//! Types.

use super::Parser;
use crate::ast::*;
use crate::diag::Diagnostic;
use crate::span::Span;
use crate::token::{Fixity, Keyword, Op, TokenKind};

/// Nesting of function types inside function types (`((Int) -> Int) -> Int` is 2) past which
/// the parser reports an error: rustc takes seconds at 20 levels and runs out of memory at 30
/// (issue #86, an upstream problem with nested `dyn Fn` types).
const MAX_FN_TYPE_NESTING: u32 = 16;

/// How deeply function types nest in `t` (0: none). Types are at most `MAX_DEPTH` deep.
fn fn_nesting(t: &Type) -> u32 {
    let max = |ts: &[Type]| ts.iter().map(fn_nesting).max().unwrap_or(0);
    match &t.kind {
        TypeKind::Function { params, ret, .. } => 1 + max(params).max(fn_nesting(ret)),
        TypeKind::Array(e) | TypeKind::Optional(e) => fn_nesting(e),
        TypeKind::Dictionary(k, v) => fn_nesting(k).max(fn_nesting(v)),
        TypeKind::Tuple(ts, _) | TypeKind::Some(ts) | TypeKind::Any(ts) | TypeKind::Composition(ts) => max(ts),
        TypeKind::Path(segs) => segs.iter().map(|s| max(&s.generic_args)).max().unwrap_or(0),
        _ => 0,
    }
}

impl<'a> Parser<'a> {
    /// A full type, including `P & Q` compositions and function types.
    pub(crate) fn parse_type(&mut self) -> Type {
        if !self.enter() {
            let sp = self.span();
            self.leave();
            return Type { kind: TypeKind::Infer, span: sp };
        }
        let t = self.parse_type_inner();
        self.leave();
        t
    }

    fn parse_type_inner(&mut self) -> Type {
        // `@Sendable () async -> Int` is recorded on the function type (`Effects::sendable`).
        // `@MainActor () -> Void`, `@DB () -> Void`: the function type's
        // global actor, checked where a value of it is called (rustyswiftc's `isolation.rs`)
        let mut global_actor = None;
        let mut sendable = false;
        while self.at(&TokenKind::At)
            && let Some(name) = self.nth(1).ident_name().map(str::to_string)
            && (name == "Sendable"
                || name == "MainActor"
                || name.starts_with(|c: char| c.is_ascii_uppercase()) && matches!(self.nth(2).kind, TokenKind::LParen | TokenKind::At))
        {
            self.bump();
            self.bump();
            if name == "Sendable" {
                sendable = true;
            } else {
                global_actor = Some(name);
                self.actor_fn_types = true;
            }
        }
        let first = self.parse_type_postfix();
        let mut first = match (global_actor, first) {
            (Some(a), Type { kind: TypeKind::Function { params, mut effects, ret }, span }) => {
                effects.global_actor = Some(a);
                Type { kind: TypeKind::Function { params, effects, ret }, span }
            }
            (_, t) => t,
        };
        if sendable {
            mark_sendable(&mut first);
        }
        let lo = first.span;
        if !self.at_op(Op::Amp) {
            return self.maybe_unparenthesized_fn(first);
        }
        let mut elems = vec![first];
        while self.at_op(Op::Amp) {
            self.bump();
            elems.push(self.parse_type_postfix());
        }
        Type { kind: TypeKind::Composition(elems), span: lo.to(self.prev_span) }
    }

    /// `Int -> Int` is not valid: diagnose and recover as `(Int) -> Int`.
    fn maybe_unparenthesized_fn(&mut self, param: Type) -> Type {
        if !self.at_op(Op::Arrow) || matches!(param.kind, TypeKind::Function { .. }) {
            return param;
        }
        let arrow = self.span();
        let src_text = self.text(param.span).to_string();
        let d = Diagnostic::error(param.span, "single argument function types require parentheses")
            .with_label(arrow, "function type arrow")
            .with_suggestion(param.span, format!("({src_text})"), "add parentheses");
        self.emit(d);
        self.bump();
        let ret = self.parse_type();
        let span = param.span.to(ret.span);
        Type { kind: TypeKind::Function { params: vec![param], effects: Effects::default(), ret: Box::new(ret) }, span }
    }

