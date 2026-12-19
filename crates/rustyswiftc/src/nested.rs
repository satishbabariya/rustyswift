//! Nested types (#280): a type declared inside a type or an extension is hoisted to the top
//! level before indexing, so the index and the lowering only ever see top-level types
//! (`docs/DESIGN.md`, "Nested types").
//!
//! - `Outer.Inner` is renamed `Outer__nested__Inner`; printing and diagnostics undo it
//!   ([`qualified_name`]).
//! - Every type path, expression chain (`Outer.Inner(x: 1)`) and enum-case pattern type is
//!   resolved with Swift's lookup: a simple name is the innermost enclosing type's nested type of
//!   that name, else a top-level name; a qualified path extends while the next segment names a
//!   nested type.
//! - A nested type that uses its enclosing types' generic parameters takes them as leading
//!   generic parameters; references pass them on (`Node` inside `List<T>` is
//!   `List__nested__Node<T>`; `List<Int>.Node` is `List__nested__Node<Int>`).
//! - A nested type named like an associated type of some protocol binds it: the enclosing type
//!   gets `typealias Iterator = Iterator`, resolved like any other reference.
//! - A `private` nested type named from outside its enclosing type is an error.
//! - The interfaces of imported libraries are hoisted with the module, so a client names a
//!   library's nested types the same way (`Outer.Inner`, `Lib.Outer.Inner`, #295). Only the
//!   `public` ones are accessible from the client.

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::Diagnostic;
use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use crate::module::Unit;

const SEP: &str = "__nested__";

/// `Outer__nested__Inner` → `Outer.Inner` (diagnostics, a class's qualified name).
/// A local type's `__local__N` suffix (#294) is dropped too.
pub fn qualified_name(n: &str) -> String {
    crate::local_types::source_name(n).replace(SEP, ".")
}

/// A hoisted nested type's name (its text is already in its enclosing declaration's).
pub fn is_hoisted(n: &str) -> bool {
    n.contains(SEP)
}

fn mangle(qual: &[String]) -> String {
    qual.join(SEP)
}

#[derive(Clone)]
struct Info {
    mangled: String,
    vis: Visibility,
    /// declared in an imported library's interface
    external: bool,
    /// the enclosing types' generic parameters this type uses: (enclosing type, index there)
    captured: Vec<(Vec<String>, usize)>,
}

fn is_type_item(it: &Item) -> bool {
    matches!(it.kind, ItemKind::Struct(_) | ItemKind::Class(_) | ItemKind::Enum(_) | ItemKind::Protocol(_))
}

fn type_name(it: &Item) -> Option<&str> {
    match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => Some(&s.name.name),
        ItemKind::Enum(e) => Some(&e.name.name),
        ItemKind::Protocol(p) => Some(&p.name.name),
        _ => None,
    }
}

fn members_mut(it: &mut Item) -> Option<&mut Vec<Item>> {
    match &mut it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => Some(&mut s.members),
        ItemKind::Enum(e) => Some(&mut e.members),
        ItemKind::Protocol(p) => Some(&mut p.members),
        ItemKind::Extension(x) => Some(&mut x.members),
        _ => None,
    }
}

fn members(it: &Item) -> &[Item] {
    match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => &s.members,
        ItemKind::Enum(e) => &e.members,
        ItemKind::Protocol(p) => &p.members,
        ItemKind::Extension(x) => &x.members,
        _ => &[],
    }
}

fn generics_mut(it: &mut Item) -> Option<&mut Generics> {
    match &mut it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => Some(&mut s.generics),
        ItemKind::Enum(e) => Some(&mut e.generics),
        _ => None,
    }
}

/// The `where` requirements of a type's own declaration.
fn own_where(it: &Item) -> Vec<Requirement> {
    match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => s.generics.where_clause.clone(),
        ItemKind::Enum(e) => e.generics.where_clause.clone(),
        _ => vec![],
    }
}

fn own_generics(it: &Item) -> Vec<GenericParam> {
    match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => s.generics.params.clone(),
        ItemKind::Enum(e) => e.generics.params.clone(),
        _ => vec![],
    }
}

