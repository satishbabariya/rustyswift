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
    let (tokens, mut diags) = lexer::lex(src);
    let (file, pdiags) = parser::parse(src, tokens);
    diags.extend(pdiags);
    (file, diags)
}
