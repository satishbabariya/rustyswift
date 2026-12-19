//! Give lowered items real token streams, so procedural-macro derives can run on them.
//!
//! rustc hands a derive macro the item's *tokens* (`Annotatable::to_tokens`), not its AST, and
//! panics with "missing tokens for node" when an item has none (`rustc_ast/src/tokenstream.rs`,
//! reached from `rustc_expand/src/proc_macro.rs`). The lowering builds the AST directly, so no
//! item has tokens. This post-lowering pass fills them in for every struct, enum and union
//! (anywhere in the crate, including types declared inside function bodies), plus their outer
//! attributes, which `to_tokens` prepends.
//!
//! How: pretty-print the item (without its outer attributes, which rustc keeps separately), lex
//! the text into a token stream, then parse that stream back into an item. The re-parsed item has
//! the same shape as the lowered one, so walking both in the same order pairs every node
//! (identifier, type, field, variant, path, expression, …) of the printed text with the
//! lowered node it came from. Each token then takes the span of the *smallest* lowered node that
//! contains it, so a field name token points at the field in the `.swift` file, a type token at
//! the type, and keywords and punctuation at the enclosing node. A derive's error that is spanned
//! at its input (`compile_error!` at a field, a type that does not implement a trait, …) is
//! reported in the rustyswift source.
//!
//! If the printed item does not re-parse to the same shape (it always should), every token falls
//! back to the item's span, which is what rustc itself does for attribute macros on items without
//! tokens (`rustc_parse::fake_token_stream_for_item`).

use rustc_ast::mut_visit::{self, MutVisitor};
use rustc_ast::token::{Token, TokenKind};
use rustc_ast::tokenstream::{DelimSpan, LazyTokenStream, TokenStream, TokenTree};
use rustc_ast::visit::{self, BoundKind, LifetimeCtxt, Visitor};
use rustc_ast::{self as ast, AttrKind};
use rustc_ast_pretty::pprust;
use rustc_parse::parser::{AllowConstBlockItems, ForceCollect, Parser};
use rustc_session::parse::ParseSess;
use rustc_span::{FileName, Span};

/// Fill `tokens` on every struct, enum and union in the crate (and on their outer attributes).
/// First, the lowering's Rust macro placeholders become `MacCall`s ([`Macros`]).
pub fn fill(psess: &ParseSess, krate: &mut ast::Crate) {
    let mut m = Macros { psess };
    for item in krate.items.iter_mut() {
        m.visit_item(item);
    }
    let mut f = Filler { psess };
    for item in krate.items.iter_mut() {
        f.visit_item(item);
    }
}

struct Filler<'a> {
    psess: &'a ParseSess,
}

/// Rust macros called from RustySwift (#427, `lower/macros.rs`): the lowering emits
/// `__rustyswift_macro(path, args…)` with each argument a lowered expression (`name = value` for a
/// labeled one, `let P = guard` for a `case` pattern, `_` for no guard), so the passes after it
/// rewrite their paths as any other. Here each becomes `path!(args…)`, innermost first: every
/// argument is printed, lexed and re-parsed, and its tokens take the spans of the lowered nodes
/// they came from (as an item's do for a derive). A placeholder that is a whole statement
/// (`#writeln(…);`) becomes a statement macro.
struct Macros<'a> {
    psess: &'a ParseSess,
}

fn is_macro_placeholder(e: &ast::Expr) -> bool {
    matches!(&e.kind, ast::ExprKind::Call(f, _) if matches!(&f.kind, ast::ExprKind::Path(None, p)
        if p.segments.len() == 1 && p.segments[0].ident.name.as_str() == crate::lower::macros::MACRO_PLACEHOLDER))
}

