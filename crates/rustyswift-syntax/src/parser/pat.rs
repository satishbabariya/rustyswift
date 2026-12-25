//! Patterns: irrefutable (`let`/`var`/`for`) and matching (`case`, `catch`).

use super::expr::mk;
use super::Parser;
use crate::ast::*;
use crate::diag::Diagnostic;
use crate::token::{Fixity, Keyword, Op, TokenKind};

impl<'a> Parser<'a> {
    /// `_`, `name` or `(p, q)`.
    pub(crate) fn parse_irrefutable_pattern(&mut self) -> Pattern {
        self.nested(|p| p.parse_irrefutable_pattern_inner(), |sp| Pattern { kind: PatternKind::Wildcard, span: sp })
    }

    fn parse_irrefutable_pattern_inner(&mut self) -> Pattern {
        let tok = self.tok().clone();
        let lo = tok.span;
        match &tok.kind {
            TokenKind::Underscore => {
                self.bump();
                Pattern { kind: PatternKind::Wildcard, span: lo }
            }
            TokenKind::Ident { name, .. } => {
                self.bump();
                Pattern { kind: PatternKind::Ident(Ident { name: name.clone(), span: lo }), span: lo }
            }
            TokenKind::LParen => {
                let open = self.bump().span;
                let mut elems = Vec::new();
                let mut trailing = false;
                loop {
                    if self.eat(TokenKind::RParen) {
                        break;
                    }
                    let mark = self.progress_marker();
                    elems.push(self.parse_irrefutable_pattern());
                    if self.eat(TokenKind::Comma) {
                        trailing = true;
                        continue;
                    }
                    trailing = false;
                    if !self.expect_closing(TokenKind::RParen, open) {
                        self.recover_to(&[TokenKind::RParen]);
                        self.eat(TokenKind::RParen);
                    }
                    let _ = mark;
                    break;
                }
                let span = open.to(self.prev_span);
                if elems.len() == 1 && !trailing
                    && let Some(mut p) = elems.pop() {
                        p.span = span;
                        return p;
                    }
                Pattern { kind: PatternKind::Tuple(elems), span }
            }
            TokenKind::Keyword(kw @ (Keyword::Let | Keyword::Var)) => {
                let d = Diagnostic::error(lo, format!("`{}` cannot appear nested inside another `let` or `var` pattern", kw.as_str()))
                    .with_suggestion(lo.to(self.nth(1).span.shrink_to_lo()), "", "remove it");
                self.emit(d);
                self.bump();
                // skip any further `let`/`var` here: one error is enough, and no recursion
                while matches!(self.tok().kind, TokenKind::Keyword(Keyword::Let | Keyword::Var)) {
                    self.bump();
                }
                self.parse_irrefutable_pattern()
            }
            _ => {
                self.expect_thing("identifier");
                self.expect_thing("`_`");
                self.expect_thing("`(`");
                if let TokenKind::Keyword(kw) = tok.kind {
                    if let Some(d) = self.build_expected_error() {
                        let d = d.with_suggestion(lo, format!("`{}`", kw.as_str()), "escape the keyword with backticks to use it as a name");
                        self.emit(d);
                    }
                } else {
                    self.error_expected();
                }
                Pattern { kind: PatternKind::Wildcard, span: lo.shrink_to_lo() }
            }
        }
    }

    /// A matching pattern (switch cases, `if case`, `catch`).
    pub(crate) fn parse_pattern(&mut self) -> Pattern {
        if !self.enter() {
            let sp = self.span();
            self.leave();
            return Pattern { kind: PatternKind::Wildcard, span: sp };
        }
        let p = self.parse_pattern_inner();
        self.leave();
        p
    }

