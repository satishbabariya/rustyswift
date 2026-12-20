//! `textDocument/formatting`: indentation only. Each line is indented one level deeper than the
//! line that opened its innermost bracket, Swift style:
//! - a closing bracket that starts a line goes back to its opening line's level (`}`, `})`);
//! - in a `switch`, `case` and `default` are at the `switch`'s level and their bodies one deeper;
//! - a line that starts with `.` or a binary operator continues the previous one, one level
//!   deeper.
//!
//! The lines inside a multi-line string or a block comment are left alone, and nothing but the
//! leading whitespace of a line changes (a whitespace-only line becomes empty).

use rustyswift_syntax::token::{Fixity, Keyword, Token, TokenKind};

/// One edit: replace bytes `lo..hi` with `text`.
pub type Edit = (usize, usize, String);

/// Block comments of `src`, as byte ranges: what lies between the tokens.
fn block_comments(src: &str, tokens: &[Token]) -> Vec<(usize, usize)> {
    let mut out = vec![];
    let mut gaps = vec![];
    let mut prev = 0usize;
    for t in tokens {
        gaps.push((prev, t.span.lo as usize));
        prev = prev.max(t.span.hi as usize);
    }
    gaps.push((prev, src.len()));
    for (a, b) in gaps {
        let g = src.get(a..b).unwrap_or("");
        let mut i = 0;
        while i < g.len() {
            if g[i..].starts_with("//") {
                i += g[i..].find('\n').unwrap_or(g.len() - i);
            } else if g[i..].starts_with("/*") {
                let start = i;
                let mut depth = 0;
                while i < g.len() {
                    if g[i..].starts_with("/*") {
                        depth += 1;
                        i += 2;
                    } else if g[i..].starts_with("*/") {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            break;
                        }
                    } else {
                        i += g[i..].chars().next().map_or(1, char::len_utf8);
                    }
                }
                out.push((a + start, a + i));
            } else {
                i += g[i..].chars().next().map_or(1, char::len_utf8);
            }
        }
    }
    out
}

fn is_opener(k: &TokenKind) -> bool {
    matches!(k, TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace)
}

fn is_closer(k: &TokenKind) -> bool {
    matches!(k, TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace)
}

/// The edits that re-indent `src` with `unit` per level.
pub fn format(src: &str, unit: &str) -> Vec<Edit> {
    let (tokens, _) = rustyswift_syntax::lexer::lex(src);
    let tokens: Vec<Token> = tokens.into_iter().filter(|t| t.kind != TokenKind::Eof).collect();
    let comments = block_comments(src, &tokens);
    // open brackets: (the level of the line that opened it, a `switch`'s brace)
    let mut stack: Vec<(usize, bool)> = vec![];
    let mut pending_switch = false;
    let mut ti = 0;
    let mut out = vec![];
    let mut line_start = 0usize;
    while line_start <= src.len() {
        let line_end = src[line_start..].find('\n').map_or(src.len(), |i| line_start + i);
        let line = &src[line_start..line_end];
        let indent_len = line.len() - line.trim_start_matches([' ', '\t']).len();
        let first = line_start + indent_len;
        // a token that started on an earlier line (a multi-line string) and goes on here
        let inside_token = ti > 0 && (tokens[ti - 1].span.hi as usize) > first;
        let inside_comment = comments.iter().any(|&(a, b)| a < first && first < b);
        let blank = line.trim().is_empty();
        let level = if inside_token || inside_comment || blank {
            None
        } else {
            let tok = tokens.get(ti).filter(|t| t.span.lo as usize == first);
            let mut level = stack.last().map_or(0, |&(base, _)| base + 1);
            if let Some(t) = tok {
                if is_closer(&t.kind) {
                    level = stack.last().map_or(0, |&(base, _)| base);
                } else if stack.last().is_some_and(|&(_, sw)| sw) && (t.is_kw(Keyword::Case) || t.is_kw(Keyword::Default) || matches!(&t.kind, TokenKind::At)) {
                    level -= 1;
                } else if matches!(t.kind, TokenKind::Period) || matches!(&t.kind, TokenKind::Op(_, Fixity::Binary) | TokenKind::CustomOp(_, Fixity::Binary)) {
                    level += 1;
                }
            }
            Some(level)
        };
        match level {
            Some(level) => {
                let want = unit.repeat(level);
                if line[..indent_len] != want {
                    out.push((line_start, first, want));
                }
            }
            None if blank && !line.is_empty() && !inside_token && !inside_comment => out.push((line_start, line_end, String::new())),
            None => {}
        }
        // the tokens that start on this line
        let lvl = level.unwrap_or_else(|| stack.last().map_or(0, |&(b, _)| b + 1));
        while ti < tokens.len() && (tokens[ti].span.lo as usize) <= line_end {
            step(&tokens[ti], &mut stack, &mut pending_switch, lvl);
            ti += 1;
        }
        if line_end >= src.len() {
            break;
        }
        line_start = line_end + 1;
    }
    out
}

/// Track the open brackets through one token, opened on a line at `level`.
fn step(t: &Token, stack: &mut Vec<(usize, bool)>, pending_switch: &mut bool, level: usize) {
    if t.is_kw(Keyword::Switch) {
        *pending_switch = true;
    } else if is_opener(&t.kind) {
        let sw = t.kind == TokenKind::LBrace && std::mem::take(pending_switch);
        stack.push((level, sw));
    } else if is_closer(&t.kind) {
        stack.pop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn apply(src: &str) -> String {
        let mut s = src.to_string();
        for (lo, hi, t) in format(src, "    ").into_iter().rev() {
            s.replace_range(lo..hi, &t);
        }
        s
    }

    #[test]
    fn indents_blocks_switches_and_continuations() {
        let src = "struct P {\nvar x: Int\n  func f() -> Int {\nswitch x {\n    case 0:\nreturn 1\ndefault:\n        return items\n.map { $0 }\n.count\n}\n}\n}\nlet a = [\n1,\n   2,\n]\nfoo(bar {\nx\n})\n";
        let want = "struct P {\n    var x: Int\n    func f() -> Int {\n        switch x {\n        case 0:\n            return 1\n        default:\n            return items\n                .map { $0 }\n                .count\n        }\n    }\n}\nlet a = [\n    1,\n    2,\n]\nfoo(bar {\n    x\n})\n";
        assert_eq!(apply(src), want);
    }

    #[test]
    fn leaves_strings_and_comments_alone() {
        let src = "func f() {\nlet s = \"\"\"\n  keep\n    this\n  \"\"\"\n/* a\n   comment */\n// note\n  \n}\n";
        let want = "func f() {\n    let s = \"\"\"\n  keep\n    this\n  \"\"\"\n    /* a\n   comment */\n    // note\n\n}\n";
        assert_eq!(apply(src), want);
        // already formatted: no edits
        assert!(format(want, "    ").is_empty());
    }

    #[test]
    fn else_and_closers_line_up() {
        let src = "if a {\nb()\n} else {\nc()\n}\n";
        assert_eq!(apply(src), "if a {\n    b()\n} else {\n    c()\n}\n");
        assert_eq!(apply("let x = f(\na,\nb\n)\n"), "let x = f(\n    a,\n    b\n)\n");
    }
}
