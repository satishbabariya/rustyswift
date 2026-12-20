//! `textDocument/completion` and `textDocument/signatureHelp`, answered in process from the
//! buffer as typed: the parser's outline of the module, the local bindings in scope, the last
//! check's facts (`rustyswiftc --ide-facts`) and the standard library's declarations
//! (`stdapi.rs`). No compiler runs for a completion.
//!
//! **Types.** After `x.`, the receiver's type comes from, in order:
//! - the facts' type for the receiver, when its text is unchanged since the last check (an edit
//!   elsewhere in the file is mapped through: the facts stay valid before and after it);
//! - a syntactic guess: a local's annotation, the facts' type of its declaration, or its
//!   initializer's type (`Point(…)` is a `Point`, `[1, 2]` an `[Int]`, a member's declared type,
//!   a method's declared result, an element of a collection).
//!
//! When the type is unknown, every member name of the module is offered, as the definition
//! fallback does.

use std::path::Path;

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::json::Json;
use super::nav::{self, Binding, FileFacts, Origin, Parsed};
use super::stdapi;
use super::symbols::Symbol;

// ---------------------------------------------------------------------------------------------
// Types as completion sees them

/// A type: `Array<Int>` is `{ head: "Array", args: [Int] }`; a tuple's head is `()`, with its
/// labels; a function's head is `->`.
#[derive(Clone, Debug, PartialEq)]
pub struct Ty {
    pub head: String,
    pub args: Vec<Ty>,
    pub labels: Vec<String>,
}

impl Ty {
    pub fn named(head: &str, args: Vec<Ty>) -> Ty {
        Ty { head: head.to_string(), args, labels: vec![] }
    }

    /// Parse a type as written (`[String: Int]`, `Point?`, `Geo.Pt`, `(key: K, value: V)`).
    pub fn parse(s: &str) -> Option<Ty> {
        let s = s.trim();
        for p in ["inout ", "some ", "any ", "borrowing ", "consuming ", "__owned ", "@escaping "] {
            if let Some(r) = s.strip_prefix(p) {
                return Ty::parse(r);
            }
        }
        if s.is_empty() {
            return None;
        }
        if top_level_split(s, "->").len() > 1 {
            return Some(Ty::named("->", vec![]));
        }
        if let Some(inner) = s.strip_suffix('?').or_else(|| s.strip_suffix('!')) {
            return Some(Ty::named("Optional", vec![Ty::parse(inner)?]));
        }
        if let Some(inner) = s.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            let kv = top_level_split(inner, ":");
            return Some(if kv.len() == 2 {
                Ty::named("Dictionary", vec![Ty::parse(kv[0])?, Ty::parse(kv[1])?])
            } else {
                Ty::named("Array", vec![Ty::parse(inner)?])
            });
        }
        if let Some(inner) = s.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
            let parts = top_level_split(inner, ",");
            if parts.len() == 1 && !inner.contains(':') {
                return Ty::parse(inner);
            }
            let mut t = Ty::named("()", vec![]);
            for p in parts {
                let lv = top_level_split(p, ":");
                let (label, ty) = if lv.len() == 2 { (lv[0].trim().to_string(), lv[1]) } else { (String::new(), p) };
                t.labels.push(label);
                t.args.push(Ty::parse(ty).unwrap_or_else(|| Ty::named("?", vec![])));
            }
            return Some(t);
        }
        let (name, args) = match s.find('<') {
            Some(i) if s.ends_with('>') => (&s[..i], top_level_split(&s[i + 1..s.len() - 1], ",").into_iter().filter_map(Ty::parse).collect()),
            _ => (s, vec![]),
        };
        if !name.chars().all(|c| c.is_alphanumeric() || c == '_' || c == '.') {
            return None;
        }
        // `Geo.Pt` → `Pt` (a library's type, found by its name)
        let head = name.rsplit_once('.').map_or(name, |(_, last)| last);
        Some(Ty::named(head, args))
    }

    /// The optional's wrapped type, or the type itself.
    fn unwrapped(self) -> Ty {
        if self.head == "Optional" && self.args.len() == 1 { self.args.into_iter().next().unwrap() } else { self }
    }

    /// The element type of a sequence.
    fn element(&self) -> Option<Ty> {
        match (self.head.as_str(), self.args.as_slice()) {
            ("Array" | "Set" | "ArraySlice" | "ContiguousArray" | "Range" | "ClosedRange", [e]) => Some(e.clone()),
            ("Dictionary", [k, v]) => Some(Ty { head: "()".into(), args: vec![k.clone(), v.clone()], labels: vec!["key".into(), "value".into()] }),
            ("String" | "Substring", _) => Some(Ty::named("Character", vec![])),
            _ => None,
        }
    }

    /// Replace the standard library's placeholders (`Element`, `Key`, `Self`, …) in `t`, the
    /// type of one of this type's members.
    fn subst(&self, t: Ty) -> Ty {
        let arg = |i: usize| self.args.get(i).cloned();
        let rep = match t.head.as_str() {
            "Element" => self.element(),
            "Key" if self.head == "Dictionary" => arg(0),
            "Value" if self.head == "Dictionary" => arg(1),
            "Bound" | "Wrapped" | "Success" => arg(0),
            "Failure" => arg(1),
            "Self" => Some(self.clone()),
            "Index" if matches!(self.head.as_str(), "String" | "Substring") => Some(Ty::named("Index", vec![])),
            "Index" => Some(Ty::named("Int", vec![])),
            "SubSequence" if matches!(self.head.as_str(), "String" | "Substring") => Some(Ty::named("Substring", vec![])),
            "SubSequence" => Some(Ty::named("Array", self.element().into_iter().collect())),
            _ => None,
        };
        match rep {
            Some(r) if t.args.is_empty() => r,
            _ => Ty { args: t.args.into_iter().map(|a| self.subst(a)).collect(), ..t },
        }
    }
}

