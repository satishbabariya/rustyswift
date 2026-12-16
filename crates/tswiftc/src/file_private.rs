//! File-private top-level names that more than one file of a module declares (#240).
//!
//! Swift lets two files each declare `private let limit` (or a private function, type or
//! global variable) with the same name. Each file is its own Rust module (`module.rs`), but the
//! index and the lowering see the whole module as one file, keyed by name. So, before the files
//! are combined, such a declaration is renamed `limit__file1` (the file's index) together with
//! every use of the name in its file. The output strips the suffix again: printed type names,
//! trap messages (`source_name`) and rustc's diagnostics (`diagnostics::text::demangle`).
//!
//! The rename is consistent within the file: every identifier in a value or type position with
//! that name is renamed, local bindings and parameters included, so shadowing keeps its meaning.
//! Members, argument labels and enum cases are not names of this kind and are left alone, and
//! so are the bodies of a type (and of its extensions) that has a member of the same name, where
//! the bare name means `self.name`.

use std::collections::{HashMap, HashSet};

use tswift_syntax::ast::*;

use crate::module::Unit;

const SUFFIX: &str = "__file";

/// `limit__file1` → `limit`; any other name unchanged.
pub fn source_name(n: &str) -> &str {
    match n.rsplit_once(SUFFIX) {
        Some((base, i)) if !base.is_empty() && !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()) => base,
        _ => n,
    }
}

/// The name a top-level item declares.
fn declared(it: &Item) -> Option<&str> {
    match &it.kind {
        ItemKind::Func(f) => Some(&f.name.name),
        ItemKind::Var(v) => match &v.pattern.kind {
            PatternKind::Ident(id) => Some(&id.name),
            PatternKind::Typed(p, _) => match &p.kind {
                PatternKind::Ident(id) => Some(&id.name),
                _ => None,
            },
            _ => None,
        },
        ItemKind::Struct(s) | ItemKind::Class(s) => Some(&s.name.name),
        ItemKind::Enum(e) => Some(&e.name.name),
        ItemKind::Protocol(p) => Some(&p.name.name),
        ItemKind::TypeAlias(t) => Some(&t.name.name),
        _ => None,
    }
}

/// The member names of each type, over every file (declarations and extensions).
fn members_by_type(units: &[Unit]) -> HashMap<String, HashSet<String>> {
    let mut out: HashMap<String, HashSet<String>> = HashMap::new();
    for u in units {
        for it in &u.file.items {
            let (ty, members, cases): (Option<&str>, &[Item], &[EnumCase]) = match &it.kind {
                ItemKind::Struct(s) | ItemKind::Class(s) => (Some(&s.name.name), &s.members, &[]),
                ItemKind::Enum(e) => (Some(&e.name.name), &e.members, &e.cases),
                ItemKind::Protocol(p) => (Some(&p.name.name), &p.members, &[]),
                ItemKind::Extension(x) => match &x.ty.kind {
                    TypeKind::Path(segs) => (segs.last().map(|s| s.name.name.as_str()), &x.members, &[]),
                    _ => (None, &[], &[]),
                },
                _ => (None, &[], &[]),
            };
            let Some(ty) = ty else { continue };
            let set = out.entry(ty.to_string()).or_default();
            set.extend(members.iter().filter_map(declared).map(str::to_string));
            set.extend(cases.iter().map(|c| c.name.name.clone()));
        }
    }
    out
}

/// Rename the file-private declarations that clash with another file's top-level name.
pub fn mangle(units: &mut [Unit]) {
    if units.len() < 2 {
        return;
    }
    // how many files declare each top-level name
    let mut files_declaring: HashMap<String, usize> = HashMap::new();
    for u in units.iter() {
        let names: HashSet<&str> = u.file.items.iter().filter_map(declared).collect();
        for n in names {
            *files_declaring.entry(n.to_string()).or_default() += 1;
        }
    }
    let members = members_by_type(units);
    for (i, u) in units.iter_mut().enumerate() {
        let map: HashMap<String, String> = u
            .file
            .items
            .iter()
            .filter(|it| matches!(it.vis, Visibility::Private | Visibility::FilePrivate))
            .filter_map(declared)
            .filter(|n| files_declaring.get(*n).is_some_and(|c| *c > 1))
            .map(|n| (n.to_string(), format!("{n}{SUFFIX}{i}")))
            .collect();
        if map.is_empty() {
            continue;
        }
        let mut r = Renamer { map: &map, members: &members, skip: HashSet::new(), strip: &HashSet::new(), stripped: HashSet::new(), types: None };
        for it in &mut u.file.items {
            r.item(it, false);
        }
    }
}

