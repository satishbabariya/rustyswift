//! `textDocument/semanticTokens/full`: the lexer's tokens, with each name classified by the
//! parser's outline and the local bindings (a type, a function or method, a property, an enum
//! case, a parameter, a variable). Cheap: no compiler, the buffer as typed.

use std::collections::HashMap;

use rustyswift_syntax::token::{StrSeg, Token, TokenKind};

use super::json::Json;
use super::nav;
use super::stdapi;
use super::symbols::{self, Symbol};
use super::text::{Encoding, LineIndex};

/// The token types, in the legend's order.
pub const TYPES: &[&str] = &[
    "namespace", "type", "class", "enum", "interface", "struct", "typeParameter", "parameter", "variable", "property",
    "enumMember", "function", "method", "keyword", "comment", "string", "number", "operator",
];
/// The modifiers, in the legend's order (bit 0, 1).
pub const MODIFIERS: &[&str] = &["declaration", "static"];

fn ty(name: &str) -> u32 {
    TYPES.iter().position(|t| *t == name).unwrap_or(0) as u32
}

/// The semantic token type of an outline entry.
fn of_symbol(kind: u32) -> &'static str {
    match kind {
        5 => "class",
        10 => "enum",
        11 => "interface",
        23 => "struct",
        26 => "typeParameter",
        12 => "function",
        6 | 9 | 25 => "method",
        7 | 8 => "property",
        22 => "enumMember",
        3 => "namespace",
        _ => "variable",
    }
}

/// Words that the lexer leaves as identifiers but that act as keywords before another word.
const CONTEXTUAL: &[&str] = &[
    "mutating", "nonmutating", "override", "convenience", "required", "lazy", "weak", "unowned", "final", "open",
    "some", "any", "get", "set", "willSet", "didSet", "actor", "nonisolated", "async", "await", "throws", "rethrows",
    "inout", "indirect", "dynamic", "optional", "consuming", "borrowing", "consume", "copy", "isolated",
];

/// The legend, for `initialize`.
pub fn legend() -> Json {
    Json::obj([
        ("tokenTypes", Json::Arr(TYPES.iter().map(|t| Json::str(*t)).collect())),
        ("tokenModifiers", Json::Arr(MODIFIERS.iter().map(|t| Json::str(*t)).collect())),
    ])
}