/// `s` split at `sep` outside brackets, parentheses and angle brackets.
pub fn top_level_split<'a>(s: &'a str, sep: &str) -> Vec<&'a str> {
    let mut out = vec![];
    let mut depth = 0i32;
    let mut start = 0;
    let b = s.as_bytes();
    let mut i = 0;
    while i < b.len() {
        if depth == 0 && s[i..].starts_with(sep) {
            out.push(s[start..i].trim());
            i += sep.len();
            start = i;
            continue;
        }
        match b[i] {
            b'(' | b'[' | b'<' => depth += 1,
            b')' | b']' => depth -= 1,
            b'>' if !(i > 0 && b[i - 1] == b'-') => depth -= 1,
            _ => {}
        }
        i += 1;
    }
    out.push(s[start..].trim());
    out
}

/// The type a declaration gives its value: a variable's annotation, a function's result
/// (`Void` when it has none); `None` for an initializer.
pub fn decl_type(decl: &str) -> Option<Ty> {
    let words: Vec<&str> = decl.split_whitespace().collect();
    if words.contains(&"func") {
        let parts = top_level_split(decl, "->");
        if parts.len() == 1 {
            return Some(Ty::named("Void", vec![]));
        }
        let r = parts.last()?;
        return Ty::parse(r.split(" where ").next().unwrap_or(r));
    }
    if words.contains(&"var") || words.contains(&"let") {
        let parts = top_level_split(decl, ":");
        if parts.len() >= 2 {
            let t = parts[1..].join(":");
            let t = t.split(" {").next().unwrap_or(&t);
            let t = t.split(" =").next().unwrap_or(t);
            return Ty::parse(t);
        }
    }
    None
}

/// The generic parameters a declaration introduces (`func map<T>(…)` → `T`).
fn generic_params(decl: &str) -> Vec<&str> {
    let Some(open) = decl.find(['(', '<']) else { return vec![] };
    if decl.as_bytes()[open] != b'<' {
        return vec![];
    }
    let close = decl[open..].find('>').map_or(decl.len(), |i| open + i);
    decl[open + 1..close].split(',').map(|p| p.split(':').next().unwrap_or(p).trim()).collect()
}

/// `decl_type`, but unknown (`None`) when it is one of the declaration's own generic parameters
/// (`reduce<Result>(…) -> Result` is not the standard library's `Result`).
fn result_type(decl: &str) -> Option<Ty> {
    let t = decl_type(decl)?;
    (!generic_params(decl).contains(&t.head.as_str())).then_some(t)
}

/// A `static` (or `class`) member's declaration.
fn is_static(decl: &str) -> bool {
    decl.split_whitespace().take_while(|x| !matches!(*x, "func" | "var" | "let" | "subscript")).any(|x| x == "static" || x == "class")
}

// ---------------------------------------------------------------------------------------------
// The context of one request

/// What completion knows about a position.
pub struct Ctx<'a> {
    pub path: &'a Path,
    pub text: &'a str,
    pub off: usize,
    /// the module's files, this one (as typed) among them
    pub module: &'a [Parsed],
    pub bindings: Vec<Binding>,
    /// the last check's facts of this file (possibly for an older text)
    pub facts: Option<&'a FileFacts>,
}

/// What an expression names: a value of a type, or the type itself (`Point.`).
#[derive(Clone, Debug, PartialEq)]
pub enum Val {
    Value(Ty),
    Type(Ty),
}

/// A member of a type, for completion and signature help.
#[derive(Clone, Debug)]
pub struct Member {
    pub name: String,
    pub decl: String,
    /// its LSP `SymbolKind`, as in the outline (6 method, 7 property, 9 initializer, …)
    pub kind: u32,
}

