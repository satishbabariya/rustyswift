//! `textDocument/references` and `textDocument/rename`, within a package
//! (`docs/design/lsp.md`, section 9).
//!
//! The declaration a name refers to comes from the last check's facts when they belong to the
//! text (rustc's resolution), else from the syntactic fallback (`nav::resolve`). The candidates
//! are the identifiers of that name in the files of the package (every module: `src/`, the
//! `[targets]`, `tests/`), or the file alone outside a package; each is kept when it refers to
//! the same declaration, judged the same way. An argument label (`P(x: 1)`) is not a reference
//! to a property `x`, and a rename leaves it alone.

use std::path::{Path, PathBuf};

use rustyswift_syntax::token::{StrSeg, Token, TokenKind};

use super::check;
use super::nav::{self, FactsDb, Loc, Parsed};
use super::symbols;

/// Every identifier token of `src` named `name`: (lo, hi), in order.
pub fn occurrences(src: &str, name: &str) -> Vec<(u32, u32)> {
    fn walk(tokens: &[Token], name: &str, out: &mut Vec<(u32, u32)>) {
        for t in tokens {
            match &t.kind {
                TokenKind::Ident { name: n, escaped } if n == name => {
                    // `` `name` ``: the name inside the backquotes
                    let (lo, hi) = if *escaped { (t.span.lo + 1, t.span.hi - 1) } else { (t.span.lo, t.span.hi) };
                    out.push((lo, hi));
                }
                TokenKind::Str(s) => {
                    for seg in &s.segments {
                        if let StrSeg::Interp { tokens, .. } = seg {
                            walk(tokens, name, out);
                        }
                    }
                }
                _ => {}
            }
        }
    }
    let (tokens, _) = rustyswift_syntax::lexer::lex(src);
    let mut out = vec![];
    walk(&tokens, name, &mut out);
    out
}

/// The `.swift` files a reference search covers for `file`: its package's (every module, not its
/// dependencies'), or the file alone.
pub fn search_files(file: &Path) -> Vec<PathBuf> {
    let t = check::target_of(file);
    let Some((dir, _)) = t.package else { return vec![t.key] };
    let mut out = vec![];
    let mut stack = vec![dir];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        let mut entries: Vec<PathBuf> = rd.filter_map(|e| e.ok().map(|e| e.path())).collect();
        entries.sort();
        for p in entries {
            let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
            if name.starts_with('.') || name == "node_modules" || name == "target" {
                continue;
            }
            if p.is_dir() {
                // a nested package is not this one
                if !p.join(crate::package::MANIFEST).is_file() {
                    stack.push(p);
                }
            } else if name.ends_with(".swift") {
                out.push(p.canonicalize().unwrap_or(p));
            }
        }
    }
    out.sort();
    out
}

/// Text access and facts, as the server has them.
pub trait Source {
    fn text(&self, path: &Path) -> Option<String>;
}

/// The declaration that the identifier `lo..hi` (named `name`) of `path` refers to, or that it
/// declares.
/// `module` holds the parsed files the fallback resolves names in.
#[allow(clippy::too_many_arguments)]
pub fn target(src: &dyn Source, facts: &FactsDb, path: &Path, text: &str, lo: usize, hi: usize, name: &str, module: &[Parsed]) -> Option<Loc> {
    let narrow = |d: &Loc| match src.text(&d.0) {
        Some(t) => nav::narrow(d, &t, name),
        None => d.clone(),
    };
    if let Some(ff) = facts.get(path).filter(|ff| ff.text == text) {
        if let Some(u) = ff.uses.iter().find(|u| u.0 as usize <= lo && hi <= u.1 as usize) {
            return Some(narrow(&u.2));
        }
        // a declaration that something uses
        let here = (path.to_path_buf(), lo as u32, hi as u32);
        if facts.values().flat_map(|f| f.uses.iter()).any(|u| narrow(&u.2) == here) {
            return Some(here);
        }
    }
    // the fallback: a declaration here, or what the name resolves to
    if is_declaration(text, lo as u32) {
        return Some((path.to_path_buf(), lo as u32, hi as u32));
    }
    let (_, _, found) = nav::resolve(path, text, lo, module)?;
    match found {
        nav::Found::Local(l, _) => Some(l),
        nav::Found::Symbols(v) => (v.len() == 1).then(|| v[0].0.clone()),
    }
}