    /// `some P`, `any P`, a simple type, then `?` suffixes.
    fn parse_type_postfix(&mut self) -> Type {
        let lo = self.span();
        let some_any = (self.at_contextual("some") || self.at_contextual("any")) && !self.nth(1).at_line_start && {
            let n = self.nth(1);
            matches!(n.kind, TokenKind::Ident { .. } | TokenKind::Keyword(Keyword::SelfType) | TokenKind::LParen | TokenKind::Op(Op::Tilde, _))
        };
        if some_any {
            let is_some = self.bump().is_contextual("some");
            // `some some …` nests: count it against MAX_DEPTH (#81)
            let infer = |sp| Type { kind: TypeKind::Infer, span: sp };
            let mut elems = vec![self.nested(|p| p.parse_type_postfix(), infer)];
            while self.at_op(Op::Amp) {
                self.bump();
                elems.push(self.nested(|p| p.parse_type_postfix(), infer));
            }
            let kind = if is_some { TypeKind::Some(elems) } else { TypeKind::Any(elems) };
            return Type { kind, span: lo.to(self.prev_span) };
        }
        let mut ty = self.parse_type_simple();
        loop {
            match self.tok().kind {
                TokenKind::Op(Op::Question, Fixity::Postfix) => {
                    self.bump();
                    ty = Type { kind: TypeKind::Optional(Box::new(ty)), span: lo.to(self.prev_span) };
                }
                TokenKind::Op(Op::Bang, Fixity::Postfix) => {
                    let sp = self.span();
                    let d = Diagnostic::error(sp, "implicitly unwrapped optionals are not supported")
                        .with_suggestion(sp, "?", "use an optional");
                    self.emit(d);
                    self.bump();
                    ty = Type { kind: TypeKind::Optional(Box::new(ty)), span: lo.to(self.prev_span) };
                }
                _ => break,
            }
        }
        ty
    }

    fn parse_type_simple(&mut self) -> Type {
        let tok = self.tok().clone();
        let lo = tok.span;
        match &tok.kind {
            TokenKind::Op(Op::Tilde, _) => {
                self.bump();
                let inner = self.parse_type_simple();
                Type { kind: TypeKind::Suppressed(Box::new(inner)), span: lo.to(self.prev_span) }
            }
            TokenKind::Keyword(Keyword::SelfType) => {
                self.bump();
                if self.at(&TokenKind::Period) && matches!(self.nth(1).kind, TokenKind::Ident { .. }) {
                    let first = PathSegment { name: Ident { name: "Self".into(), span: lo }, generic_args: vec![] };
                    return self.parse_type_path_rest(vec![first], lo);
                }
                Type { kind: TypeKind::SelfType, span: lo }
            }
            TokenKind::Ident { name, .. } => {
                self.bump();
                let generic_args = self.parse_type_generic_args_opt();
                let first = PathSegment { name: Ident { name: name.clone(), span: lo }, generic_args };
                self.parse_type_path_rest(vec![first], lo)
            }
            TokenKind::Underscore => {
                self.bump();
                Type { kind: TypeKind::Infer, span: lo }
            }
            TokenKind::LBracket => {
                let open = self.bump().span;
                let elem = self.parse_type();
                let kind = if self.eat(TokenKind::Colon) {
                    let v = self.parse_type();
                    TypeKind::Dictionary(Box::new(elem), Box::new(v))
                } else {
                    TypeKind::Array(Box::new(elem))
                };
                if !self.expect_closing(TokenKind::RBracket, open) {
                    self.recover_to(&[TokenKind::RBracket]);
                    self.eat(TokenKind::RBracket);
                }
                Type { kind, span: open.to(self.prev_span) }
            }
            TokenKind::LParen => self.parse_tuple_or_fn_type(),
            _ => {
                self.expect_thing("type");
                self.error_expected();
                Type { kind: TypeKind::Infer, span: lo.shrink_to_lo() }
            }
        }
    }

    /// `.Name<Args>` continuations of a type path.
    fn parse_type_path_rest(&mut self, mut segs: Vec<PathSegment>, lo: Span) -> Type {
        while self.at(&TokenKind::Period) && matches!(self.nth(1).kind, TokenKind::Ident { .. }) {
            self.bump();
            let t = self.bump();
            let name = Ident { name: t.ident_name().unwrap_or_default().to_string(), span: t.span };
            let generic_args = self.parse_type_generic_args_opt();
            segs.push(PathSegment { name, generic_args });
        }
        Type { kind: TypeKind::Path(segs), span: lo.to(self.prev_span) }
    }

    /// In type context `<` after a name always starts generic arguments.
    /// The type a result builder attribute names, after its `@`: `HTMLBuilder`,
    /// `ArrayBuilder<Int>`, `HTML.Builder`.
    pub(crate) fn parse_builder_attr_type(&mut self) -> Type {
        self.parse_type_simple()
    }

    pub(crate) fn parse_type_generic_args_opt(&mut self) -> Vec<Type> {
        if !self.at_op(Op::Lt) {
            return vec![];
        }
        let open = self.bump().span;
        let mut args = Vec::new();
        loop {
            if self.eat_gt() {
                break;
            }
            let mark = self.progress_marker();
            args.push(self.parse_type());
            if self.eat(TokenKind::Comma) {
                continue;
            }
            if !self.eat_gt() {
                if let Some(d) = self.build_expected_error() {
                    let d = d.with_label(open, "generic argument list starts here");
                    self.emit(d);
                }
                if self.progress_marker() == mark {
                    break;
                }
            }
            break;
        }
        args
    }