impl<'a> Ctx<'a> {
    pub fn new(path: &'a Path, text: &'a str, off: usize, module: &'a [Parsed], facts: Option<&'a FileFacts>) -> Ctx<'a> {
        let ast = super::symbols::parse(text);
        let bindings = nav::bindings(text, &ast);
        Ctx { path, text, off, module, bindings, facts }
    }

    fn here(&self) -> Option<&'a Parsed> {
        let m: &'a [Parsed] = self.module;
        m.iter().find(|p| p.path == self.path)
    }

    /// The facts' type of the current text's bytes `lo..hi`, when they are unchanged since the
    /// check.
    fn fact_type(&self, lo: usize, hi: usize) -> Option<Ty> {
        let f = self.facts?;
        let (clo, chi) = nav::map_span(&f.text, self.text, lo, hi)?;
        let t = f.types.iter().find(|t| t.0 as usize == clo && t.1 as usize == chi)?;
        Ty::parse(&t.2).filter(|t| t.head != "->")
    }

    /// The module's declarations of the type `head` (nested ones too), and its extensions.
    fn type_decls(&self, head: &str) -> Vec<&'a Symbol> {
        let mut out = vec![];
        for p in self.module {
            let mut stack: Vec<&Symbol> = p.outline.iter().collect();
            while let Some(s) = stack.pop() {
                let is_type = matches!(s.kind, 5 | 10 | 11 | 23);
                let ext = s.name.strip_prefix("extension ").and_then(Ty::parse);
                if is_type && s.name == head || ext.is_some_and(|t| t.head == head) {
                    out.push(s);
                }
                if is_type {
                    stack.extend(s.children.iter());
                }
            }
        }
        out
    }

    fn is_type_name(&self, name: &str) -> bool {
        stdapi::TYPE_NAMES.contains(&name) || self.type_decls(name).iter().any(|s| !s.name.starts_with("extension "))
    }

    /// The innermost type declaration (or extension) around the cursor.
    fn enclosing_type(&self) -> Option<&'a Symbol> {
        let o = self.off as u32;
        let mut found = None;
        let mut level: &[Symbol] = &self.here()?.outline;
        while let Some(s) = level.iter().find(|s| matches!(s.kind, 3 | 5 | 10 | 11 | 23) && s.span.lo <= o && o <= s.span.hi) {
            found = Some(s);
            level = &s.children;
        }
        found
    }

    fn enclosing_type_ty(&self) -> Option<Ty> {
        let s = self.enclosing_type()?;
        Ty::parse(s.name.strip_prefix("extension ").unwrap_or(&s.name))
    }

    /// The protocols a type conforms to, as its declarations and extensions list them.
    fn conformances(&self, head: &str) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        for s in self.type_decls(head) {
            for p in top_level_split(&s.detail, ",") {
                let name = p.split('<').next().unwrap_or(p).trim().to_string();
                if !name.is_empty() && !out.contains(&name) {
                    out.push(name);
                }
            }
        }
        out
    }

    /// The members of `t`: its declarations' and extensions', its protocols' (with their
    /// extensions), and the standard library's.
    pub fn members(&self, t: &Ty) -> Vec<Member> {
        let mut out: Vec<Member> = vec![];
        let push = |m: Member, out: &mut Vec<Member>| {
            if !out.iter().any(|x| x.name == m.name && x.decl == m.decl) {
                out.push(m);
            }
        };
        if t.head == "()" {
            for (i, l) in t.labels.iter().enumerate() {
                let name = if l.is_empty() { i.to_string() } else { l.clone() };
                push(Member { name, decl: String::new(), kind: 8 }, &mut out);
            }
            return out;
        }
        let mut heads = vec![t.head.clone()];
        let mut i = 0;
        while i < heads.len() && i < 16 {
            let h = heads[i].clone();
            for s in self.type_decls(&h) {
                for c in s.children.iter().filter(|c| c.kind != 26) {
                    push(Member { name: c.name.clone(), decl: c.decl.clone(), kind: c.kind }, &mut out);
                }
            }
            for p in self.conformances(&h) {
                if !heads.contains(&p) {
                    heads.push(p);
                }
            }
            for (name, decl) in stdapi::members(&h) {
                let kind = if name == "init" {
                    9
                } else if decl.split_whitespace().any(|w| w == "func") {
                    6
                } else {
                    7
                };
                push(Member { name, decl, kind }, &mut out);
            }
            i += 1;
        }
        out
    }

    fn member_type(&self, owner: &Ty, name: &str, want_static: bool) -> Option<Val> {
        let ms = self.members(owner);
        let m = ms.iter().find(|m| m.name == name && m.kind != 9 && (is_static(&m.decl) == want_static || m.kind == 22 || matches!(m.kind, 5 | 10 | 11 | 23)))?;
        if m.kind == 22 {
            return Some(Val::Value(owner.clone()));
        }
        if matches!(m.kind, 5 | 10 | 11 | 23) {
            return Some(Val::Type(Ty::named(&m.name, vec![])));
        }
        result_type(&m.decl).map(|t| Val::Value(owner.subst(t)))
    }

    /// The value or type an identifier names at the cursor.
    fn ident(&self, name: &str, use_span: Option<(usize, usize)>, depth: u32) -> Option<Val> {
        if let Some((lo, hi)) = use_span
            && let Some(t) = self.fact_type(lo, hi)
        {
            return Some(Val::Value(t));
        }
        if let Some(b) = nav::resolve_local(&self.bindings, name, self.off as u32) {
            return self.binding_type(b, depth).map(Val::Value);
        }
        if let Some(t) = self.enclosing_type_ty()
            && let Some(v) = self.member_type(&t, name, false).or_else(|| self.member_type(&t, name, true))
        {
            return Some(v);
        }
        for p in self.module {
            if let Some(s) = p.outline.iter().find(|s| s.name == name && matches!(s.kind, 13 | 14)) {
                return decl_type(&s.decl).map(Val::Value);
            }
        }
        if self.is_type_name(name) {
            return Some(Val::Type(Ty::named(name, vec![])));
        }
        None
    }

    fn binding_type(&self, b: &Binding, depth: u32) -> Option<Ty> {
        if let Some(t) = b.ty.as_deref().and_then(Ty::parse) {
            return Some(t);
        }
        if let Some(t) = self.fact_type(b.span.lo as usize, b.span.hi as usize) {
            return Some(t);
        }
        if depth > 8 {
            return None;
        }
        let value = |e: &Expr| match self.expr(e, None, depth + 1)? {
            Val::Value(t) => Some(t),
            Val::Type(_) => None,
        };
        match &b.origin {
            Origin::Init(e) => value(e),
            Origin::Unwrap(e) => value(e).map(Ty::unwrapped),
            Origin::Element(e) => value(e)?.element(),
            Origin::UnwrapName(n) => {
                // the variable of that name outside this binding
                let outer = self
                    .bindings
                    .iter()
                    .filter(|o| o.name == *n && o.span.lo < b.span.lo && o.scope.lo <= b.span.lo && b.span.lo <= o.scope.hi)
                    .max_by_key(|o| o.span.lo)?;
                self.binding_type(outer, depth + 1).map(Ty::unwrapped)
            }
            Origin::Unknown => None,
        }
    }

    /// The value or type of an expression. `base` is the absolute offset of the text the
    /// expression was parsed from (`None`: its spans are the file's own).
    fn expr(&self, e: &Expr, base: Option<usize>, depth: u32) -> Option<Val> {
        if depth > 12 {
            return None;
        }
        let abs = |sp: Span| (base.unwrap_or(0) + sp.lo as usize, base.unwrap_or(0) + sp.hi as usize);
        let value = |e: &Expr| match self.expr(e, base, depth + 1)? {
            Val::Value(t) => Some(t),
            Val::Type(_) => None,
        };
        Some(match &e.kind {
            ExprKind::Int(_) => Val::Value(Ty::named("Int", vec![])),
            ExprKind::Float(_) => Val::Value(Ty::named("Double", vec![])),
            ExprKind::Str(_) => Val::Value(Ty::named("String", vec![])),
            ExprKind::Char(_) => Val::Value(Ty::named("Character", vec![])),
            ExprKind::Bool(_) => Val::Value(Ty::named("Bool", vec![])),
            ExprKind::Array(xs) => Val::Value(Ty::named("Array", xs.first().and_then(value).into_iter().collect())),
            ExprKind::Dictionary(kv) => {
                let (k, v) = kv.first().map(|(k, v)| (value(k), value(v))).unwrap_or((None, None));
                Val::Value(Ty::named("Dictionary", k.into_iter().chain(v).collect()))
            }
            ExprKind::Paren(x) | ExprKind::Try(_, x) | ExprKind::Await(x) | ExprKind::Ownership(_, x) => self.expr(x, base, depth + 1)?,
            ExprKind::ForceUnwrap(x) | ExprKind::OptionalChain(x) => Val::Value(value(x)?.unwrapped()),
            ExprKind::SelfValue => Val::Value(self.enclosing_type_ty()?),
            ExprKind::SelfType => Val::Type(self.enclosing_type_ty()?),
            ExprKind::Ident(id, _) => self.ident(&id.name, Some(abs(id.span)), depth)?,
            ExprKind::Member(b, name) => {
                let (lo, hi) = abs(name.span);
                if let Some(t) = self.fact_type(lo, hi) {
                    return Some(Val::Value(t));
                }
                match self.expr(b, base, depth + 1)? {
                    Val::Value(t) => {
                        if let Ok(i) = name.name.parse::<usize>() {
                            return t.args.get(i).cloned().map(Val::Value);
                        }
                        if t.head == "()" {
                            let i = t.labels.iter().position(|l| *l == name.name)?;
                            return t.args.get(i).cloned().map(Val::Value);
                        }
                        self.member_type(&t, &name.name, false)?
                    }
                    Val::Type(t) => self.member_type(&t, &name.name, true)?,
                }
            }
            ExprKind::Call(callee, _) => match &callee.kind {
                ExprKind::Ident(id, _) => match self.ident(&id.name, None, depth)? {
                    Val::Type(t) => Val::Value(t),
                    Val::Value(_) => Val::Value(result_type(&self.function(&id.name)?)?),
                },
                ExprKind::Member(b, name) => match self.expr(b, base, depth + 1)? {
                    Val::Value(t) => {
                        let ms = self.members(&t);
                        let m = ms.iter().find(|m| m.name == name.name && !is_static(&m.decl) && m.kind != 9)?;
                        Val::Value(t.subst(result_type(&m.decl)?))
                    }
                    Val::Type(t) if name.name == "init" => Val::Value(t),
                    Val::Type(t) => {
                        let ms = self.members(&t);
                        let m = ms.iter().find(|m| m.name == name.name && (is_static(&m.decl) || m.kind == 22))?;
                        if m.kind == 22 { Val::Value(t) } else { Val::Value(t.subst(result_type(&m.decl)?)) }
                    }
                },
                ExprKind::SelfType => Val::Value(self.enclosing_type_ty()?),
                _ => return None,
            },
            ExprKind::Subscript(b, _) => {
                let t = value(b)?;
                Val::Value(match t.head.as_str() {
                    "Dictionary" => Ty::named("Optional", t.args.get(1).cloned().into_iter().collect()),
                    _ => t.element()?,
                })
            }
            ExprKind::Cast(_, _, t) => {
                let (lo, hi) = abs(t.span);
                let src = if base.is_some() { self.text.get(lo..hi)? } else { return None };
                Val::Value(Ty::parse(src)?)
            }
            ExprKind::Binary(_, a, _) => Val::Value(value(a)?),
            _ => return None,
        })
    }

    /// The declaration of a top-level function of the module or of the standard library.
    fn function(&self, name: &str) -> Option<String> {
        for p in self.module {
            if let Some(s) = p.outline.iter().find(|s| s.name == name && s.kind == 12) {
                return Some(s.decl.clone());
            }
        }
        stdapi::globals().into_iter().find(|(n, _)| n == name).map(|(_, d)| d)
    }

    /// The value or type of the receiver `text[lo..hi]` (what precedes a `.`).
    pub fn receiver(&self, lo: usize, hi: usize) -> Option<Val> {
        let (file, _) = rustyswift_syntax::parse_file(&self.text[lo..hi]);
        let e = file.items.iter().find_map(|it| match &it.kind {
            ItemKind::Stmt(s) => match &s.kind {
                StmtKind::Expr(e) => Some(e),
                _ => None,
            },
            _ => None,
        })?;
        self.expr(e, Some(lo), 0)
    }
}

