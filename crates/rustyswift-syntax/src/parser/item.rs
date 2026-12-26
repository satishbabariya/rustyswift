//! Declarations: attributes, modifiers, `func`, `init`, `let`/`var`, `struct`, `enum`,
//! `protocol`, `extension`, `typealias`, `import`, `associatedtype`.

use super::Parser;
use crate::ast::*;
use crate::diag::Diagnostic;
use crate::span::Span;
use crate::token::{Keyword, Op, StrSeg, Token, TokenKind};

/// Where a declaration appears (affects what is allowed).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum DeclCtx {
    /// top level or inside a function body
    Local,
    Struct,
    Enum,
    Protocol,
    Extension,
    Class,
}

const CONTEXTUAL_MODIFIERS: &[&str] = &[
    "mutating", "consuming", "borrowing", "indirect", "prefix", "infix", "postfix", "final", "convenience", "weak", "unowned", "override",
    "required", "open", "async", "nonisolated", "lazy",
];
const UNSUPPORTED_MODIFIERS: &[&str] = &["nonmutating", "package", "dynamic", "optional"];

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
        || t.is_contextual("precedencegroup")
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
        // `unowned(unsafe)` / `unowned(safe)` / `nonisolated(unsafe)`
        if (t.is_contextual("unowned") || t.is_contextual("nonisolated")) && self.nth(i + 1).kind == TokenKind::LParen && self.nth(i + 3).kind == TokenKind::RParen {
            let next = self.nth(i + 4);
            return is_decl_keyword(next) || is_reserved_modifier(next) || self.is_contextual_modifier_at(i + 4);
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
            return is_decl_keyword(t) || self.is_actor_head(i);
        }
    }

    /// `actor Name {`, `actor Name: P`, `actor Name<T>`: an actor declaration
    fn is_actor_head(&self, i: usize) -> bool {
        self.nth(i).is_contextual("actor")
            && matches!(self.nth(i + 1).kind, TokenKind::Ident { .. })
            && (matches!(self.nth(i + 2).kind, TokenKind::LBrace | TokenKind::Colon) || self.nth(i + 2).is_op(Op::Lt))
    }

    // ───────────────────────────────────────────────────────── attributes / modifiers

    fn parse_attributes(&mut self) -> Vec<Attribute> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::At) {
            let lo = self.bump().span;
            let Some(name) = self.parse_ident() else {
                break;
            };
            // `@tokio.main`: a dotted path (no spaces around the dots)
            let mut path = vec![name.clone()];
            while self.at(&TokenKind::Period) && self.tok().left_bound && self.tok().right_bound {
                self.bump();
                match self.attr_name() {
                    Some(id) => path.push(id),
                    None => {
                        self.error(self.span(), "expected a name after `.` in an attribute");
                        break;
                    }
                }
            }
            let mut args = Vec::new();
            let mut meta = None;
            let mut call_args = None;
            // `@Clamped(0...100)`: a capitalized attribute names a type (a property wrapper),
            // and its arguments are expressions
            let capitalized = path.len() == 1 && name.name.starts_with(char::is_uppercase);
            // `@ArrayBuilder<Int>`: a generic result builder
            let generic_args = if capitalized && self.at_op(Op::Lt) && self.tok().left_bound { self.parse_type_generic_args_opt() } else { vec![] };
            if capitalized && self.at(&TokenKind::LParen) && !self.tok().at_line_start {
                call_args = Some(self.parse_call_args());
            } else if self.at(&TokenKind::LParen) && !self.tok().at_line_start {
                let list = self.parse_attr_args();
                for a in &list {
                    if let AttrArg::Path(p) = a
                        && p.len() == 1
                    {
                        args.push(p[0].clone());
                    }
                }
                meta = Some(list);
            }
            attrs.push(Attribute { name, path, args, meta, call_args, generic_args, span: lo.to(self.prev_span) });
        }
        attrs
    }

    /// An identifier, or a keyword used as a name (`default`, `crate` in Rust attributes).
    fn attr_name(&mut self) -> Option<Ident> {
        let t = self.tok().clone();
        let name = match &t.kind {
            TokenKind::Ident { name, .. } => name.clone(),
            TokenKind::Keyword(k) => k.as_str().to_string(),
            _ => return None,
        };
        self.bump();
        Some(Ident { name, span: t.span })
    }

    /// `( arg, … )` of an attribute; the current token is `(`.
    fn parse_attr_args(&mut self) -> Vec<AttrArg> {
        let open = self.bump().span;
        let mut out = vec![];
        loop {
            if self.eat(TokenKind::RParen) {
                break;
            }
            match self.parse_attr_arg() {
                Some(a) => out.push(a),
                None => {
                    self.error(self.span(), "expected an attribute argument: a name, a literal, `label: value` or `name(…)`");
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
        out
    }

    fn parse_attr_arg(&mut self) -> Option<AttrArg> {
        let t = self.tok().clone();
        let lit = |kind| Some(AttrArg::Lit(AttrLit { kind, span: t.span }));
        match &t.kind {
            TokenKind::Str(s) => {
                let mut text = String::new();
                for seg in &s.segments {
                    match seg {
                        StrSeg::Lit(l) => text.push_str(l),
                        StrSeg::Interp { span, .. } => {
                            self.error(*span, "string interpolation is not allowed in an attribute argument");
                        }
                    }
                }
                self.bump();
                lit(AttrLitKind::Str(text))
            }
            TokenKind::Int(n) => {
                let n = n.clone();
                self.bump();
                lit(AttrLitKind::Int(n))
            }
            TokenKind::Float(n) => {
                let n = n.clone();
                self.bump();
                lit(AttrLitKind::Float(n))
            }
            TokenKind::Keyword(k @ (Keyword::True | Keyword::False)) => {
                let b = *k == Keyword::True;
                self.bump();
                lit(AttrLitKind::Bool(b))
            }
            TokenKind::Ident { .. } | TokenKind::Keyword(_) => {
                let first = self.attr_name()?;
                if self.at(&TokenKind::Colon) {
                    self.bump();
                    let v = self.parse_attr_arg()?;
                    return Some(AttrArg::Labeled(first, Box::new(v)));
                }
                let mut path = vec![first];
                while self.at(&TokenKind::Period) {
                    self.bump();
                    path.push(self.attr_name()?);
                }
                if self.at(&TokenKind::LParen) {
                    let lo = path[0].span;
                    let args = self.parse_attr_args();
                    return Some(AttrArg::Call(path, args, lo.to(self.prev_span)));
                }
                Some(AttrArg::Path(path))
            }
            _ => None,
        }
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
                // `private(set)` restricts only the setter; it is accepted and has no effect
                // (Rust has no per-accessor visibility, and v0 programs are one module)
                if self.at(&TokenKind::LParen) && !self.tok().at_line_start {
                    let open = self.bump().span;
                    if self.at_contextual("set") && self.nth(1).kind == TokenKind::RParen {
                        self.bump();
                        self.bump();
                    } else {
                        self.error(open.to(self.span()), "expected `set` in an access modifier argument, as in `private(set)`");
                        self.recover_to(&[TokenKind::RParen]);
                        self.eat(TokenKind::RParen);
                    }
                    continue;
                }
                if let Some(prev) = vis_span {
                    let d = Diagnostic::error(t.span, "multiple access-control modifiers").with_label(prev, "first modifier here");
                    self.emit(d);
                }
                vis = v;
                vis_span = Some(t.span);
                continue;
            }
            if t.is_kw(Keyword::Static) {
                self.bump();
                mods.is_static = true;
                continue;
            }
            // `class func` / `class var` inside a class: a type member, like `static`
            if t.is_kw(Keyword::Class) && matches!(self.nth(1).kind, TokenKind::Keyword(Keyword::Func | Keyword::Var | Keyword::Let | Keyword::Subscript)) {
                self.bump();
                mods.is_static = true;
                mods.is_class = true;
                continue;
            }
            if self.is_contextual_modifier_at(0) {
                self.bump();
                match t.ident_name() {
                    Some("mutating") => mods.is_mutating = true,
                    Some("consuming") => mods.is_consuming = true,
                    Some("borrowing") => mods.is_borrowing = true,
                    Some("indirect") => mods.is_indirect = true,
                    Some("prefix") => mods.is_prefix = true,
                    Some("infix") => {}
                    Some("final") => mods.is_final = true,
                    Some("convenience") => mods.is_convenience = true,
                    Some("async") => mods.is_async = true,
                    Some("nonisolated") => {
                        mods.is_nonisolated = true;
                        if self.at(&TokenKind::LParen) && self.nth(2).kind == TokenKind::RParen {
                            self.bump();
                            let arg = self.bump();
                            match arg.ident_name() {
                                Some("unsafe") => mods.nonisolated_unsafe = true,
                                _ => self.error(arg.span, "expected `unsafe` in `nonisolated(…)`"),
                            }
                            self.bump();
                        }
                    }
                    Some("lazy") => mods.lazy = Some(t.span),
                    Some("weak") => mods.ownership = Some(RefOwnership::Weak),
                    Some("unowned") => {
                        mods.ownership = Some(RefOwnership::Unowned);
                        if self.at(&TokenKind::LParen) && self.nth(2).kind == TokenKind::RParen {
                            self.bump();
                            let arg = self.bump();
                            match arg.ident_name() {
                                Some("unsafe") => mods.ownership = Some(RefOwnership::UnownedUnsafe),
                                Some("safe") => {}
                                _ => self.error(arg.span, "expected `safe` or `unsafe` in `unowned(…)`"),
                            }
                            self.bump();
                        }
                    }
                    Some(m @ ("override" | "required" | "open")) => {
                        // `open` is Swift's access level above `public`
                        if m == "open" && vis == Visibility::Default {
                            vis = Visibility::Public;
                        }
                        mods.subclassing.push((m.to_string(), t.span))
                    }
                    Some("postfix") => mods.is_postfix = true,
                    Some(other) => {
                        let d = Diagnostic::error(t.span, format!("`{other}` is not supported in rustyswift"))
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
                if mods.ownership.is_some() && !matches!(ctx, DeclCtx::Class | DeclCtx::Local) {
                    let kw = if mods.ownership == Some(RefOwnership::Weak) { "weak" } else { "unowned" };
                    self.error(lo.to(tok.span), format!("`{kw}` is only supported on local variables and the stored properties of a class in rustyswift"));
                }
                let decls = self.parse_var_decls(ctx);
                decls
                    .into_iter()
                    .map(|(d, span)| Item { attrs: attrs.clone(), vis, mods: mods.clone(), kind: ItemKind::Var(d), span: lo.to(span) })
                    .collect()
            }
            TokenKind::Keyword(Keyword::Func) => {
                let mut f = self.parse_func();
                // `prefix func √`, `postfix func °`: the custom operator's prefix/postfix function
                if let Some(rest) = f.name.name.strip_prefix("__op_") {
                    if mods.is_prefix {
                        f.name.name = format!("__opp_{rest}");
                    } else if mods.is_postfix {
                        f.name.name = format!("__opq_{rest}");
                    }
                } else if mods.is_postfix {
                    let d = Diagnostic::error(f.name.span, "postfix functions of the standard operators are not supported in rustyswift");
                    self.emit(d);
                }
                vec![item(self, ItemKind::Func(f), attrs, mods)]
            }
            // `precedencegroup ExponentPrecedence { … }`: read by the parser's operator table
            TokenKind::Ident { .. } if tok.is_contextual("precedencegroup") => {
                self.bump();
                let _ = self.parse_ident();
                if self.at(&TokenKind::LBrace) {
                    self.bump();
                    self.recover_to(&[TokenKind::RBrace]);
                    self.eat(TokenKind::RBrace);
                }
                vec![]
            }
            TokenKind::Keyword(Keyword::Init) => {
                if ctx == DeclCtx::Local {
                    // (where Swift reports it: after `init`)
                    self.error(Span::new(tok.span.hi, tok.span.hi + 1), "initializers may only be declared within a type");
                }
                let f = self.parse_init();
                vec![item(self, ItemKind::Init(f), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Struct) => {
                let s = self.parse_struct();
                vec![item(self, ItemKind::Struct(s), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Class) => {
                let (name, generics, inherits) = self.parse_type_head();
                let mut mods = mods;
                mods.unchecked_sendable = self.unchecked.take();
                let members = self.parse_member_block(DeclCtx::Class);
                vec![item(self, ItemKind::Class(StructDecl { name, generics, inherits, members }), attrs, mods)]
            }
            // `actor A { … }`: a class whose state other code reaches only with `await`
            TokenKind::Ident { .. } if self.is_actor_head(0) => {
                let (name, generics, inherits) = self.parse_type_head();
                self.unchecked = None;
                let members = self.parse_member_block(DeclCtx::Class);
                let mut mods = mods;
                mods.is_actor = true;
                vec![item(self, ItemKind::Class(StructDecl { name, generics, inherits, members }), attrs, mods)]
            }
            TokenKind::Keyword(Keyword::Deinit) => {
                self.bump();
                if ctx != DeclCtx::Class {
                    self.error(tok.span, "deinitializers may only be declared within a class");
                }
                self.fn_names.push("deinit".into());
                let body = self.parse_block();
                self.fn_names.pop();
                vec![item(self, ItemKind::Deinit(body), attrs, mods)]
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
                if ctx != DeclCtx::Local {
                    self.error(tok.span, "declaration is only valid at file scope");
                }
                let mut e = self.parse_extension();
                // `public extension X { func f() }`: a member without its own access level has
                // the extension's (`private extension`: `fileprivate`, as in Swift)
                if vis != Visibility::Default {
                    let member_vis = if vis == Visibility::Private { Visibility::FilePrivate } else { vis };
                    for m in &mut e.members {
                        if m.vis == Visibility::Default {
                            m.vis = member_vis;
                        }
                    }
                }
                let mut mods = mods;
                mods.unchecked_sendable = self.unchecked.take();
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
            TokenKind::Keyword(Keyword::Subscript) => {
                let s = self.parse_subscript(ctx);
                vec![item(self, ItemKind::Subscript(s), attrs, mods)]
            }
            // `infix operator <>: AdditionPrecedence`: read by the parser's operator table
            TokenKind::Keyword(Keyword::Operator) => {
                self.bump();
                if matches!(self.tok().kind, TokenKind::CustomOp(..) | TokenKind::Op(..)) {
                    self.bump();
                } else {
                    self.error_here("expected an operator after `operator`");
                }
                if self.eat(TokenKind::Colon) {
                    let _ = self.parse_ident();
                }
                vec![]
            }
            _ => {
                self.expect_thing("declaration");
                self.error_expected();
                vec![]
            }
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
        // nested type declarations recurse through here (#81)
        if !self.enter() {
            self.leave();
            self.recover_to(&[TokenKind::RBrace]);
            self.eat(TokenKind::RBrace);
            return;
        }
        self.parse_member_block_body(ctx, members, cases, open);
        self.leave();
    }

    fn parse_member_block_body(&mut self, ctx: DeclCtx, members: &mut Vec<Item>, cases: &mut Vec<EnumCase>, open: Span) {
        self.parse_member_list(ctx, members, cases);
        if !self.expect_closing(TokenKind::RBrace, open) {
            self.recover_to(&[TokenKind::RBrace]);
            self.eat(TokenKind::RBrace);
        }
    }

    /// The members of a type body until its `}` (or, in a branch of an `#if` block, the next
    /// directive).
    fn parse_member_list(&mut self, ctx: DeclCtx, members: &mut Vec<Item>, cases: &mut Vec<EnumCase>) {
        loop {
            while self.eat(TokenKind::Semi) {}
            if self.at(&TokenKind::RBrace) || self.at_eof() || self.at_if_config_clause_end() {
                break;
            }
            self.expected.clear();
            let start = self.progress_marker();
            let nd = self.diags.len();
            // `#if` … `#endif` around members (and enum cases): the active branch's
            if self.at_if_config() {
                if let Some((m, c)) = self.parse_if_config(|p| {
                    let (mut m, mut c) = (vec![], vec![]);
                    p.parse_member_list(ctx, &mut m, &mut c);
                    (m, c)
                }) {
                    members.extend(m);
                    cases.extend(c);
                }
                continue;
            }
            if self.at_stray_directive() {
                self.stray_directive();
                continue;
            }
            // attributes before a `case` belong to the cases; before a declaration, to it
            let attrs = if ctx == DeclCtx::Enum && self.at(&TokenKind::At) { self.parse_attributes() } else { vec![] };
            let is_case = self.at_kw(Keyword::Case) || (self.at_contextual("indirect") && self.nth(1).is_kw(Keyword::Case));
            if !attrs.is_empty() && !is_case {
                let mut items = self.parse_decl(ctx);
                for it in items.iter_mut() {
                    let mut a = attrs.clone();
                    a.append(&mut it.attrs);
                    it.attrs = a;
                }
                members.extend(items);
            } else if is_case {
                if ctx == DeclCtx::Enum {
                    let first = cases.len();
                    self.parse_enum_cases(cases);
                    for c in cases[first..].iter_mut() {
                        c.attrs = attrs.clone();
                    }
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
                    let at = self.prev_span.shrink_to_hi();
                    let d = Diagnostic::error(at, "consecutive declarations on a line must be separated by `;`")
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
    }

    fn parse_var_decls(&mut self, ctx: DeclCtx) -> Vec<(VarDecl, Span)> {
        let is_let = self.bump().is_kw(Keyword::Let);
        let mut out = Vec::new();
        loop {
            let pattern = self.parse_irrefutable_pattern();
            // `var st Stack<Int>()`: Swift's error, at the second name
            if matches!(self.tok().kind, TokenKind::Ident { .. }) && !self.tok().at_line_start && matches!(&pattern.kind, PatternKind::Ident(id) if id.name != "mut") {
                let what = if is_let { "constant" } else { "variable" };
                let sp = self.span();
                self.error(sp, format!("found an unexpected second identifier in {what} declaration; is there an accidental break?"));
                self.recover_to_stmt_end();
            }
            let ty = if self.eat(TokenKind::Colon) { Some(self.parse_type()) } else { None };
            let init = if self.eat_op(Op::Assign) { Some(self.parse_expr()) } else { None };
            let mut acc = Accessors::default();
            let observers_next = self.at(&TokenKind::LBrace) && (self.nth(1).is_contextual("willSet") || self.nth(1).is_contextual("didSet"));
            if (init.is_none() || observers_next) && self.at(&TokenKind::LBrace) && !self.tok().at_line_start {
                if is_let {
                    let sp = self.span();
                    self.error(sp, "computed properties must be declared with `var`");
                }
                let name = match &pattern.kind {
                    PatternKind::Ident(id) => id.name.clone(),
                    _ => String::new(),
                };
                self.fn_names.push(name);
                acc = self.parse_accessor_block(ctx);
                self.fn_names.pop();
                if init.is_some() && (acc.getter.is_some() || acc.setter.is_some()) {
                    self.error(pattern.span, "a property with an initial value cannot have `get`/`set` accessors");
                }
            }
            let Accessors { getter, setter, will_set, did_set, settable } = acc;
            out.push((VarDecl { is_let, pattern, ty, init, getter, setter, will_set, did_set, settable }, self.prev_span));
            if !self.eat(TokenKind::Comma) {
                break;
            }
        }
        // `var w, h: Double`: a bare name takes the type annotation of the next name that has one
        let mut next_ty: Option<Type> = None;
        for (d, _) in out.iter_mut().rev() {
            let bare = d.init.is_none() && d.getter.is_none() && d.setter.is_none() && d.will_set.is_none() && d.did_set.is_none();
            match &d.ty {
                Some(t) if bare => next_ty = Some(t.clone()),
                Some(_) => next_ty = None,
                None if bare => d.ty = next_ty.clone(),
                None => next_ty = None,
            }
        }
        out
    }

    /// `{ stmts }`, `{ get { ... } set(v) { ... } }`, `{ willSet { ... } didSet { ... } }`
    /// or (in protocols) `{ get set }`.
    fn parse_accessor_block(&mut self, ctx: DeclCtx) -> Accessors {
        // `var x { var y { … } }` recurses through here (#81)
        if !self.enter() {
            self.leave();
            let open = self.bump().span;
            self.recover_to(&[TokenKind::RBrace]);
            self.eat(TokenKind::RBrace);
            return Accessors { getter: Some(Block { stmts: vec![], span: open.to(self.prev_span) }), ..Accessors::default() };
        }
        let acc = self.parse_accessor_block_inner(ctx);
        self.leave();
        acc
    }

    fn parse_accessor_block_inner(&mut self, ctx: DeclCtx) -> Accessors {
        let open = self.bump().span;
        let accessor_names = ["get", "set", "willSet", "didSet", "_modify", "_read"];
        let is_accessor_form = accessor_names.iter().any(|n| self.at_contextual(n))
            && matches!(self.nth(1).kind, TokenKind::LBrace | TokenKind::RBrace | TokenKind::LParen | TokenKind::Ident { .. });
        let mut acc = Accessors::default();
        if !is_accessor_form {
            let stmts = self.parse_stmt_list(super::stmt::ListEnd::Brace);
            if !self.expect_closing(TokenKind::RBrace, open) {
                self.recover_to(&[TokenKind::RBrace]);
                self.eat(TokenKind::RBrace);
            }
            if ctx == DeclCtx::Protocol {
                self.error(open.to(self.prev_span), "protocol property requirements cannot have a body; write `{ get }`");
            }
            acc.getter = Some(Block { stmts, span: open.to(self.prev_span) });
            return acc;
        }
        loop {
            if self.at(&TokenKind::RBrace) || self.at_eof() {
                break;
            }
            let mark = self.progress_marker();
            let t = self.tok().clone();
            if t.is_contextual("get") {
                self.bump();
                if self.at(&TokenKind::LBrace) {
                    acc.getter = Some(self.parse_block());
                    if ctx == DeclCtx::Protocol {
                        self.error(t.span, "protocol property requirements cannot have a body; write `{ get }`");
                    }
                } else if ctx != DeclCtx::Protocol {
                    self.check(TokenKind::LBrace);
                    self.error_expected();
                }
            } else if ["set", "willSet", "didSet"].iter().any(|n| t.is_contextual(n)) {
                let name = t.ident_name().unwrap_or("set").to_string();
                self.bump();
                let mut param = None;
                if self.at(&TokenKind::LParen) {
                    let open = self.bump().span;
                    param = self.parse_ident();
                    if !self.expect_closing(TokenKind::RParen, open) {
                        self.recover_to(&[TokenKind::RParen]);
                        self.eat(TokenKind::RParen);
                    }
                }
                if ctx == DeclCtx::Protocol && name == "set" && !self.at(&TokenKind::LBrace) {
                    // `{ get set }` requirement: settable, lowered like `{ get }`
                    acc.settable = true;
                } else {
                    let body = self.parse_block();
                    let a = Some(Accessor { param, span: t.span.to(self.prev_span), body });
                    match name.as_str() {
                        "set" => acc.setter = a,
                        "willSet" => acc.will_set = a,
                        _ => acc.did_set = a,
                    }
                }
            } else if t.is_contextual("_modify") || t.is_contextual("_read") {
                self.error(t.span, "`_modify`/`_read` accessors are not supported in rustyswift");
                self.bump();
                if self.at(&TokenKind::LBrace) {
                    let _ = self.parse_block();
                }
            } else if self.at_contextual("mutating") || self.at_contextual("nonmutating") {
                self.error(t.span, "accessor modifiers are not supported in rustyswift");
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
        if (acc.will_set.is_some() || acc.did_set.is_some()) && (acc.getter.is_some() || acc.setter.is_some()) {
            self.error(open, "`willSet`/`didSet` cannot be combined with `get`/`set`");
        }
        if acc.setter.is_some() && acc.getter.is_none() {
            self.error(open, "a property with a setter must also have a getter");
        }
        acc
    }

    /// `subscript(params) -> T { get { … } set(v) { … } }` or `subscript(params) -> T { body }`
    fn parse_subscript(&mut self, ctx: DeclCtx) -> SubscriptDecl {
        let kw_span = self.bump().span;
        let mut generics = self.parse_generic_params_opt(kw_span);
        let mut params = self.parse_params();
        // subscript parameters have no argument label unless one is written separately
        for p in &mut params {
            if let (Some(l), Some(n)) = (&p.label, &p.name)
                && l.span == n.span
            {
                p.label = None;
            }
        }
        let ret = if self.eat_op(Op::Arrow) {
            self.parse_type()
        } else {
            self.error_expected();
            Type { kind: TypeKind::Infer, span: self.prev_span }
        };
        // `subscript(i: Int) -> First where First == Second { … }`
        if self.at_kw(Keyword::Where) {
            generics.where_clause.extend(self.parse_where_clause());
        }
        let mut acc = Accessors::default();
        if self.at(&TokenKind::LBrace) {
            self.fn_names.push(function_name("subscript", &params));
            acc = self.parse_accessor_block(ctx);
            self.fn_names.pop();
        } else if ctx != DeclCtx::Protocol {
            self.check(TokenKind::LBrace);
            self.error_expected();
        }
        if acc.will_set.is_some() || acc.did_set.is_some() {
            self.error(kw_span, "subscripts cannot have `willSet`/`didSet`");
        }
        SubscriptDecl { generics, params, ret, getter: acc.getter, setter: acc.setter, settable_requirement: acc.settable, kw_span }
    }

    fn parse_func(&mut self) -> FuncDecl {
        self.bump(); // func
        let name = if let TokenKind::CustomOp(op, _) = &self.tok().kind {
            // a custom operator's function `static func <> (a: Self, b: Self) -> Self`
            let name = crate::token::operator_fn_name(op, crate::token::Fixity::Binary);
            let sp = self.span();
            self.bump();
            Ident { name, span: sp }
        } else if let TokenKind::Op(op, _) = self.tok().kind {
            // operator function `static func + (lhs: V, rhs: V) -> V`
            let sp = self.span();
            self.bump();
            Ident { name: op.as_str().to_string(), span: sp }
        } else {
            self.parse_ident().unwrap_or_else(|| Ident { name: String::new(), span: self.span().shrink_to_lo() })
        };
        let mut generics = self.parse_generic_params_opt(name.span);
        let mut params = self.parse_params();
        // an operator function's parameters have no argument labels (`a <> b`)
        if name.name.starts_with("__op") && crate::token::operator_of_fn_name(&name.name).is_some() {
            for p in &mut params {
                p.label = None;
            }
        }
        let effects = self.parse_effects();
        let ret = if self.eat_op(Op::Arrow) {
            self.eat_sending();
            Some(self.parse_type())
        } else {
            None
        };
        if self.at_kw(Keyword::Where) {
            generics.where_clause = self.parse_where_clause();
        }
        let body = if self.at(&TokenKind::LBrace) {
            self.fn_names.push(function_name(&name.name, &params));
            let b = self.parse_block();
            self.fn_names.pop();
            Some(b)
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
        self.fn_names.push(function_name("init", &params));
        let body = if self.at(&TokenKind::LBrace) { Some(self.parse_block()) } else { None };
        self.fn_names.pop();
        InitDecl { failable, generics, params, effects, body, kw_span, rust_base: None }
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
        // `@HTMLBuilder content: () -> [Node]`: a result builder attribute before the name
        let mut builder = None;
        while self.at(&TokenKind::At) && matches!(self.nth(1).kind, TokenKind::Ident { .. }) {
            self.bump();
            let t = self.parse_builder_attr_type();
            if builder.is_none() {
                builder = Some(t);
            } else {
                self.error(t.span, "a parameter can have only one result builder attribute");
            }
        }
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
        // `@escaping` is recorded: the parameter may be stored, so it must own its captures
        // and so is `@autoclosure`: a call's argument is wrapped in a closure
        let mut escaping = false;
        let mut autoclosure = false;
        let mut i = 0;
        while matches!(self.nth(i).kind, TokenKind::At)
            && (self.nth(i + 1).is_contextual("escaping") || self.nth(i + 1).is_contextual("Sendable") || self.nth(i + 1).is_contextual("autoclosure"))
        {
            escaping |= self.nth(i + 1).is_contextual("escaping");
            autoclosure |= self.nth(i + 1).is_contextual("autoclosure");
            i += 2;
        }
        let (mode, sendable) = self.parse_param_mode_sendable();
        // `c: isolated Counter` (SE-0313): the function runs isolated to the actor `c`
        let isolated = self.at_contextual("isolated")
            && !self.nth(1).at_line_start
            && matches!(self.nth(1).kind, TokenKind::Ident { .. } | TokenKind::LParen | TokenKind::Keyword(Keyword::SelfType));
        if isolated {
            self.bump();
        }
        let sending = self.eat_sending();
        let mut ty = self.parse_type();
        if sendable {
            super::ty::mark_sendable(&mut ty);
        }
        let mut variadic = false;
        if self.at_op(Op::Closed) {
            // `xs: Int...` is an `[Int]` inside the function
            let sp = self.bump().span;
            variadic = true;
            let span = ty.span.to(sp);
            ty = Type { kind: TypeKind::Array(Box::new(ty)), span };
        }
        let default = if self.eat_op(Op::Assign) { Some(self.parse_expr()) } else { None };
        Some(Param { label, name, mode, ty, default, variadic, escaping, autoclosure, builder, isolated, sending, span: lo.to(self.prev_span) })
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
        self.unchecked = None;
        loop {
            // `@unchecked Sendable`
            if self.at(&TokenKind::At) && self.nth(1).ident_name() == Some("unchecked") {
                let at = self.bump().span;
                let end = self.bump().span;
                self.unchecked = Some(at.to(end));
            }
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
        self.unchecked = None;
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
                    } else if matches!(self.tok().kind, TokenKind::Keyword(k) if !matches!(k, Keyword::Inout | Keyword::Let | Keyword::Var)) && self.nth(1).kind == TokenKind::Colon {
                        // a keyword as a label: `case variable(String, default: String?)`
                        let id = self.bump_name();
                        self.bump();
                        Some(id)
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
            out.push(EnumCase { name, indirect, payload, raw_value, attrs: vec![], span: lo.to(self.prev_span) });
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
        let mut primary = vec![];
        if self.at_op(Op::Lt) {
            self.bump();
            loop {
                match self.parse_ident() {
                    Some(id) => primary.push(id),
                    None => {
                        self.recover_to(&[TokenKind::LBrace, TokenKind::Colon]);
                        break;
                    }
                }
                if self.eat(TokenKind::Comma) {
                    continue;
                }
                if !self.eat_gt() {
                    self.error_expected();
                    self.recover_to(&[TokenKind::LBrace, TokenKind::Colon]);
                }
                break;
            }
        }
        let inherits = if self.eat(TokenKind::Colon) { self.parse_inheritance_list() } else { vec![] };
        let where_clause = if self.at_kw(Keyword::Where) { self.parse_where_clause() } else { vec![] };
        let members = self.parse_member_block(DeclCtx::Protocol);
        ProtocolDecl { name, primary, inherits, where_clause, members }
    }

    fn parse_extension(&mut self) -> ExtensionDecl {
        self.bump(); // extension
        self.unchecked = None;
        let ty = self.parse_type();
        let inherits = if self.eat(TokenKind::Colon) { self.parse_inheritance_list() } else { vec![] };
        let unchecked = self.unchecked.take();
        let where_clause = if self.at_kw(Keyword::Where) { self.parse_where_clause() } else { vec![] };
        let members = self.parse_member_block(DeclCtx::Extension);
        self.unchecked = unchecked;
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

/// The accessors of a property or subscript body.
#[derive(Default)]
struct Accessors {
    getter: Option<Block>,
    setter: Option<Accessor>,
    will_set: Option<Accessor>,
    did_set: Option<Accessor>,
    /// a protocol requirement's `{ get set }`
    settable: bool,
}

/// A declaration's name as Swift's `#function` spells it: `greet(name:_:)`, `init()`.
fn function_name(base: &str, params: &[Param]) -> String {
    let labels: String = params.iter().map(|p| format!("{}:", p.label.as_ref().map_or("_", |l| l.name.as_str()))).collect();
    format!("{base}({labels})")
}
