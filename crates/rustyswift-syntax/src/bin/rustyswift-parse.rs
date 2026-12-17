//! Debug helper: parse `.swift` files and print diagnostics (and optionally the AST).
//!
//! Usage: `rustyswift-parse [--ast] [--tokens] FILE...`

use std::process::ExitCode;
use rustyswift_syntax::diag::Level;

fn line_col(src: &str, offset: u32) -> (usize, usize) {
    let offset = (offset as usize).min(src.len());
    let before = &src[..offset];
    let line = before.matches('\n').count() + 1;
    let col = before.rfind('\n').map_or(offset, |nl| offset - nl - 1) + 1;
    (line, col)
}

fn main() -> ExitCode {
    let mut show_ast = false;
    let mut show_tokens = false;
    let mut files = Vec::new();
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--ast" => show_ast = true,
            "--tokens" => show_tokens = true,
            _ => files.push(arg),
        }
    }
    if files.is_empty() {
        eprintln!("usage: rustyswift-parse [--ast] [--tokens] FILE...");
        return ExitCode::from(2);
    }
    let mut errors = 0;
    for path in &files {
        let src = match std::fs::read_to_string(path) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("{path}: {e}");
                errors += 1;
                continue;
            }
        };
        if show_tokens {
            let (toks, _) = rustyswift_syntax::lexer::lex(&src);
            for t in &toks {
                let (l, c) = line_col(&src, t.span.lo);
                println!("{l}:{c} {:?} nl={} lb={} rb={}", t.kind, t.at_line_start, t.left_bound, t.right_bound);
            }
        }
        let (file, diags) = rustyswift_syntax::parse_file(&src);
        if show_ast {
            println!("{file:#?}");
        }
        for d in &diags {
            let (l, c) = line_col(&src, d.span.lo);
            let level = if d.level == Level::Error { "error" } else { "warning" };
            eprintln!("{path}:{l}:{c}: {level}: {}", d.message);
            for (sp, label) in &d.labels {
                let (l, c) = line_col(&src, sp.lo);
                eprintln!("    {l}:{c}: {label}");
            }
            for n in &d.notes {
                eprintln!("    note: {n}");
            }
            if let Some((sp, repl, msg)) = &d.suggestion {
                let (l, c) = line_col(&src, sp.lo);
                eprintln!("    help: {msg} ({l}:{c}: `{repl}`)");
            }
            if d.level == Level::Error {
                errors += 1;
            }
        }
    }
    if errors > 0 { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