// ---------------------------------------------------------------------------------------------
// Scanning the text around the cursor

fn is_id(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The start of the identifier that ends at `off` (the word being typed).
pub fn word_start(text: &str, off: usize) -> usize {
    text[..off].char_indices().rev().take_while(|(_, c)| is_id(*c)).last().map_or(off, |(i, _)| i)
}

/// The start of the expression that ends at `end` (just before a `.`): a chain of names, calls,
/// subscripts, `?`/`!`, literals.
pub fn receiver_start(text: &str, end: usize) -> usize {
    let b = text.as_bytes();
    let mut i = end;
    loop {
        while i > 0 && (b[i - 1] == b'?' || b[i - 1] == b'!') {
            i -= 1;
        }
        if i == 0 {
            return 0;
        }
        match b[i - 1] {
            b')' | b']' => {
                let Some(open) = matching_open(text, i - 1) else { return i };
                i = open;
                // a call or subscript continues with its callee; a parenthesized expression or
                // a collection literal is the start
                if i > 0 && (is_id(b[i - 1] as char) || matches!(b[i - 1], b')' | b']' | b'?' | b'!')) {
                    continue;
                }
                return i;
            }
            b'"' => return text[..i - 1].rfind('"').unwrap_or(i - 1),
            c if is_id(c as char) || c >= 0x80 => {
                i = word_start(text, i);
                if i > 0 && b[i - 1] == b'.' && !(i > 1 && b[i - 2] == b'.') {
                    i -= 1;
                    continue;
                }
                return i;
            }
            _ => return i,
        }
    }
}

/// The opening bracket of the `)` or `]` at `close`, skipping nested brackets and strings.
fn matching_open(text: &str, close: usize) -> Option<usize> {
    let b = text.as_bytes();
    let mut depth = 0i32;
    let mut i = close + 1;
    let mut in_str = false;
    while i > 0 {
        i -= 1;
        let c = b[i];
        if c == b'"' && !(i > 0 && b[i - 1] == b'\\') {
            in_str = !in_str;
            continue;
        }
        if in_str {
            continue;
        }
        match c {
            b')' | b']' => depth += 1,
            b'(' | b'[' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
    }
    None
}

/// Whether `off` is in a line comment or a one-line string literal (no completion there).
fn in_comment_or_string(text: &str, off: usize) -> bool {
    let line_start = text[..off].rfind('\n').map_or(0, |i| i + 1);
    let line = &text[line_start..off];
    if let Some(c) = line.find("//")
        && line[..c].matches('"').count() % 2 == 0
    {
        return true;
    }
    line.matches('"').count() % 2 == 1 && !line.contains("\\(")
}

/// `label` starts with `word`, ignoring case (the editor ranks and filters further).
fn fuzzy(word: &str, label: &str) -> bool {
    let mut l = label.chars().flat_map(char::to_lowercase);
    word.chars().flat_map(char::to_lowercase).all(|c| l.next() == Some(c))
}

// ---------------------------------------------------------------------------------------------
// Completion

/// LSP `CompletionItemKind` for an outline `SymbolKind`.
fn item_kind(symbol_kind: u32) -> i64 {
    match symbol_kind {
        3 => 9,
        5 => 7,
        6 => 2,
        7 => 10,
        8 => 5,
        9 => 4,
        10 => 13,
        11 => 8,
        12 => 3,
        13 => 6,
        14 => 21,
        22 => 20,
        23 => 22,
        25 => 24,
        26 => 25,
        _ => 1,
    }
}

/// The keywords offered in code.
const KEYWORDS: &[&str] = &[
    "let", "var", "func", "if", "else", "guard", "for", "in", "while", "repeat", "return", "switch", "case", "default",
    "break", "continue", "defer", "do", "catch", "throw", "throws", "try", "await", "async", "import", "struct", "class",
    "enum", "protocol", "extension", "init", "deinit", "self", "Self", "super", "nil", "true", "false", "is", "as",
    "where", "typealias", "static", "private", "fileprivate", "internal", "public", "mutating", "inout", "some", "any",
    "actor", "final", "override", "lazy", "weak", "subscript", "fallthrough",
];

/// The keywords that start a member declaration, offered in a type's body.
const DECL_KEYWORDS: &[&str] = &[
    "func", "var", "let", "init", "deinit", "static", "private", "fileprivate", "public", "internal", "mutating",
    "subscript", "case", "struct", "class", "enum", "typealias", "lazy", "override", "final", "convenience",
];

struct Items {
    word: String,
    out: Vec<Json>,
    seen: std::collections::HashSet<(String, String)>,
}

impl Items {
    fn add(&mut self, label: &str, kind: i64, detail: &str, sort: u32) {
        if fuzzy(&self.word, label) {
            self.push(label, kind, detail, sort, None);
        }
    }

    fn push(&mut self, label: &str, kind: i64, detail: &str, sort: u32, snippet: Option<String>) {
        if label.is_empty() || !self.seen.insert((label.to_string(), detail.to_string())) {
            return;
        }
        let mut f = vec![("label", Json::str(label)), ("kind", Json::from(kind))];
        if !detail.is_empty() {
            f.push(("detail", Json::str(detail)));
        }
        f.push(("sortText", Json::str(format!("{sort}{label}"))));
        if let Some(s) = snippet {
            f.push(("insertText", Json::str(s)));
            f.push(("insertTextFormat", Json::from(2i64)));
        }
        self.out.push(Json::obj(f));
    }
}

/// The completion items at the cursor, as an LSP `CompletionList`.
pub fn complete(ctx: &Ctx) -> Json {
    let text = ctx.text;
    let start = word_start(text, ctx.off);
    let mut items = Items { word: text[start..ctx.off].to_string(), out: vec![], seen: Default::default() };
    let b = text.as_bytes();
    let after_dot = start > 0 && b[start - 1] == b'.' && !(start > 1 && b[start - 2] == b'.');
    // (not in a comment or a string, nor in a number's fraction)
    let in_number = after_dot && start > 1 && b[start - 2].is_ascii_digit() && !text[..start - 1].ends_with(|c: char| is_id(c) && !c.is_ascii_digit()) && {
        let w = word_start(text, start - 1);
        text[w..start - 1].chars().all(|c| c.is_ascii_digit())
    };
    if in_comment_or_string(text, start) || in_number {
        return list(items.out);
    }
    if after_dot {
        member_items(ctx, start - 1, &mut items);
    } else if let Some(t) = declaration_context(ctx) {
        requirement_items(ctx, t, &mut items);
        for k in DECL_KEYWORDS {
            items.add(k, 14, "", 5);
        }
    } else {
        scope_items(ctx, &mut items);
    }
    list(items.out)
}

fn list(items: Vec<Json>) -> Json {
    Json::obj([("isIncomplete", Json::Bool(false)), ("items", Json::Arr(items))])
}

/// After `receiver.`: its members (a type's static members, cases and initializers).
fn member_items(ctx: &Ctx, dot: usize, items: &mut Items) {
    let lo = receiver_start(ctx.text, dot);
    if ctx.text[lo..dot].trim().is_empty() {
        // an implicit member (`.north`): the module's enum cases and static members
        for p in ctx.module {
            let mut stack: Vec<&Symbol> = p.outline.iter().collect();
            while let Some(s) = stack.pop() {
                for c in s.children.iter().filter(|c| c.kind == 22 || is_static(&c.decl) && c.kind != 25) {
                    items.add(&c.name, item_kind(c.kind), &c.decl, 1);
                }
                stack.extend(s.children.iter().filter(|c| matches!(c.kind, 5 | 10 | 23)));
            }
        }
        return;
    }
    match ctx.receiver(lo, dot) {
        Some(Val::Value(t)) => {
            for m in ctx.members(&t) {
                if !is_static(&m.decl) && !matches!(m.kind, 5 | 9 | 10 | 11 | 22 | 23 | 25 | 26) {
                    items.add(&m.name, item_kind(m.kind), &m.decl, 1);
                }
            }
        }
        Some(Val::Type(t)) => {
            for m in ctx.members(&t) {
                if is_static(&m.decl) && m.kind != 25 || matches!(m.kind, 5 | 9 | 10 | 11 | 22 | 23) {
                    items.add(&m.name, item_kind(m.kind), &m.decl, 1);
                }
            }
        }
        None => {
            // an unknown type: every member name of the module
            for p in ctx.module {
                let mut stack: Vec<&Symbol> = p.outline.iter().collect();
                while let Some(s) = stack.pop() {
                    for c in &s.children {
                        if !matches!(c.kind, 9 | 25 | 26) {
                            items.add(&c.name, item_kind(c.kind), &c.decl, 2);
                        }
                        stack.push(c);
                    }
                }
            }
        }
    }
}

/// The type declaration in whose body, between its members, the cursor starts a line.
fn declaration_context<'a>(ctx: &Ctx<'a>) -> Option<&'a Symbol> {
    let t = ctx.enclosing_type()?;
    let o = ctx.off as u32;
    let body_lo = t.name_span.hi as usize + ctx.text.get(t.name_span.hi as usize..)?.find('{')?;
    if ctx.off <= body_lo || t.children.iter().any(|c| c.span.lo < o && o <= c.span.hi) {
        return None;
    }
    let start = word_start(ctx.text, ctx.off);
    let line_start = ctx.text[..start].rfind('\n').map_or(0, |i| i + 1);
    ctx.text[line_start..start].trim().is_empty().then_some(t)
}