/// Rename `map`'s names in `stmts` and `items` (local types hoisted out of a block, #294).
pub(crate) fn rename_scoped(stmts: &mut [Stmt], items: &mut [Item], map: &HashMap<String, String>) {
    let members = HashMap::new();
    let strip = HashSet::new();
    let mut r = Renamer { map, members: &members, skip: HashSet::new(), strip: &strip, stripped: HashSet::new(), types: None };
    for s in stmts {
        r.stmt(s);
    }
    for it in items {
        r.item(it, false);
    }
}

struct Renamer<'a> {
    map: &'a HashMap<String, String>,
    members: &'a HashMap<String, HashSet<String>>,
    /// names that mean a member of the type being walked (`self.name`)
    skip: HashSet<String>,
    /// module names whose qualification is dropped (`Swift.min` → `min`, #265)
    strip: &'a HashSet<String>,
    /// where a qualification was dropped: the name's span start
    stripped: HashSet<u32>,
    /// type names replaced by a whole type (`Element` → `[Int]`, #304)
    types: Option<&'a HashMap<String, Type>>,
}

/// Drops module qualification: `Swift.min(a, b)` is `min(a, b)`, `Swift.Int` is `Int`, and
/// `JSONKit.parse(s)` in a client of the library `JSONKit` is `parse(s)` (#265). A name that the
/// program declares, or that is in `taken` (the imported libraries' types), is not a qualifier.
/// `libraries` are the imported tswift libraries.
pub fn strip_module_qualifiers(file: &mut File, libraries: &[String], taken: &HashSet<String>) -> HashSet<u32> {
    // `Swift` and every imported tswift library (not a Rust crate: `serde_json.Error` stays a
    // path), unless the program uses the name for something else
    let mut modules: HashSet<String> = HashSet::from(["Swift".to_string()]);
    modules.extend(libraries.iter().cloned());
    for it in &file.items {
        if let Some(n) = declared(it) {
            modules.remove(n);
        }
    }
    modules.retain(|m| !taken.contains(m));
    if modules.is_empty() {
        return HashSet::new();
    }
    let modules = &modules;
    let (map, members) = (HashMap::new(), HashMap::new());
    let mut r = Renamer { map: &map, members: &members, skip: HashSet::new(), strip: modules, stripped: HashSet::new(), types: None };
    for it in &mut file.items {
        r.item(it, false);
    }
    r.stripped
}

/// Rename identifiers by `map` throughout one item: its signature, `where` clause and body
/// (`same_type.rs`, #296).
pub fn rename_in(it: &mut Item, map: &HashMap<String, String>) {
    let (members, strip) = (HashMap::new(), HashSet::new());
    let mut r = Renamer { map, members: &members, skip: HashSet::new(), strip: &strip, stripped: HashSet::new(), types: None };
    r.item(it, true);
}

/// Replace the type names in `types` by their types, and rename identifiers by `map` (the
/// replacements that are simple names, for expressions such as `Element.self`), throughout
/// some items and requirements (`same_type.rs`, #304).
pub fn substitute_in(items: &mut [Item], reqs: &mut [Requirement], map: &HashMap<String, String>, types: &HashMap<String, Type>) {
    let (members, strip) = (HashMap::new(), HashSet::new());
    let mut r = Renamer { map, members: &members, skip: HashSet::new(), strip: &strip, stripped: HashSet::new(), types: Some(types) };
    for it in items {
        r.item(it, true);
    }
    r.requirements(reqs);
}