/// Whether a declaration's name (an outline entry's, or a local binding's) starts at `lo`.
fn is_declaration(text: &str, lo: u32) -> bool {
    if symbols::find_by_name_span(&symbols::outline(text), lo).is_some() {
        return true;
    }
    let ast = symbols::parse(text);
    nav::bindings(text, &ast).iter().any(|b| b.span.lo == lo)
}

/// The struct whose memberwise initializer has `def`, a stored property, as a parameter: the
/// argument labels of its calls (`Point(x: 1)`) name the property too.
fn memberwise_owner(src: &dyn Source, def: &Loc) -> Option<String> {
    let text = src.text(&def.0)?;
    let outline = symbols::outline(&text);
    let owner = outline.iter().find(|s| s.kind == 23 && s.children.iter().any(|c| c.name_span.lo == def.1 && c.kind == 8))?;
    let stored = owner.children.iter().find(|c| c.name_span.lo == def.1)?;
    // a `let` with a value is not a parameter; an explicit initializer replaces the memberwise one
    if stored.decl.starts_with("let") && text[stored.span.lo as usize..stored.span.hi as usize].contains('=') || owner.children.iter().any(|c| c.kind == 9) {
        return None;
    }
    Some(owner.name.clone())
}

/// The references to `def` named `name`: (file, lo, hi), the declaration first when wanted.
pub fn references(src: &dyn Source, facts: &FactsDb, def: &Loc, name: &str, from: &Path, include_decl: bool) -> Vec<Loc> {
    let mut out = vec![];
    let memberwise = memberwise_owner(src, def);
    // the fallback resolves names in the whole package: a test program sees its library
    let package: Vec<Parsed> = search_files(from).into_iter().filter_map(|f| Some(Parsed::new(f.clone(), src.text(&f)?))).collect();
    let mut files = search_files(from);
    if !files.contains(&def.0) && def.0.exists() {
        files.push(def.0.clone());
    }
    for f in files {
        let Some(text) = src.text(&f) else { continue };
        let fresh = facts.get(&f).filter(|ff| ff.text == text);
        for (lo, hi) in occurrences(&text, name) {
            let here = (f.clone(), lo, hi);
            if here == *def {
                if include_decl {
                    out.insert(0, here);
                }
                continue;
            }
            // an argument label of the memberwise initializer
            if let Some(owner) = &memberwise
                && text[hi as usize..].trim_start().starts_with(':')
                && let Some((open, _)) = super::complete::enclosing_call(&text, lo as usize)
                && text[super::complete::word_start(&text, open)..open] == *owner
                && {
                    // the first argument, or one after a `,`
                    let before = text[open + 1..lo as usize].trim_end();
                    before.is_empty() || before.ends_with(',')
                }
            {
                out.push(here);
                continue;
            }
            let refers = match fresh {
                Some(ff) => ff.uses.iter().find(|u| u.0 == lo && u.1 == hi).is_some_and(|u| {
                    let t = src.text(&u.2.0);
                    t.map_or(u.2.clone(), |t| nav::narrow(&u.2, &t, name)) == *def
                }),
                None => target(src, &FactsDb::new(), &f, &text, lo as usize, hi as usize, name, &package).is_some_and(|t| t == *def),
            };
            if refers {
                out.push(here);
            }
        }
    }
    out
}

/// A valid new name for a rename: an identifier that is not a keyword (or one in backquotes).
pub fn valid_name(s: &str) -> bool {
    let inner = s.strip_prefix('`').and_then(|r| r.strip_suffix('`'));
    let n = inner.unwrap_or(s);
    let ok = !n.is_empty() && !n.starts_with(|c: char| c.is_ascii_digit()) && n.chars().all(|c| c.is_alphanumeric() || c == '_');
    ok && (inner.is_some() || rustyswift_syntax::token::Keyword::from_text(n).is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifiers_of_a_name_including_interpolations() {
        let src = "let count = 1\nprint(\"\\(count) items\", `count`)\nlet counter = count";
        let occ = occurrences(src, "count");
        assert_eq!(occ.len(), 4);
        assert!(occ.iter().all(|&(lo, hi)| &src[lo as usize..hi as usize] == "count"));
    }

    #[test]
    fn new_names() {
        assert!(valid_name("total") && valid_name("`default`") && valid_name("é1"));
        assert!(!valid_name("1x") && !valid_name("default") && !valid_name("a b") && !valid_name(""));
    }
}
