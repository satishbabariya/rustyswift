//! Attributes: Swift's own, `@derive`, and Rust attributes written in Swift syntax.
//!
//! | rustyswift                                  | Rust                                      |
//! |-----------------------------------------|-------------------------------------------|
//! | `@derive(Debug, serde.Serialize)`       | `#[derive(Debug, serde::Serialize)]`      |
//! | `@serde(rename: "id", default)`         | `#[serde(rename = "id", default)]`        |
//! | `@serde(rename(serialize: "a"))`        | `#[serde(rename(serialize = "a"))]`       |
//! | `@tokio.main`, `@tracing.instrument`    | `#[tokio::main]`, `#[tracing::instrument]`|
//! | `@inline(__always)` / `@inlinable`      | `#[inline(always)]` / `#[inline]`         |
//!
//! A dotted name is a path, `label: value` is `label = value`, and literals keep their
//! spelling. Swift attributes with no Rust meaning (`@discardableResult`, `@available`,
//! `@objc`, …) are accepted and ignored; `@main` marks the entry point (`lower_file`). Every other attribute is passed to rustc, which reports an
//! unknown one ("cannot find attribute `x` in this scope"). Rust attributes go on functions,
//! methods, structs, enums, enum cases and stored properties of structs; anywhere else they are an
//! error, never silently dropped.

use rustc_ast as r;
use rustc_ast::token::{Delimiter, LitKind, TokenKind};
use rustc_ast::tokenstream::{DelimSpacing, DelimSpan, Spacing, TokenStream, TokenTree};
use rustc_span::Symbol;
use rustyswift_syntax::ast::*;

use super::Lcx;

/// Swift attributes that are accepted and are not Rust attributes (`main` is read by `lower_file`).
const IGNORED: &[&str] = &[
    "discardableResult",
    // the standard library's `@_arrayLike extension Sequence` (`stdlib_core.rs`; read by
    // `foreign_extension`)
    "_arrayLike",
    // an `extension Substring` or `extension StringProtocol`, made an `extension String` (`main.rs`)
    "_textExtension",
    "available",
    "main",
    "objc",
    "nonobjc",
    "objcMembers",
    "frozen",
    "usableFromInline",
    "testable",
    "MainActor",
    // a global actor type (`isolation.rs`; its name as an attribute is skipped by `rust_attrs`)
    "globalActor",
    // a task-local value (`task_local.rs`)
    "TaskLocal",
    "preconcurrency",
    "Sendable",
    "escaping",
    "unknown",
    "warn_unqualified_access",
    "dynamicMemberLookup",
    "propertyWrapper",
    // a result builder type (`result_builders.rs` applies it before the lowering)
    "resultBuilder",
    "_spi",
    "_implementationOnly",
    // a struct whose initializer with a `where` clause moved to an extension (`member_where.rs`)
    "_bodyInit",
    // `Codable` through serde (`codable.rs`; read by `lower/item.rs`)
    "_codableRawValue",
    "_codableDefault",
];

/// `@inlinable`, `@inline(__always)`, `@inline(never)`: the attributes a computed property takes,
/// for its getter and setter.
pub fn is_inline_attr(a: &Attribute) -> bool {
    a.path.len() == 1 && (a.name.name == "inlinable" || a.name.name == "inline")
}

/// Is this attribute handled by rustyswift itself (or ignored), rather than passed to rustc?
pub fn is_rustyswift_attr(a: &Attribute) -> bool {
    a.path.len() == 1 && (a.name.name == "derive" || IGNORED.contains(&a.name.name.as_str()))
}