/// In a conforming type's body: the requirements of its protocols that it does not implement
/// yet, as stubs.
fn requirement_items(ctx: &Ctx, t: &Symbol, items: &mut Items) {
    let head = Ty::parse(t.name.strip_prefix("extension ").unwrap_or(&t.name)).map(|t| t.head).unwrap_or_default();
    let have: Vec<String> = ctx.type_decls(&head).iter().flat_map(|s| s.children.iter().map(|c| c.name.clone())).collect();
    let mut protocols: Vec<String> = top_level_split(&t.detail, ",").into_iter().map(|p| p.split('<').next().unwrap_or(p).trim().to_string()).filter(|p| !p.is_empty()).collect();
    let stub = |decl: &str| format!("{decl} {{\n\t$0\n}}");
    let mut i = 0;
    while i < protocols.len() && i < 16 {
        let p = protocols[i].clone();
        i += 1;
        let offer = |name: &str, decl: &str, items: &mut Items| {
            if !have.iter().any(|h| h == name) && (fuzzy(&items.word, name) || fuzzy(&items.word, decl)) {
                items.push(decl, 15, &format!("requirement of {p}"), 0, Some(stub(decl)));
            }
        };
        if let Some((_, decl)) = stdapi::REQUIREMENTS.iter().find(|(n, _)| *n == p) {
            if !decl.is_empty() {
                offer(&stdapi::decl_name(decl).unwrap_or_default(), decl, items);
            }
            continue;
        }
        for s in ctx.type_decls(&p).into_iter().filter(|s| s.kind == 11) {
            for c in s.children.iter().filter(|c| c.kind != 26) {
                offer(&c.name, c.decl.trim(), items);
            }
            for q in top_level_split(&s.detail, ",") {
                if !q.is_empty() && !protocols.iter().any(|x| x == q) {
                    protocols.push(q.to_string());
                }
            }
        }
    }
}

