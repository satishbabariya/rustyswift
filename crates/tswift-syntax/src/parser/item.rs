//! Declarations: attributes, modifiers, `func`, `init`, `let`/`var`, `struct`, `enum`,
//! `protocol`, `extension`, `typealias`, `import`, `associatedtype`.

use super::Parser;
use crate::ast::*;
use crate::diag::Diagnostic;
use crate::span::Span;
use crate::token::{Keyword, Op, Token, TokenKind};

/// Where a declaration appears (affects what is allowed).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DeclCtx {
    /// top level or inside a function body
    Local,
    Struct,
    Enum,
    Protocol,
    Extension,
}

const CONTEXTUAL_MODIFIERS: &[&str] = &["mutating", "consuming", "borrowing", "indirect"];
const UNSUPPORTED_MODIFIERS: &[&str] =
    &["nonmutating", "final", "override", "lazy", "open", "package", "weak", "unowned", "convenience", "required", "dynamic", "nonisolated", "optional"];

fn is_decl_keyword(t: &Token) -> bool {
    matches!(
        t.kind,
        TokenKind::Keyword(
            Keyword::Let
                | Keyword::Var
                | Keyword::Func
                | Keyword::Struct
                | Keyword::Enum
                | Keyword::Protocol
                | Keyword::Extension
                | Keyword::Typealias
                | Keyword::Import
                | Keyword::Init
                | Keyword::Class
                | Keyword::Deinit
                | Keyword::Subscript
                | Keyword::Operator
        )
    ) || t.is_contextual("associatedtype")
}

fn is_reserved_modifier(t: &Token) -> bool {
    matches!(t.kind, TokenKind::Keyword(Keyword::Public | Keyword::Private | Keyword::Fileprivate | Keyword::Internal | Keyword::Static))
}

impl<'a> Parser<'a> {
    /// Is `nth(i)` a contextual modifier (followed by a declaration keyword or modifier)?
    fn is_contextual_modifier_at(&self, i: usize) -> bool {
        let t = self.nth(i);
        let is_mod = CONTEXTUAL_MODIFIERS.iter().chain(UNSUPPORTED_MODIFIERS).any(|m| t.is_contextual(m));
        if !is_mod {
            return false;
        }
        let next = self.nth(i + 1);
        is_decl_keyword(next) || is_reserved_modifier(next) || next.is_kw(Keyword::Case) || self.is_contextual_modifier_at(i + 1)
    }

    /// Does a declaration start here (after skipping attributes and modifiers)?
    pub(crate) fn at_decl_start(&self) -> bool {
        let t = self.tok();
        if t.kind == TokenKind::At {
            return true;
        }
        let mut i = 0;
        loop {
            let t = self.nth(i);
            if is_reserved_modifier(t) || self.is_contextual_modifier_at(i) {
                i += 1;
                // `private(set)`
                if self.nth(i).kind == TokenKind::LParen && self.nth(i + 2).kind == TokenKind::RParen {
                    i += 3;
                }
                continue;
            }
            return is_decl_keyword(t);
        }
    }

    // ───────────────────────────────────────────────────────── attributes / modifiers