/// The semantic tokens of `src`: `{ "data": [...] }`.
pub fn tokens(src: &str, module: &[nav::Parsed], enc: Encoding) -> Json {
    let outline = symbols::outline(src);
    let ast = symbols::parse(src);
    let bindings = nav::bindings(src, &ast);
    // declarations by the start of their name
    let mut decls: HashMap<u32, (&'static str, bool)> = HashMap::new();
    fn walk(syms: &[Symbol], decls: &mut HashMap<u32, (&'static str, bool)>) {
        for s in syms {
            let statik = s.decl.split_whitespace().take_while(|w| !matches!(*w, "func" | "var" | "let")).any(|w| w == "static" || w == "class");
            if !s.name.starts_with("extension ") {
                decls.insert(s.name_span.lo, (of_symbol(s.kind), statik));
            }
            walk(&s.children, decls);
        }
    }
    walk(&outline, &mut decls);
    for b in &bindings {
        let param = !b.decl.starts_with("let ") && !b.decl.starts_with("var ");
        decls.entry(b.span.lo).or_insert((if param { "parameter" } else { "variable" }, false));
    }
    // the module's names: types, enum cases, functions
    let mut names: HashMap<String, &'static str> = HashMap::new();
    for t in stdapi::TYPE_NAMES {
        names.insert(t.to_string(), "type");
    }
    for p in module {
        let mut stack: Vec<&Symbol> = p.outline.iter().collect();
        while let Some(s) = stack.pop() {
            if matches!(s.kind, 5 | 10 | 11 | 23 | 26) {
                names.insert(s.name.clone(), of_symbol(s.kind));
            } else if s.kind == 22 {
                names.entry(s.name.clone()).or_insert("enumMember");
            }
            stack.extend(s.children.iter());
        }
    }
    let (toks, _) = rustyswift_syntax::lexer::lex(src);
    let mut spans: Vec<(u32, u32, u32, u32)> = vec![]; // lo, hi, type, modifiers
    classify(src, &toks, &decls, &names, &bindings, &mut spans);
    // comments, between the tokens
    let mut prev = 0usize;
    let mut gaps = vec![];
    for t in toks.iter().filter(|t| t.kind != TokenKind::Eof) {
        gaps.push((prev, t.span.lo as usize));
        prev = prev.max(t.span.hi as usize);
    }
    gaps.push((prev, src.len()));
    for (a, b) in gaps {
        let g = src.get(a..b).unwrap_or("");
        let mut i = 0;
        while let Some(j) = g[i..].find('/') {
            let k = i + j;
            if g[k..].starts_with("//") || g[k..].starts_with("/*") {
                // a comment runs to the next token (the gap holds only whitespace and comments)
                let end = g.trim_end().len().max(k);
                spans.push(((a + k) as u32, (a + end) as u32, ty("comment"), 0));
                break;
            }
            i = k + 1;
        }
    }
    spans.sort_by_key(|s| s.0);
    encode(src, &spans, enc)
}

fn classify(src: &str, toks: &[Token], decls: &HashMap<u32, (&'static str, bool)>, names: &HashMap<String, &'static str>, bindings: &[nav::Binding], out: &mut Vec<(u32, u32, u32, u32)>) {
    for (i, t) in toks.iter().enumerate() {
        let (lo, hi) = (t.span.lo, t.span.hi);
        let next = toks.get(i + 1).map(|n| &n.kind);
        match &t.kind {
            TokenKind::Keyword(_) => out.push((lo, hi, ty("keyword"), 0)),
            TokenKind::Int(_) | TokenKind::Float(_) => out.push((lo, hi, ty("number"), 0)),
            TokenKind::Char(_) => out.push((lo, hi, ty("string"), 0)),
            TokenKind::Op(..) | TokenKind::CustomOp(..) => out.push((lo, hi, ty("operator"), 0)),
            TokenKind::Str(s) => {
                // the literal's text, around its interpolations
                let mut from = lo;
                for seg in &s.segments {
                    if let StrSeg::Interp { tokens, span } = seg {
                        out.push((from, span.lo + 2, ty("string"), 0));
                        classify(src, tokens, decls, names, bindings, out);
                        from = span.hi.saturating_sub(1);
                    }
                }
                out.push((from, hi, ty("string"), 0));
            }
            TokenKind::Ident { name, .. } => {
                if let Some(&(kind, statik)) = decls.get(&lo) {
                    out.push((lo, hi, ty(kind), 1 | if statik { 2 } else { 0 }));
                    continue;
                }
                let after_dot = i > 0 && toks[i - 1].kind == TokenKind::Period;
                let called = matches!(next, Some(TokenKind::LParen));
                let kind = if CONTEXTUAL.contains(&name.as_str()) && matches!(next, Some(TokenKind::Ident { .. } | TokenKind::Keyword(_) | TokenKind::LBrace)) {
                    "keyword"
                } else if let Some(k) = names.get(name.as_str()).filter(|k| **k != "enumMember" || after_dot) {
                    k
                } else if after_dot {
                    if called { "method" } else { "property" }
                } else if let Some(b) = nav::resolve_local(bindings, name, lo) {
                    if !b.decl.starts_with("let ") && !b.decl.starts_with("var ") { "parameter" } else { "variable" }
                } else if called {
                    "function"
                } else {
                    "variable"
                };
                out.push((lo, hi, ty(kind), 0));
            }
            _ => {}
        }
    }
}

/// LSP's relative encoding; a token that spans lines is split at each line end.
fn encode(src: &str, spans: &[(u32, u32, u32, u32)], enc: Encoding) -> Json {
    let ix = LineIndex::new(src);
    let mut data: Vec<Json> = vec![];
    let (mut pl, mut pc) = (0u32, 0u32);
    for &(lo, hi, t, m) in spans {
        let mut a = lo as usize;
        while a < hi as usize {
            let line_end = src[a..].find('\n').map_or(src.len(), |i| a + i).min(hi as usize);
            if line_end > a {
                let (l, c) = ix.position(a, enc);
                let (_, ec) = ix.position(line_end, enc);
                let dl = l - pl;
                let dc = if dl == 0 { c - pc } else { c };
                for v in [dl, dc, ec - c, t, m] {
                    data.push(Json::from(v as i64));
                }
                (pl, pc) = (l, c);
            }
            a = line_end + 1;
        }
    }
    Json::obj([("data", Json::Arr(data))])
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn names_are_classified() {
        let src = "struct P { var x: Int }\nfunc f(by d: Int) -> P {\n  let p = P(x: d) // make\n  return p\n}\n";
        let module = vec![nav::Parsed::new(PathBuf::from("/m.swift"), src.to_string())];
        let data: Vec<i64> = tokens(src, &module, Encoding::Utf16).get("data").as_arr().iter().map(|j| j.as_i64().unwrap()).collect();
        // decode: (line, col, len, type)
        let mut toks = vec![];
        let (mut l, mut c) = (0, 0);
        for q in data.chunks(5) {
            if q[0] > 0 {
                c = 0;
            }
            l += q[0];
            c += q[1];
            let line = src.lines().nth(l as usize).unwrap();
            toks.push((line[c as usize..(c + q[2]) as usize].to_string(), TYPES[q[3] as usize]));
        }
        let find = |w: &str, n: usize| toks.iter().filter(|t| t.0 == w).nth(n).map(|t| t.1);
        assert_eq!(find("struct", 0), Some("keyword"));
        assert_eq!(find("P", 0), Some("struct"));
        assert_eq!(find("x", 0), Some("property"));
        assert_eq!(find("Int", 0), Some("type"));
        assert_eq!(find("f", 0), Some("function"));
        assert_eq!(find("d", 0), Some("parameter"));
        assert_eq!(find("p", 0), Some("variable"));
        assert_eq!(find("P", 2), Some("struct"));
        assert_eq!(find("// make", 0), Some("comment"));
    }
}
