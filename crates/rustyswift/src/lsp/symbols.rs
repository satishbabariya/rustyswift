//! `textDocument/documentSymbol`: the outline of a file, from the parser alone
//! (`docs/design/lsp.md`, section 4). Works on unsaved text, and on text with syntax errors
//! (the parser recovers).

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::json::Json;
use super::text::{Encoding, LineIndex};

/// LSP `SymbolKind` values used here.
mod kind {
    pub const NAMESPACE: u32 = 3;
    pub const CLASS: u32 = 5;
    pub const METHOD: u32 = 6;
    pub const PROPERTY: u32 = 7;
    pub const FIELD: u32 = 8;
    pub const CONSTRUCTOR: u32 = 9;
    pub const ENUM: u32 = 10;
    pub const INTERFACE: u32 = 11;
    pub const FUNCTION: u32 = 12;
    pub const VARIABLE: u32 = 13;
    pub const CONSTANT: u32 = 14;
    pub const ENUM_MEMBER: u32 = 22;
    pub const STRUCT: u32 = 23;
    pub const OPERATOR: u32 = 25;
    pub const TYPE_PARAMETER: u32 = 26;
}

/// One outline entry, before conversion to JSON.
#[derive(Debug)]
pub struct Symbol {
    pub name: String,
    pub detail: String,
    pub kind: u32,
    pub span: Span,
    pub name_span: Span,
    pub children: Vec<Symbol>,
    /// the declaration as written, up to its body or initializer (`func f(x: Int) -> Int`,
    /// `var count: Int`, `case circle(r: Double)`): what hover shows
    pub decl: String,
}

/// Parse `src` as the editor's checks compile it: for the host, as a debug build (`#if DEBUG` is
/// true, as in `rustyswift build`), so the outline shows the declarations the check sees.
pub fn parse(src: &str) -> rustyswift_syntax::ast::File {
    let mut config = rustyswift_syntax::ifconfig::BuildConfig::host();
    config.flags.insert("DEBUG".into());
    rustyswift_syntax::ifconfig::with_build_config(config, || rustyswift_syntax::parse_file(src).0)
}

/// The outline of `src`.
pub fn outline(src: &str) -> Vec<Symbol> {
    let file = parse(src);
    let mut out = vec![];
    for it in &file.items {
        item(src, it, false, &mut out);
    }
    out
}

/// The outline as LSP `DocumentSymbol[]`.
pub fn document_symbols(src: &str, enc: Encoding) -> Json {
    let ix = LineIndex::new(src);
    Json::Arr(outline(src).iter().map(|s| to_json(s, &ix, enc)).collect())
}

fn to_json(s: &Symbol, ix: &LineIndex, enc: Encoding) -> Json {
    // LSP requires `selectionRange` inside `range`
    let range = s.span.to(s.name_span);
    let mut fields = vec![
        ("name", Json::str(&s.name)),
        ("kind", Json::from(s.kind)),
        ("range", ix.range(range.lo as usize, range.hi as usize, enc)),
        ("selectionRange", ix.range(s.name_span.lo as usize, s.name_span.hi as usize, enc)),
    ];
    if !s.detail.is_empty() {
        fields.push(("detail", Json::str(&s.detail)));
    }
    if !s.children.is_empty() {
        fields.push(("children", Json::Arr(s.children.iter().map(|c| to_json(c, ix, enc)).collect())));
    }
    Json::obj(fields)
}