    fn parse_pattern_inner(&mut self) -> Pattern {
        let tok = self.tok().clone();
        let lo = tok.span;
        let mut pat = match &tok.kind {
            TokenKind::Keyword(Keyword::Let | Keyword::Var) => {
                let is_let = self.bump().is_kw(Keyword::Let);
                let outer = std::mem::replace(&mut self.in_binding_pattern, true);
                let inner = self.parse_pattern();
                self.in_binding_pattern = outer;
                return Pattern { kind: PatternKind::Binding { is_let, inner: Box::new(inner) }, span: lo.to(self.prev_span) };
            }
            TokenKind::Keyword(Keyword::Is) => {
                self.bump();
                let ty = self.parse_type();
                return Pattern { kind: PatternKind::Is(ty), span: lo.to(self.prev_span) };
            }
            TokenKind::Underscore => {
                self.bump();
                Pattern { kind: PatternKind::Wildcard, span: lo }
            }
            TokenKind::LParen => self.parse_tuple_pattern(),
            TokenKind::Period => {
                self.bump();
                if !self.at_name_like() {
                    self.expect_thing("enum case name");
                    self.error_expected();
                    return Pattern { kind: PatternKind::Wildcard, span: lo };
                }
                let case = self.bump_name();
                let payload = self.parse_pattern_payload_opt();
                Pattern { kind: PatternKind::EnumCase { ty: None, case, payload }, span: lo.to(self.prev_span) }
            }
            TokenKind::Ident { .. } | TokenKind::Keyword(Keyword::SelfType) if self.nth(1).kind == TokenKind::Period || self.nth(1).is_op(Op::Lt) => {
                self.parse_path_case_pattern()
            }
            TokenKind::Ident { name, .. } => {
                self.bump();
                let id = Ident { name: name.clone(), span: lo };
                if self.at(&TokenKind::LParen) && !self.tok().at_line_start {
                    let d = Diagnostic::error(lo, format!("enum case pattern `{name}(...)` needs a leading `.`"))
                        .with_suggestion(lo.shrink_to_lo(), ".", "add `.` to match an enum case");
                    self.emit(d);
                    let payload = self.parse_pattern_payload_opt();
                    Pattern { kind: PatternKind::EnumCase { ty: None, case: id, payload }, span: lo.to(self.prev_span) }
                } else if self.in_binding_pattern {
                    Pattern { kind: PatternKind::Ident(id), span: lo }
                } else {
                    // `case limit:`: the value of `limit`, compared with `==` (an undeclared
                    // name gets the bare-identifier error from the lowering)
                    Pattern { kind: PatternKind::Literal(Expr { kind: ExprKind::Ident(id, vec![]), span: lo }), span: lo }
                }
            }
            // an expression pattern of an array literal: `case ([3, 2], _)` (matched by `==`)
            TokenKind::LBracket => {
                let e = self.parse_unary();
                match e.kind {
                    // `[7]?`: the optional's value (`.some([7])`)
                    ExprKind::OptionalChain(inner) => {
                        let lit = Pattern { span: inner.span, kind: PatternKind::Literal(*inner) };
                        Pattern { span: e.span, kind: PatternKind::OptionalSome(Box::new(lit)) }
                    }
                    _ => Pattern { span: e.span, kind: PatternKind::Literal(e) },
                }
            }
            TokenKind::Op(op @ (Op::HalfOpen | Op::Closed), Fixity::Prefix) => {
                let closed = *op == Op::Closed;
                self.bump();
                let hi = self.parse_unary();
                Pattern { kind: PatternKind::Range { lo: None, hi: Some(hi), closed }, span: lo.to(self.prev_span) }
            }
            _ => match self.parse_literal_expr() {
                Some(e) => Pattern { span: e.span, kind: PatternKind::Literal(e) },
                None => {
                    self.expect_thing("pattern");
                    self.error_expected();
                    return Pattern { kind: PatternKind::Wildcard, span: lo.shrink_to_lo() };
                }
            },
        };
        // ranges `1...5`, `0..<n`, `5...`
        let bound_ok = matches!(pat.kind, PatternKind::Literal(_) | PatternKind::Ident(_))
            || matches!(&pat.kind, PatternKind::EnumCase { ty: Some(_), payload: None, .. });
        if bound_ok
            && let TokenKind::Op(op @ (Op::HalfOpen | Op::Closed), fix) = self.tok().kind {
                let closed = op == Op::Closed;
                let lo_expr = pattern_to_expr(&pat);
                if fix == Fixity::Postfix && closed {
                    self.bump();
                    pat = Pattern { kind: PatternKind::Range { lo: Some(lo_expr), hi: None, closed }, span: lo.to(self.prev_span) };
                } else if fix == Fixity::Binary {
                    self.bump();
                    let hi = self.parse_unary();
                    pat = Pattern { kind: PatternKind::Range { lo: Some(lo_expr), hi: Some(hi), closed }, span: lo.to(self.prev_span) };
                }
            }
        // `x?`
        while matches!(self.tok().kind, TokenKind::Op(Op::Question, Fixity::Postfix)) {
            self.bump();
            pat = Pattern { kind: PatternKind::OptionalSome(Box::new(pat)), span: lo.to(self.prev_span) };
        }
        pat
    }

    fn parse_tuple_pattern(&mut self) -> Pattern {
        let open = self.bump().span;
        let mut elems = Vec::new();
        let mut trailing = false;
        loop {
            if self.eat(TokenKind::RParen) {
                break;
            }
            // tuple element labels `(x: let a, y: _)` are positional: drop them
            if matches!(self.tok().kind, TokenKind::Ident { .. }) && self.nth(1).kind == TokenKind::Colon {
                self.bump();
                self.bump();
            }
            let mut e = self.parse_pattern();
            // `.failure(let e as NetError)`: a cast inside a payload
            if self.eat_kw(Keyword::As) {
                let ty = self.parse_type();
                let span = e.span.to(ty.span);
                e = Pattern { kind: PatternKind::Cast(Box::new(e), ty), span };
            }
            elems.push(e);
            if self.eat(TokenKind::Comma) {
                trailing = true;
                continue;
            }
            trailing = false;
            if !self.expect_closing(TokenKind::RParen, open) {
                self.recover_to(&[TokenKind::RParen]);
                self.eat(TokenKind::RParen);
            }
            break;
        }
        let span = open.to(self.prev_span);
        if elems.len() == 1 && !trailing
            && let Some(mut p) = elems.pop() {
                p.span = span;
                return p;
            }
        Pattern { kind: PatternKind::Tuple(elems), span }
    }

