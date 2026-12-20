//! `textDocument/definition` and `textDocument/hover` (`docs/design/lsp.md`, section 5).
//!
//! Two sources, the better one first:
//! - **compiler facts** from the last successful check (`rustyswiftc --ide-facts`): rustc's own
//!   resolution and types. They belong to the text that was checked, and are used only while a
//!   document still has that text.
//! - **a syntactic fallback** over the parsed buffer: locals and parameters by scope, then the
//!   members of the enclosing type, then the module's top-level declarations, then (after a
//!   `.`) every member with the name. Hover then shows the declaration as written, with no
//!   inferred type.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::json::Json;
use super::symbols::{self, Symbol};
use super::text::{Encoding, LineIndex, path_to_uri};

/// A byte range of one file.
pub type Loc = (PathBuf, u32, u32);

/// The compiler facts of one file, with the text they were computed from.
#[derive(Default, Debug)]
pub struct FileFacts {
    pub text: String,
    /// (use lo, use hi, definition)
    pub uses: Vec<(u32, u32, Loc)>,
    /// (lo, hi, Swift type)
    pub types: Vec<(u32, u32, String)>,
}

/// Facts by file, replaced by each check of a module.
pub type FactsDb = HashMap<PathBuf, FileFacts>;

/// Parse a facts file (`ide.rs` in rustyswiftc) into per-file facts, with each file's text.
pub fn parse_facts(text: &str, texts: &HashMap<PathBuf, String>) -> FactsDb {
    let mut db: FactsDb = HashMap::new();
    let loc = |j: &Json| -> Option<Loc> {
        let a = j.as_arr();
        Some((PathBuf::from(a.first()?.as_str()?), a.get(1)?.as_i64()? as u32, a.get(2)?.as_i64()? as u32))
    };
    for (f, t) in texts {
        db.insert(f.clone(), FileFacts { text: t.clone(), ..Default::default() });
    }
    for line in text.lines() {
        let Ok(j) = Json::parse(line) else { continue };
        if let (Some(u), Some(d)) = (loc(j.get("use")), loc(j.get("def"))) {
            if let Some(ff) = db.get_mut(&u.0) {
                ff.uses.push((u.1, u.2, d));
            }
        } else if let (Some(t), Some(ty)) = (loc(j.get("type")), j.get("ty").as_str())
            && let Some(ff) = db.get_mut(&t.0)
        {
            ff.types.push((t.1, t.2, ty.to_string()));
        }
    }
    db
}

/// The edit between two texts: the lengths of their common prefix and common suffix (which do
/// not overlap).
pub fn diff_bounds(old: &str, new: &str) -> (usize, usize) {
    let (a, b) = (old.as_bytes(), new.as_bytes());
    let mut p = a.iter().zip(b).take_while(|(x, y)| x == y).count();
    while !old.is_char_boundary(p) {
        p -= 1;
    }
    let max = a.len().min(b.len()) - p;
    let mut s = a.iter().rev().zip(b.iter().rev()).take(max).take_while(|(x, y)| x == y).count();
    while !old.is_char_boundary(a.len() - s) || !new.is_char_boundary(b.len() - s) {
        s -= 1;
    }
    (p, s)
}

/// The bytes `lo..hi` of the new text as offsets in the old one, when the edit between them
/// (`diff_bounds`) leaves them alone.
pub fn map_through(bounds: (usize, usize), old_len: usize, new_len: usize, lo: usize, hi: usize) -> Option<(usize, usize)> {
    let (p, s) = bounds;
    if hi <= p {
        Some((lo, hi))
    } else if lo >= new_len - s {
        Some((lo + old_len - new_len, hi + old_len - new_len))
    } else {
        None
    }
}

/// The bytes `lo..hi` of `current` as offsets in `checked` (see `map_through`).
pub fn map_span(checked: &str, current: &str, lo: usize, hi: usize) -> Option<(usize, usize)> {
    if checked == current {
        return Some((lo, hi));
    }
    map_through(diff_bounds(checked, current), checked.len(), current.len(), lo, hi)
}