/// The source text of `sp`, with runs of whitespace collapsed to one space.
fn snippet(src: &str, lo: u32, hi: u32) -> String {
    let t = src.get(lo as usize..(hi as usize).min(src.len())).unwrap_or("");
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The header text from `lo` to the first `{` outside brackets (or `hi`).
fn header(src: &str, lo: u32, hi: u32) -> String {
    let t = src.get(lo as usize..(hi as usize).min(src.len())).unwrap_or("");
    let mut depth = 0i32;
    let mut end = t.len();
    for (i, c) in t.char_indices() {
        match c {
            '(' | '[' | '<' => depth += 1,
            ')' | ']' => depth -= 1,
            '>' if depth > 0 && !t[..i].ends_with('-') => depth -= 1,
            '{' if depth <= 0 => {
                end = i;
                break;
            }
            _ => {}
        }
    }
    t[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_operator(name: &str) -> bool {
    !name.is_empty() && !name.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_' || c == '`')
}

fn types(src: &str, tys: &[Type]) -> String {
    tys.iter().map(|t| snippet(src, t.span.lo, t.span.hi)).collect::<Vec<_>>().join(", ")
}

fn pattern_names(p: &Pattern, out: &mut Vec<Ident>) {
    match &p.kind {
        PatternKind::Ident(id) => out.push(id.clone()),
        PatternKind::Binding { inner, .. } | PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) | PatternKind::Cast(inner, _) => {
            pattern_names(inner, out)
        }
        PatternKind::Tuple(ps) => ps.iter().for_each(|p| pattern_names(p, out)),
        _ => {}
    }
}

fn members(src: &str, items: &[Item]) -> Vec<Symbol> {
    let mut out = vec![];
    for it in items {
        item(src, it, true, &mut out);
    }
    out
}

fn item(src: &str, it: &Item, in_type: bool, out: &mut Vec<Symbol>) {
    let sym = |name: String, detail: String, kind: u32, name_span: Span, children: Vec<Symbol>| Symbol {
        name,
        detail,
        kind,
        span: it.span,
        name_span,
        children,
        decl: String::new(),
    };
    let first = out.len();
    match &it.kind {
        ItemKind::Func(f) => {
            let k = if is_operator(&f.name.name) {
                kind::OPERATOR
            } else if in_type {
                kind::METHOD
            } else {
                kind::FUNCTION
            };
            let end = f.body.as_ref().map_or(it.span.hi, |b| b.span.lo);
            out.push(sym(f.name.name.clone(), header(src, f.name.span.hi, end), k, f.name.span, vec![]));
        }
        ItemKind::Init(i) => {
            let end = i.body.as_ref().map_or(it.span.hi, |b| b.span.lo);
            let name = if i.failable { "init?" } else { "init" };
            let detail = header(src, i.kw_span.hi, end);
            let detail = detail.strip_prefix('?').map(str::trim_start).unwrap_or(&detail).to_string();
            out.push(sym(name.into(), detail, kind::CONSTRUCTOR, i.kw_span, vec![]));
        }
        ItemKind::Subscript(s) => {
            out.push(sym("subscript".into(), header(src, s.kw_span.hi, it.span.hi), kind::METHOD, s.kw_span, vec![]));
        }
        ItemKind::Var(v) => {
            let mut names = vec![];
            pattern_names(&v.pattern, &mut names);
            let detail = v.ty.as_ref().map(|t| snippet(src, t.span.lo, t.span.hi)).unwrap_or_default();
            let k = if in_type {
                if v.getter.is_some() { kind::PROPERTY } else { kind::FIELD }
            } else if v.is_let {
                kind::CONSTANT
            } else {
                kind::VARIABLE
            };
            for n in names {
                out.push(sym(n.name.clone(), detail.clone(), k, n.span, vec![]));
            }
        }
        ItemKind::Struct(s) | ItemKind::Class(s) => {
            let k = if matches!(it.kind, ItemKind::Struct(_)) { kind::STRUCT } else { kind::CLASS };
            out.push(sym(s.name.name.clone(), types(src, &s.inherits), k, s.name.span, members(src, &s.members)));
        }
        ItemKind::Enum(e) => {
            let mut children: Vec<Symbol> = e
                .cases
                .iter()
                .map(|c| Symbol {
                    name: c.name.name.clone(),
                    detail: snippet(src, c.name.span.hi, c.span.hi),
                    kind: kind::ENUM_MEMBER,
                    span: c.span,
                    name_span: c.name.span,
                    children: vec![],
                    decl: format!("case {}", snippet(src, c.span.lo, c.span.hi)),
                })
                .collect();
            children.extend(members(src, &e.members));
            children.sort_by_key(|c| c.span.lo);
            out.push(sym(e.name.name.clone(), types(src, &e.inherits), kind::ENUM, e.name.span, children));
        }
        ItemKind::Protocol(p) => {
            // a property requirement (`var name: String { get }`) has no body but is not stored
            let mut reqs = members(src, &p.members);
            for r in &mut reqs {
                if r.kind == kind::FIELD {
                    r.kind = kind::PROPERTY;
                }
            }
            out.push(sym(p.name.name.clone(), types(src, &p.inherits), kind::INTERFACE, p.name.span, reqs));
        }
        ItemKind::Extension(x) => {
            let name = format!("extension {}", snippet(src, x.ty.span.lo, x.ty.span.hi));
            out.push(sym(name, types(src, &x.inherits), kind::NAMESPACE, x.ty.span, members(src, &x.members)));
        }
        ItemKind::TypeAlias(t) => {
            out.push(sym(t.name.name.clone(), snippet(src, t.ty.span.lo, t.ty.span.hi), kind::TYPE_PARAMETER, t.name.span, vec![]));
        }
        ItemKind::AssociatedType(a) => {
            out.push(sym(a.name.name.clone(), types(src, &a.bounds), kind::TYPE_PARAMETER, a.name.span, vec![]));
        }
        ItemKind::Deinit(_) => {
            let name_span = Span::new(it.span.lo, (it.span.lo + 6).min(it.span.hi));
            out.push(sym("deinit".into(), String::new(), kind::METHOD, name_span, vec![]));
        }
        ItemKind::Import(_) | ItemKind::Stmt(_) => {}
    }
    let decl = match &it.kind {
        ItemKind::Var(_) => var_header(src, it.span.lo, it.span.hi),
        _ => header(src, it.span.lo, it.span.hi),
    };
    for s in &mut out[first..] {
        s.decl = decl.clone();
    }
}

/// A variable's declaration up to its initializer or accessors.
fn var_header(src: &str, lo: u32, hi: u32) -> String {
    let h = header(src, lo, hi);
    let mut depth = 0i32;
    for (i, c) in h.char_indices() {
        match c {
            '(' | '[' | '<' => depth += 1,
            ')' | ']' | '>' => depth -= 1,
            '=' if depth <= 0 => return h[..i].trim_end().to_string(),
            _ => {}
        }
    }
    h
}

/// The innermost symbol whose name is at `name_lo`, in `syms` or their children.
pub fn find_by_name_span(syms: &[Symbol], name_lo: u32) -> Option<&Symbol> {
    for s in syms {
        if s.name_span.lo == name_lo {
            return Some(s);
        }
        if let Some(c) = find_by_name_span(&s.children, name_lo) {
            return Some(c);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flat(syms: &[Symbol], depth: usize, out: &mut Vec<String>) {
        for s in syms {
            out.push(format!("{}{} {} [{}] {{{}}}", "  ".repeat(depth), s.kind, s.name, s.detail, s.decl));
            flat(&s.children, depth + 1, out);
        }
    }

    #[test]
    fn outlines_every_item_kind() {
        let src = r#"
import Foundation
let limit = 10
var count: Int = 0
func add(_ a: Int, to b: Int) -> Int { a + b }
struct Point: Equatable {
    var x: Int
    var norm: Int { x * x }
    init(x: Int) { self.x = x }
    mutating func move(by d: Int) { x += d }
    static func == (l: Point, r: Point) -> Bool { l.x == r.x }
    subscript(i: Int) -> Int { x }
}
enum Shape { case circle(r: Double), square
    func area() -> Double { 0 }
}
protocol Named { associatedtype ID; var name: String { get } }
extension Point: Named { var name: String { "p" } }
final class Box { let (a, b): (Int, Int) = (1, 2); deinit {} }
typealias Pair = (Int, Int)
print(limit)
"#;
        let mut got = vec![];
        flat(&outline(src), 0, &mut got);
        assert_eq!(
            got,
            [
                "14 limit [] {let limit}",
                "13 count [Int] {var count: Int}",
                "12 add [(_ a: Int, to b: Int) -> Int] {func add(_ a: Int, to b: Int) -> Int}",
                "23 Point [Equatable] {struct Point: Equatable}",
                "  8 x [Int] {var x: Int}",
                "  7 norm [Int] {var norm: Int}",
                "  9 init [(x: Int)] {init(x: Int)}",
                "  6 move [(by d: Int)] {mutating func move(by d: Int)}",
                "  25 == [(l: Point, r: Point) -> Bool] {static func == (l: Point, r: Point) -> Bool}",
                "  6 subscript [(i: Int) -> Int] {subscript(i: Int) -> Int}",
                "10 Shape [] {enum Shape}",
                "  22 circle [(r: Double)] {case circle(r: Double)}",
                "  22 square [] {case square}",
                "  6 area [() -> Double] {func area() -> Double}",
                "11 Named [] {protocol Named}",
                "  26 ID [] {associatedtype ID}",
                "  7 name [String] {var name: String}",
                "3 extension Point [Named] {extension Point: Named}",
                "  7 name [String] {var name: String}",
                "5 Box [] {final class Box}",
                "  8 a [(Int, Int)] {let (a, b): (Int, Int)}",
                "  8 b [(Int, Int)] {let (a, b): (Int, Int)}",
                "  6 deinit [] {deinit}",
                "26 Pair [(Int, Int)] {typealias Pair = (Int, Int)}",
            ]
        );
    }

    #[test]
    fn selection_is_inside_range_and_broken_code_still_has_an_outline() {
        let src = "struct S {\n  func f( {\n}\nfunc g() {}\n";
        let syms = outline(src);
        assert!(syms.iter().any(|s| s.name == "S"));
        for s in &syms {
            let r = s.span.to(s.name_span);
            assert!(r.lo <= s.name_span.lo && s.name_span.hi <= r.hi);
        }
    }
}