impl Macros<'_> {
    fn mac_call(&self, e: &ast::Expr) -> Box<ast::MacCall> {
        let ast::ExprKind::Call(_, args) = &e.kind else { unreachable!() };
        let ast::ExprKind::Path(None, path) = &args[0].kind else { unreachable!() };
        let mut tts: Vec<TokenTree> = vec![];
        for (i, a) in args[1..].iter().enumerate() {
            if i > 0 {
                tts.push(TokenTree::token_alone(TokenKind::Comma, a.span));
            }
            match &a.kind {
                ast::ExprKind::Let(pat, guard, ..) => {
                    let src = pprust::pat_to_string(pat);
                    tts.extend(lex(self.psess, &src, Some(pat.span)).unwrap_or_default().iter().cloned());
                    if !matches!(guard.kind, ast::ExprKind::Underscore) {
                        tts.push(TokenTree::token_alone(TokenKind::Ident(rustc_span::kw::If, rustc_ast::token::IdentKind::Normal), guard.span));
                        tts.extend(expr_tokens(self.psess, guard).iter().cloned());
                    }
                }
                _ => tts.extend(expr_tokens(self.psess, a).iter().cloned()),
            }
        }
        Box::new(ast::MacCall {
            path: path.clone(),
            args: Box::new(ast::DelimArgs { dspan: DelimSpan::from_single(e.span), delim: rustc_ast::token::Delimiter::Parenthesis, tokens: TokenStream::new(tts) }),
        })
    }
}

impl MutVisitor for Macros<'_> {
    fn visit_expr(&mut self, e: &mut ast::Expr) {
        mut_visit::walk_expr(self, e);
        if is_macro_placeholder(e) {
            e.kind = ast::ExprKind::MacCall(self.mac_call(e));
        }
    }

    fn visit_block(&mut self, b: &mut ast::Block) {
        for s in b.stmts.iter_mut() {
            if let ast::StmtKind::Semi(e) = &mut s.kind
                && is_macro_placeholder(e)
            {
                mut_visit::walk_expr(self, e);
                let mac = self.mac_call(e);
                s.kind = ast::StmtKind::MacCall(Box::new(ast::MacCallStmt { mac, style: ast::MacStmtStyle::Semicolon, attrs: Default::default(), tokens: None }));
            }
        }
        mut_visit::walk_block(self, b);
    }
}

/// The token stream of a lowered expression, spanned into the rustyswift source (all at the
/// expression's span if the printed text does not re-parse to the same shape).
fn expr_tokens(psess: &ParseSess, e: &ast::Expr) -> TokenStream {
    let src = pprust::expr_to_string(e);
    let fallback = || lex(psess, &src, Some(e.span)).unwrap_or_default();
    let Some(stream) = lex(psess, &src, None) else { return fallback() };
    let mut parser = Parser::new(psess, stream.clone(), None);
    let reparsed = match parser.parse_expr() {
        Ok(x) if parser.token.kind == TokenKind::Eof => x,
        Ok(_) => return fallback(),
        Err(diag) => {
            diag.cancel();
            return fallback();
        }
    };
    let mut lowered = Nodes(vec![]);
    lowered.visit_expr(e);
    let mut printed = Nodes(vec![]);
    printed.visit_expr(&reparsed);
    if lowered.0.len() != printed.0.len() || lowered.0.iter().zip(&printed.0).any(|(a, b)| a.0 != b.0) {
        return fallback();
    }
    let mut map: Vec<(Span, Span)> = vec![(reparsed.span, e.span)];
    for ((_, orig), (_, fake)) in lowered.0.iter().zip(&printed.0) {
        if !orig.is_dummy() && !fake.is_dummy() {
            map.push((*fake, *orig));
        }
    }
    respan(&stream, &map, e.span)
}

/// Does the item carry an attribute that may be a macro (anything but the lowering's `allow`s)?
fn has_macro_attr(attrs: &[ast::Attribute]) -> bool {
    attrs.iter().any(|a| !a.has_name(rustc_span::sym::allow))
}