    /// `(A, B)`, `(A) -> R`, `(x: Int) async throws -> R`, `()`
    fn parse_tuple_or_fn_type(&mut self) -> Type {
        let open = self.bump().span;
        let mut elems = Vec::new();
        let mut trailing_comma = false;
        let mut had_label = false;
        let mut labels: Vec<Option<String>> = Vec::new();
        loop {
            if self.eat(TokenKind::RParen) {
                break;
            }
            let mark = self.progress_marker();
            // element labels `(x: Int, y: Int)`, also `_ x: Int` (parameter names in function types)
            let mut label = None;
            if matches!(self.tok().kind, TokenKind::Ident { .. } | TokenKind::Underscore) && self.nth(1).kind == TokenKind::Colon {
                if let TokenKind::Ident { name, .. } = self.bump().kind {
                    label = Some(name.to_string());
                }
                self.bump();
                had_label = true;
            } else if matches!(self.tok().kind, TokenKind::Keyword(k) if !matches!(k, Keyword::Inout | Keyword::Let | Keyword::Var)) && self.nth(1).kind == TokenKind::Colon {
                // a keyword as a label: `case variable(String, default: String?)`
                label = Some(self.bump_name().name);
                self.bump();
                had_label = true;
            } else if matches!(self.tok().kind, TokenKind::Ident { .. } | TokenKind::Underscore)
                && matches!(self.nth(1).kind, TokenKind::Ident { .. })
                && self.nth(2).kind == TokenKind::Colon
            {
                self.bump();
                self.bump();
                self.bump();
                had_label = true;
            }
            labels.push(label);
            let mode_tok = self.tok().clone();
            let (mode, sendable) = self.parse_param_mode_sendable();
            if !matches!(mode, ParamMode::Owned | ParamMode::Inout | ParamMode::Borrowing) {
                self.error(
                    mode_tok.span,
                    format!("`{}` in function types is not supported in rustyswift", self.token_text(&mode_tok)),
                );
            }
            self.eat_sending();
            let mut t = self.parse_type();
            if sendable {
                mark_sendable(&mut t);
            }
            // `(inout T) -> Void`: the parameter type `inout<T>`, a `&mut T` (`crate::ast::INOUT_TYPE`);
            // `(borrowing T) -> Bool`: `borrowing<T>`, a `&T` (`crate::ast::BORROWING_TYPE`)
            let wrapper = match mode {
                ParamMode::Inout => Some(INOUT_TYPE),
                ParamMode::Borrowing => Some(BORROWING_TYPE),
                _ => None,
            };
            let t = if let Some(w) = wrapper {
                let span = mode_tok.span.to(t.span);
                Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: w.into(), span: mode_tok.span }, generic_args: vec![t] }]), span }
            } else {
                t
            };
            elems.push(t);
            if self.eat(TokenKind::Comma) {
                trailing_comma = true;
                continue;
            }
            trailing_comma = false;
            if !self.expect_closing(TokenKind::RParen, open) {
                self.recover_to(&[TokenKind::RParen]);
                self.eat(TokenKind::RParen);
            }
            if self.progress_marker() == mark {
                break;
            }
            break;
        }
        let paren_span = open.to(self.prev_span);
        let is_fn = self.at_op(Op::Arrow)
            || self.at_kw(Keyword::Throws)
            || self.at_kw(Keyword::Rethrows)
            || (self.at_contextual("async") && (self.nth(1).is_op(Op::Arrow) || self.nth(1).is_kw(Keyword::Throws)));
        if is_fn {
            let effects = self.parse_effects();
            let ret = if self.check_op(Op::Arrow) {
                self.bump();
                self.eat_sending();
                self.parse_type()
            } else {
                self.error_expected();
                Type { kind: TypeKind::Tuple(vec![], vec![]), span: self.span().shrink_to_lo() }
            };
            let span = open.to(self.prev_span);
            let t = Type { kind: TypeKind::Function { params: elems, effects, ret: Box::new(ret) }, span };
            if fn_nesting(&t) == MAX_FN_TYPE_NESTING + 1 {
                // issue #86: each level becomes a `Box<dyn Fn(…)>`, and rustc's compile time
                // (and memory) grows exponentially with their nesting
                let d = Diagnostic::error(span, format!("function type is nested too deeply (more than {MAX_FN_TYPE_NESTING} levels)"))
                    .with_note("give an inner function type a name with `typealias`, or restructure the code");
                self.emit(d);
            }
            return t;
        }
        if elems.len() == 1 && !trailing_comma && !had_label
            && let Some(mut t) = elems.pop() {
                t.span = paren_span;
                return t;
            }
        if labels.iter().all(Option::is_none) {
            labels.clear();
        }
        Type { kind: TypeKind::Tuple(elems, labels), span: paren_span }
    }
}

/// `@Sendable` written before a function type: set `Effects::sendable` on it.
pub(crate) fn mark_sendable(t: &mut Type) {
    if let TypeKind::Function { effects, .. } = &mut t.kind {
        effects.sendable = true;
    }
}