/// The identifier at byte `off` (or just before it, at its end): `(lo, hi, name)`.
pub fn ident_at(text: &str, off: usize) -> Option<(usize, usize, &str)> {
    let is_id = |c: char| c.is_alphanumeric() || c == '_';
    let off = off.min(text.len());
    if !text.is_char_boundary(off) {
        return None;
    }
    let lo = text[..off].char_indices().rev().take_while(|(_, c)| is_id(*c)).last().map_or(off, |(i, _)| i);
    let hi = off + text[off..].char_indices().take_while(|(_, c)| is_id(*c)).last().map_or(0, |(i, c)| i + c.len_utf8());
    let name = &text[lo..hi];
    (!name.is_empty() && !name.starts_with(|c: char| c.is_ascii_digit())).then_some((lo, hi, name))
}

// ---------------------------------------------------------------------------------------------
// Local bindings, for the fallback

#[derive(Clone, Copy, Debug, PartialEq)]
enum BindKind {
    Let,
    Var,
}

#[derive(Debug)]
pub struct Binding {
    pub name: String,
    pub span: Span,
    /// where the name is visible
    pub scope: Span,
    /// the declaration as written (`let x: Int`, `by d: Int`)
    pub decl: String,
    /// written with a type annotation
    pub annotated: bool,
    /// the annotated type as written (`Int`, `[String]`)
    pub ty: Option<String>,
    /// where its value comes from, when it has no annotation (for completion's types)
    pub origin: Origin,
}

/// Where a binding's value comes from.
#[derive(Clone, Debug, Default)]
pub enum Origin {
    #[default]
    Unknown,
    /// `let x = e`
    Init(Expr),
    /// `if let x = e`: `e` unwrapped
    Unwrap(Expr),
    /// `if let x`: the variable `x` outside, unwrapped
    UnwrapName(String),
    /// `for x in e`: an element of `e`
    Element(Expr),
}

struct Collector<'a> {
    src: &'a str,
    out: Vec<Binding>,
}

/// Every local binding of a file (parameters, `let`/`var` in bodies, pattern bindings, closure
/// parameters) and every top-level variable, with the region where it is visible.
pub fn bindings(src: &str, file: &File) -> Vec<Binding> {
    let mut c = Collector { src, out: vec![] };
    for it in &file.items {
        c.item(it, file.span);
    }
    c.out
}

