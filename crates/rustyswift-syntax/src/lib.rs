//! rustyswift syntax: lexer, parser and AST for Swift-like syntax.
//!
//! This crate has no rustc dependencies; `rustyswiftc` lowers [`ast::File`] to `rustc_ast`.

pub mod ast;
pub mod diag;
pub mod ifconfig;
pub mod lexer;
pub mod parser;
pub mod span;
pub mod token;

pub use diag::Diagnostic;
pub use span::Span;

/// Lex and parse a whole source file. Always returns a (possibly partial) tree;
/// check the diagnostics for errors.
pub fn parse_file(src: &str) -> (ast::File, Vec<Diagnostic>) {
    parse_file_at(src, 0)
}

/// [`parse_file`] for a file whose first byte is at offset `base` (one file of a module whose
/// files share one span space): every span of the tree and the diagnostics is `base` later.
pub fn parse_file_at(src: &str, base: u32) -> (ast::File, Vec<Diagnostic>) {
    let (mut tokens, mut diags) = lexer::lex(src);
    if base != 0 {
        lexer::shift_tokens(&mut tokens, base);
        for d in &mut diags {
            d.shift(base);
        }
    }
    let (file, pdiags) = parser::parse_at(src, base, tokens);
    diags.extend(pdiags);
    (file, diags)
}

/// The `operator` and `precedencegroup` declarations of several sources (the files of one
/// module), for [`parser::with_module_operators`].
/// The modules a source file imports (`import Vectors`, `import struct Vectors.V`,
/// `@testable import Vectors`), found from its tokens, so comments and any whitespace between
/// `import` and the name do not matter.
pub fn imported_modules(src: &str) -> Vec<String> {
    use token::{Keyword, TokenKind};
    if !src.contains("import") {
        return vec![];
    }
    let toks = lexer::lex(src).0;
    let mut out = vec![];
    for (i, t) in toks.iter().enumerate() {
        if !matches!(t.kind, TokenKind::Keyword(Keyword::Import)) {
            continue;
        }
        // `import struct M.X`: the kind of declaration comes first
        let mut j = i + 1;
        if matches!(toks.get(j).map(|t| &t.kind), Some(TokenKind::Keyword(_))) {
            j += 1;
        }
        if let Some(TokenKind::Ident { name, .. }) = toks.get(j).map(|t| &t.kind) {
            out.push(name.clone());
        }
    }
    out
}

pub fn operator_decls<'s>(srcs: impl IntoIterator<Item = &'s str>) -> parser::OperatorDecls {
    let mut out = parser::OperatorDecls::default();
    for src in srcs {
        if src.contains("operator") || src.contains("precedencegroup") {
            out.extend(parser::OperatorDecls::scan(&lexer::lex(src).0));
        }
    }
    out
}