impl Lcx<'_> {
    /// The Rust attributes among `attrs` (`@derive` and Swift's own attributes excluded).
    pub fn rust_attrs(&mut self, attrs: &[Attribute]) -> r::AttrVec {
        let mut out = r::AttrVec::new();
        for a in attrs {
            if is_rustyswift_attr(a) || self.is_global_actor_attr(a) {
                continue;
            }
            out.push(self.rust_attr(a));
        }
        out
    }

    /// Report the Rust attributes in a position that cannot carry them.
    pub fn reject_rust_attrs(&mut self, attrs: &[Attribute], what: &str) {
        for a in attrs {
            if !is_rustyswift_attr(a) && !self.is_global_actor_attr(a) {
                let name = a.path.iter().map(|p| p.name.as_str()).collect::<Vec<_>>().join(".");
                self.diags.push(
                    rustyswift_syntax::Diagnostic::error(a.span, format!("attribute `@{name}` is not supported on {what}"))
                        .with_note("Rust attributes can be written on functions, methods, structs, enums, enum cases and stored properties of structs"),
                );
            }
        }
    }

    /// The derives of `@derive(…)`: `Debug`, `serde::Serialize`.
    pub fn derive_paths(attrs: &[Attribute]) -> Vec<String> {
        let mut out = vec![];
        for a in attrs.iter().filter(|a| a.path.len() == 1 && a.name.name == "derive") {
            for arg in a.meta.iter().flatten() {
                if let AttrArg::Path(p) = arg {
                    out.push(p.iter().map(|i| i.name.as_str()).collect::<Vec<_>>().join("::"));
                }
            }
        }
        out
    }

    /// Check `@derive`'s arguments (each must be a name or a path).
    pub fn check_derive(&mut self, attrs: &[Attribute]) {
        for a in attrs.iter().filter(|a| a.path.len() == 1 && a.name.name == "derive") {
            for arg in a.meta.iter().flatten() {
                if !matches!(arg, AttrArg::Path(_)) {
                    self.err(arg.span(), "`@derive` takes the names of the traits to derive, like `@derive(Debug, serde.Serialize)`");
                }
            }
        }
    }

    fn rust_attr(&mut self, a: &Attribute) -> r::Attribute {
        let sp = self.sp(a.span);
        let mut segs: Vec<String> = a.path.iter().map(|p| p.name.clone()).collect();
        let mut meta = a.meta.clone();
        // Swift spellings of Rust's `#[inline]`
        if segs == ["inlinable"] {
            segs = vec!["inline".into()];
        }
        if segs == ["inline"]
            && let Some([AttrArg::Path(p)]) = meta.as_deref()
            && p.len() == 1
            && p[0].name == "__always"
        {
            meta = Some(vec![AttrArg::Path(vec![Ident { name: "always".into(), span: p[0].span }])]);
        }
        let path = r::Path {
            span: sp,
            segments: a.path.iter().zip(&segs).map(|(id, s)| r::PathSegment::from_ident(self.rb.ident(s, self.sp(id.span)))).collect(),
        };
        let args = match &meta {
            None => r::AttrArgs::Empty,
            Some(list) => r::AttrArgs::Delimited(r::DelimArgs {
                dspan: DelimSpan::from_single(sp),
                delim: Delimiter::Parenthesis,
                tokens: self.attr_tokens(list),
            }),
        };
        let item = r::AttrItem { unsafety: r::Safety::Default, path, args, span: sp };
        rustc_ast::attr::mk_attr_from_item(&self.sess.psess.attr_id_generator, item, None, r::AttrStyle::Outer, sp)
    }

    fn attr_tokens(&mut self, list: &[AttrArg]) -> TokenStream {
        let mut tts = vec![];
        for (i, a) in list.iter().enumerate() {
            if i > 0 {
                tts.push(TokenTree::token_alone(TokenKind::Comma, self.sp(a.span())));
            }
            self.attr_arg_tokens(a, &mut tts);
        }
        TokenStream::new(tts)
    }

    fn attr_arg_tokens(&mut self, a: &AttrArg, tts: &mut Vec<TokenTree>) {
        match a {
            AttrArg::Path(p) => self.path_tokens(p, tts),
            AttrArg::Lit(l) => {
                let sp = self.sp(l.span);
                let (kind, text) = match &l.kind {
                    AttrLitKind::Str(s) => (LitKind::Str, crate::rb::escape_str(s)),
                    AttrLitKind::Int(n) => (LitKind::Integer, n.clone()),
                    AttrLitKind::Float(f) => (LitKind::Float, f.clone()),
                    AttrLitKind::Bool(b) => {
                        tts.push(self.rb.tok_ident(if *b { "true" } else { "false" }, sp));
                        return;
                    }
                };
                tts.push(TokenTree::token_alone(TokenKind::lit(kind, Symbol::intern(&text), None), sp));
            }
            AttrArg::Labeled(label, v) => {
                self.path_tokens(std::slice::from_ref(label), tts);
                tts.push(TokenTree::token_alone(TokenKind::Eq, self.sp(label.span)));
                self.attr_arg_tokens(v, tts);
            }
            AttrArg::Call(p, args, span) => {
                self.path_tokens(p, tts);
                let inner = self.attr_tokens(args);
                let sp = self.sp(*span);
                tts.push(TokenTree::Delimited(DelimSpan::from_single(sp), DelimSpacing::new(Spacing::Alone, Spacing::Alone), Delimiter::Parenthesis, inner));
            }
        }
    }

    fn path_tokens(&self, p: &[Ident], tts: &mut Vec<TokenTree>) {
        for (j, seg) in p.iter().enumerate() {
            let sp = self.sp(seg.span);
            if j > 0 {
                tts.push(TokenTree::token_alone(TokenKind::PathSep, sp));
            }
            tts.push(self.rb.tok_ident(&seg.name, sp));
        }
    }
}