/// Everything a name can be here: locals, the enclosing type's members, the module's
/// declarations, the standard library's functions and types, keywords.
fn scope_items(ctx: &Ctx, items: &mut Items) {
    let o = ctx.off as u32;
    let mut locals: Vec<&Binding> = ctx.bindings.iter().filter(|b| b.scope.lo <= o && o <= b.scope.hi && b.span.hi < o).collect();
    locals.sort_by_key(|b| std::cmp::Reverse((b.scope.lo, b.span.lo)));
    for b in locals {
        items.add(&b.name, 6, &b.decl, 0);
    }
    if let Some(t) = ctx.enclosing_type_ty() {
        for m in ctx.members(&t) {
            if !matches!(m.kind, 9 | 25) {
                items.add(&m.name, item_kind(m.kind), &m.decl, 1);
            }
        }
    }
    for p in ctx.module {
        for s in &p.outline {
            if !s.name.starts_with("extension ") && s.kind != 25 {
                items.add(&s.name, item_kind(s.kind), &s.decl, 2);
            }
        }
    }
    for (name, decl) in stdapi::globals() {
        items.add(&name, 3, &decl, 3);
    }
    for t in stdapi::TYPE_NAMES {
        items.add(t, 7, "", 4);
    }
    for k in KEYWORDS {
        items.add(k, 14, "", 5);
    }
}

// ---------------------------------------------------------------------------------------------
// Signature help