impl Renamer<'_> {
    fn id(&self, i: &mut Ident) {
        if !self.skip.contains(&i.name)
            && let Some(n) = self.map.get(&i.name)
        {
            i.name = n.clone();
        }
    }

    /// Walk the members of the type `ty` with its own member names shadowing ours.
    fn type_body(&mut self, ty: Option<&str>, members: &mut [Item]) {
        let saved = self.skip.clone();
        if let Some(ms) = ty.and_then(|t| self.members.get(t)) {
            self.skip.extend(ms.iter().filter(|m| self.map.contains_key(*m)).cloned());
        }
        for m in members {
            self.item(m, true);
        }
        self.skip = saved;
    }

    /// `member`: the item is a member of a type (its own name is not renamed).
    fn item(&mut self, it: &mut Item, member: bool) {
        match &mut it.kind {
            ItemKind::Import(_) => {}
            ItemKind::Func(f) => {
                if !member {
                    self.id(&mut f.name);
                }
                self.generics(&mut f.generics);
                self.params(&mut f.params);
                self.effects(&mut f.effects);
                if let Some(t) = &mut f.ret {
                    self.ty(t);
                }
                if let Some(b) = &mut f.body {
                    self.block(b);
                }
            }
            ItemKind::Init(f) => {
                self.generics(&mut f.generics);
                self.params(&mut f.params);
                self.effects(&mut f.effects);
                if let Some(b) = &mut f.body {
                    self.block(b);
                }
            }
            ItemKind::Var(v) => {
                if !member {
                    self.pattern(&mut v.pattern);
                } else if let PatternKind::Typed(_, t) = &mut v.pattern.kind {
                    self.ty(t);
                }
                if let Some(t) = &mut v.ty {
                    self.ty(t);
                }
                if let Some(e) = &mut v.init {
                    self.expr(e);
                }
                if let Some(b) = &mut v.getter {
                    self.block(b);
                }
                for a in [&mut v.setter, &mut v.will_set, &mut v.did_set].into_iter().flatten() {
                    self.accessor(a);
                }
            }
            ItemKind::Struct(s) | ItemKind::Class(s) => {
                let ty = s.name.name.clone();
                if !member {
                    self.id(&mut s.name);
                }
                self.generics(&mut s.generics);
                self.types(&mut s.inherits);
                self.type_body(Some(&ty), &mut s.members);
            }
            ItemKind::Enum(e) => {
                let ty = e.name.name.clone();
                if !member {
                    self.id(&mut e.name);
                }
                self.generics(&mut e.generics);
                self.types(&mut e.inherits);
                for c in &mut e.cases {
                    for p in c.payload.iter_mut().flatten() {
                        self.ty(&mut p.ty);
                    }
                    if let Some(v) = &mut c.raw_value {
                        self.expr(v);
                    }
                }
                self.type_body(Some(&ty), &mut e.members);
            }
            ItemKind::Protocol(p) => {
                let ty = p.name.name.clone();
                if !member {
                    self.id(&mut p.name);
                }
                self.types(&mut p.inherits);
                self.requirements(&mut p.where_clause);
                self.type_body(Some(&ty), &mut p.members);
            }
            ItemKind::Extension(x) => {
                let ty = match &x.ty.kind {
                    TypeKind::Path(segs) => segs.last().map(|s| s.name.name.clone()),
                    _ => None,
                };
                self.ty(&mut x.ty);
                self.types(&mut x.inherits);
                self.requirements(&mut x.where_clause);
                self.type_body(ty.as_deref(), &mut x.members);
            }
            ItemKind::TypeAlias(t) => {
                if !member {
                    self.id(&mut t.name);
                }
                self.generics(&mut t.generics);
                self.ty(&mut t.ty);
            }
            ItemKind::AssociatedType(a) => {
                self.types(&mut a.bounds);
                if let Some(t) = &mut a.default {
                    self.ty(t);
                }
            }
            ItemKind::Stmt(s) => self.stmt(s),
            ItemKind::Subscript(s) => {
                self.generics(&mut s.generics);
                self.params(&mut s.params);
                self.ty(&mut s.ret);
                if let Some(b) = &mut s.getter {
                    self.block(b);
                }
                if let Some(a) = &mut s.setter {
                    self.accessor(a);
                }
            }
            ItemKind::Deinit(b) => self.block(b),
        }
    }

    fn accessor(&mut self, a: &mut Accessor) {
        if let Some(p) = &mut a.param {
            self.id(p);
        }
        self.block(&mut a.body);
    }

    fn params(&mut self, ps: &mut [Param]) {
        for p in ps {
            if let Some(n) = &mut p.name {
                self.id(n);
            }
            self.ty(&mut p.ty);
            if let Some(d) = &mut p.default {
                self.expr(d);
            }
        }
    }

    fn effects(&mut self, e: &mut Effects) {
        if let Some(Some(t)) = &mut e.throws {
            self.ty(t);
        }
    }

    fn generics(&mut self, g: &mut Generics) {
        for p in &mut g.params {
            self.id(&mut p.name);
            self.types(&mut p.bounds);
        }
        self.requirements(&mut g.where_clause);
    }

    fn requirements(&mut self, rs: &mut [Requirement]) {
        for r in rs {
            match r {
                Requirement::Conforms(t, ps) => {
                    self.ty(t);
                    self.types(ps);
                }
                Requirement::SameType(a, b) => {
                    self.ty(a);
                    self.ty(b);
                }
            }
        }
    }

    fn types(&mut self, ts: &mut [Type]) {
        for t in ts {
            self.ty(t);
        }
    }

    fn segments(&mut self, segs: &mut [PathSegment]) {
        if let Some(first) = segs.first_mut() {
            self.id(&mut first.name);
        }
        for s in segs {
            self.types(&mut s.generic_args);
        }
    }

    fn ty(&mut self, t: &mut Type) {
        if let Some(types) = self.types
            && let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && seg.generic_args.is_empty()
            && let Some(to) = types.get(&seg.name.name)
        {
            *t = to.clone();
            return;
        }
        if let TypeKind::Path(segs) = &mut t.kind
            && segs.len() > 1
            && segs[0].generic_args.is_empty()
            && self.strip.contains(&segs[0].name.name)
        {
            segs.remove(0);
        }
        match &mut t.kind {
            TypeKind::Path(segs) => self.segments(segs),
            TypeKind::Array(a) | TypeKind::Optional(a) | TypeKind::Suppressed(a) => self.ty(a),
            TypeKind::Dictionary(k, v) => {
                self.ty(k);
                self.ty(v);
            }
            TypeKind::Tuple(ts, _) | TypeKind::Some(ts) | TypeKind::Any(ts) | TypeKind::Composition(ts) => self.types(ts),
            TypeKind::Function { params, effects, ret } => {
                self.types(params);
                self.effects(effects);
                self.ty(ret);
            }
            TypeKind::SelfType | TypeKind::Infer => {}
        }
    }

    fn block(&mut self, b: &mut Block) {
        for s in &mut b.stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match &mut s.kind {
            StmtKind::Item(it) => self.item(it, false),
            StmtKind::Expr(e) | StmtKind::Throw(e) => self.expr(e),
            StmtKind::Return(e) => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => {}
            StmtKind::Guard { conds, else_block } => {
                self.conds(conds);
                self.block(else_block);
            }
            StmtKind::While { conds, body, .. } => {
                self.conds(conds);
                self.block(body);
            }
            StmtKind::Repeat { body, cond, .. } => {
                self.block(body);
                self.expr(cond);
            }
            StmtKind::For { pattern, seq, where_clause, body, .. } => {
                self.pattern(pattern);
                self.expr(seq);
                if let Some(w) = where_clause {
                    self.expr(w);
                }
                self.block(body);
            }
            StmtKind::Do { body, catches } => {
                self.block(body);
                for c in catches {
                    for p in &mut c.patterns {
                        self.pattern(p);
                    }
                    if let Some(w) = &mut c.where_clause {
                        self.expr(w);
                    }
                    self.block(&mut c.body);
                }
            }
            StmtKind::Defer(b) => self.block(b),
            StmtKind::Labeled(_, s) => self.stmt(s),
        }
    }

    fn conds(&mut self, cs: &mut [Condition]) {
        for c in cs {
            match c {
                Condition::Expr(e) => self.expr(e),
                Condition::OptionalBinding { pattern, ty, init, .. } => {
                    // the value first: `if let k = k` reads the outer `k`
                    if let Some(e) = init {
                        self.expr(e);
                    }
                    if let Some(t) = ty {
                        self.ty(t);
                    }
                    self.pattern(pattern);
                }
                Condition::Case { pattern, init, .. } => {
                    self.expr(init);
                    self.pattern(pattern);
                }
            }
        }
    }

    fn args(&mut self, args: &mut [Arg]) {
        for a in args {
            self.expr(&mut a.value);
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        if let ExprKind::Member(b, n) = &e.kind
            && let ExprKind::Ident(q, g) = &b.kind
            && g.is_empty()
            && self.strip.contains(&q.name)
        {
            self.stripped.insert(n.span.lo);
            e.kind = ExprKind::Ident(n.clone(), vec![]);
        }
        match &mut e.kind {
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Char(_)
            | ExprKind::Bool(_)
            | ExprKind::Nil
            | ExprKind::SelfValue
            | ExprKind::Super
            | ExprKind::SelfType
            | ExprKind::Dollar(..)
            | ExprKind::Discard
            | ExprKind::ImplicitMember(_)
            | ExprKind::OperatorRef(_)
            | ExprKind::Error => {}
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Interp(x) = p {
                        self.expr(x);
                    }
                }
            }
            ExprKind::Ident(id, gargs) => {
                self.id(id);
                self.types(gargs);
            }
            ExprKind::Member(b, _)
            | ExprKind::ForceUnwrap(b)
            | ExprKind::OptionalChain(b)
            | ExprKind::Unary(_, b)
            | ExprKind::InOut(b)
            | ExprKind::Try(_, b)
            | ExprKind::Await(b)
            | ExprKind::Ownership(_, b)
            | ExprKind::Paren(b) => self.expr(b),
            ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => {
                self.expr(c);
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
            ExprKind::Cast(x, _, t) => {
                self.expr(x);
                self.ty(t);
            }
            ExprKind::Tuple(args) => self.args(args),
            ExprKind::Array(xs) => {
                for x in xs {
                    self.expr(x);
                }
            }
            ExprKind::Dictionary(kvs) => {
                for (k, v) in kvs {
                    self.expr(k);
                    self.expr(v);
                }
            }
            ExprKind::Closure(c) => {
                for cap in &mut c.captures {
                    self.id(&mut cap.name);
                }
                for p in c.params.iter_mut().flatten() {
                    if let Some(n) = &mut p.name {
                        self.id(n);
                    }
                    if let Some(t) = &mut p.ty {
                        self.ty(t);
                    }
                }
                self.effects(&mut c.effects);
                if let Some(t) = &mut c.ret {
                    self.ty(t);
                }
                self.block(&mut c.body);
            }
            ExprKind::If(i) => self.if_expr(i),
            ExprKind::Switch(s) => {
                self.expr(&mut s.subject);
                for c in &mut s.cases {
                    for item in &mut c.items {
                        self.pattern(&mut item.pattern);
                        if let Some(w) = &mut item.where_clause {
                            self.expr(w);
                        }
                    }
                    for st in &mut c.body {
                        self.stmt(st);
                    }
                }
            }
            ExprKind::Range(a, b, _) => {
                for x in [a, b].into_iter().flatten() {
                    self.expr(x);
                }
            }
        }
    }

    fn if_expr(&mut self, i: &mut IfExpr) {
        self.conds(&mut i.conds);
        self.block(&mut i.then_block);
        match &mut i.else_branch {
            Some(ElseBranch::If(e)) => self.expr(e),
            Some(ElseBranch::Block(b)) => self.block(b),
            None => {}
        }
    }

    fn pattern(&mut self, p: &mut Pattern) {
        match &mut p.kind {
            PatternKind::Wildcard => {}
            PatternKind::Ident(id) => self.id(id),
            PatternKind::Binding { inner, .. } | PatternKind::OptionalSome(inner) => self.pattern(inner),
            PatternKind::Tuple(ps) => {
                for p in ps {
                    self.pattern(p);
                }
            }
            PatternKind::EnumCase { ty, payload, .. } => {
                if let Some(segs) = ty {
                    self.segments(segs);
                }
                for a in payload.iter_mut().flatten() {
                    self.pattern(&mut a.pattern);
                }
            }
            PatternKind::Literal(e) => self.expr(e),
            PatternKind::Range { lo, hi, .. } => {
                for x in [lo, hi].into_iter().flatten() {
                    self.expr(x);
                }
            }
            PatternKind::Typed(p, t) | PatternKind::Cast(p, t) => {
                self.pattern(p);
                self.ty(t);
            }
            PatternKind::Is(t) => self.ty(t),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::source_name;

    #[test]
    fn strips_the_file_suffix() {
        assert_eq!(source_name("limit__file1"), "limit");
        assert_eq!(source_name("Point__file12"), "Point");
        assert_eq!(source_name("limit"), "limit");
        assert_eq!(source_name("__file1"), "__file1");
        assert_eq!(source_name("a__filex"), "a__filex");
    }
}