impl Collector<'_> {
    fn text(&self, sp: Span) -> String {
        self.src.get(sp.lo as usize..sp.hi as usize).unwrap_or("").split_whitespace().collect::<Vec<_>>().join(" ")
    }

    fn pattern(&mut self, p: &Pattern, bound: bool, kind: BindKind, scope: Span, ann: Option<&Type>) {
        self.pattern_from(p, bound, kind, scope, ann, Origin::Unknown)
    }

    fn pattern_from(&mut self, p: &Pattern, bound: bool, kind: BindKind, scope: Span, ann: Option<&Type>, origin: Origin) {
        match &p.kind {
            PatternKind::Ident(id) if bound => {
                let kw = if kind == BindKind::Var { "var" } else { "let" };
                let decl = match ann {
                    Some(t) => format!("{kw} {}: {}", id.name, self.text(t.span)),
                    None => format!("{kw} {}", id.name),
                };
                let ty = ann.map(|t| self.text(t.span));
                self.out.push(Binding { name: id.name.clone(), span: id.span, scope, decl, annotated: ann.is_some(), ty, origin });
            }
            PatternKind::Binding { is_let, inner } => {
                let k = if *is_let { BindKind::Let } else { BindKind::Var };
                self.pattern_from(inner, true, k, scope, ann, origin)
            }
            PatternKind::Typed(inner, t) => self.pattern_from(inner, bound, kind, scope, Some(t), origin),
            PatternKind::Tuple(ps) => ps.iter().for_each(|q| self.pattern(q, bound, kind, scope, None)),
            PatternKind::OptionalSome(inner) | PatternKind::Cast(inner, _) => self.pattern(inner, bound, kind, scope, ann),
            PatternKind::EnumCase { payload: Some(args), .. } => {
                args.iter().for_each(|a| self.pattern(&a.pattern, bound, kind, scope, None))
            }
            _ => {}
        }
    }

    fn params(&mut self, ps: &[Param], scope: Span) {
        for p in ps {
            if let Some(n) = &p.name {
                let ty = Some(self.text(p.ty.span));
                self.out.push(Binding { name: n.name.clone(), span: n.span, scope, decl: self.text(p.span), annotated: true, ty, origin: Origin::Unknown });
            }
        }
    }

    /// An item; `scope` is where a variable it declares is visible.
    fn item(&mut self, it: &Item, scope: Span) {
        match &it.kind {
            ItemKind::Func(f) => {
                if let Some(b) = &f.body {
                    self.params(&f.params, b.span);
                    self.block(b);
                }
            }
            ItemKind::Init(i) => {
                if let Some(b) = &i.body {
                    self.params(&i.params, b.span);
                    self.block(b);
                }
            }
            ItemKind::Subscript(s) => {
                for b in s.getter.iter().chain(s.setter.as_ref().map(|a| &a.body)) {
                    self.params(&s.params, b.span);
                    self.block(b);
                }
            }
            ItemKind::Var(v) => {
                let kind = if v.is_let { BindKind::Let } else { BindKind::Var };
                // a variable is visible from its declaration on
                let vis = Span::new(it.span.lo, scope.hi.max(it.span.hi));
                let origin = v.init.clone().map_or(Origin::Unknown, Origin::Init);
                self.pattern_from(&v.pattern, true, kind, vis, v.ty.as_ref(), origin);
                if let Some(e) = &v.init {
                    self.expr(e);
                }
                for b in v.getter.iter().chain(v.setter.as_ref().map(|a| &a.body)).chain(v.will_set.as_ref().map(|a| &a.body)).chain(v.did_set.as_ref().map(|a| &a.body)) {
                    self.block(b);
                }
            }
            ItemKind::Struct(s) | ItemKind::Class(s) => s.members.iter().for_each(|m| self.item(m, it.span)),
            ItemKind::Enum(e) => e.members.iter().for_each(|m| self.item(m, it.span)),
            ItemKind::Protocol(p) => p.members.iter().for_each(|m| self.item(m, it.span)),
            ItemKind::Extension(x) => x.members.iter().for_each(|m| self.item(m, it.span)),
            ItemKind::Stmt(s) => self.stmt(s, scope),
            ItemKind::Deinit(b) => self.block(b),
            ItemKind::Import(_) | ItemKind::TypeAlias(_) | ItemKind::AssociatedType(_) => {}
        }
    }

    fn block(&mut self, b: &Block) {
        for s in &b.stmts {
            self.stmt(s, b.span);
        }
    }

    fn conds(&mut self, conds: &[Condition], scope_hi: u32) {
        for c in conds {
            match c {
                Condition::Expr(e) => self.expr(e),
                Condition::OptionalBinding { is_let, pattern, ty, init, span } => {
                    if let Some(e) = init {
                        self.expr(e);
                    }
                    let k = if *is_let { BindKind::Let } else { BindKind::Var };
                    let origin = match (init, &pattern.kind) {
                        (Some(e), _) => Origin::Unwrap(e.clone()),
                        (None, PatternKind::Ident(id)) => Origin::UnwrapName(id.name.clone()),
                        _ => Origin::Unknown,
                    };
                    self.pattern_from(pattern, true, k, Span::new(span.lo, scope_hi), ty.as_ref(), origin);
                }
                Condition::Case { pattern, init, span } => {
                    self.expr(init);
                    self.pattern(pattern, false, BindKind::Let, Span::new(span.lo, scope_hi), None);
                }
            }
        }
    }

    fn stmt(&mut self, s: &Stmt, scope: Span) {
        match &s.kind {
            StmtKind::Item(it) => self.item(it, scope),
            StmtKind::Expr(e) | StmtKind::Throw(e) | StmtKind::Return(Some(e)) => self.expr(e),
            StmtKind::Guard { conds, else_block } => {
                self.conds(conds, scope.hi);
                self.block(else_block);
            }
            StmtKind::While { conds, body, .. } => {
                self.conds(conds, body.span.hi);
                self.block(body);
            }
            StmtKind::Repeat { body, cond, .. } => {
                self.block(body);
                self.expr(cond);
            }
            StmtKind::For { pattern, seq, where_clause, body, is_case, .. } => {
                self.expr(seq);
                self.pattern_from(pattern, !*is_case, BindKind::Let, Span::new(pattern.span.lo, body.span.hi), None, Origin::Element(seq.clone()));
                if let Some(w) = where_clause {
                    self.expr(w);
                }
                self.block(body);
            }
            StmtKind::Do { body, catches } => {
                self.block(body);
                for c in catches {
                    for p in &c.patterns {
                        self.pattern(p, false, BindKind::Let, c.span, None);
                    }
                    self.block(&c.body);
                }
            }
            StmtKind::Defer(b) => self.block(b),
            StmtKind::Labeled(_, s) => self.stmt(s, scope),
            StmtKind::Return(None) | StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => {}
        }
    }

    fn args(&mut self, args: &[Arg]) {
        args.iter().for_each(|a| self.expr(&a.value));
    }

    fn expr(&mut self, e: &Expr) {
        match &e.kind {
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Interp(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Member(b, _)
            | ExprKind::ForceUnwrap(b)
            | ExprKind::OptionalChain(b)
            | ExprKind::Unary(_, b)
            | ExprKind::Cast(b, _, _)
            | ExprKind::InOut(b)
            | ExprKind::Try(_, b)
            | ExprKind::Await(b)
            | ExprKind::Ownership(_, b)
            | ExprKind::Paren(b) => self.expr(b),
            ExprKind::Call(f, args) | ExprKind::Subscript(f, args) => {
                self.expr(f);
                self.args(args);
            }
            ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Ternary(a, b, c) => {
                self.expr(a);
                self.expr(b);
                self.expr(c);
            }
            ExprKind::Tuple(args) => self.args(args),
            ExprKind::Array(xs) => xs.iter().for_each(|x| self.expr(x)),
            ExprKind::Dictionary(kv) => kv.iter().for_each(|(k, v)| {
                self.expr(k);
                self.expr(v);
            }),
            ExprKind::Closure(c) => {
                for p in c.params.iter().flatten() {
                    if let Some(n) = &p.name {
                        let ty = p.ty.as_ref().map(|t| self.text(t.span));
                        self.out.push(Binding { name: n.name.clone(), span: n.span, scope: e.span, decl: self.text(p.span), annotated: p.ty.is_some(), ty, origin: Origin::Unknown });
                    }
                }
                self.block(&c.body);
            }
            ExprKind::If(i) => self.if_expr(i),
            ExprKind::Switch(sw) => {
                self.expr(&sw.subject);
                for case in &sw.cases {
                    for item in &case.items {
                        self.pattern(&item.pattern, false, BindKind::Let, case.span, None);
                        if let Some(w) = &item.where_clause {
                            self.expr(w);
                        }
                    }
                    for s in &case.body {
                        self.stmt(s, case.span);
                    }
                }
            }
            ExprKind::Range(a, b, _) => {
                if let Some(a) = a {
                    self.expr(a);
                }
                if let Some(b) = b {
                    self.expr(b);
                }
            }
            _ => {}
        }
    }

    fn if_expr(&mut self, i: &IfExpr) {
        self.conds(&i.conds, i.then_block.span.hi);
        self.block(&i.then_block);
        match &i.else_branch {
            Some(ElseBranch::If(e)) => self.expr(e),
            Some(ElseBranch::Block(b)) => self.block(b),
            None => {}
        }
    }
}