/// The call around the cursor: the offset of its `(`, and the index of the argument the cursor
/// is in.
pub fn enclosing_call(text: &str, off: usize) -> Option<(usize, u32)> {
    let b = text.as_bytes();
    let mut depth = 0i32;
    let mut commas = 0u32;
    let mut i = off;
    let mut in_str = false;
    let floor = off.saturating_sub(4000);
    while i > floor {
        i -= 1;
        let c = b[i];
        if c == b'"' && !(i > 0 && b[i - 1] == b'\\') {
            in_str = !in_str;
            continue;
        }
        if in_str {
            continue;
        }
        match c {
            b')' | b']' | b'}' => depth += 1,
            b'[' | b'{' if depth == 0 => return None,
            b'(' if depth == 0 => return Some((i, commas)),
            b'(' | b'[' | b'{' => depth -= 1,
            b',' if depth == 0 => commas += 1,
            _ => {}
        }
    }
    None
}

/// The byte ranges of a declaration's parameters (`func f(_ a: Int, to b: Int)` → `_ a: Int`,
/// `to b: Int`).
pub fn params_of(decl: &str) -> Vec<(usize, usize)> {
    let b = decl.as_bytes();
    // the parameter list's `(`: after the name and any generic parameters
    let mut depth = 0i32;
    let mut open = None;
    for (i, &c) in b.iter().enumerate() {
        match c {
            b'<' => depth += 1,
            b'>' if i > 0 && b[i - 1] != b'-' => depth -= 1,
            b'(' if depth == 0 => {
                open = Some(i);
                break;
            }
            _ => {}
        }
    }
    let Some(open) = open else { return vec![] };
    let mut out = vec![];
    let mut start = open + 1;
    depth = 0;
    for (i, &c) in b.iter().enumerate().skip(open) {
        match c {
            b'(' | b'[' | b'<' => depth += 1,
            b')' | b']' => {
                depth -= 1;
                if depth == 0 {
                    if !decl[start..i].trim().is_empty() {
                        out.push((start, i));
                    }
                    return out;
                }
            }
            b'>' if b[i - 1] != b'-' => depth -= 1,
            b',' if depth == 1 => {
                out.push((start, i));
                start = i + 1;
            }
            _ => {}
        }
    }
    out
}