/// `extension Outer.Inner`: the extended type's qualified name.
fn extension_qual(it: &Item) -> Option<Vec<String>> {
    match &it.kind {
        ItemKind::Extension(x) => match &x.ty.kind {
            TypeKind::Path(segs) => Some(segs.iter().map(|s| s.name.name.clone()).filter(|n| n != "Swift").collect()),
            _ => None,
        },
        _ => None,
    }
}

/// Every name an item mentions, not counting its own nested types (an over-approximation of
/// the generic parameters it uses: any identifier or type name).
fn mentioned(it: &Item) -> HashSet<String> {
    let mut it = it.clone();
    if let Some(ms) = members_mut(&mut it) {
        ms.retain(|m| !is_type_item(m));
    }
    let text = format!("{it:?}");
    let mut out = HashSet::default();
    for part in text.split("name: \"").skip(1) {
        if let Some(end) = part.find('"') {
            out.insert(part[..end].to_string());
        }
    }
    out
}

struct Tables {
    /// nested types by qualified name
    nested: HashMap<Vec<String>, Info>,
    /// the own generic parameters of every type (top-level or nested), by qualified name
    generics: HashMap<Vec<String>, Vec<GenericParam>>,
    /// the `where` requirements of every type, by qualified name (a nested type that captures a
    /// parameter takes the requirements on it: `where Base.Element == Int`)
    wheres: HashMap<Vec<String>, Vec<Requirement>>,
    /// top-level type names that have nested types
    roots: HashSet<String>,
    /// the imported rustyswift libraries' names: `Lib.Outer.Inner` names `Outer.Inner`
    libraries: HashSet<String>,
}