/// The binding that `name` at `off` refers to: visible there, innermost, latest.
pub fn resolve_local<'a>(bs: &'a [Binding], name: &str, off: u32) -> Option<&'a Binding> {
    bs.iter()
        .filter(|b| b.name == name && b.scope.lo <= off && off <= b.scope.hi && b.span.lo <= off)
        .max_by_key(|b| (b.scope.lo, b.span.lo))
}

fn all_symbols<'a>(syms: &'a [Symbol], depth: usize, out: &mut Vec<(&'a Symbol, usize)>) {
    for s in syms {
        out.push((s, depth));
        all_symbols(&s.children, depth + 1, out);
    }
}

/// What the fallback found.
pub enum Found {
    Local(Loc, String),
    Symbols(Vec<(Loc, String)>),
}

/// One file of the module, parsed.
pub struct Parsed {
    pub path: PathBuf,
    pub outline: Vec<Symbol>,
}

impl Parsed {
    pub fn new(path: PathBuf, text: String) -> Parsed {
        let outline = symbols::outline(&text);
        Parsed { path, outline }
    }
}

/// The syntactic fallback for the identifier `name` at `off` in `file` (whose text is `text`).
pub fn resolve(file: &Path, text: &str, off: usize, module: &[Parsed]) -> Option<(usize, usize, Found)> {
    let (lo, hi, name) = ident_at(text, off)?;
    let o = lo as u32;
    let member_access = text[..lo].trim_end().ends_with('.');
    let ast = super::symbols::parse(text);
    let here = Parsed::new(file.to_path_buf(), text.to_string());
    let loc = |p: &Path, s: Span| (p.to_path_buf(), s.lo, s.hi);
    if !member_access {
        let bs = bindings(text, &ast);
        if let Some(b) = resolve_local(&bs, name, o) {
            return Some((lo, hi, Found::Local(loc(file, b.span), b.decl.clone())));
        }
    }
    let mut found: Vec<(Loc, String)> = vec![];
    let files = std::iter::once(&here).chain(module.iter().filter(|m| m.path != file));
    let mut syms: Vec<(&Parsed, &Symbol, usize)> = vec![];
    for p in files {
        let mut v = vec![];
        all_symbols(&p.outline, 0, &mut v);
        syms.extend(v.into_iter().map(|(s, d)| (p, s, d)));
    }
    let named = |s: &&(&Parsed, &Symbol, usize)| s.1.name == name || (s.1.name == "init" && name == "init");
    if member_access {
        found.extend(syms.iter().filter(named).filter(|s| s.2 > 0).map(|s| (loc(&s.0.path, s.1.name_span), s.1.decl.clone())));
    } else {
        // members of the types (and their extensions) around the cursor: implicit `self`
        let around: Vec<String> = here
            .outline
            .iter()
            .filter(|s| s.span.lo <= o && o <= s.span.hi && !s.children.is_empty())
            .map(|s| s.name.strip_prefix("extension ").unwrap_or(&s.name).to_string())
            .collect();
        for (p, t, _) in syms.iter().filter(|s| s.2 == 0 && around.contains(&s.1.name.strip_prefix("extension ").unwrap_or(&s.1.name).to_string())) {
            for c in t.children.iter().filter(|c| c.name == name) {
                found.push((loc(&p.path, c.name_span), c.decl.clone()));
            }
        }
        if found.is_empty() {
            found.extend(syms.iter().filter(named).filter(|s| s.2 == 0).map(|s| (loc(&s.0.path, s.1.name_span), s.1.decl.clone())));
        }
    }
    found.dedup_by(|a, b| a.0 == b.0);
    (!found.is_empty()).then_some((lo, hi, Found::Symbols(found)))
}