/// `textDocument/signatureHelp`: the declarations of the function, method or initializer called
/// around the cursor, and the argument being typed.
pub fn signature_help(ctx: &Ctx) -> Option<Json> {
    let (open, active) = enclosing_call(ctx.text, ctx.off)?;
    let name_lo = word_start(ctx.text, open);
    let name = &ctx.text[name_lo..open];
    if name.is_empty() || KEYWORDS.contains(&name) && name != "init" {
        return None;
    }
    let mut decls: Vec<String> = vec![];
    if name_lo > 0 && ctx.text.as_bytes()[name_lo - 1] == b'.' {
        let lo = receiver_start(ctx.text, name_lo - 1);
        let recv = if lo < name_lo - 1 { ctx.receiver(lo, name_lo - 1) } else { None };
        match &recv {
            Some(Val::Value(t)) | Some(Val::Type(t)) => {
                decls.extend(ctx.members(t).into_iter().filter(|m| m.name == name || name == "init" && m.kind == 9).map(|m| m.decl));
            }
            None => {
                for p in ctx.module {
                    let mut stack: Vec<&Symbol> = p.outline.iter().collect();
                    while let Some(s) = stack.pop() {
                        decls.extend(s.children.iter().filter(|c| c.name == name).map(|c| c.decl.clone()));
                        stack.extend(s.children.iter());
                    }
                }
            }
        }
    } else {
        match ctx.ident(name, None, 0) {
            Some(Val::Type(t)) => {
                decls.extend(ctx.members(&t).into_iter().filter(|m| m.kind == 9).map(|m| m.decl));
                if decls.is_empty() {
                    // a struct's memberwise initializer: its stored properties
                    let fields: Vec<String> = ctx
                        .type_decls(&t.head)
                        .iter()
                        .filter(|s| s.kind == 23)
                        .flat_map(|s| s.children.iter().filter(|c| c.kind == 8 && !is_static(&c.decl)))
                        .filter_map(|c| Some(format!("{}: {}", c.name, top_level_split(&c.decl, ":").get(1)?)))
                        .collect();
                    if !fields.is_empty() {
                        decls.push(format!("init({})", fields.join(", ")));
                    }
                }
            }
            _ => {
                if let Some(t) = ctx.enclosing_type_ty() {
                    decls.extend(ctx.members(&t).into_iter().filter(|m| m.name == name && m.kind != 9).map(|m| m.decl));
                }
                for p in ctx.module {
                    decls.extend(p.outline.iter().filter(|s| s.name == name && s.kind == 12).map(|s| s.decl.clone()));
                }
                decls.extend(stdapi::globals().into_iter().filter(|(n, _)| n == name).map(|(_, d)| d));
            }
        }
    }
    let mut seen = std::collections::HashSet::new();
    decls.retain(|d| seen.insert(d.clone()));
    if decls.is_empty() {
        return None;
    }
    // the first declaration with enough parameters for the argument being typed
    let active_sig = decls.iter().position(|d| params_of(d).len() as u32 > active).unwrap_or(0);
    let sigs: Vec<Json> = decls
        .iter()
        .map(|d| {
            let ps: Vec<Json> = params_of(d).iter().map(|&(a, b)| Json::obj([("label", Json::str(d[a..b].trim()))])).collect();
            Json::obj([("label", Json::str(d.as_str())), ("parameters", Json::Arr(ps))])
        })
        .collect();
    Some(Json::obj([("signatures", Json::Arr(sigs)), ("activeSignature", Json::from(active_sig as i64)), ("activeParameter", Json::from(active as i64))]))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn at(src: &str) -> (String, usize) {
        let off = src.find('|').unwrap();
        (src.replacen('|', "", 1), off)
    }

    fn with_ctx<R>(src: &str, f: impl FnOnce(&Ctx) -> R) -> R {
        let (text, off) = at(src);
        let path = PathBuf::from("/m/main.swift");
        let module = vec![Parsed::new(path.clone(), text.clone())];
        let ctx = Ctx::new(&path, &text, off, &module, None);
        f(&ctx)
    }

    fn complete_src(src: &str) -> Vec<String> {
        with_ctx(src, |c| complete(c).get("items").as_arr().iter().filter_map(|i| i.get("label").as_str().map(str::to_string)).collect())
    }

    #[test]
    fn types_parse_the_swift_way() {
        assert_eq!(Ty::parse("[Int]"), Some(Ty::named("Array", vec![Ty::named("Int", vec![])])));
        assert_eq!(Ty::parse("[String: [Int]]").unwrap().head, "Dictionary");
        assert_eq!(Ty::parse("Point?").unwrap().head, "Optional");
        assert_eq!(Ty::parse("Geo.Pt").unwrap().head, "Pt");
        assert_eq!(Ty::parse("(Int) -> Int").unwrap().head, "->");
        assert_eq!(Ty::parse("(key: String, value: Int)").unwrap().labels, ["key", "value"]);
        assert_eq!(decl_type("func f(_ a: Int) -> [String]"), Ty::parse("[String]"));
        assert_eq!(decl_type("var count: Int"), Ty::parse("Int"));
        assert_eq!(decl_type("mutating func append(_ x: Element)").unwrap().head, "Void");
        assert!(is_static("static func make() -> Self") && !is_static("func make() -> Self"));
        assert_eq!(result_type("func reduce<Result>(_ r: Result) -> Result"), None);
        assert_eq!(result_type("func map<T>(_ f: (Element) -> T) -> [T]").unwrap().head, "Array");
    }

    #[test]
    fn receivers_end_at_the_dot() {
        let t = "let a = foo.bar(x: 1)[0]?.baz";
        assert_eq!(&t[receiver_start(t, t.len())..], "foo.bar(x: 1)[0]?.baz");
        let t = "print(\"ab\".count";
        assert_eq!(&t[receiver_start(t, t.len() - 6)..t.len() - 6], "\"ab\"");
        let t = "  [1, 2]";
        assert_eq!(&t[receiver_start(t, t.len())..], "[1, 2]");
    }

    #[test]
    fn members_of_locals_through_their_initializers() {
        let src = "struct Point { var x: Int\n func moved(by d: Int) -> Point { self }\n static let origin = Point(x: 0) }\nfunc f() {\n let p = Point(x: 1)\n p.|\n}\n";
        let got = complete_src(src);
        assert!(got.contains(&"x".to_string()) && got.contains(&"moved".to_string()), "{got:?}");
        assert!(!got.contains(&"origin".to_string()));
        let got = complete_src("struct Point { var x: Int\n static let origin = Point(x: 0) }\nlet o = Point.|");
        assert!(got.contains(&"origin".to_string()) && !got.contains(&"x".to_string()), "{got:?}");
        let mut got = complete_src("let xs = [1, 2, 3]\nxs.appe|");
        got.dedup();
        assert_eq!(got, ["append"]);
        let got = complete_src("let xs = [\"a\"]\nlet n = xs.first!.|");
        assert!(got.contains(&"uppercased".to_string()) && got.contains(&"count".to_string()), "{got:?}");
        assert_eq!(complete_src("let n = 4\nn.isMul|"), ["isMultiple"]);
        let got = complete_src("func f(names: [String: Int]) {\n names.|\n}");
        assert!(got.contains(&"keys".to_string()) && got.contains(&"updateValue".to_string()), "{got:?}");
        let got = complete_src("struct P { var x: Int\n func f() { self.|\n } }");
        assert!(got.contains(&"x".to_string()) && got.contains(&"f".to_string()), "{got:?}");
        assert!(complete_src("let d = 1.|").is_empty());
    }

    #[test]
    fn names_in_scope_and_keywords() {
        let got = complete_src("let total = 1\nfunc f(count: Int) {\n let local = 2\n |\n}");
        for n in ["local", "count", "total", "f", "print", "guard", "String"] {
            assert!(got.contains(&n.to_string()), "{n} in {got:?}");
        }
        assert_eq!(complete_src("func f() {\n gua|\n}"), ["guard"]);
        assert!(complete_src("// pri|").is_empty());
    }

    #[test]
    fn requirements_of_a_conformance() {
        let src = "protocol Shape { func area() -> Double\n var name: String { get } }\nstruct Sq: Shape, Equatable {\n var name: String { \"sq\" }\n |\n}";
        let got = complete_src(src);
        assert!(got.contains(&"func area() -> Double".to_string()), "{got:?}");
        assert!(got.contains(&"static func == (lhs: Self, rhs: Self) -> Bool".to_string()), "{got:?}");
        assert!(!got.iter().any(|l| l.starts_with("var name")), "{got:?}");
        assert!(got.contains(&"func".to_string()));
    }

    #[test]
    fn signatures_of_calls() {
        let h = with_ctx("func add(_ a: Int, to b: Int) -> Int { a + b }\nlet x = add(1, |", |c| signature_help(c).unwrap());
        assert_eq!(h.get("activeParameter").as_i64(), Some(1));
        let sig = &h.get("signatures").as_arr()[0];
        assert_eq!(sig.get("label").as_str(), Some("func add(_ a: Int, to b: Int) -> Int"));
        assert_eq!(sig.get("parameters").as_arr()[1].get("label").as_str(), Some("to b: Int"));
        let h = with_ctx("struct P { var x: Int\n var y: Int }\nlet p = P(x: 1, |)", |c| signature_help(c).unwrap());
        assert_eq!(h.get("signatures").as_arr()[0].get("label").as_str(), Some("init(x: Int, y: Int)"));
        let h = with_ctx("var xs = [1]\nxs.append(|", |c| signature_help(c).unwrap());
        assert!(h.get("signatures").as_arr().iter().any(|s| s.get("label").as_str() == Some("mutating func append(_ newElement: Element)")), "{}", h.dump());
        assert_eq!(params_of("func map<T>(_ f: (Element) -> T) -> [T]").len(), 1);
    }
}