impl MutVisitor for Filler<'_> {
    fn visit_item(&mut self, item: &mut ast::Item) {
        mut_visit::walk_item(self, item);
        let is_adt = matches!(item.kind, ast::ItemKind::Struct(..) | ast::ItemKind::Enum(..) | ast::ItemKind::Union(..));
        // derives run on types; attribute macros (`@tokio.main`, `@traced`) on any item
        if !is_adt && !has_macro_attr(&item.attrs) {
            return;
        }
        for attr in item.attrs.iter_mut() {
            attr_tokens(self.psess, attr);
        }
        if item.tokens.is_none() {
            item.tokens = Some(LazyTokenStream::new_direct(item_tokens(self.psess, item)));
        }
    }

    fn visit_assoc_item(&mut self, item: &mut ast::AssocItem, ctxt: rustc_ast::visit::AssocCtxt) {
        mut_visit::walk_assoc_item(self, item, ctxt);
        if !has_macro_attr(&item.attrs) {
            return;
        }
        for attr in item.attrs.iter_mut() {
            attr_tokens(self.psess, attr);
        }
        if item.tokens.is_none() {
            // a method's tokens are all spanned at the method (an attribute macro's errors point there)
            let mut bare = item.clone();
            bare.attrs = Default::default();
            let src = pprust::assoc_item_to_string(&bare);
            if let Some(ts) = lex(self.psess, &src, Some(item.span)) {
                item.tokens = Some(LazyTokenStream::new_direct(ts));
            }
        }
    }
}

/// `#[path(args)]` → tokens, all spanned at the attribute.
fn attr_tokens(psess: &ParseSess, attr: &mut ast::Attribute) {
    let span = attr.span;
    if let AttrKind::Normal(normal) = &attr.kind
        && normal.tokens.is_some()
    {
        return;
    }
    let src = pprust::attribute_to_string(attr);
    let Some(ts) = lex(psess, &src, Some(span)) else { return };
    if let AttrKind::Normal(normal) = &mut attr.kind {
        normal.tokens = Some(LazyTokenStream::new_direct(ts));
    }
}

/// The token stream of `item` without its outer attributes, spanned into the rustyswift source.
fn item_tokens(psess: &ParseSess, item: &ast::Item) -> TokenStream {
    let mut bare = item.clone();
    bare.attrs = Default::default();
    bare.tokens = None;
    let src = pprust::item_to_string(&bare);
    let fallback = || lex(psess, &src, Some(item.span)).unwrap_or_default();

    // Lex the printed text in its own (virtual) file, then parse it back.
    let Some(stream) = lex(psess, &src, None) else { return fallback() };
    let mut parser = Parser::new(psess, stream.clone(), None);
    let reparsed = match parser.parse_item(ForceCollect::No, AllowConstBlockItems::Yes) {
        Ok(Some(it)) if parser.token.kind == TokenKind::Eof => it,
        Ok(_) => return fallback(),
        Err(diag) => {
            diag.cancel();
            return fallback();
        }
    };

    // Pair the nodes of the printed item with the lowered ones, in walk order.
    let lowered = Nodes::of(&bare);
    let printed = Nodes::of(&reparsed);
    if lowered.0.len() != printed.0.len() || lowered.0.iter().zip(&printed.0).any(|(a, b)| a.0 != b.0) {
        return fallback();
    }
    let mut map: Vec<(Span, Span)> = vec![(reparsed.span, item.span)];
    for ((_, orig), (_, fake)) in lowered.0.iter().zip(&printed.0) {
        if !orig.is_dummy() && !fake.is_dummy() {
            map.push((*fake, *orig));
        }
    }
    respan(&stream, &map, item.span)
}

/// Lex `src` as a separate source file. With `override_span`, every token gets that span.
fn lex(psess: &ParseSess, src: &str, override_span: Option<Span>) -> Option<TokenStream> {
    let name = FileName::macro_expansion_source_code(src);
    match rustc_parse::source_str_to_stream(psess, name, src.to_string(), override_span) {
        Ok(ts) => Some(ts),
        Err(diags) => {
            for d in diags {
                d.cancel();
            }
            None
        }
    }
}

/// The smallest mapped node containing `sp` gives the original span.
fn lookup(sp: Span, map: &[(Span, Span)], default: Span) -> Span {
    let mut best: Option<(u32, Span)> = None;
    for (fake, orig) in map {
        if fake.lo() <= sp.lo() && sp.hi() <= fake.hi() {
            let len = (fake.hi() - fake.lo()).0;
            if best.is_none_or(|(l, _)| len < l) {
                best = Some((len, *orig));
            }
        }
    }
    best.map_or(default, |(_, s)| s)
}