    fn parse_attributes(&mut self) -> Vec<Attribute> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::At) {
            let lo = self.bump().span;
            let Some(name) = self.parse_ident() else {
                break;
            };
            let mut args = Vec::new();
            if self.at(&TokenKind::LParen) && !self.tok().at_line_start {
                let open = self.bump().span;
                loop {
                    if self.eat(TokenKind::RParen) {
                        break;
                    }
                    match self.parse_ident() {
                        Some(id) => args.push(id),
                        None => {
                            self.recover_to(&[TokenKind::RParen]);
                            self.eat(TokenKind::RParen);
                            break;
                        }
                    }
                    if self.eat(TokenKind::Comma) {
                        continue;
                    }
                    if !self.expect_closing(TokenKind::RParen, open) {
                        self.recover_to(&[TokenKind::RParen]);
                        self.eat(TokenKind::RParen);
                    }
                    break;
                }
            }
            attrs.push(Attribute { name, args, span: lo.to(self.prev_span) });
        }
        attrs
    }

    fn parse_modifiers(&mut self) -> (Visibility, Modifiers) {
        let mut vis = Visibility::Default;
        let mut vis_span: Option<Span> = None;
        let mut mods = Modifiers::default();
        loop {
            let t = self.tok().clone();
            let new_vis = match t.kind {
                TokenKind::Keyword(Keyword::Public) => Some(Visibility::Public),
                TokenKind::Keyword(Keyword::Private) => Some(Visibility::Private),
                TokenKind::Keyword(Keyword::Fileprivate) => Some(Visibility::FilePrivate),
                TokenKind::Keyword(Keyword::Internal) => Some(Visibility::Internal),
                _ => None,
            };
            if let Some(v) = new_vis {
                self.bump();
                if let Some(prev) = vis_span {
                    let d = Diagnostic::error(t.span, "multiple access-control modifiers").with_label(prev, "first modifier here");
                    self.emit(d);
                }
                vis = v;
                vis_span = Some(t.span);
                // `private(set)`
                if self.at(&TokenKind::LParen) && !self.tok().at_line_start {
                    let open = self.bump().span;
                    self.error(open.to(self.span()), "access modifiers with arguments (like `private(set)`) are not supported");
                    self.recover_to(&[TokenKind::RParen]);
                    self.eat(TokenKind::RParen);
                }
                continue;
            }
            if t.is_kw(Keyword::Static) {
                self.bump();
                mods.is_static = true;
                continue;
            }
            if self.is_contextual_modifier_at(0) {
                self.bump();
                match t.ident_name() {
                    Some("mutating") => mods.is_mutating = true,
                    Some("consuming") => mods.is_consuming = true,
                    Some("borrowing") => mods.is_borrowing = true,
                    Some("indirect") => mods.is_indirect = true,
                    Some(other) => {
                        let d = Diagnostic::error(t.span, format!("`{other}` is not supported in tswift"))
                            .with_suggestion(Span::new(t.span.lo, self.span().lo), "", "remove it");
                        self.emit(d);
                    }
                    None => {}
                }
                continue;
            }
            break;
        }
        (vis, mods)
    }

    // ───────────────────────────────────────────────────────── declarations

    /// Parse one declaration (several items for `let a = 1, b = 2`).
    pub(crate) fn parse_decl(&mut self, ctx: DeclCtx) -> Vec<Item> {
        let lo = self.span();
        let attrs = self.parse_attributes();
        let (vis, mods) = self.parse_modifiers();
        let item = |p: &Parser<'_>, kind: ItemKind, attrs: Vec<Attribute>, mods: Modifiers| Item { attrs, vis, mods, kind, span: lo.to(p.prev_span) };
        let tok = self.tok().clone();
        match tok.kind {
            TokenKind::Keyword(Keyword::Let | Keyword::Var) => {
                let decls = self.parse_var_decls(ctx);
                decls
                    .into_iter()
                    .map(|(d, span)| Item { attrs: attrs.clone(), vis, mods: mods.clone(), kind: ItemKind::Var(d), span: lo.to(span) })
                    .collect()
            }
            TokenKind::Keyword(Keyword::Func) => {
                let f = self.parse_func();
                vec![item(self, ItemKind::Func(f), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Init) => {
                let f = self.parse_init();
                vec![item(self, ItemKind::Init(f), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Struct | Keyword::Class) => {
                if tok.is_kw(Keyword::Class) {
                    let d = Diagnostic::error(tok.span, "classes are not supported in tswift")
                        .with_suggestion(tok.span, "struct", "use a `struct`");
                    self.emit(d);
                }
                let s = self.parse_struct();
                vec![item(self, ItemKind::Struct(s), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Enum) => {
                let e = self.parse_enum();
                vec![item(self, ItemKind::Enum(e), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Protocol) => {
                let p = self.parse_protocol();
                vec![item(self, ItemKind::Protocol(p), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Extension) => {
                let e = self.parse_extension();
                vec![item(self, ItemKind::Extension(e), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Typealias) => {
                let t = self.parse_typealias();
                vec![item(self, ItemKind::TypeAlias(t), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Import) => {
                self.bump();
                let mut path = Vec::new();
                if let Some(id) = self.parse_ident() {
                    path.push(id);
                    while self.at(&TokenKind::Period) && !self.tok().at_line_start {
                        self.bump();
                        match self.parse_ident() {
                            Some(id) => path.push(id),
                            None => break,
                        }
                    }
                }
                vec![item(self, ItemKind::Import(path), attrs, mods)]
            }
            TokenKind::Ident { .. } if tok.is_contextual("associatedtype") => {
                if ctx != DeclCtx::Protocol {
                    self.error(tok.span, "`associatedtype` is only allowed inside a protocol");
                }
                self.bump();
                let name = self.parse_ident().unwrap_or_else(|| Ident { name: String::new(), span: self.prev_span });
                let bounds = if self.eat(TokenKind::Colon) { self.parse_inheritance_list() } else { vec![] };
                let default = if self.eat_op(Op::Assign) { Some(self.parse_type()) } else { None };
                if self.at_kw(Keyword::Where) {
                    let sp = self.span();
                    self.error(sp, "`where` clauses on associated types are not supported");
                    let _ = self.parse_where_clause();
                }
                vec![item(self, ItemKind::AssociatedType(AssociatedTypeDecl { name, bounds, default }), attrs, mods)]
            }
            TokenKind::Keyword(kw @ (Keyword::Deinit | Keyword::Subscript | Keyword::Operator)) => {
                let what = match kw {
                    Keyword::Deinit => "`deinit` is not supported in tswift; implement `Drop` instead",
                    Keyword::Subscript => "`subscript` declarations are not supported in tswift",
                    _ => "operator declarations are not supported in tswift",
                };
                self.error(tok.span, what);
                self.skip_decl();
                vec![]
            }
            _ => {
                self.expect_thing("declaration");
                self.error_expected();
                vec![]
            }
        }
    }

    /// Skip an unsupported declaration: to the end of the line, including a `{ }` body.
    fn skip_decl(&mut self) {
        self.bump();
        loop {
            let t = self.tok();
            if t.kind == TokenKind::Eof || t.kind == TokenKind::RBrace || (t.at_line_start && t.kind != TokenKind::LBrace) {
                return;
            }
            if t.kind == TokenKind::LBrace {
                self.bump();
                self.recover_to(&[TokenKind::RBrace]);
                self.eat(TokenKind::RBrace);
                return;
            }
            self.bump();
        }
    }

    /// `{ members }` of a struct / extension / protocol (enums use their own loop).
    fn parse_member_block(&mut self, ctx: DeclCtx) -> Vec<Item> {
        let mut members = Vec::new();
        let mut cases = Vec::new();
        self.parse_member_block_into(ctx, &mut members, &mut cases);
        members
    }

    fn parse_member_block_into(&mut self, ctx: DeclCtx, members: &mut Vec<Item>, cases: &mut Vec<EnumCase>) {
        if !self.check(TokenKind::LBrace) {
            self.error_expected();
            return;
        }
        let open = self.bump().span;
        loop {
            while self.eat(TokenKind::Semi) {}
            if self.at(&TokenKind::RBrace) || self.at_eof() {
                break;
            }
            self.expected.clear();
            let start = self.progress_marker();
            let nd = self.diags.len();
            let is_case = self.at_kw(Keyword::Case) || (self.at_contextual("indirect") && self.nth(1).is_kw(Keyword::Case));
            if is_case {
                if ctx == DeclCtx::Enum {
                    self.parse_enum_cases(cases);
                } else {
                    let sp = self.span();
                    self.error(sp, "enum cases are only allowed inside an `enum`");
                    self.recover_to_stmt_end();
                }
            } else if self.at_decl_start() {
                members.extend(self.parse_decl(ctx));
            } else {
                self.expect_thing("declaration");
                if let Some(d) = self.build_expected_error() {
                    let d = d.with_note("only declarations are allowed in a type body; statements belong inside a `func`");
                    self.emit(d);
                }
            }
            if self.diags.len() > nd {
                self.recover_to_stmt_end();
            } else {
                let t = self.tok();
                if !(t.at_line_start || matches!(t.kind, TokenKind::Semi | TokenKind::RBrace | TokenKind::Eof)) {
                    let sp = self.span();
                    let at = self.prev_span.shrink_to_hi();
                    let d = Diagnostic::error(sp, "consecutive declarations on a line must be separated by `;`")
                        .with_label(at, "expected `;` or a newline here")
                        .with_suggestion(at, ";", "add `;`");
                    self.emit(d);
                }
            }
            if self.progress_marker() == start {
                self.bump();
                self.recover_to_stmt_end();
            }
        }
        if !self.expect_closing(TokenKind::RBrace, open) {
            self.recover_to(&[TokenKind::RBrace]);
            self.eat(TokenKind::RBrace);
        }
    }

    fn parse_var_decls(&mut self, ctx: DeclCtx) -> Vec<(VarDecl, Span)> {
        let is_let = self.bump().is_kw(Keyword::Let);
        let mut out = Vec::new();
        loop {
            let pattern = self.parse_irrefutable_pattern();
            let ty = if self.eat(TokenKind::Colon) { Some(self.parse_type()) } else { None };
            let init = if self.eat_op(Op::Assign) { Some(self.parse_expr()) } else { None };
            let mut getter = None;
            if init.is_none() && self.at(&TokenKind::LBrace) && !self.tok().at_line_start {
                if is_let {
                    let sp = self.span();
                    self.error(sp, "computed properties must be declared with `var`");
                }
                getter = self.parse_accessor_block(ctx);
            }
            out.push((VarDecl { is_let, pattern, ty, init, getter }, self.prev_span));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        out
    }

    /// `{ stmts }`, `{ get { ... } }` or (in protocols) `{ get }`.
    fn parse_accessor_block(&mut self, ctx: DeclCtx) -> Option<Block> {
        let open = self.bump().span;
        let accessor_names = ["get", "set", "willSet", "didSet", "_modify", "_read"];
        let is_accessor_form = accessor_names.iter().any(|n| self.at_contextual(n))
            && matches!(self.nth(1).kind, TokenKind::LBrace | TokenKind::RBrace | TokenKind::LParen | TokenKind::Ident { .. });
        if !is_accessor_form {
            let stmts = self.parse_stmt_list(super::stmt::ListEnd::Brace);
            if !self.expect_closing(TokenKind::RBrace, open) {
                self.recover_to(&[TokenKind::RBrace]);
                self.eat(TokenKind::RBrace);
            }
            if ctx == DeclCtx::Protocol {
                self.error(open.to(self.prev_span), "protocol property requirements cannot have a body; write `{ get }`");
            }
            return Some(Block { stmts, span: open.to(self.prev_span) });
        }
        let mut getter = None;
        loop {
            if self.at(&TokenKind::RBrace) || self.at_eof() {
                break;
            }
            let mark = self.progress_marker();
            let t = self.tok().clone();
            if t.is_contextual("get") {
                self.bump();
                if self.at(&TokenKind::LBrace) {
                    getter = Some(self.parse_block());
                    if ctx == DeclCtx::Protocol {
                        self.error(t.span, "protocol property requirements cannot have a body; write `{ get }`");
                    }
                } else if ctx != DeclCtx::Protocol {
                    self.check(TokenKind::LBrace);
                    self.error_expected();
                }
            } else if accessor_names[1..].iter().any(|n| t.is_contextual(n)) {
                let name = t.ident_name().unwrap_or("set").to_string();
                let d = Diagnostic::error(t.span, format!("`{name}` accessors are not supported in tswift; properties are read-only or stored"));
                self.emit(d);
                self.bump();
                if self.at(&TokenKind::LParen) {
                    self.bump();
                    self.recover_to(&[TokenKind::RParen]);
                    self.eat(TokenKind::RParen);
                }
                if self.at(&TokenKind::LBrace) {
                    let _ = self.parse_block();
                }
            } else if self.at_contextual("mutating") || self.at_contextual("nonmutating") {
                self.error(t.span, "accessor modifiers are not supported in tswift");
                self.bump();
            } else {
                self.check_contextual("get");
                self.check(TokenKind::RBrace);
                self.error_expected();
                self.recover_to(&[TokenKind::RBrace]);
                break;
            }
            if self.progress_marker() == mark {
                self.bump();
            }
        }
        if !self.expect_closing(TokenKind::RBrace, open) {
            self.recover_to(&[TokenKind::RBrace]);
            self.eat(TokenKind::RBrace);
        }
        getter
    }

    fn parse_func(&mut self) -> FuncDecl {
        self.bump(); // func
        let name = if let TokenKind::Op(op, _) = self.tok().kind {
            let sp = self.span();
            let d = Diagnostic::error(sp, format!("operator functions like `{}` are not supported in tswift", op.as_str()))
                .with_note("conform to `Equatable`/`Hashable`/`Comparable` (derived) or implement the Rust operator trait instead");
            self.emit(d);
            self.bump();
            Ident { name: op.as_str().to_string(), span: sp }
        } else {
            self.parse_ident().unwrap_or_else(|| Ident { name: String::new(), span: self.span().shrink_to_lo() })
        };
        let mut generics = self.parse_generic_params_opt(name.span);
        let params = self.parse_params();
        let effects = self.parse_effects();
        let ret = if self.eat_op(Op::Arrow) { Some(self.parse_type()) } else { None };
        if self.at_kw(Keyword::Where) {
            generics.where_clause = self.parse_where_clause();
        }
        let body = if self.at(&TokenKind::LBrace) {
            Some(self.parse_block())
        } else {
            self.record("`{`");
            None
        };
        FuncDecl { name, generics, params, effects, ret, body }
    }

    fn parse_init(&mut self) -> InitDecl {
        let kw_span = self.bump().span;
        let failable = match self.tok().kind {
            TokenKind::Op(Op::Question, crate::token::Fixity::Postfix) => {
                self.bump();
                true
            }
            TokenKind::Op(Op::Bang, crate::token::Fixity::Postfix) => {
                let sp = self.span();
                let d = Diagnostic::error(sp, "implicitly unwrapped `init!` is not supported").with_suggestion(sp, "?", "use `init?`");
                self.emit(d);
                self.bump();
                true
            }
            _ => false,
        };
        let mut generics = self.parse_generic_params_opt(kw_span);
        let params = self.parse_params();
        let effects = self.parse_effects();
        if self.at_kw(Keyword::Where) {
            generics.where_clause = self.parse_where_clause();
        }
        let body = if self.at(&TokenKind::LBrace) { Some(self.parse_block()) } else { None };
        InitDecl { failable, generics, params, effects, body, kw_span }
    }

    /// `( [label] name: [mode] Type [= default], ... )`
    fn parse_params(&mut self) -> Vec<Param> {
        let mut params = Vec::new();
        if !self.check(TokenKind::LParen) {
            self.error_expected();
            return params;
        }
        let open = self.bump().span;
        loop {
            if self.eat(TokenKind::RParen) {
                break;
            }
            let nd = self.diags.len();
            if let Some(p) = self.parse_param() {
                params.push(p);
            }
            if self.diags.len() > nd {
                self.recover_to(&[TokenKind::Comma, TokenKind::RParen, TokenKind::LBrace]);
            }
            if self.eat(TokenKind::Comma) {
                continue;
            }
            if !self.expect_closing(TokenKind::RParen, open) {
                self.recover_to(&[TokenKind::RParen, TokenKind::LBrace, TokenKind::Op(Op::Arrow, crate::token::Fixity::Binary)]);
                self.eat(TokenKind::RParen);
            }
            break;
        }
        params
    }

    fn parse_param(&mut self) -> Option<Param> {
        let lo = self.span();
        let name_of = |t: &Token| -> Option<Option<Ident>> {
            match &t.kind {
                TokenKind::Ident { name, .. } => Some(Some(Ident { name: name.clone(), span: t.span })),
                TokenKind::Underscore => Some(None),
                // most keywords may be used as argument labels (`for`, `in`, `default`, ...)
                TokenKind::Keyword(k) if !matches!(k, Keyword::Inout | Keyword::Let | Keyword::Var) => {
                    Some(Some(Ident { name: k.as_str().to_string(), span: t.span }))
                }
                _ => None,
            }
        };
        let Some(first) = name_of(self.tok()) else {
            self.expect_thing("parameter name");
            self.error_expected();
            return None;
        };
        let first_tok = self.bump();
        let (label, name) = if self.tok().kind != TokenKind::Colon {
            match &self.tok().kind {
                TokenKind::Ident { name, .. } => {
                    let id = Ident { name: name.clone(), span: self.span() };
                    self.bump();
                    (first, Some(id))
                }
                TokenKind::Underscore => {
                    self.bump();
                    (first, None)
                }
                _ => (first.clone(), first),
            }
        } else {
            if let TokenKind::Keyword(k) = first_tok.kind {
                // a keyword can be a label but not a local name
                let d = Diagnostic::error(first_tok.span, format!("keyword `{}` cannot be used as a parameter name", k.as_str()))
                    .with_suggestion(first_tok.span, format!("{0} {0}_", k.as_str()), "add a separate local name");
                self.emit(d);
            }
            (first.clone(), first)
        };
        if !self.expect(TokenKind::Colon) {
            return None;
        }
        let mode = self.parse_param_mode();
        let ty = self.parse_type();
        if self.at_op(Op::Closed) {
            let sp = self.span();
            self.error(sp, "variadic parameters are not supported; take an array `[T]` instead");
            self.bump();
        }
        let default = if self.eat_op(Op::Assign) { Some(self.parse_expr()) } else { None };
        Some(Param { label, name, mode, ty, default, span: lo.to(self.prev_span) })
    }

    /// Optional `<T: P & Q, U>`.
    fn parse_generic_params_opt(&mut self, after: Span) -> Generics {
        let mut g = Generics { params: vec![], where_clause: vec![], span: after.shrink_to_hi() };
        if !self.at_op(Op::Lt) {
            self.record("`<`");
            return g;
        }
        let lo = self.bump().span;
        loop {
            if self.eat_gt() {
                break;
            }
            let Some(name) = self.parse_ident() else {
                self.recover_to(&[TokenKind::LParen, TokenKind::LBrace]);
                break;
            };
            let bounds = if self.eat(TokenKind::Colon) { self.parse_constraint() } else { vec![] };
            g.params.push(GenericParam { name, bounds });
            if self.eat(TokenKind::Comma) {
                continue;
            }
            if self.at_kw(Keyword::Where) {
                g.where_clause = self.parse_where_clause();
            }
            if !self.eat_gt() {
                self.error_expected();
                self.recover_to(&[TokenKind::LParen, TokenKind::LBrace]);
            }
            break;
        }
        g.span = lo.to(self.prev_span);
        g
    }

    /// `P & Q` → [P, Q]
    pub(crate) fn parse_constraint(&mut self) -> Vec<Type> {
        let ty = self.parse_type();
        match ty.kind {
            TypeKind::Composition(v) => v,
            _ => vec![ty],
        }
    }

    /// `: A, B & C` (after the colon) → [A, B, C]
    fn parse_inheritance_list(&mut self) -> Vec<Type> {
        let mut out = Vec::new();
        loop {
            out.extend(self.parse_constraint());
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        out
    }

    /// `where T: P, U == V`
    pub(crate) fn parse_where_clause(&mut self) -> Vec<Requirement> {
        self.bump(); // where
        let mut reqs = Vec::new();
        loop {
            let lhs = self.parse_type();
            if self.eat(TokenKind::Colon) {
                let bounds = self.parse_constraint();
                reqs.push(Requirement::Conforms(lhs, bounds));
            } else if self.eat_op(Op::EqEq) {
                let rhs = self.parse_type();
                reqs.push(Requirement::SameType(lhs, rhs));
            } else {
                self.error_expected();
                break;
            }
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        reqs
    }

    fn parse_type_head(&mut self) -> (Ident, Generics, Vec<Type>) {
        self.bump(); // keyword
        let name = self.parse_ident().unwrap_or_else(|| Ident { name: String::new(), span: self.span().shrink_to_lo() });
        let mut generics = self.parse_generic_params_opt(name.span);
        let inherits = if self.eat(TokenKind::Colon) { self.parse_inheritance_list() } else { vec![] };
        if self.at_kw(Keyword::Where) {
            let mut reqs = self.parse_where_clause();
            generics.where_clause.append(&mut reqs);
        }
        (name, generics, inherits)
    }

    fn parse_struct(&mut self) -> StructDecl {
        let (name, generics, inherits) = self.parse_type_head();
        let members = self.parse_member_block(DeclCtx::Struct);
        StructDecl { name, generics, inherits, members }
    }

    fn parse_enum(&mut self) -> EnumDecl {
        let (name, generics, inherits) = self.parse_type_head();
        let mut members = Vec::new();
        let mut cases = Vec::new();
        self.parse_member_block_into(DeclCtx::Enum, &mut members, &mut cases);
        EnumDecl { name, generics, inherits, cases, members }
    }

    /// `[indirect] case a, b(Int), c(x: Int) = 1`
    fn parse_enum_cases(&mut self, out: &mut Vec<EnumCase>) {
        let indirect = if self.at_contextual("indirect") {
            self.bump();
            true
        } else {
            false
        };
        self.bump(); // case
        loop {
            let lo = self.span();
            let Some(name) = self.parse_ident() else {
                return;
            };
            let payload = if self.at(&TokenKind::LParen) && !self.tok().at_line_start {
                let open = self.bump().span;
                let mut params = Vec::new();
                loop {
                    if self.eat(TokenKind::RParen) {
                        break;
                    }
                    let mark = self.progress_marker();
                    let label = if matches!(self.tok().kind, TokenKind::Ident { .. } | TokenKind::Underscore) && self.nth(1).kind == TokenKind::Colon {
                        let t = self.bump();
                        self.bump();
                        t.ident_name().map(|n| Ident { name: n.to_string(), span: t.span })
                    } else if self.at(&TokenKind::Underscore) && self.at_ident_at(1) && self.nth(2).kind == TokenKind::Colon {
                        self.bump();
                        let t = self.bump();
                        self.bump();
                        t.ident_name().map(|n| Ident { name: n.to_string(), span: t.span })
                    } else {
                        None
                    };
                    let ty = self.parse_type();
                    if self.at_op(Op::Assign) {
                        let sp = self.span();
                        self.error(sp, "default values for enum payloads are not supported");
                        self.bump();
                        let _ = self.parse_expr();
                    }
                    params.push(CaseParam { label, ty });
                    if self.eat(TokenKind::Comma) {
                        continue;
                    }
                    if !self.expect_closing(TokenKind::RParen, open) {
                        self.recover_to(&[TokenKind::RParen]);
                        self.eat(TokenKind::RParen);
                    }
                    if self.progress_marker() == mark {
                        break;
                    }
                    break;
                }
                Some(params)
            } else {
                None
            };
            let raw_value = if self.eat_op(Op::Assign) { Some(self.parse_expr()) } else { None };
            out.push(EnumCase { name, indirect, payload, raw_value, span: lo.to(self.prev_span) });
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
    }

    fn at_ident_at(&self, n: usize) -> bool {
        matches!(self.nth(n).kind, TokenKind::Ident { .. })
    }

    fn parse_protocol(&mut self) -> ProtocolDecl {
        self.bump(); // protocol
        let name = self.parse_ident().unwrap_or_else(|| Ident { name: String::new(), span: self.span().shrink_to_lo() });
        if self.at_op(Op::Lt) {
            let sp = self.span();
            self.error(sp, "primary associated types (`protocol P<T>`) are not supported");
            self.bump();
            self.recover_to(&[TokenKind::LBrace, TokenKind::Colon]);
        }
        let inherits = if self.eat(TokenKind::Colon) { self.parse_inheritance_list() } else { vec![] };
        let where_clause = if self.at_kw(Keyword::Where) { self.parse_where_clause() } else { vec![] };
        let members = self.parse_member_block(DeclCtx::Protocol);
        ProtocolDecl { name, inherits, where_clause, members }
    }

    fn parse_extension(&mut self) -> ExtensionDecl {
        self.bump(); // extension
        let ty = self.parse_type();
        let inherits = if self.eat(TokenKind::Colon) { self.parse_inheritance_list() } else { vec![] };
        let where_clause = if self.at_kw(Keyword::Where) { self.parse_where_clause() } else { vec![] };
        let members = self.parse_member_block(DeclCtx::Extension);
        ExtensionDecl { ty, inherits, where_clause, members }
    }

    fn parse_typealias(&mut self) -> TypeAliasDecl {
        self.bump(); // typealias
        let name = self.parse_ident().unwrap_or_else(|| Ident { name: String::new(), span: self.span().shrink_to_lo() });
        let generics = self.parse_generic_params_opt(name.span);
        let ty = if self.check_op(Op::Assign) {
            self.bump();
            self.parse_type()
        } else {
            self.error_expected();
            Type { kind: TypeKind::Infer, span: self.span().shrink_to_lo() }
        };
        TypeAliasDecl { name, generics, ty }
    }
}