/// Hoist the nested types of the module's `units` and of the imported libraries' interfaces
/// (`externals`, which are indexed but not lowered), and resolve every reference to them.
/// Returns the access errors.
pub fn hoist(units: &mut [Unit], externals: &mut [Unit], libraries: &[String]) -> Vec<Diagnostic> {
    // 1. collect: qualified names, generics, access
    type Nested = HashMap<Vec<String>, (Visibility, HashSet<String>)>;
    let mut nested: Nested = HashMap::default();
    let mut generics: HashMap<Vec<String>, Vec<GenericParam>> = HashMap::default();
    let mut wheres: HashMap<Vec<String>, Vec<Requirement>> = HashMap::default();
    type Wheres = HashMap<Vec<String>, Vec<Requirement>>;
    let mut external: HashSet<Vec<String>> = HashSet::default();
    fn walk(items: &[Item], parent: &[String], parent_vis: Visibility, nested: &mut Nested, generics: &mut HashMap<Vec<String>, Vec<GenericParam>>, wheres: &mut Wheres) {
        for it in items {
            if let Some(name) = type_name(it) {
                let mut q = parent.to_vec();
                q.push(name.to_string());
                generics.insert(q.clone(), own_generics(it));
                wheres.insert(q.clone(), own_where(it));
                let vis = if it.vis == Visibility::Default && matches!(parent_vis, Visibility::Private | Visibility::FilePrivate) { parent_vis } else { it.vis };
                if !parent.is_empty() {
                    nested.insert(q.clone(), (vis, mentioned(it)));
                }
                walk(members(it), &q, vis, nested, generics, wheres);
            } else if parent.is_empty()
                && let Some(q) = extension_qual(it)
            {
                walk(members(it), &q, it.vis, nested, generics, wheres);
            }
        }
    }
    for u in units.iter() {
        walk(&u.file.items, &[], Visibility::Default, &mut nested, &mut generics, &mut wheres);
    }
    for u in externals.iter() {
        let before: HashSet<Vec<String>> = nested.keys().cloned().collect();
        walk(&u.file.items, &[], Visibility::Default, &mut nested, &mut generics, &mut wheres);
        external.extend(nested.keys().filter(|q| !before.contains(*q)).cloned());
    }
    if nested.is_empty() {
        return vec![];
    }
    // 2. which enclosing generic parameters each nested type uses (also through the nested
    //    types it names), to a fixpoint
    let mut captured: HashMap<Vec<String>, Vec<(Vec<String>, usize)>> = HashMap::default();
    loop {
        let mut changed = false;
        for (q, (_, names)) in &nested {
            let own: HashSet<&str> = generics.get(q).into_iter().flatten().map(|p| p.name.name.as_str()).collect();
            let mut want: Vec<(Vec<String>, usize)> = vec![];
            for k in 1..q.len() {
                let level = q[..k].to_vec();
                for (i, p) in generics.get(&level).into_iter().flatten().enumerate() {
                    let via_nested = nested.keys().any(|m| {
                        let parent = &m[..m.len() - 1];
                        parent.len() <= q.len()
                            && q[..parent.len()] == *parent
                            && m.last().is_some_and(|n| names.contains(n))
                            && captured.get(m).is_some_and(|c| c.contains(&(level.clone(), i)))
                    });
                    let used = names.contains(&p.name.name) || via_nested;
                    if used && !own.contains(p.name.name.as_str()) {
                        want.push((level.clone(), i));
                    }
                }
            }
            if captured.get(q) != Some(&want) {
                captured.insert(q.clone(), want);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    let tables = Tables {
        roots: nested.keys().map(|q| q[0].clone()).collect(),
        nested: nested
            .iter()
            .map(|(q, (vis, _))| (q.clone(), Info { mangled: mangle(q), vis: *vis, external: external.contains(q), captured: captured.get(q).cloned().unwrap_or_default() }))
            .collect(),
        generics,
        wheres,
        libraries: libraries.iter().cloned().collect(),
    };
    // 3. associated types a nested type may bind
    let assoc: HashSet<String> = units
        .iter()
        .chain(externals.iter())
        .flat_map(|u| u.file.items.iter())
        .filter_map(|it| match &it.kind {
            ItemKind::Protocol(p) => Some(p.members.iter().filter_map(|m| match &m.kind {
                ItemKind::AssociatedType(a) => Some(a.name.name.clone()),
                _ => None,
            })),
            _ => None,
        })
        .flatten()
        .chain(["AsyncIterator", "Iterator", "Element"].map(str::to_string))
        .collect();
    // 4. hoist, then resolve every reference
    let mut diags = vec![];
    for (u, in_external) in units.iter_mut().map(|u| (u, false)).chain(externals.iter_mut().map(|u| (u, true))) {
        let items = std::mem::take(&mut u.file.items);
        let mut out = Vec::with_capacity(items.len());
        for mut it in items {
            let q = type_name(&it).map(|n| vec![n.to_string()]).or_else(|| extension_qual(&it));
            let mut hoisted = vec![];
            if let Some(q) = &q {
                take_nested(&mut it, q, &tables, &assoc, &mut hoisted);
            }
            out.push(it);
            out.extend(hoisted);
        }
        let mut r = Resolver { t: &tables, scope: vec![], in_scope: vec![], in_external, diags: &mut diags };
        for it in &mut out {
            r.top_item(it);
        }
        u.file.items = out;
    }
    diags
}

/// Move the nested types out of `it` (recursively) into `out`, renamed and with the enclosing
/// generic parameters they use.
fn take_nested(it: &mut Item, q: &[String], t: &Tables, assoc: &HashSet<String>, out: &mut Vec<Item>) {
    let Some(ms) = members_mut(it) else { return };
    let declared: HashSet<String> = ms.iter().filter_map(|m| match &m.kind {
        ItemKind::TypeAlias(a) => Some(a.name.name.clone()),
        _ => None,
    }).collect();
    let mut kept = vec![];
    let mut aliases = vec![];
    for mut m in std::mem::take(ms) {
        if !is_type_item(&m) {
            kept.push(m);
            continue;
        }
        let name = type_name(&m).unwrap_or_default().to_string();
        let mut mq = q.to_vec();
        mq.push(name.clone());
        let Some(info) = t.nested.get(&mq) else {
            kept.push(m);
            continue;
        };
        if assoc.contains(&name) && !declared.contains(&name) && !matches!(m.kind, ItemKind::Protocol(_)) {
            let sp = m.span;
            let target = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: name.clone(), span: sp }, generic_args: vec![] }]), span: sp };
            aliases.push(Item {
                attrs: vec![],
                vis: m.vis,
                mods: Modifiers::default(),
                kind: ItemKind::TypeAlias(TypeAliasDecl { name: Ident { name: name.clone(), span: sp }, generics: Generics { params: vec![], where_clause: vec![], span: sp }, ty: target }),
                span: sp,
            });
        }
        let mut inner = vec![];
        take_nested(&mut m, &mq, t, assoc, &mut inner);
        m.vis = info.vis;
        match &mut m.kind {
            ItemKind::Struct(s) | ItemKind::Class(s) => s.name.name = info.mangled.clone(),
            ItemKind::Enum(e) => e.name.name = info.mangled.clone(),
            ItemKind::Protocol(p) => p.name.name = info.mangled.clone(),
            _ => {}
        }
        if let Some(g) = generics_mut(&mut m) {
            let mut lead: Vec<GenericParam> = info.captured.iter().filter_map(|(level, i)| t.generics.get(level).and_then(|ps| ps.get(*i)).cloned()).collect();
            // the enclosing types' requirements on the captured parameters
            let names: HashSet<String> = lead.iter().map(|p| p.name.name.clone()).collect();
            let mut levels: Vec<&Vec<String>> = info.captured.iter().map(|(level, _)| level).collect();
            levels.dedup();
            let mut reqs: Vec<Requirement> = levels
                .into_iter()
                .flat_map(|level| t.wheres.get(level).into_iter().flatten())
                .filter(|r| {
                    let subject = match r {
                        Requirement::Conforms(t, _) | Requirement::SameType(t, _) => t,
                    };
                    matches!(&subject.kind, TypeKind::Path(segs) if segs.first().is_some_and(|s| names.contains(&s.name.name)))
                })
                .cloned()
                .collect();
            lead.append(&mut g.params);
            g.params = lead;
            reqs.append(&mut g.where_clause);
            g.where_clause = reqs;
        }
        out.push(m);
        out.extend(inner);
    }
    kept.extend(aliases);
    *ms = kept;
}