    /// `Shape.circle(radius: let r)`, `Result<Int, E>.success(let x)`
    fn parse_path_case_pattern(&mut self) -> Pattern {
        let lo = self.span();
        let mut segs: Vec<PathSegment> = Vec::new();
        let first = self.bump_name();
        let generic_args = self.try_parse_expr_generic_args().unwrap_or_default();
        segs.push(PathSegment { name: first, generic_args });
        while self.at(&TokenKind::Period) {
            self.bump();
            if !self.at_name_like() {
                self.expect_thing("enum case name");
                self.error_expected();
                break;
            }
            let name = self.bump_name();
            let generic_args = if self.at(&TokenKind::Period) { self.try_parse_expr_generic_args().unwrap_or_default() } else { vec![] };
            segs.push(PathSegment { name, generic_args });
        }
        if segs.len() < 2 {
            let span = lo.to(self.prev_span);
            let name = segs.pop().map(|s| s.name).unwrap_or(Ident { name: String::new(), span });
            return Pattern { kind: PatternKind::Ident(name), span };
        }
        let case = segs.pop().map(|s| s.name).unwrap_or(Ident { name: String::new(), span: lo });
        let payload = self.parse_pattern_payload_opt();
        Pattern { kind: PatternKind::EnumCase { ty: Some(segs), case, payload }, span: lo.to(self.prev_span) }
    }

    /// Optional `(label: pat, pat)` after an enum case name.
    fn parse_pattern_payload_opt(&mut self) -> Option<Vec<PatternArg>> {
        if !self.at(&TokenKind::LParen) || self.tok().at_line_start {
            return None;
        }
        let open = self.bump().span;
        let mut args = Vec::new();
        loop {
            if self.eat(TokenKind::RParen) {
                break;
            }
            let label = if self.at_name_like() && self.nth(1).kind == TokenKind::Colon {
                let id = self.bump_name();
                self.bump();
                Some(id)
            } else {
                None
            };
            let mut pattern = self.parse_pattern();
            // `.failure(let e as NetError)`: a cast inside a payload
            if self.eat_kw(Keyword::As) {
                let ty = self.parse_type();
                let span = pattern.span.to(ty.span);
                pattern = Pattern { kind: PatternKind::Cast(Box::new(pattern), ty), span };
            }
            args.push(PatternArg { label, pattern });
            if self.eat(TokenKind::Comma) {
                continue;
            }
            if !self.expect_closing(TokenKind::RParen, open) {
                self.recover_to(&[TokenKind::RParen]);
                self.eat(TokenKind::RParen);
            }
            break;
        }
        Some(args)
    }

    /// Literal for patterns: numbers (possibly negated), strings, chars, bools, `nil`.
    fn parse_literal_expr(&mut self) -> Option<Expr> {
        let tok = self.tok().clone();
        let lo = tok.span;
        let kind = match &tok.kind {
            TokenKind::Int(s) => ExprKind::Int(s.clone()),
            TokenKind::Float(s) => ExprKind::Float(s.clone()),
            TokenKind::Char(c) => ExprKind::Char(*c),
            TokenKind::Keyword(Keyword::True) => ExprKind::Bool(true),
            TokenKind::Keyword(Keyword::False) => ExprKind::Bool(false),
            TokenKind::Keyword(Keyword::Nil) => ExprKind::Nil,
            TokenKind::Str(lit) => {
                self.bump();
                let parts = self.lower_str(lit);
                return Some(mk(ExprKind::Str(parts), lo));
            }
            TokenKind::Op(Op::Minus, _) if matches!(self.nth(1).kind, TokenKind::Int(_) | TokenKind::Float(_)) => {
                self.bump();
                let inner = self.parse_literal_expr()?;
                return Some(mk(ExprKind::Unary(UnOp::Neg, Box::new(inner)), lo.to(self.prev_span)));
            }
            _ => return None,
        };
        self.bump();
        Some(mk(kind, lo))
    }
}

fn pattern_to_expr(p: &Pattern) -> Expr {
    match &p.kind {
        PatternKind::Literal(e) => e.clone(),
        PatternKind::Ident(id) => mk(ExprKind::Ident(id.clone(), vec![]), p.span),
        // `Int.min..<0`: a static member as a range bound
        PatternKind::EnumCase { ty: Some(segs), case, payload: None } if !segs.is_empty() => {
            let first = &segs[0];
            let mut e = mk(ExprKind::Ident(first.name.clone(), first.generic_args.clone()), first.name.span);
            for s in &segs[1..] {
                e = mk(ExprKind::Member(Box::new(e), s.name.clone()), first.name.span.to(s.name.span));
            }
            mk(ExprKind::Member(Box::new(e), case.clone()), p.span)
        }
        _ => mk(ExprKind::Error, p.span),
    }
}
