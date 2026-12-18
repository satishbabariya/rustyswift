//! rustyswift syntax: lexer, parser and AST for Swift-like syntax.
//!
//! This crate has no rustc dependencies; `rustyswiftc` lowers [`ast::File`] to `rustc_ast`.

pub mod ast;
pub mod diag;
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