struct Resolver<'a> {
    t: &'a Tables,
    /// the qualified names of the types enclosing the current position, outermost first
    scope: Vec<Vec<String>>,
    /// the generic parameter names of those types
    in_scope: Vec<String>,
    /// resolving an imported library's interface
    in_external: bool,
    diags: &'a mut Vec<Diagnostic>,
}

impl Resolver<'_> {
    fn id(&self, _: &mut Ident) {}

    /// The qualified name of a top-level item's type (`Outer`, a hoisted `Outer.Inner`).
    fn qual_of_mangled(&self, n: &str) -> Vec<String> {
        n.split(SEP).map(str::to_string).collect()
    }

    fn enter(&mut self, q: &[String]) -> (usize, usize) {
        let saved = (self.scope.len(), self.in_scope.len());
        for k in 1..=q.len() {
            self.scope.push(q[..k].to_vec());
            for p in self.t.generics.get(&q[..k]).into_iter().flatten() {
                self.in_scope.push(p.name.name.clone());
            }
        }
        saved
    }

    fn leave(&mut self, saved: (usize, usize)) {
        self.scope.truncate(saved.0);
        self.in_scope.truncate(saved.1);
    }

    fn top_item(&mut self, it: &mut Item) {
        let q = match type_name(it) {
            Some(n) => Some(self.qual_of_mangled(n)),
            None => extension_qual(it).map(|q| self.resolve_ext(&q)),
        };
        // the extended type's own name: `extension Outer.Inner` → `extension Outer__nested__Inner`
        if let ItemKind::Extension(x) = &mut it.kind
            && let Some(q) = &q
            && q.len() > 1
            && self.t.nested.contains_key(q)
            && let TypeKind::Path(segs) = &mut x.ty.kind
        {
            let sp = x.ty.span;
            *segs = vec![PathSegment { name: Ident { name: mangle(q), span: sp }, generic_args: vec![] }];
        }
        let saved = q.as_ref().map(|q| self.enter(q));
        self.item(it, false);
        if let Some(s) = saved {
            self.leave(s);
        }
    }

    /// `extension Inner` inside nothing: names are resolved from the top level
    fn resolve_ext(&self, q: &[String]) -> Vec<String> {
        q.to_vec()
    }

    /// The nested type a simple name means here, innermost enclosing type first.
    fn resolve_simple(&self, name: &str) -> Option<Vec<String>> {
        for s in self.scope.iter().rev() {
            let mut q = s.clone();
            q.push(name.to_string());
            if self.t.nested.contains_key(&q) {
                return Some(q);
            }
        }
        None
    }

    /// Resolve the longest nested-type prefix of `names`: the qualified type and how many
    /// segments it used.
    fn resolve(&self, names: &[&str]) -> Option<(Vec<String>, usize)> {
        let first = names.first()?;
        let mut q = match self.resolve_simple(first) {
            Some(q) => q,
            None if self.t.roots.contains(*first) => vec![first.to_string()],
            None => return None,
        };
        let mut used = 1;
        while used < names.len() {
            let mut next = q.clone();
            next.push(names[used].to_string());
            if !self.t.nested.contains_key(&next) {
                break;
            }
            q = next;
            used += 1;
        }
        (q.len() > 1).then_some((q, used))
    }

    /// The generic arguments of a reference to nested type `q`: the enclosing parameters it
    /// captured (from the written enclosing segments, or the parameters in scope), then its own.
    fn args_for(&self, q: &[String], written: &[(Vec<String>, Vec<Type>)], own: Vec<Type>, sp: Span) -> Vec<Type> {
        let info = &self.t.nested[q];
        let mut out = vec![];
        for (level, i) in &info.captured {
            let from_written = written.iter().find(|(l, a)| l == level && !a.is_empty()).and_then(|(_, a)| a.get(*i).cloned());
            let name = self.t.generics.get(level).and_then(|ps| ps.get(*i)).map(|p| p.name.name.clone());
            match (from_written, name) {
                (Some(t), _) => out.push(t),
                (None, Some(n)) if self.in_scope.contains(&n) => {
                    out.push(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n, span: sp }, generic_args: vec![] }]), span: sp })
                }
                // outside the enclosing type with no arguments: rustc infers them
                _ => return own,
            }
        }
        out.extend(own);
        out
    }

    fn check_access(&mut self, q: &[String], sp: Span) {
        let info = &self.t.nested[q];
        // another module sees only the public nested types of a library (#295)
        if info.external && !self.in_external && info.vis != Visibility::Public {
            let level = if matches!(info.vis, Visibility::Private | Visibility::FilePrivate) { "private" } else { "internal" };
            self.diags.push(Diagnostic::error(sp, format!("'{}' is inaccessible due to '{level}' protection level", q.last().unwrap())));
            return;
        }
        if info.vis == Visibility::Private {
            let parent = &q[..q.len() - 1];
            if !self.scope.iter().any(|s| s.len() >= parent.len() && &s[..parent.len()] == parent) {
                self.diags.push(Diagnostic::error(sp, format!("'{}' is inaccessible due to 'private' protection level", q.last().unwrap())));
            }
        }
    }

    fn rewrite_path(&mut self, segs: &mut Vec<PathSegment>, span: Span) {
        // `Swift.Error`: the standard library's name, never a nested type
        if segs.len() > 1 && segs[0].name.name == "Swift" {
            segs.remove(0);
            return;
        }
        // `Lib.Outer.Inner`: the library's name is dropped when a nested type follows (#295)
        if segs.len() > 2 && self.t.libraries.contains(&segs[0].name.name) {
            let names: Vec<&str> = segs[1..].iter().map(|s| s.name.name.as_str()).collect();
            if self.resolve(&names).is_some() {
                segs.remove(0);
            }
        }
        let names: Vec<&str> = segs.iter().map(|s| s.name.name.as_str()).collect();
        let Some((q, used)) = self.resolve(&names) else { return };
        self.check_access(&q, span);
        // which written segment stands for which enclosing type
        let offset = q.len() - used;
        let written: Vec<(Vec<String>, Vec<Type>)> = segs[..used].iter().enumerate().map(|(i, s)| (q[..offset + i + 1].to_vec(), s.generic_args.clone())).collect();
        let own = segs[used - 1].generic_args.clone();
        let args = self.args_for(&q, &written, own, span);
        let sp = segs[0].name.span.to(segs[used - 1].name.span);
        let rest = segs.split_off(used);
        *segs = vec![PathSegment { name: Ident { name: mangle(&q), span: sp }, generic_args: args }];
        segs.extend(rest);
    }

    /// `Outer.Inner(x: 1)`, `Outer.Inner.make()`, `Inner.Kind.a`: a chain of names that starts
    /// with a nested type becomes one identifier. Returns whether `e` was such a chain.
    fn rewrite_chain(&mut self, e: &mut Expr) -> bool {
        let mut chain: Vec<(String, Vec<Type>, Span)> = vec![];
        let mut cur = &*e;
        loop {
            match &cur.kind {
                ExprKind::Ident(id, g) => {
                    chain.push((id.name.clone(), g.clone(), id.span));
                    break;
                }
                ExprKind::Member(b, n) => {
                    chain.push((n.name.clone(), vec![], n.span));
                    cur = b;
                }
                // `Outer.Inner<Int>(…)` (#442)
                ExprKind::Specialize(m, g) if let ExprKind::Member(b, n) = &m.kind => {
                    chain.push((n.name.clone(), g.clone(), n.span));
                    cur = b;
                }
                _ => return false,
            }
        }
        chain.reverse();
        // `Lib.Outer.Inner(…)`: the library's name is dropped when a nested type follows (#295)
        if chain.len() > 2 && self.t.libraries.contains(&chain[0].0) && chain[0].1.is_empty() {
            let names: Vec<&str> = chain[1..].iter().map(|c| c.0.as_str()).collect();
            if self.resolve(&names).is_some() {
                chain.remove(0);
            }
        }
        let names: Vec<&str> = chain.iter().map(|c| c.0.as_str()).collect();
        let Some((q, used)) = self.resolve(&names) else { return false };
        if chain[used..].iter().any(|c| !c.1.is_empty()) {
            return false;
        }
        let sp = chain[0].2.to(chain[used - 1].2);
        self.check_access(&q, sp);
        let offset = q.len() - used;
        let written: Vec<(Vec<String>, Vec<Type>)> = chain[..used].iter().enumerate().map(|(i, c)| (q[..offset + i + 1].to_vec(), c.1.clone())).collect();
        let mut own = chain[used - 1].1.clone();
        for t in &mut own {
            self.ty(t);
        }
        let args = self.args_for(&q, &written, own, sp);
        // in an expression the enclosing arguments are only needed when written
        let args = if written.iter().any(|(_, a)| !a.is_empty()) { args } else { Vec::new() };
        let mut out = Expr { kind: ExprKind::Ident(Ident { name: mangle(&q), span: sp }, args), span: sp };
        for (n, _, nsp) in &chain[used..] {
            let span = out.span.to(*nsp);
            out = Expr { kind: ExprKind::Member(Box::new(out), Ident { name: n.clone(), span: *nsp }), span };
        }
        out.span = e.span;
        *e = out;
        true
    }

    /// `member`: the item is a member of a type.
    fn item(&mut self, it: &mut Item, member: bool) {
        let _ = member;
        match &mut it.kind {
            ItemKind::Import(_) => {}
            ItemKind::Func(f) => {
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
                self.pattern(&mut v.pattern);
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
                self.generics(&mut s.generics);
                self.types(&mut s.inherits);
                for m in &mut s.members {
                    self.item(m, true);
                }
            }
            ItemKind::Enum(e) => {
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
                for m in &mut e.members {
                    self.item(m, true);
                }
            }
            ItemKind::Protocol(p) => {
                self.types(&mut p.inherits);
                self.requirements(&mut p.where_clause);
                for m in &mut p.members {
                    self.item(m, true);
                }
            }
            ItemKind::Extension(x) => {
                self.types(&mut x.inherits);
                self.requirements(&mut x.where_clause);
                for m in &mut x.members {
                    self.item(m, true);
                }
            }
            ItemKind::TypeAlias(t) => {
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

    fn segments(&mut self, segs: &mut Vec<PathSegment>, span: Span) {
        for s in segs.iter_mut() {
            self.types(&mut s.generic_args);
        }
        self.rewrite_path(segs, span);
    }

    fn ty(&mut self, t: &mut Type) {
        let span = t.span;
        match &mut t.kind {
            TypeKind::Path(segs) => self.segments(segs, span),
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
        if self.rewrite_chain(e) {
            return;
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
            | ExprKind::Macro(_)
            | ExprKind::CasePattern(_)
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
            ExprKind::Specialize(b, gargs) => {
                self.expr(b);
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
        let span = p.span;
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
                    self.segments(segs, span);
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
    use super::*;

    #[test]
    fn names() {
        assert_eq!(qualified_name("Outer__nested__Inner"), "Outer.Inner");
        assert_eq!(qualified_name("Plain"), "Plain");
        assert_eq!(qualified_name("A__nested__B__nested__C"), "A.B.C");
    }
}