// ---------------------------------------------------------------------------------------------
// LSP results

/// A definition whose range is a whole declaration (a library's stored property, whose span
/// rustc keeps as `var x: Int`) narrowed to the first whole-word `name` in it.
pub fn narrow(l: &Loc, text: &str, name: &str) -> Loc {
    let Some(region) = text.get(l.1 as usize..l.2 as usize) else { return l.clone() };
    if region == name {
        return l.clone();
    }
    let is_id = |c: char| c.is_alphanumeric() || c == '_';
    let at = region.match_indices(name).map(|(i, _)| i).find(|&i| {
        !region[..i].chars().next_back().is_some_and(is_id) && !region[i + name.len()..].chars().next().is_some_and(is_id)
    });
    match at {
        Some(i) => (l.0.clone(), l.1 + i as u32, l.1 + (i + name.len()) as u32),
        None => l.clone(),
    }
}

pub fn location(l: &Loc, text: &str, enc: Encoding) -> Json {
    Json::obj([("uri", Json::str(path_to_uri(&l.0))), ("range", LineIndex::new(text).range(l.1 as usize, l.2 as usize, enc))])
}

pub fn hover_json(text: &str, lo: usize, hi: usize, decl: &str, enc: Encoding) -> Json {
    let value = format!("```rustyswift\n{decl}\n```");
    Json::obj([
        ("contents", Json::obj([("kind", Json::str("markdown")), ("value", Json::str(value))])),
        ("range", LineIndex::new(text).range(lo, hi, enc)),
    ])
}