fn respan(ts: &TokenStream, map: &[(Span, Span)], default: Span) -> TokenStream {
    let trees = ts
        .iter()
        .map(|tt| match tt {
            TokenTree::Token(tok, spacing) => TokenTree::Token(Token::new(tok.kind, lookup(tok.span, map, default)), *spacing),
            TokenTree::Delimited(dspan, dspacing, delim, inner) => TokenTree::Delimited(
                DelimSpan::from_pair(lookup(dspan.open, map, default), lookup(dspan.close, map, default)),
                *dspacing,
                *delim,
                respan(inner, map, default),
            ),
        })
        .collect();
    TokenStream::new(trees)
}

/// The spans of an item's nodes, in walk order, each tagged with the kind of node.
/// Parentheses are skipped on both sides: the printer adds them where precedence needs them.
struct Nodes(Vec<(u8, Span)>);

impl Nodes {
    fn of(item: &ast::Item) -> Nodes {
        let mut n = Nodes(vec![]);
        n.visit_item(item);
        n
    }
}

impl<'a> Visitor<'a> for Nodes {
    fn visit_ident(&mut self, id: &'a rustc_span::Ident) {
        self.0.push((0, id.span));
    }
    fn visit_ty(&mut self, t: &'a ast::Ty) {
        if !matches!(t.kind, ast::TyKind::Paren(_)) {
            self.0.push((1, t.span));
        }
        visit::walk_ty(self, t)
    }
    fn visit_expr(&mut self, e: &'a ast::Expr) {
        if !matches!(e.kind, ast::ExprKind::Paren(_)) {
            self.0.push((2, e.span));
        }
        visit::walk_expr(self, e)
    }
    fn visit_pat(&mut self, p: &'a ast::Pat) {
        if !matches!(p.kind, ast::PatKind::Paren(_)) {
            self.0.push((3, p.span));
        }
        visit::walk_pat(self, p)
    }
    fn visit_field_def(&mut self, f: &'a ast::FieldDef) {
        self.0.push((4, f.span));
        visit::walk_field_def(self, f)
    }
    fn visit_variant(&mut self, v: &'a ast::Variant) {
        self.0.push((5, v.span));
        visit::walk_variant(self, v)
    }
    fn visit_generic_param(&mut self, g: &'a ast::GenericParam) {
        self.0.push((6, g.span()));
        visit::walk_generic_param(self, g)
    }
    fn visit_lifetime(&mut self, l: &'a ast::Lifetime, _: LifetimeCtxt) {
        self.0.push((7, l.ident.span));
        visit::walk_lifetime(self, l)
    }
    fn visit_path(&mut self, p: &'a ast::Path) {
        self.0.push((8, p.span));
        visit::walk_path(self, p)
    }
    fn visit_param_bound(&mut self, b: &'a ast::GenericBound, _: BoundKind) {
        self.0.push((9, b.span()));
        visit::walk_param_bound(self, b)
    }
}

/// Parse compiler-written Rust items (a fixed template with names filled in), every token spanned
/// at `span`. Used for glue whose AST would be long to build by hand (#123). Returns no items if
/// the text does not parse (a compiler bug, reported by the caller).
pub fn parse_items(psess: &ParseSess, src: &str, span: Span) -> Vec<Box<ast::Item>> {
    let Some(stream) = lex(psess, src, Some(span)) else { return vec![] };
    let mut parser = Parser::new(psess, stream, None);
    let mut out = vec![];
    loop {
        match parser.parse_item(ForceCollect::No, AllowConstBlockItems::Yes) {
            Ok(Some(it)) => out.push(it),
            Ok(None) if parser.token.kind == TokenKind::Eof => return out,
            Ok(None) => return vec![],
            Err(diag) => {
                diag.cancel();
                return vec![];
            }
        }
    }
}