/// The declaration text for a definition at `def` (a symbol's `decl`, or a local binding's),
/// and whether it states its type.
pub fn decl_at(def: &Loc, text: &str) -> Option<(String, bool)> {
    let ast = super::symbols::parse(text);
    let outline = symbols::outline(text);
    if let Some(s) = symbols::find_by_name_span(&outline, def.1) {
        let typed = !matches!(s.kind, 13 | 14 | 8) || s.decl.contains(':');
        return Some((s.decl.clone(), typed));
    }
    bindings(text, &ast).into_iter().find(|b| b.span.lo == def.1).map(|b| (b.decl, b.annotated))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spans_map_around_an_edit() {
        let old = "let a = 1\nlet b = a\n";
        let new = "let a = 1\nlet c = 2\nlet b = a\n";
        assert_eq!(map_span(old, new, 4, 5), Some((4, 5)));
        let b_new = new.find("b =").unwrap();
        assert_eq!(map_span(old, new, b_new, b_new + 1), Some((old.find("b =").unwrap(), old.find("b =").unwrap() + 1)));
        let c = new.find("c =").unwrap();
        assert_eq!(map_span(old, new, c, c + 1), None);
        assert_eq!(diff_bounds("abc", "abc"), (3, 0));
    }

    #[test]
    fn identifiers_at_a_position() {
        let t = "let total = a.b + c_1";
        assert_eq!(ident_at(t, 5).map(|x| x.2), Some("total"));
        assert_eq!(ident_at(t, 9).map(|x| x.2), Some("total")); // at its end
        assert_eq!(ident_at(t, 12).map(|x| x.2), Some("a"));
        assert_eq!(ident_at(t, 15).map(|x| x.2), Some("b"));
        assert_eq!(ident_at(t, 21).map(|x| x.2), Some("c_1"));
        assert_eq!(ident_at(t, 16), None);
    }

    #[test]
    fn locals_resolve_by_scope() {
        let src = "func f(x: Int) -> Int {\n  let y = x\n  if let z = g(y) { return z }\n  for (i, w) in xs { use(i, w) }\n  return y\n}\nlet y = 1\nprint(y)\n";
        let ast = super::symbols::parse(src);
        let bs = bindings(src, &ast);
        let at = |needle: &str, nth: usize| src.match_indices(needle).nth(nth).unwrap().0 as u32;
        let decl = |name: &str, off: u32| resolve_local(&bs, name, off).map(|b| (b.span.lo, b.decl.clone()));
        assert_eq!(decl("x", at("= x", 0) + 2), Some((at("x: Int", 0), "x: Int".into())));
        assert_eq!(decl("y", at("g(y)", 0) + 2), Some((at("y = x", 0), "let y".into())));
        assert_eq!(decl("z", at("return z", 0) + 7), Some((at("z = g", 0), "let z".into())));
        assert_eq!(decl("w", at("use(i, w)", 0) + 7), Some((at("w) in", 0), "let w".into())));
        // outside the function, `y` is the top-level one
        assert_eq!(decl("y", at("print(y)", 0) + 6), Some((at("y = 1", 0), "let y".into())));
        // `z` is not visible after the `if`
        assert_eq!(decl("z", at("return y", 0)), None);
    }
}
