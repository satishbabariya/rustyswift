//! Existentials of protocols with associated types: `any Container`, `any Container<Int>`
//! (`docs/design/decisions/assoc-existentials.md`).
//!
//! Rust's `dyn Container` needs every associated type fixed, so `any P` is a box of a companion
//! trait the compiler writes from `P`'s trait once every body is lowered
//! (`pat_existential_items`):
//!
//! - `__TsDyn_P` (`any P`): each instance requirement as `__ts_dyn_m`, with the associated
//!   types erased as Swift erases them, to `Any` (`Box<dyn SwiftAny>`) or to the existential of
//!   their one protocol bound (`any Q`), and `Self` to `any P`. A blanket impl for every
//!   `__T: P + Clone` converts: a result is erased (`P::__ts_erase_A`, which a conformance
//!   overrides to box a printable value as one), an argument of an associated type or `Self`
//!   is downcast back to the value's own type.
//! - `__TsDynC_P<__A0, …>` (`any P<Int>`): the same, with the primary associated types kept as
//!   the trait's parameters (`impl<__T: P> __TsDynC_P<<__T as P>::Item> for __T`).
//! - `impl P for Box<dyn __TsDyn_P>` (and for `Box<dyn __TsDynC_P<__A0>>`): an existential
//!   conforms to its protocol, with its associated types erased (or the primary ones fixed), so
//!   a member called on it reaches the value, and it opens where a generic `T: P` or `some P`
//!   parameter takes it (SE-0352).
//!
//! The Swift side (`tyenv.rs`) gives a member of `any P` its type with the same erasure
//! (`pat_assoc_map`). A member Swift does not allow on `any P` (one taking an associated type
//! or `Self`) is Swift's error (`pat_member_error`). Casts (`dyn_cast.rs`) box a value as
//! `any P` from the conformance tables like any protocol's, and `as? any P<Int>` downcasts the
//! value's own typed box (`__ts_dyn_typed`). An `any P` of a protocol without associated types
//! passed for a generic parameter is opened through `impl P for Box<dyn P>`
//! (`opened_existential_impls`).

use rustc_ast as r;
use rustc_ast_pretty::pprust;
use thin_vec::ThinVec;

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;
use crate::fx::HashMap;

/// A protocol with associated types and its existential.
#[derive(Clone, Debug, Default)]
pub struct PatExist {
    /// the associated types, in declaration order
    pub assoc: Vec<String>,
    /// the primary associated types (`protocol Container<Item>`)
    pub primary: Vec<String>,
    /// each associated type's erasure in `any P`: `Any` or `any Q`
    pub erased: HashMap<String, Type>,
    /// why `any P` is not supported
    pub unsupported: Option<String>,
    /// a protocol of this module whose companion this crate writes
    pub emit: bool,
    /// a class protocol with a generic requirement, whose module always writes its companion
    pub class_generic: bool,
    /// members that a value of `any P` cannot call (name → why)
    pub uncallable: HashMap<String, String>,
    /// the protocols of the program it refines (after `compute_pat_existentials`: all its
    /// ancestors)
    pub parents: Vec<String>,
    /// the protocol that declares each associated type
    pub assoc_owner: HashMap<String, String>,
    /// the standard protocols it refines, which its box implements too
    pub std: StdParents,
    /// inherited associated types its `where` clause fixes (`where Item == Int`): their type
    pub fixed: HashMap<String, Type>,
    /// class-constrained (`protocol Node: AnyObject`): `any P` is `Rc<dyn __TsDyn_P>`, a shared
    /// reference to the object, with `impl P for dyn __TsDyn_P` (the class protocol's own
    /// `impl P for Rc<T>` reaches it)
    pub class: bool,
}

/// `Equatable` (`eq`), `Hashable` (`hash`), `Comparable` (`cmp`), `CustomStringConvertible`
/// (`desc`) among a protocol's ancestors.
#[derive(Clone, Copy, Debug, Default)]
pub struct StdParents {
    pub eq: bool,
    pub hash: bool,
    pub cmp: bool,
    pub desc: bool,
}

impl StdParents {
    fn merge(&mut self, o: StdParents) {
        self.eq |= o.eq;
        self.hash |= o.hash;
        self.cmp |= o.cmp;
        self.desc |= o.desc;
    }
}

/// How a type of a requirement's signature mentions `Self` (Rust source of the lowered trait).
#[derive(Clone, Debug, PartialEq)]
enum Shape {
    Plain,
    Assoc(String),
    SelfT,
    Opt(Box<Shape>),
    Vec(Box<Shape>),
    Result(Box<Shape>, String),
    /// a tuple: each element's Rust type and shape
    Tuple(Vec<(String, Shape)>),
    /// a dictionary (`HashMap<K, V>`) whose key does not mention `Self`
    Dict(String, Box<Shape>),
    Unsupported,
}

fn has_self_shape(s: &Shape) -> bool {
    match s {
        Shape::SelfT => true,
        Shape::Opt(x) | Shape::Vec(x) | Shape::Result(x, _) | Shape::Dict(_, x) => has_self_shape(x),
        Shape::Tuple(xs) => xs.iter().any(|(_, x)| has_self_shape(x)),
        _ => false,
    }
}

/// The top-level, comma-separated parts of a Rust type list (`i64, Vec<(A, B)>`).
fn split_top(s: &str) -> Vec<String> {
    let (mut out, mut cur, mut depth) = (vec![], String::new(), 0i32);
    for c in s.chars() {
        match c {
            '<' | '(' | '[' => depth += 1,
            '>' | ')' | ']' => depth -= 1,
            ',' if depth == 0 => {
                out.push(std::mem::take(&mut cur).trim().to_string());
                continue;
            }
            _ => {}
        }
        cur.push(c);
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    out
}

/// Does a shape mention `Self` only where `any P` can stand for it in a parameter (nowhere
/// nested)?
fn param_shape_ok(s: &Shape, top: bool) -> bool {
    match s {
        Shape::Plain | Shape::Assoc(_) => true,
        Shape::SelfT => top,
        Shape::Opt(x) | Shape::Vec(x) | Shape::Dict(_, x) => param_shape_ok(x, false),
        Shape::Tuple(xs) => xs.iter().all(|(_, x)| param_shape_ok(x, false)),
        Shape::Result(..) | Shape::Unsupported => false,
    }
}

fn classify(t: &str, assoc: &[String], proto: &str) -> Shape {
    let t = t.trim();
    let mentions = t.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "Self");
    if !mentions {
        return Shape::Plain;
    }
    if t == "Self" {
        return Shape::SelfT;
    }
    let _ = proto;
    for a in assoc {
        if t == format!("Self::{a}") || (t.starts_with("<Self as ") && t.ends_with(&format!(">::{a}")) && !t[9..t.len() - a.len() - 3].contains(['<', '>'])) {
            return Shape::Assoc(a.clone());
        }
    }
    let inner = |pre: &str| t.strip_prefix(pre).and_then(|r| r.strip_suffix('>'));
    if let Some(i) = inner("::std::option::Option<") {
        return match classify(i, assoc, proto) {
            Shape::Unsupported | Shape::Plain => Shape::Unsupported,
            s => Shape::Opt(Box::new(s)),
        };
    }
    if let Some(i) = inner("::std::vec::Vec<") {
        return match classify(i, assoc, proto) {
            Shape::Unsupported | Shape::Plain => Shape::Unsupported,
            s => Shape::Vec(Box::new(s)),
        };
    }
    if let Some(i) = inner("::std::collections::HashMap<")
        && let [k, v] = split_top(i).as_slice()
    {
        return match (classify(k, assoc, proto), classify(v, assoc, proto)) {
            (Shape::Plain, s) if !matches!(s, Shape::Plain | Shape::Unsupported) => Shape::Dict(k.clone(), Box::new(s)),
            _ => Shape::Unsupported,
        };
    }
    if let Some(i) = t.strip_prefix('(').and_then(|r| r.strip_suffix(')')) {
        let parts = split_top(i);
        if parts.len() >= 2 {
            let shapes: Vec<(String, Shape)> = parts.iter().map(|p| (p.clone(), classify(p, assoc, proto))).collect();
            if shapes.iter().any(|(_, s)| *s == Shape::Unsupported) {
                return Shape::Unsupported;
            }
            return Shape::Tuple(shapes);
        }
    }
    if let Some(i) = inner("::std::result::Result<")
        && let Some((ok, err)) = i.rsplit_once(", ")
        && classify(err, assoc, proto) == Shape::Plain
    {
        return match classify(ok, assoc, proto) {
            Shape::Unsupported | Shape::Plain => Shape::Unsupported,
            s => Shape::Result(Box::new(s), err.to_string()),
        };
    }
    Shape::Unsupported
}

/// How an associated type appears in a companion trait.
#[derive(Clone, Debug)]
enum Er {
    /// erased: the erased Rust type
    Erased(String),
    /// a primary associated type of `any P<…>`: the trait's parameter `__A{i}`
    Typed(usize),
    /// fixed by the protocol's `where` clause: that type, as it is
    Fixed(String),
}

/// A requirement as the companion trait has it.
struct Member {
    /// the protocol (this one or an ancestor) that declares it
    owner: String,
    name: String,
    mutable: bool,
    params: Vec<(String, String, Shape)>,
    ret: Option<(String, Shape)>,
    is_async: bool,
    /// for a generic requirement, each parameter that is of a type parameter: `T` (0), `[T]` (1)
    /// or `T?` (2), passed as `Any`
    gens: Vec<Option<u8>>,
    /// a static requirement or an initializer
    is_static: bool,
}

impl<'a> Lcx<'a> {
    /// The protocols with associated types, and whether (and how) `any P` exists for each.
    /// The class protocols with an `async` instance requirement that get a companion: a public
    /// one (of a library, or another module's), or one a class of a hierarchy adopts.
    fn async_class_protocols(&self, all: &[(ProtocolDecl, bool, bool)]) -> std::collections::HashSet<String> {
        let in_hierarchy = |c: &str| self.ix.hierarchy.superclass.contains_key(c) || self.ix.hierarchy.subclasses.get(c).is_some_and(|v| !v.is_empty());
        all.iter()
            .filter(|(p, local, public)| {
                let n = &p.name.name;
                self.ix.class_protocols.contains(n)
                    && p.members.iter().any(|m| matches!(&m.kind, ItemKind::Func(f) if f.effects.is_async && !m.mods.is_static))
                    && ((*public && (!*local || super::globals::makes_library(self.sess)))
                        || self.ix.conformances.iter().any(|(c, ps)| self.ix.classes.contains_key(c) && in_hierarchy(c) && ps.iter().any(|q| self.ix.owners_for(q).iter().any(|o| o == n))))
            })
            .map(|(p, ..)| p.name.name.clone())
            .collect()
    }

    pub fn compute_pat_existentials(&mut self, file: &File) {
        // every protocol of the program; those with associated types of their own or inherited
        let mut all: Vec<(ProtocolDecl, bool, bool)> = vec![];
        for (items, local) in [(&file.items, true), (&self.extern_items, false)] {
            for it in items.iter() {
                if let ItemKind::Protocol(p) = &it.kind {
                    all.push((p.clone(), local, it.vis == Visibility::Public));
                }
            }
        }
        self.static_protos = all
            .iter()
            .filter(|(p, ..)| p.members.iter().any(|m| (m.mods.is_static && matches!(m.kind, ItemKind::Func(_) | ItemKind::Var(_))) || matches!(m.kind, ItemKind::Init(_))))
            .map(|(p, ..)| p.name.name.clone())
            .collect();
        let parents_of = |p: &ProtocolDecl| -> Vec<String> { p.inherits.iter().filter_map(crate::index::type_head_name).collect() };
        let mut pat: std::collections::HashSet<String> =
            all.iter().filter(|(p, ..)| p.members.iter().any(|m| matches!(m.kind, ItemKind::AssociatedType(_)))).map(|(p, ..)| p.name.name.clone()).collect();
        // (and those with a generic requirement, whose `any P` needs the companion too: a trait
        // object has no generic methods)
        pat.extend(
            all.iter()
                .filter(|(p, ..)| p.members.iter().any(|m| matches!(&m.kind, ItemKind::Func(f) if !f.generics.params.is_empty())))
                .map(|(p, ..)| p.name.name.clone()),
        );
        // (and a class protocol with an `async` requirement that a class of a hierarchy of this
        // module adopts, or a library's public one: its companion is a supertrait of the
        // dispatch trait, which the protocol cannot be, `hier.rs`)
        let async_class = self.async_class_protocols(&all);
        pat.extend(async_class.iter().cloned());
        loop {
            let more: Vec<String> = all.iter().filter(|(p, ..)| !pat.contains(&p.name.name) && parents_of(p).iter().any(|q| pat.contains(q))).map(|(p, ..)| p.name.name.clone()).collect();
            if more.is_empty() {
                break;
            }
            pat.extend(more);
        }
        let protos: Vec<(ProtocolDecl, bool, bool)> = all.iter().filter(|(p, ..)| pat.contains(&p.name.name)).cloned().collect();
        if protos.is_empty() {
            return;
        }
        let dump = format!("{:?}", file.items);
        let pat_names: Vec<String> = protos.iter().map(|(p, ..)| p.name.name.clone()).collect();
        let mut out: HashMap<String, PatExist> = HashMap::default();
        for (p, local, public) in &protos {
            let n = &p.name.name;
            let mut info = PatExist { primary: p.primary.iter().map(|i| i.name.clone()).collect(), ..Default::default() };
            let mut why: Option<String> = None;
            info.class = self.ix.owners_for(n).iter().any(|q| self.ix.class_protocols.contains(q));
            // (the standard library's own, which it builds no companion for)
            if !*local && !self.is_core_shared_protocol(n) && super::is_core_numeric_protocol(n) {
                why = Some(format!("'{n}' is a standard library protocol"));
            }
            // `where Key: Hashable` (on an associated type of its own): more bounds of it
            let own_assoc = |t: &Type| -> Option<String> {
                let TypeKind::Path(segs) = &t.kind else { return None };
                let a = match segs.as_slice() {
                    [a] => a,
                    [s, a] if s.name.name == "Self" => a,
                    _ => return None,
                };
                (a.generic_args.is_empty() && p.members.iter().any(|m| matches!(&m.kind, ItemKind::AssociatedType(x) if x.name.name == a.name.name))).then(|| a.name.name.clone())
            };
            let mut extra: HashMap<String, Vec<Type>> = HashMap::default();
            let is_inherited = |t: &Type| -> Option<String> {
                let TypeKind::Path(segs) = &t.kind else { return None };
                let a = match segs.as_slice() {
                    [a] => a,
                    [s, a] if s.name.name == "Self" => a,
                    _ => return None,
                };
                (a.generic_args.is_empty() && own_assoc(t).is_none() && p.inherits.iter().any(|_| true)).then(|| a.name.name.clone())
            };
            for r in &p.where_clause {
                match r {
                    Requirement::Conforms(t, ps) if let Some(a) = own_assoc(t) => extra.entry(a).or_default().extend(ps.iter().cloned()),
                    // (`protocol Ints: Container where Item == Int`)
                    Requirement::SameType(t, u) if let Some(a) = is_inherited(t) && !super::mentions_self(u) && !matches!(u.kind, TypeKind::Infer) && crate::index::type_head_name(u).is_some_and(|h| h != "Self" && !pat.contains(&h)) => {
                        info.fixed.insert(a, u.clone());
                    }
                    _ => {
                        why.get_or_insert(format!("protocol '{n}' has a 'where' clause other than conformances of its associated types"));
                    }
                }
            }
            // what it refines: protocols with associated types, protocols with an `any` of their
            // own, and `Equatable`, `Hashable`, `Comparable`, `CustomStringConvertible`
            for t in parents_of(p) {
                if self.ix.protocols.contains_key(&t) || self.ix.types.contains(&t) {
                    if pat.contains(&t) || (self.clone_protos.contains(&t) && !self.ix.class_protocols.contains(&t)) {
                        info.parents.push(t);
                    } else {
                        why.get_or_insert(format!("protocol '{n}' refines '{t}', which has no 'any {t}'"));
                    }
                    continue;
                }
                match t.as_str() {
                    "AnyObject" if info.class => {}
                    "Sendable" if info.class => {
                        why.get_or_insert(format!("protocol '{n}' is class-constrained and refines 'Sendable'"));
                    }
                    "Sendable" | "Copyable" | "Escapable" => {}
                    "Equatable" => info.std.eq = true,
                    "Hashable" => (info.std.eq, info.std.hash) = (true, true),
                    "Comparable" => (info.std.eq, info.std.cmp) = (true, true),
                    "CustomStringConvertible" => info.std.desc = true,
                    _ => {
                        why.get_or_insert(format!("protocol '{n}' refines '{t}'"));
                    }
                }
            }
            for m in &p.members {
                if let ItemKind::AssociatedType(a) = &m.kind {
                    let an = a.name.name.clone();
                    let bounds: Vec<String> = a
                        .bounds
                        .iter()
                        .chain(extra.get(&an).into_iter().flatten())
                        .filter_map(crate::index::type_head_name).filter(|b| !matches!(b.as_str(), "Sendable" | "Copyable" | "Escapable")).collect();
                    let std_only = Type { kind: TypeKind::Any(bounds.iter().map(|b| crate::index::named_type(b)).collect()), span: Span::DUMMY };
                    let er = match bounds.as_slice() {
                        [] => Some(crate::index::named_type("Any")),
                        // (`Key: Hashable`: `any Hashable`, as Swift erases it)
                        _ if matches!(&std_only.kind, TypeKind::Any(ps) if self.std_eq_existential(ps).is_some()) => Some(std_only.clone()),
                        [q] if (self.clone_protos.contains(q) && !self.ix.class_protocols.contains(q)) || (pat_names.contains(q) && q != n) => {
                            Some(Type { kind: TypeKind::Any(vec![crate::index::named_type(q)]), span: Span::DUMMY })
                        }
                        _ => None,
                    };
                    match er {
                        Some(t) => {
                            info.erased.insert(an.clone(), t);
                        }
                        None => {
                            why.get_or_insert(format!("its associated type '{an}' requires '{}'", bounds.join(" & ")));
                        }
                    }
                    info.assoc_owner.insert(an.clone(), n.clone());
                    info.assoc.push(an);
                }
            }
            info.unsupported = why;
            let head = format!("Type {{ kind: Path([PathSegment {{ name: Ident {{ name: {n:?}, ");
            let used = ["Any([", "ty: Some(", "ret: Some(", "Array(", "Optional("].iter().any(|pre| dump.contains(&format!("{pre}{head}")));
            // (a class protocol with a generic requirement: always, as the supertrait of the
            // dispatch traits of the classes of hierarchies that adopt it, `hier.rs`)
            let class_generic = info.class && (async_class.contains(n) || p.members.iter().any(|m| matches!(&m.kind, ItemKind::Func(f) if !f.generics.params.is_empty() && !m.mods.is_static)));
            info.class_generic = class_generic;
            info.emit = *local && info.unsupported.is_none() && (used || class_generic || (*public && (self.with_core || crate::stdlib_core::SHARED_PROTOCOLS.contains(&n.as_str())) && super::globals::makes_library(self.sess)));
            out.insert(n.clone(), info);
        }
        // what a protocol inherits: the associated types (and their erasure) of its ancestors,
        // whether they are supported, and the standard protocols they refine
        let own = out.clone();
        let plain: HashMap<String, ProtocolDecl> = all.iter().filter(|(p, ..)| !pat.contains(&p.name.name)).map(|(p, ..)| (p.name.name.clone(), p.clone())).collect();
        for (n, info) in out.iter_mut() {
            let mut seen: Vec<String> = vec![];
            let mut todo: Vec<String> = info.parents.clone();
            while let Some(q) = todo.pop() {
                if seen.contains(&q) || q == *n {
                    continue;
                }
                seen.push(q.clone());
                if let Some(qi) = own.get(&q) {
                    for a in &qi.assoc {
                        if !info.assoc.contains(a) {
                            info.assoc.push(a.clone());
                            info.assoc_owner.insert(a.clone(), qi.assoc_owner[a].clone());
                            if let Some(t) = qi.erased.get(a) {
                                info.erased.insert(a.clone(), t.clone());
                            }
                        }
                    }
                    if info.unsupported.is_none()
                        && let Some(w) = &qi.unsupported
                    {
                        info.unsupported = Some(format!("it refines '{q}': {w}"));
                    }
                    info.std.merge(qi.std);
                    todo.extend(qi.parents.iter().cloned());
                } else if let Some(d) = plain.get(&q) {
                    for t in parents_of(d) {
                        match t.as_str() {
                            "Equatable" => info.std.eq = true,
                            "Hashable" => (info.std.eq, info.std.hash) = (true, true),
                            "Comparable" => (info.std.eq, info.std.cmp) = (true, true),
                            "CustomStringConvertible" => info.std.desc = true,
                            _ if self.ix.protocols.contains_key(&t) => todo.push(t),
                            _ => {}
                        }
                    }
                }
            }
            info.parents = seen;
            // (fixed by its `where` clause: the type itself; an unknown name is an error)
            for (a, t) in info.fixed.clone() {
                if info.assoc.contains(&a) {
                    info.erased.insert(a, t);
                } else if info.unsupported.is_none() {
                    info.unsupported = Some(format!("its 'where' clause names '{a}', which is not an associated type it inherits"));
                }
            }
        }
        // (an ancestor with associated types: its hidden members, which the box's impl of it
        // overrides)
        let anc: Vec<String> = out.values().filter(|i| i.emit).flat_map(|i| i.parents.clone()).collect();
        for q in anc {
            if let Some(i) = out.get_mut(&q)
                && i.unsupported.is_none()
                && protos.iter().any(|(p, local, _)| p.name.name == q && *local)
            {
                i.emit = true;
            }
        }
        // (an associated type erased to `any Q` of a protocol with associated types: `Q`'s
        // companion too)
        let qs: Vec<String> = out
            .values()
            .filter(|i| i.emit)
            .flat_map(|i| i.erased.values().filter_map(|t| match &t.kind {
                TypeKind::Any(ps) => crate::index::type_head_name(&ps[0]),
                _ => None,
            }))
            .collect();
        for q in qs {
            if let Some(i) = out.get_mut(&q)
                && i.unsupported.is_none()
                && protos.iter().any(|(p, local, _)| p.name.name == q && *local)
            {
                i.emit = true;
            }
        }
        self.pat_exist = out;
    }

    /// `any P` of a protocol with associated types (`ps` = `[P]` or `[P<Int>]`): its
    /// companion's box, or a Swift-style error.
    pub fn pat_any_ty(&mut self, t: &Type, ps: &[Type], sp: rustc_span::Span) -> Option<Box<r::Ty>> {
        let names: Vec<String> = ps.iter().filter_map(crate::index::type_head_name).collect();
        let pi = names.iter().position(|n| self.pat_exist.contains_key(n))?;
        let n = names[pi].clone();
        let info = self.pat_exist[&n].clone();
        if ps.len() > 1 {
            self.err(t.span, format!("'any' of a composition with protocol '{n}', which has associated types, is not supported in rustyswift"));
            return Some(self.rb.ty_infer(sp));
        }
        if let Some(why) = &info.unsupported {
            // (every associated type fixed, `any Store<String, Int>`: `dyn Store<Key = …>`,
            // as before)
            let fixed = match &ps[0].kind {
                TypeKind::Path(segs) => segs.last().map_or(0, |s| s.generic_args.len()),
                _ => 0,
            };
            if fixed > 0 && fixed == info.primary.len() && info.assoc.iter().all(|a| info.primary.contains(a)) {
                return None;
            }
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(t.span, format!("'any {n}' is not supported in rustyswift: {why}"))
                    .with_note(format!("use a generic parameter or `some {n}` instead")),
            );
            return Some(self.rb.ty_infer(sp));
        }
        let args = match &ps[0].kind {
            TypeKind::Path(segs) => segs.last().map(|s| s.generic_args.clone()).unwrap_or_default(),
            _ => vec![],
        };
        if args.is_empty() {
            let dynt = self.rb.ty_dyn(thin_vec::thin_vec![self.rb.trait_bound(self.rb.path(&[&format!("__TsDyn_{n}")], sp), false)], sp);
            return Some(self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec::thin_vec![dynt], sp));
        }
        if args.len() != info.primary.len() {
            self.err(t.span, format!("protocol type '{n}' specialized with {} arguments, but it has {} primary associated types", args.len(), info.primary.len()));
            return Some(self.rb.ty_infer(sp));
        }
        let rargs: ThinVec<Box<r::Ty>> = args.iter().map(|a| self.ty(a, super::ty::TyPos::Other)).collect();
        let mut path = self.rb.path(&[], sp);
        path.segments.push(self.rb.segment(&format!("__TsDynC_{n}"), sp, Some(rargs)));
        let dynt = self.rb.ty_dyn(thin_vec::thin_vec![self.rb.trait_bound(path, false)], sp);
        Some(self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec::thin_vec![dynt], sp))
    }

    /// The protocol with associated types of an `any P` or `any P<…>` type, and its type
    /// arguments.
    pub fn pat_of(&self, t: &Type) -> Option<(String, Vec<Type>)> {
        let TypeKind::Any(ps) = &t.kind else { return None };
        let [p] = ps.as_slice() else { return None };
        let TypeKind::Path(segs) = &p.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        self.pat_exist.get(&seg.name.name).filter(|i| i.unsupported.is_none())?;
        Some((seg.name.name.clone(), seg.generic_args.clone()))
    }

    /// `any Hashable`, `any Equatable`, `any Comparable` and their compositions with each other
    /// and the description protocols: `SwiftAnyEq`, which compares (`eq`), hashes (`hash`) and
    /// orders (`cmp`) as its value does.
    pub fn std_eq_existential(&self, ps: &[Type]) -> Option<(bool, bool, bool)> {
        let (mut eq, mut hash, mut cmp) = (false, false, false);
        for p in ps {
            let n = match &p.kind {
                TypeKind::Path(segs) if let [seg] = segs.as_slice() && seg.generic_args.is_empty() => seg.name.name.clone(),
                TypeKind::Composition(qs) | TypeKind::Any(qs) => {
                    let (e, h, c) = self.std_eq_existential(qs).unwrap_or((false, false, false));
                    if !(e || h || c) && !qs.iter().all(|q| crate::index::type_head_name(q).is_some_and(|n| matches!(n.as_str(), "CustomStringConvertible" | "CustomDebugStringConvertible" | "Sendable"))) {
                        return None;
                    }
                    (eq, hash, cmp) = (eq || e, hash || h, cmp || c);
                    continue;
                }
                _ => return None,
            };
            if self.ix.protocols.contains_key(&n) || self.ix.types.contains(&n) {
                return None;
            }
            match n.as_str() {
                "Hashable" => (eq, hash) = (true, true),
                "Equatable" => eq = true,
                "Comparable" => (eq, cmp) = (true, true),
                "CustomStringConvertible" | "CustomDebugStringConvertible" | "Sendable" => {}
                _ => return None,
            }
        }
        (eq || hash || cmp).then_some((eq, hash, cmp))
    }

    /// Rust source of `v` (a value of a concrete or generic type) as an `any Hashable` (…):
    /// `SwiftAnyEq`, described when its type is printable.
    pub fn std_eq_value_src(v: &str, (eq, hash, cmp): (bool, bool, bool)) -> String {
        let mut s = format!(
            "{{ let __e = {v}; ::rustyswift_rt::SwiftAnyEq::ts_new({{ #[allow(unused_imports)] use ::rustyswift_rt::{{AnyBoxDescribed as _, AnyBoxPlain as _}}; (&&::rustyswift_rt::AnyBoxer(::std::clone::Clone::clone(&__e), ::std::option::Option::None)).ts_any_box() }})"
        );
        if eq {
            s.push_str(".ts_eq(&__e)");
        }
        if hash {
            s.push_str(".ts_hash(&__e)");
        }
        if cmp {
            s.push_str(".ts_cmp(&__e)");
        }
        s.push_str(" }");
        s
    }

    /// An `any Q` (of a protocol with associated types) where an `any P` of a protocol it
    /// refines is expected: boxed again (the box conforms to `P`).
    pub fn pat_upcast(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        let t = self.norm_ty(expected?);
        let TypeKind::Any(ps) = &t.kind else { return None };
        let [pt] = ps.as_slice() else { return None };
        let p = crate::index::type_head_name(pt)?;
        let vt = self.norm_ty(&self.type_of(e)?);
        let (q, _) = self.pat_of(&vt)?;
        if q == p || !self.pat_exist[&q].parents.contains(&p) {
            return None;
        }
        let v = if super::expr::is_place_like(e) { self.place(e, false) } else { self.expr(e) };
        let v = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec::thin_vec![self.rb.addr_of(false, v, sp)], sp);
        // (a class-constrained one's reference: the `Rc` held in another, which forwards)
        let holder: &[&str] = if self.pat_exist.get(&p).is_some_and(|i| i.class) { &["std", "rc", "Rc", "new"] } else { &["std", "boxed", "Box", "new"] };
        let b = self.rb.call_global(holder, thin_vec::thin_vec![v], sp);
        let ty = self.ty(&t, super::ty::TyPos::Other);
        Some(self.rb.paren(self.rb.cast(b, ty, sp), sp))
    }

    /// A value where an `any Hashable` (…) is expected: boxed as a `SwiftAnyEq`.
    pub fn std_eq_coerce(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        let t = self.norm_ty(expected?);
        let TypeKind::Any(ps) = &t.kind else { return None };
        let flags = self.std_eq_existential(ps)?;
        let vt = self.norm_ty(&self.type_of(e)?);
        if matches!(vt.kind, TypeKind::Infer) || matches!(&vt.kind, TypeKind::Any(qs) if self.std_eq_existential(qs).is_some()) {
            return None;
        }
        let v = self.expr_with(e, Some(&vt));
        let body = parse_expr_src(self, &Self::std_eq_value_src("__ts_eqv", flags), sp)?;
        let arm = self.rb.arm(self.rb.pat_ident("__ts_eqv", false, sp), None, body, sp);
        Some(self.rb.match_(v, thin_vec::thin_vec![arm], sp))
    }

    /// An `any P` (`P` without associated types) passed for a generic parameter bound by `P`
    /// (`T: P`, `some P`): Swift opens it (SE-0352), and rustyswift passes the box, which
    /// conforms through its object (`opened_existential_impls`).
    /// `Some(key)`: the value's protocol has static requirements, which the callee calls on the
    /// value's type: the closure (Rust source) that gives what they are called on, a copy of the
    /// box or the value's metatype (`ts_open_arg`).
    pub fn note_opened_existential(&mut self, value: &Expr, pty: &Type) -> Option<String> {
        let vt = self.type_of(value).map(|t| self.norm_ty(&t))?;
        let TypeKind::Any(ps) = &vt.kind else { return None };
        let [pt] = ps.as_slice() else { return None };
        let p = crate::index::type_head_name(pt)?;
        // (a class protocol's `any P` conforms through its object, unless it has a companion,
        // which forwards only some requirements: `uncallable`)
        if !self.ix.protocols.contains_key(&p) || (self.ix.class_protocols.contains(&p) && !self.pat_exist.contains_key(&p)) {
            return None;
        }
        let bound = match &pty.kind {
            TypeKind::Some(qs) => qs.iter().filter_map(crate::index::type_head_name).any(|q| q == p),
            TypeKind::Path(segs) if let [seg] = segs.as_slice() && seg.generic_args.is_empty() => {
                self.callee_bounds.iter().any(|(n, b)| *n == seg.name.name && b.contains(&p))
            }
            _ => false,
        };
        // (a type parameter another parameter mentions too, `func same<T: P>(_ a: T, _ b: T)`,
        // cannot be opened: Swift's error)
        if bound
            && let TypeKind::Path(segs) = &pty.kind
            && let [seg] = segs.as_slice()
            && self.callee_param_types.iter().filter(|t| super::tyenv::mentions(t, std::slice::from_ref(&seg.name.name))).count() > 1
        {
            let msg = format!("type 'any {p}' cannot conform to '{p}'");
            if !self.diags.iter().any(|d| d.span == value.span && d.message == msg) {
                self.diags.push(rustyswift_syntax::Diagnostic::error(value.span, msg).with_note(format!("'{}' is also the type of another parameter, so the value inside cannot be opened for it", seg.name.name)));
            }
            return None;
        }
        if !bound {
            return None;
        }
        if !self.opened_protos.iter().any(|(q, _)| *q == p) {
            self.opened_protos.push((p.clone(), value.span));
        }
        let statics = self.ix.owners_for(&p).iter().any(|o| self.static_protos.contains(o));
        if !statics {
            return None;
        }
        Some(match self.pat_exist.get(&p) {
            Some(i) if !i.class => "|__v| ::std::clone::Clone::clone(__v)".to_string(),
            Some(_) => return None,
            None if self.existential_protos.contains(&p) => format!("|__v: &::std::boxed::Box<dyn {p}>| (**__v).__ts_meta_{p}()"),
            None => return None,
        })
    }

    /// `impl P for Box<dyn P>` for each protocol whose `any P` is opened for a generic
    /// parameter: each requirement forwards to the object. A protocol rustyswift cannot do this
    /// for (a requirement with `Self`, a static one, an initializer, another module's) is an
    /// error at the first such argument.
    pub fn opened_existential_impls(&mut self, items: &mut ThinVec<Box<r::Item>>, sp: rustc_span::Span) {
        for (p, at) in std::mem::take(&mut self.opened_protos) {
            if self.erased_protos.contains(&p) {
                continue;
            }
            // (a protocol with associated types: its box conforms already, except for the
            // members it cannot forward)
            if let Some(info) = self.pat_exist.get(&p) {
                let mut bad: Vec<(&String, &String)> = info.uncallable.iter().collect();
                bad.sort();
                if let Some((m, why)) = bad.first() {
                    self.diags.push(
                        rustyswift_syntax::Diagnostic::error(at, format!("passing a value of type 'any {p}' for a generic parameter is not supported in rustyswift"))
                            .with_note(format!("its requirement '{m}' cannot be called on the opened value: {why}; pass a value of a concrete type")),
                    );
                }
                continue;
            }
            let why = if self.ix.external.contains(&p) {
                Some(format!("protocol '{p}' is declared in another module"))
            } else if !self.clone_protos.contains(&p) {
                Some(format!("protocol '{p}' has no 'any {p}' value"))
            } else if !self.erasable_protos.contains(&p) {
                // (requirements with `Self`: through the copy glue, `__TsClone_P`)
                match self.self_opened_impl(&p, items, sp) {
                    Ok(()) => continue,
                    Err(why) => Some(why),
                }
            } else {
                None
            };
            if let Some(why) = why {
                self.diags.push(
                    rustyswift_syntax::Diagnostic::error(at, format!("passing a value of type 'any {p}' for a generic parameter is not supported in rustyswift"))
                        .with_note(format!("{why}, so rustyswift cannot open the existential; pass a value of a concrete type, or make the parameter 'any {p}'")),
                );
                continue;
            }
            let mut reqs: Vec<Box<r::Fn>> = vec![];
            for it in items.iter() {
                if let r::ItemKind::Trait(t) = &it.kind
                    && t.ident.name.as_str() == p
                {
                    for ai in &t.items {
                        if let r::AssocItemKind::Fn(f) = &ai.kind
                            && f.generics.params.is_empty()
                            && !f.generics.where_clause.predicates.iter().any(|w| matches!(&w.kind, r::WherePredicateKind::BoundPredicate(b) if pprust::where_bound_predicate_to_string(b).contains("Sized")))
                            && f.sig.decl.inputs.first().is_some_and(|q| q.is_self())
                        {
                            let mut f = f.clone();
                            f.body = None;
                            reqs.push(f);
                        }
                    }
                }
            }
            items.extend(self.erased_protocol_impl(&p, &reqs, sp));
        }
    }

    /// `impl P for Box<dyn P>` for a protocol (without associated types) whose requirements
    /// mention `Self`: a requirement returning `Self` goes through the copy glue's
    /// `__ts_any_m`, one taking `Self` through a new glue member `__ts_open_m` that downcasts the
    /// argument to the value's own type. `Err`: why it cannot.
    fn self_opened_impl(&mut self, p: &str, items: &mut ThinVec<Box<r::Item>>, sp: rustc_span::Span) -> Result<(), String> {
        let glue = format!("__TsClone_{p}");
        let Some(tr) = items.iter().find_map(|it| match &it.kind {
            r::ItemKind::Trait(t) if t.ident.name.as_str() == p => Some(t.clone()),
            _ => None,
        }) else {
            return Err(format!("protocol '{p}' has no trait"));
        };
        let glue_fns: Vec<String> = items
            .iter()
            .find_map(|it| match &it.kind {
                r::ItemKind::Trait(t) if t.ident.name.as_str() == glue => Some(t.items.iter().filter_map(|i| i.kind.ident().map(|x| x.name.to_string())).collect()),
                _ => None,
            })
            .unwrap_or_default();
        let self_shape = |t: &str| match t.trim() {
            "Self" => Some(1),
            "::std::option::Option<Self>" => Some(2),
            x if !x.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "Self") => Some(0),
            _ => None,
        };
        let mut box_fns = String::new();
        let (mut glue_decl, mut glue_impl) = (String::new(), String::new());
        for ai in &tr.items {
            let r::AssocItemKind::Fn(f) = &ai.kind else { continue };
            let name = f.ident.name.to_string();
            if name.starts_with("__ts_") {
                continue;
            }
            let Some(slf) = f.sig.decl.inputs.first().and_then(|q| q.to_self()) else {
                if f.body.is_some() {
                    continue;
                }
                // (a static requirement or an initializer: through the metatype of the value the
                // call opened, `ts_opened`, which `any P.Type` has too, `exist_meta.rs`)
                let Some(m) = self.exist_meta_members.get(p).and_then(|ms| ms.iter().find(|m| m.name == name)).filter(|m| !m.is_async).cloned() else {
                    return Err(format!("its requirement '{name}' is static or an initializer"));
                };
                let ret = match &f.sig.decl.output {
                    r::FnRetTy::Default(_) => String::new(),
                    r::FnRetTy::Ty(t) => format!(" -> {}", pprust::ty_to_string(t)),
                };
                let call = format!("::rustyswift_rt::ts_opened::<::std::rc::Rc<dyn __TsMeta_{p}>>().{name}({})", m.args);
                box_fns.push_str(&format!("#[allow(unused_variables)] fn {name}({}){ret} {{ {call} }} ", m.params.trim_start_matches(", ")));
                continue;
            };
            if !f.generics.params.is_empty() || f.sig.header.coroutine_marker.is_some() {
                return Err(format!("its requirement '{name}' is generic or 'async'"));
            }
            let recv = match slf.node {
                r::SelfKind::Region(_, r::Mutability::Mut) => "&mut self",
                r::SelfKind::Region(..) => "&self",
                _ => return Err(format!("its requirement '{name}' consumes its value")),
            };
            let mut params: Vec<(String, String, bool)> = vec![];
            for q in f.sig.decl.inputs.iter().skip(1) {
                let r::PatKind::Ident(_, id, _) = &q.pat.kind else { return Err(format!("rustyswift cannot forward '{name}'")) };
                let ts = pprust::ty_to_string(&q.ty);
                match self_shape(&ts) {
                    Some(0) => params.push((id.name.to_string(), ts, false)),
                    Some(1) => params.push((id.name.to_string(), ts, true)),
                    _ => return Err(format!("its requirement '{name}' takes 'Self' inside another type")),
                }
            }
            let ret = match &f.sig.decl.output {
                r::FnRetTy::Default(_) => String::new(),
                r::FnRetTy::Ty(t) => pprust::ty_to_string(t),
            };
            let rshape = if ret.is_empty() { 0 } else { self_shape(&ret).ok_or_else(|| format!("its requirement '{name}' returns 'Self' inside another type"))? };
            let sig_params: Vec<String> = params.iter().map(|(n, t, _)| format!("{n}: {t}")).collect();
            let ret_txt = if ret.is_empty() { String::new() } else { format!(" -> {ret}") };
            let where_ = if params.iter().any(|x| x.2) || rshape != 0 { " where Self: ::std::marker::Sized" } else { "" };
            let head = format!("fn {name}({recv}{}{}){ret_txt}{where_}", if sig_params.is_empty() { "" } else { ", " }, sig_params.join(", "));
            let names: Vec<String> = params.iter().map(|x| x.0.clone()).collect();
            let body = if params.iter().any(|x| x.2) {
                // (a new glue member, whose argument of type `Self` is the other value's object)
                let g = format!("__ts_open_{name}");
                let gparams: Vec<String> = params.iter().map(|(n, t, s)| if *s { format!("{n}: &dyn ::std::any::Any") } else { format!("{n}: {t}") }).collect();
                let gret = match rshape {
                    0 if ret.is_empty() => String::new(),
                    0 => format!(" -> {ret}"),
                    1 => format!(" -> ::std::boxed::Box<dyn {p}>"),
                    _ => format!(" -> ::std::option::Option<::std::boxed::Box<dyn {p}>>"),
                };
                let gsig = format!("fn {g}({recv}{}{}){gret} where Self: 'static", if gparams.is_empty() { "" } else { ", " }, gparams.join(", "));
                glue_decl.push_str(&format!("{gsig} {{ ::std::unreachable!() }} "));
                let cargs: Vec<String> = params
                    .iter()
                    .map(|(n, _, s)| if *s { format!("::std::clone::Clone::clone({n}.downcast_ref::<__T>().expect(\"a value of another type for 'Self' of an opened 'any {p}'\"))") } else { n.clone() })
                    .collect();
                let call = format!("<__T as {p}>::{name}(self{}{})", if cargs.is_empty() { "" } else { ", " }, cargs.join(", "));
                let conv = match rshape {
                    1 => format!("(::std::boxed::Box::new({call}) as ::std::boxed::Box<dyn {p}>)"),
                    2 => format!("{call}.map(|__x| ::std::boxed::Box::new(__x) as ::std::boxed::Box<dyn {p}>)"),
                    _ => call,
                };
                glue_impl.push_str(&format!("{gsig} {{ {conv} }} "));
                let args: Vec<String> = params.iter().map(|(n, _, s)| if *s { format!("(*{n}).__ts_dyn_any()") } else { n.clone() }).collect();
                format!("(**self).{g}({})", args.join(", "))
            } else if rshape != 0 {
                let g = format!("__ts_any_{name}");
                if !glue_fns.contains(&g) {
                    return Err(format!("its requirement '{name}' returns 'Self'"));
                }
                format!("(**self).{g}({})", names.join(", "))
            } else {
                let this = if recv == "&mut self" { "&mut **self" } else { "&**self" };
                format!("<dyn {p} as {p}>::{name}({this}{}{})", if names.is_empty() { "" } else { ", " }, names.join(", "))
            };
            box_fns.push_str(&format!("{head} {{ {body} }} "));
        }
        let src = format!("impl {p} for ::std::boxed::Box<dyn {p}> {{ {box_fns} }}");
        let parsed = crate::tokens::parse_items(&self.sess.psess, &src, sp);
        if parsed.is_empty() {
            return Err(format!("rustyswift could not forward the requirements of '{p}'"));
        }
        let decl = parse_trait_items(self, &glue_decl, sp);
        let imp = parse_trait_items(self, &glue_impl, sp);
        for it in items.iter_mut() {
            match &mut it.kind {
                r::ItemKind::Trait(t) if t.ident.name.as_str() == glue => t.items.extend(decl.iter().cloned()),
                r::ItemKind::Impl(im) if im.of_trait.as_ref().is_some_and(|t| t.trait_ref.path.segments.last().is_some_and(|s| s.ident.name.as_str() == glue)) => {
                    im.items.extend(imp.iter().cloned())
                }
                _ => {}
            }
        }
        items.extend(parsed);
        Ok(())
    }

    /// `c.push(x)` on an `any Container`, whose parameter is of an erased associated type or
    /// `Self`: Swift's error. A result rustyswift cannot erase is an error too. `true`: reported.
    pub fn pat_member_error(&mut self, base: &Expr, name: &Ident, args: &[Arg]) -> bool {
        let Some(bt) = self.type_of(base) else { return false };
        let bt = self.norm_ty(&bt);
        let Some((pn, targs)) = self.pat_of(&bt) else { return false };
        let info = self.pat_exist[&pn].clone();
        let Some(f) = self.method_on(&pn, &name.name, args) else { return false };
        if f.is_static {
            return false;
        }
        // (a generic one is called with `Any` for its type parameters: each bounded at most by
        // `CustomStringConvertible`, given by an argument `T`, `[T]` or `T?`, not in the result)
        let generic_ok = f.generics.iter().all(|g| {
            let in_param = |t: &Type| match &t.kind {
                TypeKind::Path(s) => s.len() == 1 && s[0].name.name == *g && s[0].generic_args.is_empty(),
                _ => false,
            };
            f.generic_bounds.iter().filter(|(n, _)| n == g).all(|(_, bs)| bs.iter().all(|b| b == "CustomStringConvertible"))
                && f.param_types.iter().any(|t| in_param(t) || matches!(&t.kind, TypeKind::Array(x) | TypeKind::Optional(x) if in_param(x)))
                && f.param_types.iter().all(|t| !names_in(t, std::slice::from_ref(g)) || in_param(t) || matches!(&t.kind, TypeKind::Array(x) | TypeKind::Optional(x) if in_param(x)))
                && f.ret.as_ref().is_none_or(|r| !names_in(r, std::slice::from_ref(g)))
        });
        if !f.generics.is_empty() && !generic_ok {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(name.span, format!("member '{}' of '{}' is not supported in rustyswift: it is generic, and rustyswift calls a generic member on it only with 'Any' for its type parameters", name.name, super::globals::type_source(&bt)))
                    .with_note("call it through a generic constraint instead"),
            );
            return true;
        }
        let fixed: Vec<String> = info.primary.iter().take(targs.len()).cloned().collect();
        let erased: Vec<String> = info.assoc.iter().filter(|a| !fixed.contains(*a) && !info.fixed.contains_key(*a)).cloned().collect();
        let written = super::globals::type_source(&bt);
        let bad_param = f.param_types.iter().any(|t| super::mentions_self(t) || names_in(t, &erased));
        if bad_param {
            self.diags.push(rustyswift_syntax::Diagnostic::error(
                name.span,
                format!("member '{}' cannot be used on value of type '{written}'; consider using a generic constraint instead", name.name),
            ));
            return true;
        }
        if let Some(r) = &f.ret
            && (super::mentions_self(r) || names_in(r, &erased))
            && !erasable_result(r, &erased)
        {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(name.span, format!("member '{}' of '{written}' is not supported in rustyswift: its result mentions an associated type rustyswift cannot erase here", name.name))
                    .with_note("an associated type (or `Self`) is erased in a result that is the type itself, an Optional or an Array of it; call the member through a generic constraint instead"),
            );
            return true;
        }
        false
    }

    /// The types of `any P`'s associated types, as a member's type sees them: erased, or the
    /// primary ones `any P<Int>` fixes.
    pub fn pat_assoc_map(&self, o: &Type) -> Option<HashMap<String, Type>> {
        let (n, args) = self.pat_of(o)?;
        let info = &self.pat_exist[&n];
        let mut map: HashMap<String, Type> = info.erased.clone();
        for (a, t) in info.primary.iter().zip(args.iter()) {
            map.insert(a.clone(), t.clone());
        }
        Some(map)
    }

    /// The companion traits of the existentials of protocols with associated types, after every
    /// body is lowered.
    pub fn pat_existential_items(&mut self, items: &mut ThinVec<Box<r::Item>>, sp: rustc_span::Span) {
        let mut names: Vec<String> = self.pat_exist.iter().filter(|(_, i)| i.emit).map(|(n, _)| n.clone()).collect();
        if names.is_empty() {
            return;
        }
        names.sort();
        let mut src = String::new();
        let mut erase_overrides: Vec<(String, Vec<(String, String, String)>)> = vec![];
        let mut to_any_overrides: Vec<(String, String)> = vec![];
        for n in &names {
            let info = self.pat_exist[n].clone();
            // (the core's shared protocols have the conformance glue whatever the core itself uses,
            // as its clients may)
            let glue = self.conformance_glue || (!self.with_core && crate::stdlib_core::SHARED_PROTOCOLS.contains(&n.as_str()));
            let Some(trait_item) = items.iter().find(|it| matches!(&it.kind, r::ItemKind::Trait(t) if t.ident.name.as_str() == n)) else { continue };
            let pub_ = if matches!(trait_item.vis.kind, r::VisibilityKind::Public) { "pub " } else { "" };
            let r::ItemKind::Trait(tr) = &trait_item.kind else { continue };
            // the trait and its ancestors' (protocols of the program)
            let mut chain: Vec<(String, Box<r::Trait>)> = vec![(n.clone(), tr.clone())];
            for q in &info.parents {
                match items.iter().find_map(|it| match &it.kind {
                    r::ItemKind::Trait(t) if t.ident.name.as_str() == q => Some(t.clone()),
                    _ => None,
                }) {
                    Some(t) => chain.push((q.clone(), t)),
                    None => self.err(Span::DUMMY, format!("internal error: no trait for '{q}', which '{n}' refines")),
                }
            }
            // the standard protocols it refines (the traits' supertraits): the box implements them
            // through the value (`__ts_dyn_eq`, …)
            let supers: Vec<String> = chain
                .iter()
                .flat_map(|(_, t)| t.bounds.iter().map(|b| pprust::bounds_to_string(std::slice::from_ref(b)).split_whitespace().collect::<Vec<_>>().join(" ")))
                .collect();
            let has = |w: &str| supers.iter().any(|b| b == w);
            let (s_eq, s_full_eq, s_hash, s_cmp, s_desc, s_disp) = (
                info.std.eq || has("::std::cmp::PartialEq") || has("::std::cmp::Eq") || has("::std::cmp::PartialOrd"),
                info.std.hash || has("::std::cmp::Eq"),
                info.std.hash || has("::std::hash::Hash"),
                info.std.cmp || has("::std::cmp::PartialOrd"),
                info.std.desc || has("::rustyswift_rt::SwiftDescription"),
                info.std.desc || has("::std::fmt::Display"),
            );
            // subscript requirements (`SubscriptGet<I, Value = V>`, `SubscriptSet<I, V>` supertraits)
            let mut subs_get: Vec<(String, String)> = vec![];
            let mut subs_set: Vec<(String, String)> = vec![];
            for b in &supers {
                let b = b.as_str();
                if let Some(i) = b.strip_prefix("::rustyswift_rt::SubscriptGet<").and_then(|r| r.strip_suffix('>'))
                    && let [idx, v] = split_top(i).as_slice()
                    && let Some(v) = v.strip_prefix("Value = ")
                {
                    subs_get.push((idx.clone(), v.to_string()));
                } else if let Some(i) = b.strip_prefix("::rustyswift_rt::SubscriptSet<").and_then(|r| r.strip_suffix('>'))
                    && let [idx, v] = split_top(i).as_slice()
                {
                    subs_set.push((idx.clone(), v.clone()));
                }
            }
            // the protocol that declares each associated type
            let ow: HashMap<String, String> = info.assoc.iter().map(|a| (a.clone(), info.assoc_owner.get(a).cloned().unwrap_or_else(|| n.clone()))).collect();
            // the associated types' bounds (Rust)
            let mut abounds: HashMap<String, String> = HashMap::default();
            for (_, t) in &chain {
                for ai in &t.items {
                    if let r::AssocItemKind::Type(ta) = &ai.kind {
                        abounds.entry(ta.ident.name.to_string()).or_insert_with(|| pprust::bounds_to_string(&ta.bounds));
                    }
                }
            }
            // (the trait's `where Self::Key: Hash + Eq`: more bounds of the associated type, and
            // a `where` clause of the blanket impls)
            let mut blanket_where: Vec<String> = vec![];
            for (o, t) in &chain {
                for w in &t.generics.where_clause.predicates {
                    let r::WherePredicateKind::BoundPredicate(b) = &w.kind else { continue };
                    let ty = pprust::ty_to_string(&b.bounded_ty);
                    let bs = pprust::bounds_to_string(&b.bounds);
                    let own = ty.strip_prefix("Self::").or_else(|| ty.strip_prefix("<Self as ").and_then(|t| t.split_once(">::")).map(|(_, a)| a));
                    if let Some(a) = own
                        && let Some(x) = abounds.get_mut(a)
                    {
                        *x = if x.is_empty() { bs.clone() } else { format!("{x} + {bs}") };
                    }
                    let ty = if ty == "Self" { "__T".to_string() } else { ty.replace("<Self as ", "<__T as ").replace("Self::", &format!("<__T as {o}>::")) };
                    blanket_where.push(format!("{ty}: {bs}"));
                }
            }
            let blanket_where = if blanket_where.is_empty() { String::new() } else { format!("where {}", blanket_where.join(", ")) };
            let erased_rust: HashMap<String, String> = info
                .erased
                .iter()
                .map(|(a, t)| (a.clone(), pprust::ty_to_string(&self.ty(t, super::ty::TyPos::Other))))
                .collect();
            // the members
            let mut members: Vec<Member> = vec![];
            let mut statics: Vec<String> = vec![];
            let mut uncallable: HashMap<String, String> = HashMap::default();
            let mut seen_fns: Vec<String> = vec![];
            for (owner, ai) in chain.iter().flat_map(|(o, t)| t.items.iter().map(move |ai| (o, ai))) {
                let r::AssocItemKind::Fn(f) = &ai.kind else { continue };
                let name = f.ident.name.to_string();
                if (name.starts_with("__ts_") && !(info.class && (name.starts_with("__ts_set_ref_") || name.starts_with("__ts_self_")))) || seen_fns.contains(&name) {
                    continue;
                }
                seen_fns.push(name.clone());
                // (a static requirement or an initializer: called on the value the call that opened
                // the `any P` remembered, `ts_opened`)
                let (mutable, is_static) = match f.sig.decl.inputs.first().and_then(|q| q.to_self()) {
                    None => {
                        statics.push(name.clone());
                        if info.class || f.sig.header.coroutine_marker.is_some() {
                            continue;
                        }
                        (false, true)
                    }
                    Some(slf) => match slf.node {
                        r::SelfKind::Region(_, m) => (m == r::Mutability::Mut, false),
                        _ => {
                            uncallable.insert(name, "it consumes its value".into());
                            continue;
                        }
                    },
                };
                // a generic requirement (`func put<T>(_ x: T)`): called on the value with each type
                // parameter as `Any` (`Box<dyn SwiftAny>`), which the box's own generic member
                // boxes its arguments into; each parameter must be bounded only by what `Any` meets
                let mut gnames: Vec<String> = vec![];
                let mut gen_ok = f.generics.where_clause.predicates.iter().all(|w| matches!(&w.kind, r::WherePredicateKind::BoundPredicate(b) if pprust::ty_to_string(&b.bounded_ty) == "Self"));
                for gp in &f.generics.params {
                    match &gp.kind {
                        r::GenericParamKind::Type { default: None } => {
                            let bs = pprust::bounds_to_string(&gp.bounds).split_whitespace().collect::<Vec<_>>().join(" ");
                            gen_ok &= bs.split(" + ").map(str::trim).all(|b| {
                                matches!(b, "::std::clone::Clone" | "'static" | "::rustyswift_rt::SwiftDescription" | "::std::fmt::Display" | "")
                            });
                            gnames.push(gp.ident.name.to_string());
                        }
                        _ => gen_ok = false,
                    }
                }
                if !gen_ok {
                    uncallable.insert(name, "it is generic, with a constraint that 'Any' does not meet".into());
                    continue;
                }
                let mentions_gen = |t: &str| t.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| gnames.iter().any(|g| g == w));
                // (a member of a constrained extension, `where Value: AdditiveArithmetic`: the
                // box keeps its default body, which applies when the erased type meets the bound)
                if f.body.is_some() && !f.generics.where_clause.predicates.is_empty() {
                    continue;
                }
                let is_async = f.sig.header.coroutine_marker.is_some();
                let mut params = vec![];
                let mut gens: Vec<Option<u8>> = vec![];
                let mut ok = true;
                for q in f.sig.decl.inputs.iter().skip(usize::from(!is_static)) {
                    let r::PatKind::Ident(_, id, _) = &q.pat.kind else {
                        ok = false;
                        break;
                    };
                    let mut ts = pprust::ty_to_string(&q.ty);
                    let mut g = None;
                    if mentions_gen(&ts) {
                        const ANY: &str = "::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny>";
                        let inner = |pre: &str| ts.strip_prefix(pre).and_then(|r| r.strip_suffix('>')).map(str::to_string);
                        (g, ts) = if gnames.contains(&ts) {
                            (Some(0u8), ANY.to_string())
                        } else if let Some(i) = inner("::std::vec::Vec<") && gnames.contains(&i) {
                            (Some(1), format!("::std::vec::Vec<{ANY}>"))
                        } else if let Some(i) = inner("::std::option::Option<") && gnames.contains(&i) {
                            (Some(2), format!("::std::option::Option<{ANY}>"))
                        } else {
                            ok = false;
                            break;
                        };
                    }
                    let shape = classify(&ts, &info.assoc, n);
                    if !param_shape_ok(&shape, true) || ts.contains("impl ") {
                        ok = false;
                        break;
                    }
                    params.push((id.name.to_string(), ts, shape));
                    gens.push(g);
                }
                // (each type parameter must be given by an argument)
                if ok && gnames.iter().any(|g| !f.sig.decl.inputs.iter().skip(usize::from(!is_static)).any(|q| pprust::ty_to_string(&q.ty).split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == g))) {
                    ok = false;
                }
                let ret = match &f.sig.decl.output {
                    r::FnRetTy::Default(_) => None,
                    r::FnRetTy::Ty(t) => {
                        let ts = pprust::ty_to_string(t);
                        let shape = classify(&ts, &info.assoc, n);
                        if shape == Shape::Unsupported || ts.contains("impl ") || mentions_gen(&ts) {
                            ok = false;
                        }
                        Some((ts, shape))
                    }
                };
                if !ok {
                    uncallable.insert(name, "rustyswift cannot erase its signature".into());
                    continue;
                }
                // (`Self` of a class-constrained protocol is the class's reference: the reference's
                // impl calls the hidden `__ts_self_m`, a member, `class_self.rs`)
                if info.class && (params.iter().any(|(_, _, s)| has_self_shape(s)) || ret.as_ref().is_some_and(|(_, s)| has_self_shape(s))) {
                    if !self.class_self_reqs.get(owner).is_some_and(|v| v.iter().any(|q| q.name == name)) {
                        uncallable.insert(name, "it takes or returns 'Self'".into());
                    }
                    continue;
                }
                members.push(Member { owner: owner.clone(), name, mutable, params, ret, is_async, gens, is_static });
            }
            // (a static requirement without a default: an opened `any P` has no type to call it on)
            for (_, t) in &chain {
                for ai in &t.items {
                    if let r::AssocItemKind::Fn(f) = &ai.kind
                        && statics.contains(&f.ident.name.to_string())
                        && f.body.is_none()
                        && !members.iter().any(|m| m.name == f.ident.name.as_str())
                        && !uncallable.contains_key(f.ident.name.as_str())
                    {
                        uncallable.insert(f.ident.name.to_string(), "it is a static requirement or an initializer".into());
                    }
                }
            }
            if let Some(i) = self.pat_exist.get_mut(n) {
                i.uncallable = uncallable.clone();
            }
            let assoc = &info.assoc;
            let anames: Vec<String> = info.primary.clone();
            // one companion (`typed`: `__TsDynC_P<…>`)
            for typed in [false, true] {
                if typed && anames.is_empty() {
                    continue;
                }
                let er: HashMap<String, Er> = assoc
                    .iter()
                    .map(|a| match anames.iter().position(|x| x == a) {
                        Some(i) if typed => (a.clone(), Er::Typed(i)),
                        _ if info.fixed.contains_key(a) => (a.clone(), Er::Fixed(erased_rust.get(a).cloned().unwrap_or_default())),
                        _ => (a.clone(), Er::Erased(erased_rust.get(a).cloned().unwrap_or_default())),
                    })
                    .collect();
                let gparams: Vec<String> = (0..anames.len()).map(|i| format!("__A{i}")).collect();
                let tname = if typed { format!("__TsDynC_{n}") } else { format!("__TsDyn_{n}") };
                let tdecl = if typed {
                    let ps: Vec<String> = anames.iter().enumerate().map(|(i, a)| format!("__A{i}: {}", abounds.get(a).cloned().unwrap_or_else(|| "'static".into()))).collect();
                    format!("{tname}<{}>", ps.join(", "))
                } else {
                    tname.clone()
                };
                let tuse = if typed { format!("{tname}<{}>", gparams.join(", ")) } else { tname.clone() };
                let tuse_impl = if typed { format!("{tname}<{}>", anames.iter().map(|a| format!("<__T as {}>::{a}", ow[a])).collect::<Vec<_>>().join(", ")) } else { tname.clone() };
                // a type of the signature (in the trait, or in its blanket impl)
                let sty = |s: &Shape, orig: &str, imp: bool, param: bool| -> String {
                    fn go(s: &Shape, orig: &str, er: &HashMap<String, Er>, n: &HashMap<String, String>, imp: bool, param: bool, me: &str) -> String {
                        match s {
                            Shape::Plain => orig.to_string(),
                            Shape::Assoc(a) => match &er[a] {
                                Er::Erased(t) | Er::Fixed(t) => t.clone(),
                                Er::Typed(_) if imp => format!("<__T as {}>::{a}", n[a]),
                                Er::Typed(i) => format!("__A{i}"),
                            },
                            Shape::SelfT if param => "&dyn ::std::any::Any".to_string(),
                            Shape::SelfT => format!("::std::boxed::Box<dyn {me}>"),
                            Shape::Opt(x) => format!("::std::option::Option<{}>", go(x, "", er, n, imp, param, me)),
                            Shape::Vec(x) => format!("::std::vec::Vec<{}>", go(x, "", er, n, imp, param, me)),
                            Shape::Result(x, e) => format!("::std::result::Result<{}, {e}>", go(x, "", er, n, imp, param, me)),
                            Shape::Tuple(xs) => format!("({})", xs.iter().map(|(o, x)| go(x, o, er, n, imp, param, me)).collect::<Vec<_>>().join(", ")),
                            Shape::Dict(k, x) => format!("::std::collections::HashMap<{k}, {}>", go(x, "", er, n, imp, param, me)),
                            Shape::Unsupported => "()".to_string(),
                        }
                    }
                    go(s, orig, &er, &ow, imp, param, if imp { &tuse_impl } else { &tuse })
                };
                // a result converted from the requirement's (blanket impl)
                fn conv(s: &Shape, v: &str, er: &HashMap<String, Er>, n: &HashMap<String, String>, me: &str) -> String {
                    match s {
                        Shape::Plain | Shape::Unsupported => v.to_string(),
                        Shape::Assoc(a) => match &er[a] {
                            Er::Erased(_) => format!("<__T as {}>::__ts_erase_{a}({v})", n[a]),
                            Er::Typed(_) | Er::Fixed(_) => v.to_string(),
                        },
                        Shape::SelfT => format!("(::std::boxed::Box::new({v}) as ::std::boxed::Box<dyn {me}>)"),
                        Shape::Opt(x) | Shape::Result(x, _) => format!("{v}.map(|__x| {})", conv(x, "__x", er, n, me)),
                        Shape::Vec(x) => format!("{v}.into_iter().map(|__x| {}).collect::<::std::vec::Vec<_>>()", conv(x, "__x", er, n, me)),
                        Shape::Tuple(xs) => {
                            let names: Vec<String> = (0..xs.len()).map(|i| format!("__t{i}")).collect();
                            let parts: Vec<String> = xs.iter().zip(&names).map(|((_, x), nm)| conv(x, nm, er, n, me)).collect();
                            format!("{{ let ({}) = {v}; ({}) }}", names.join(", "), parts.join(", "))
                        }
                        Shape::Dict(_, x) => format!("{v}.into_iter().map(|(__k, __x)| (__k, {})).collect::<::std::collections::HashMap<_, _>>()", conv(x, "__x", er, n, me)),
                    }
                }
                // an argument converted back to the value's own types (blanket impl): an erased
                // associated type is downcast
                fn unconv(s: &Shape, v: &str, er: &HashMap<String, Er>, n: &HashMap<String, String>) -> String {
                    match s {
                        Shape::Assoc(a) if matches!(er[a], Er::Erased(_)) => format!(
                            "::std::clone::Clone::clone({v}.__ts_dyn_any().downcast_ref::<<__T as {o}>::{a}>().expect(\"an argument of another type for '{a}' of an opened 'any {o}'\"))",
                            o = n[a]
                        ),
                        Shape::SelfT => format!("::std::clone::Clone::clone({v}.downcast_ref::<__T>().expect(\"a value of another type for 'Self' of an opened existential\"))"),
                        Shape::Opt(x) => format!("{v}.map(|__y| {})", unconv(x, "__y", er, n)),
                        Shape::Vec(x) => format!("{v}.into_iter().map(|__y| {}).collect::<::std::vec::Vec<_>>()", unconv(x, "__y", er, n)),
                        Shape::Dict(_, x) => format!("{v}.into_iter().map(|(__k, __y)| (__k, {})).collect::<::std::collections::HashMap<_, _>>()", unconv(x, "__y", er, n)),
                        Shape::Tuple(xs) => {
                            let names: Vec<String> = (0..xs.len()).map(|i| format!("__u{i}")).collect();
                            let parts: Vec<String> = xs.iter().zip(&names).map(|((_, x), nm)| unconv(x, nm, er, n)).collect();
                            format!("{{ let ({}) = {v}; ({}) }}", names.join(", "), parts.join(", "))
                        }
                        _ => v.to_string(),
                    }
                }
                let mut tr_items = if info.class {
                    "fn __ts_dyn_as_any(&self) -> &dyn ::std::any::Any; ".to_string()
                } else {
                    format!(
                    "fn __ts_dyn_clone(&self) -> ::std::boxed::Box<dyn {tuse}>; fn __ts_dyn_as_any(&self) -> &dyn ::std::any::Any; fn __ts_dyn_to_any(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny>; "
                    )
                };
                let mut im_items = if info.class {
                    "fn __ts_dyn_as_any(&self) -> &dyn ::std::any::Any { self } ".to_string()
                } else {
                    format!(
                    "fn __ts_dyn_clone(&self) -> ::std::boxed::Box<dyn {tuse_impl}> {{ ::std::boxed::Box::new(::std::clone::Clone::clone(self)) }} \
                     fn __ts_dyn_as_any(&self) -> &dyn ::std::any::Any {{ self }} \
                     fn __ts_dyn_to_any(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny> {{ <__T as {n}>::__ts_to_any_value(self) }} "
                    )
                };
                if typed && info.class {
                    // (the same reference, as an `any P`)
                    tr_items.push_str(&format!("fn __ts_dyn_erase(self: ::std::rc::Rc<Self>) -> ::std::rc::Rc<dyn __TsDyn_{n}>; "));
                    im_items.push_str(&format!("fn __ts_dyn_erase(self: ::std::rc::Rc<Self>) -> ::std::rc::Rc<dyn __TsDyn_{n}> {{ self }} "));
                } else if typed {
                    tr_items.push_str(&format!("fn __ts_dyn_erase(&self) -> ::std::boxed::Box<dyn __TsDyn_{n}>; "));
                    im_items.push_str(&format!("fn __ts_dyn_erase(&self) -> ::std::boxed::Box<dyn __TsDyn_{n}> {{ ::std::boxed::Box::new(::std::clone::Clone::clone(self)) }} "));
                } else if !anames.is_empty() && !info.class {
                    // (`as? any P<Int>`: the value as an `any P<…>` of its own types, to downcast)
                    let own = format!("__TsDynC_{n}<{}>", anames.iter().map(|a| format!("<__T as {}>::{a}", ow[a])).collect::<Vec<_>>().join(", "));
                    tr_items.push_str("fn __ts_dyn_typed(&self) -> ::std::boxed::Box<dyn ::std::any::Any>; ");
                    im_items.push_str(&format!(
                        "fn __ts_dyn_typed(&self) -> ::std::boxed::Box<dyn ::std::any::Any> {{ <__T as {n}>::__ts_typed_value(self).unwrap_or_else(|| ::std::boxed::Box::new(::std::boxed::Box::new(::std::clone::Clone::clone(self)) as ::std::boxed::Box<dyn {own}>)) }} "
                    ));
                }
                if glue {
                    tr_items.push_str("fn __ts_dyn_conf(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>>; ");
                    im_items.push_str(&format!("fn __ts_dyn_conf(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> {{ <__T as {n}>::__ts_conforms(self, __p) }} "));
                }
                // (the standard protocols it refines)
                let mut std_impls = String::new();
                let bounds_ = if typed {
                    format!("<{}>", anames.iter().enumerate().map(|(i, a)| format!("__A{i}: {}", abounds.get(a).cloned().unwrap_or_else(|| "'static".into()))).collect::<Vec<_>>().join(", "))
                } else {
                    String::new()
                };
                if s_eq {
                    tr_items.push_str("fn __ts_dyn_eq(&self, __o: &dyn ::std::any::Any) -> bool; ");
                    im_items.push_str("fn __ts_dyn_eq(&self, __o: &dyn ::std::any::Any) -> bool { __o.downcast_ref::<__T>().is_some_and(|__o| <__T as ::std::cmp::PartialEq>::eq(self, __o)) } ");
                    std_impls.push_str(&format!("impl{bounds_} ::std::cmp::PartialEq for dyn {tuse} {{ fn eq(&self, __o: &Self) -> bool {{ self.__ts_dyn_eq(__o.__ts_dyn_as_any()) }} }}\n"));
                }
                if s_full_eq {
                    std_impls.push_str(&format!("impl{bounds_} ::std::cmp::Eq for dyn {tuse} {{}}\n"));
                }
                if s_hash {
                    tr_items.push_str("fn __ts_dyn_hash(&self) -> u64; ");
                    im_items.push_str("fn __ts_dyn_hash(&self) -> u64 { let mut __h = ::std::collections::hash_map::DefaultHasher::new(); <__T as ::std::hash::Hash>::hash(self, &mut __h); ::std::hash::Hasher::finish(&__h) } ");
                    std_impls.push_str(&format!("impl{bounds_} ::std::hash::Hash for dyn {tuse} {{ fn hash<__H: ::std::hash::Hasher>(&self, __h: &mut __H) {{ __h.write_u64(self.__ts_dyn_hash()) }} }}\n"));
                }
                if s_cmp {
                    tr_items.push_str("fn __ts_dyn_cmp(&self, __o: &dyn ::std::any::Any) -> ::std::option::Option<::std::cmp::Ordering>; ");
                    im_items.push_str("fn __ts_dyn_cmp(&self, __o: &dyn ::std::any::Any) -> ::std::option::Option<::std::cmp::Ordering> { __o.downcast_ref::<__T>().and_then(|__o| <__T as ::std::cmp::PartialOrd>::partial_cmp(self, __o)) } ");
                    std_impls.push_str(&format!("impl{bounds_} ::std::cmp::PartialOrd for dyn {tuse} {{ fn partial_cmp(&self, __o: &Self) -> ::std::option::Option<::std::cmp::Ordering> {{ self.__ts_dyn_cmp(__o.__ts_dyn_as_any()) }} }}\n"));
                }
                if s_desc || s_disp {
                    tr_items.push_str("fn __ts_dyn_describe(&self, __debug: bool) -> ::std::string::String; ");
                    let body = if s_desc {
                        "if __debug { <__T as ::rustyswift_rt::SwiftDescription>::debugDescription(self) } else { <__T as ::rustyswift_rt::SwiftDescription>::description(self) }"
                    } else {
                        "::std::string::ToString::to_string(self)"
                    };
                    im_items.push_str(&format!("fn __ts_dyn_describe(&self, __debug: bool) -> ::std::string::String {{ {body} }} "));
                    if s_desc {
                        std_impls.push_str(&format!(
                            "impl{bounds_} ::rustyswift_rt::SwiftDescription for dyn {tuse} {{ fn description(&self) -> ::std::string::String {{ self.__ts_dyn_describe(false) }} fn debugDescription(&self) -> ::std::string::String {{ self.__ts_dyn_describe(true) }} }}\n"
                        ));
                    }
                    if s_disp {
                        std_impls.push_str(&format!("impl{bounds_} ::std::fmt::Display for dyn {tuse} {{ fn fmt(&self, __f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {{ __f.write_str(&self.__ts_dyn_describe(false)) }} }}\n"));
                    }
                }
                // (printed as the value inside, which `Any` describes)
                if !s_desc && !info.class {
                    std_impls.push_str(&format!(
                        "impl{bounds_} ::rustyswift_rt::SwiftDescription for dyn {tuse} {{ fn description(&self) -> ::std::string::String {{ ::rustyswift_rt::SwiftDescription::description(&self.__ts_dyn_to_any()) }} fn debugDescription(&self) -> ::std::string::String {{ ::rustyswift_rt::SwiftDescription::debugDescription(&self.__ts_dyn_to_any()) }} }}\n"
                    ));
                }
                // (subscripts: through the value; an associated type in the index is erased and
                // downcast back, as for a member's parameter)
                let (boxed, me) = if info.class { (format!("dyn {tuse}"), "self") } else { (format!("::std::boxed::Box<dyn {tuse}>"), "(**self)") };
                let own = |t: &str| {
                    let mut t = t.replace("<Self as ", "<__T as ");
                    for a in &info.assoc {
                        t = t.replace(&format!("Self::{a}"), &format!("<__T as {}>::{a}", ow[a]));
                    }
                    t
                };
                for (k, (idx, v)) in subs_get.iter().enumerate() {
                    let (shape, ishape) = (classify(v, &info.assoc, n), classify(idx, &info.assoc, n));
                    if shape == Shape::Unsupported || !param_shape_ok(&ishape, false) {
                        continue;
                    }
                    let (tv, iv) = (sty(&shape, v, false, false), sty(&shape, v, true, false));
                    let (ti, ii) = (sty(&ishape, idx, false, true), sty(&ishape, idx, true, true));
                    tr_items.push_str(&format!("fn __ts_dyn_sub_get{k}(&self, __i: {ti}) -> {tv}; "));
                    let call = format!("<__T as ::rustyswift_rt::SubscriptGet<{}>>::ts_get(self, {})", own(idx), unconv(&ishape, "__i", &er, &ow));
                    im_items.push_str(&format!("fn __ts_dyn_sub_get{k}(&self, __i: {ii}) -> {iv} {{ {} }} ", conv(&shape, &call, &er, &ow, &tuse_impl)));
                    std_impls.push_str(&format!(
                        "impl{bounds_} ::rustyswift_rt::SubscriptGet<{ti}> for {boxed} {{ type Value = {tv}; fn ts_get(&self, __i: {ti}) -> {tv} {{ {me}.__ts_dyn_sub_get{k}(__i) }} }}\n"
                    ));
                }
                for (k, (idx, v)) in subs_set.iter().enumerate() {
                    let (shape, ishape) = (classify(v, &info.assoc, n), classify(idx, &info.assoc, n));
                    if !param_shape_ok(&shape, false) || !param_shape_ok(&ishape, false) {
                        continue;
                    }
                    let (tv, iv) = (sty(&shape, v, false, true), sty(&shape, v, true, true));
                    let (ti, ii) = (sty(&ishape, idx, false, true), sty(&ishape, idx, true, true));
                    tr_items.push_str(&format!("fn __ts_dyn_sub_set{k}(&mut self, __i: {ti}, __v: {tv}); "));
                    im_items.push_str(&format!(
                        "fn __ts_dyn_sub_set{k}(&mut self, __i: {ii}, __v: {iv}) {{ <__T as ::rustyswift_rt::SubscriptSet<{}, {}>>::ts_set(self, {}, {}) }} ",
                        own(idx),
                        own(v),
                        unconv(&ishape, "__i", &er, &ow),
                        unconv(&shape, "__v", &er, &ow)
                    ));
                    std_impls.push_str(&format!(
                        "impl{bounds_} ::rustyswift_rt::SubscriptSet<{ti}, {tv}> for {boxed} {{ fn ts_set(&mut self, __i: {ti}, __v: {tv}) {{ {me}.__ts_dyn_sub_set{k}(__i, __v) }} }}\n"
                    ));
                }
                src.push_str(&std_impls);
                let mut box_items = String::new();
                for m in &members {
                    let recv = if m.mutable { "&mut self" } else { "&self" };
                    let tparams: Vec<String> = m.params.iter().map(|(p, t, s)| format!("{p}: {}", sty(s, t, false, true))).collect();
                    let iparams: Vec<String> = m.params.iter().map(|(p, t, s)| format!("{p}: {}", sty(s, t, true, true))).collect();
                    let tret = m.ret.as_ref().map(|(t, s)| format!(" -> {}", sty(s, t, false, false))).unwrap_or_default();
                    let iret = m.ret.as_ref().map(|(t, s)| format!(" -> {}", sty(s, t, true, false))).unwrap_or_default();
                    let args: Vec<String> = m
                        .params
                        .iter()
                        .map(|(p, _, s)| unconv(s, p, &er, &ow))
                        .collect();
                    let call = if m.is_static {
                        format!("<__T as {}>::{}({})", m.owner, m.name, args.join(", "))
                    } else {
                        format!("<__T as {}>::{}(self{}{})", m.owner, m.name, if args.is_empty() { "" } else { ", " }, args.join(", "))
                    };
                    let body = match &m.ret {
                        Some((_, s)) => conv(s, &call, &er, &ow, &tuse_impl),
                        None => call,
                    };
                    if m.is_async {
                        // (a boxed future: `dyn` has no `async fn`)
                        let fut = |r: &str| format!(" -> ::std::pin::Pin<::std::boxed::Box<dyn ::std::future::Future<Output = {}> + '__a>>", r.trim_start_matches(" -> ").trim());
                        let (tr_r, im_r) = (fut(if tret.is_empty() { "()" } else { &tret }), fut(if iret.is_empty() { "()" } else { &iret }));
                        let recv_a = if m.mutable { "&'__a mut self" } else { "&'__a self" };
                        tr_items.push_str(&format!("fn __ts_dyn_{}<'__a>({recv_a}{}{}){tr_r}; ", m.name, if tparams.is_empty() { "" } else { ", " }, tparams.join(", ")));
                        let call = format!("<__T as {}>::{}(self{}{}).await", m.owner, m.name, if args.is_empty() { "" } else { ", " }, args.join(", "));
                        let body = match &m.ret {
                            Some((_, s)) => conv(s, &format!("({call})"), &er, &ow, &tuse_impl),
                            None => call,
                        };
                        im_items.push_str(&format!(
                            "fn __ts_dyn_{}<'__a>({recv_a}{}{}){im_r} {{ ::std::boxed::Box::pin(async move {{ {body} }}) }} ",
                            m.name,
                            if iparams.is_empty() { "" } else { ", " },
                            iparams.join(", ")
                        ));
                        continue;
                    }
                    tr_items.push_str(&format!("fn __ts_dyn_{}({recv}{}{}){tret}; ", m.name, if tparams.is_empty() { "" } else { ", " }, tparams.join(", ")));
                    im_items.push_str(&format!("fn __ts_dyn_{}({recv}{}{}){iret} {{ {body} }} ", m.name, if iparams.is_empty() { "" } else { ", " }, iparams.join(", ")));
                    let _ = &mut box_items;
                }
                // (an inherent method of the object, as for any other `any P`: a trait method would
                // be found ambiguously on the box, which implements both traits)
                let conforms_inh = if glue {
                    format!("#[doc(hidden)] #[allow(dead_code)] {pub_}fn __ts_dyn_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> {{ self.__ts_dyn_conf(__p) }}")
                } else {
                    String::new()
                };
                let bounds = if typed {
                    format!("<{}>", anames.iter().enumerate().map(|(i, a)| format!("__A{i}: {}", abounds.get(a).cloned().unwrap_or_else(|| "'static".into()))).collect::<Vec<_>>().join(", "))
                } else {
                    String::new()
                };
                if info.class {
                    src.push_str(&format!(
                        "#[doc(hidden)] #[allow(non_camel_case_types, dead_code, non_snake_case)] {pub_}trait {tdecl}: ::rustyswift_rt::ClassObject {{ {tr_items} }}\n\
                         impl<__T: {n} + 'static> {tuse_impl} for __T {blanket_where} {{ {im_items} }}\n\
                         impl{bounds} dyn {tuse} {{ #[doc(hidden)] #[allow(dead_code)] {pub_}fn __ts_dyn_any(&self) -> &dyn ::std::any::Any {{ self.__ts_dyn_as_any() }} {conforms_inh} }}\n"
                    ));
                    continue;
                }
                src.push_str(&format!(
                    "#[doc(hidden)] #[allow(non_camel_case_types, dead_code, non_snake_case)] {pub_}trait {tdecl} {{ {tr_items} }}\n\
                     impl<__T: {n} + ::std::clone::Clone + 'static> {tuse_impl} for __T {blanket_where} {{ {im_items} }}\n\
                     impl{bounds} ::std::clone::Clone for ::std::boxed::Box<dyn {tuse}> {{ fn clone(&self) -> Self {{ (**self).__ts_dyn_clone() }} }}\n\
                     impl{bounds} dyn {tuse} {{ #[doc(hidden)] #[allow(dead_code)] {pub_}fn __ts_dyn_any(&self) -> &dyn ::std::any::Any {{ self.__ts_dyn_as_any() }} {conforms_inh} }}\n"
                ));
            }
            // (each associated type's erasure, a hidden member of `P`, which each conformance
            // overrides with one that boxes a printable value as one)
            let mut erasers = vec![];
            for a in assoc.iter().filter(|a| ow[*a] == *n) {
                let Some(t) = erased_rust.get(a) else { continue };
                let eqf = match info.erased.get(a).map(|t| &t.kind) {
                    Some(TypeKind::Any(ps)) => self.std_eq_existential(ps),
                    _ => None,
                };
                // (the default, and each conformance's override, where the type is known)
                let (default, over) = if let Some(f) = eqf {
                    let b = Self::std_eq_value_src("__v", f);
                    (b.clone(), Some(b))
                } else if t.contains("SwiftAny") {
                    (
                        "::rustyswift_rt::ts_any(__v)".to_string(),
                        Some("#[allow(unused_imports)] use ::rustyswift_rt::{AnyBoxDescribed as _, AnyBoxPlain as _}; (&&::rustyswift_rt::AnyBoxer(__v, ::std::option::Option::None)).ts_any_box()".to_string()),
                    )
                } else {
                    (format!("(::std::boxed::Box::new(__v) as {t})"), None)
                };
                erasers.push((a.clone(), t.clone(), default, over));
            }
            erase_overrides.push((n.clone(), erasers.iter().filter_map(|(a, t, _, o)| o.clone().map(|o| (a.clone(), t.clone(), o))).collect()));
            let mut hidden = String::new();
            for (a, t, d, _) in &erasers {
                hidden.push_str(&format!("#[doc(hidden)] fn __ts_erase_{a}(__v: <Self as {n}>::{a}) -> {t} where Self: Sized {{ {d} }} "));
            }
            let conforms = if glue { format!("::std::option::Option::Some(|__x: &Self, __p: &str| <Self as {n}>::__ts_conforms(__x, __p))") } else { "::std::option::Option::None".to_string() };
            let to_any = format!(
                "#[doc(hidden)] fn __ts_to_any_value(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny> where Self: Sized + ::std::clone::Clone + 'static {{ #[allow(unused_imports)] use ::rustyswift_rt::{{AnyBoxDescribed as _, AnyBoxPlain as _}}; (&&::rustyswift_rt::AnyBoxer(::std::clone::Clone::clone(self), {conforms})).ts_any_box() }} "
            );
            // (a class's `any P` is its reference: to `Any` as any object)
            let to_any = if info.class { String::new() } else { to_any };
            hidden.push_str(&to_any);
            // (an `any P` boxed again, as a generic value: its own value's typed copy)
            if !anames.is_empty() {
                hidden.push_str("#[doc(hidden)] fn __ts_typed_value(&self) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> where Self: Sized { ::std::option::Option::None } ");
            }
            to_any_overrides.push((n.clone(), to_any));
            if glue && !tr.items.iter().any(|i| i.kind.ident().is_some_and(|x| x.name.as_str() == "__ts_conforms")) {
                hidden.push_str("#[doc(hidden)] fn __ts_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> where Self: 'static { ::std::option::Option::None } ");
            }
            let extra = parse_trait_items(self, &hidden, sp);
            // `impl P for Box<dyn __TsDyn_P>` (and `Box<dyn __TsDynC_P<…>>`), and the same for
            // each protocol it refines
            let members_by: HashMap<String, &Member> = members.iter().map(|m| (m.name.clone(), m)).collect();
            let mut forwards: HashMap<String, Vec<Box<r::AssocItem>>> = HashMap::default();
            for (o, t) in &chain {
                let o_pat = self.pat_exist.contains_key(o);
                for typed in [false, true] {
                    if typed && anames.is_empty() {
                        continue;
                    }
                    let gparams: Vec<String> = (0..anames.len()).map(|i| format!("__A{i}")).collect();
                    let (head, target) = if typed {
                        let ps: Vec<String> = anames.iter().enumerate().map(|(i, a)| format!("__A{i}: {}", abounds.get(a).cloned().unwrap_or_else(|| "'static".into()))).collect();
                        let target = if info.class { format!("dyn __TsDynC_{n}<{}>", gparams.join(", ")) } else { format!("::std::boxed::Box<dyn __TsDynC_{n}<{}>>", gparams.join(", ")) };
                        (format!("impl<{}>", ps.join(", ")), target)
                    } else {
                        ("impl".to_string(), if info.class { format!("dyn __TsDyn_{n}") } else { format!("::std::boxed::Box<dyn __TsDyn_{n}>") })
                    };
                    let mut body = String::new();
                    for a in assoc.iter().filter(|a| ow[*a] == *o) {
                        let t = match anames.iter().position(|x| x == a) {
                            Some(i) if typed => format!("__A{i}"),
                            _ => erased_rust.get(a).cloned().unwrap_or_default(),
                        };
                        body.push_str(&format!("type {a} = {t}; "));
                        if !(typed && anames.contains(a)) && erased_rust.contains_key(a) && !info.fixed.contains_key(a) {
                            body.push_str(&format!("fn __ts_erase_{a}(__v: <Self as {o}>::{a}) -> {t} {{ __v }} "));
                        }
                    }
                    if o_pat && !info.class {
                        body.push_str("fn __ts_to_any_value(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny> { (**self).__ts_dyn_to_any() } ");
                        if glue {
                            body.push_str("fn __ts_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> { (**self).__ts_dyn_conf(__p) } ");
                        }
                    } else if o_pat && glue {
                        body.push_str("fn __ts_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> { self.__ts_dyn_conf(__p) } ");
                    }
                    if o == n && !anames.is_empty() && !info.class {
                        body.push_str(if typed {
                            "fn __ts_typed_value(&self) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> { ::std::option::Option::Some(::std::boxed::Box::new(::std::clone::Clone::clone(self))) } "
                        } else {
                            "fn __ts_typed_value(&self) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> { ::std::option::Option::Some((**self).__ts_dyn_typed()) } "
                        });
                    }
                    src.push_str(&format!("#[allow(non_snake_case)] {head} {o} for {target} {{ {body} }}\n"));
                }
                // the forwarding members
                for ai in &t.items {
                    let r::AssocItemKind::Fn(f) = &ai.kind else { continue };
                    let name = f.ident.name.to_string();
                    if name.starts_with("__ts_") && !members_by.contains_key(&name) {
                        continue;
                    }
                    let mut g = f.clone();
                    let body = if let Some(m) = members_by.get(&name) {
                        let args: Vec<String> = m
                            .params
                            .iter()
                            .zip(&m.gens)
                            .map(|((p, _, s), g)| match g {
                                Some(0) => format!("::rustyswift_rt::ts_any({p})"),
                                Some(1) => format!("{p}.into_iter().map(::rustyswift_rt::ts_any).collect::<::std::vec::Vec<_>>()"),
                                Some(_) => format!("{p}.map(::rustyswift_rt::ts_any)"),
                                None if *s == Shape::SelfT => format!("(*{p}).__ts_dyn_as_any()"),
                                None => p.clone(),
                            })
                            .collect();
                        let recv = if m.is_static {
                            "(*::rustyswift_rt::ts_opened::<Self>())"
                        } else if info.class {
                            "self"
                        } else {
                            "(**self)"
                        };
                        format!("{recv}.__ts_dyn_{name}({}){}", args.join(", "), if m.is_async { ".await" } else { "" })
                    } else if f.body.is_some() && (statics.contains(&name) || !f.generics.where_clause.predicates.is_empty()) {
                        continue;
                    } else if info.class && self.class_self_reqs.get(o).is_some_and(|v| v.iter().any(|q| q.name == name)) {
                        // (`where Self: Sized`, never met by the `dyn` type: `class_self.rs`)
                        continue;
                    } else {
                        format!("::std::unreachable!(\"rustyswift: '{name}' of an opened 'any {n}'\")")
                    };
                    let Some(e) = parse_expr_src(self, &body, sp) else { continue };
                    g.body = Some(self.rb.block_of_expr(e));
                    forwards.entry(o.clone()).or_default().push(self.rb.assoc(r::AssocItemKind::Fn(g), false, sp));
                }
            }
            for it in items.iter_mut() {
                if let r::ItemKind::Trait(t) = &mut it.kind
                    && t.ident.name.as_str() == n
                {
                    t.items.extend(extra.clone());
                }
            }
            let parsed = crate::tokens::parse_items(&self.sess.psess, &std::mem::take(&mut src), sp);
            if parsed.is_empty() {
                self.err(Span::DUMMY, format!("internal error: could not build 'any {n}'"));
            }
            for mut it in parsed {
                if let r::ItemKind::Impl(im) = &mut it.kind
                    && let Some(tn) = im.of_trait.as_ref().and_then(|t| t.trait_ref.path.segments.last()).map(|s| s.ident.name.to_string())
                    && let Some(fw) = forwards.get(&tn)
                {
                    im.items.extend(fw.iter().cloned());
                }
                items.push(it);
            }
        }
        // each conformance's erasure of a printable associated type
        for (n, erasers) in erase_overrides {
            let mut s = String::new();
            for (a, t, body) in &erasers {
                s.push_str(&format!("#[doc(hidden)] fn __ts_erase_{a}(__v: <Self as {n}>::{a}) -> {t} {{ {body} }} "));
            }
            // (a class is no `Clone`: its own `__ts_to_any_value` is the default's)
            let over_class = parse_trait_items(self, &s, sp);
            let to_any = to_any_overrides.iter().find(|(m, _)| *m == n).map(|(_, t)| t.clone()).unwrap_or_default();
            let over = parse_trait_items(self, &(to_any + &s), sp);
            for it in items.iter_mut() {
                let r::ItemKind::Impl(im) = &mut it.kind else { continue };
                let Some(tr) = &im.of_trait else { continue };
                if !tr.trait_ref.path.segments.last().is_some_and(|s| s.ident.name.as_str() == n) {
                    continue;
                }
                let r::TyKind::Path(None, p) = &im.self_ty.kind else { continue };
                if p.segments.iter().any(|s| s.ident.name.as_str() == "Box") {
                    continue;
                }
                let class = p.segments.len() == 1 && self.is_class(p.segments[0].ident.name.as_str());
                im.items.extend(if class { &over_class } else { &over }.iter().cloned());
            }
        }
    }
}

/// The items of a trait written as source (`trait X { … }`).
fn parse_trait_items(cx: &Lcx<'_>, body: &str, sp: rustc_span::Span) -> Vec<Box<r::AssocItem>> {
    match crate::tokens::parse_items(&cx.sess.psess, &format!("trait __X {{ {body} }}"), sp).pop().map(|i| i.kind) {
        Some(r::ItemKind::Trait(t)) => t.items.into_iter().collect(),
        _ => vec![],
    }
}

/// A compiler-written Rust expression.
pub(super) fn parse_expr_src(cx: &Lcx<'_>, src: &str, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
    let item = crate::tokens::parse_items(&cx.sess.psess, &format!("fn __ts_glue() {{ {src} }}"), sp).pop()?;
    let r::ItemKind::Fn(f) = item.kind else { return None };
    let stmt = f.body?.stmts.pop()?;
    match stmt.kind {
        r::StmtKind::Expr(e) => Some(e),
        _ => None,
    }
}

/// A result type with `Self` or an associated type in a position `any P` erases it in: the type
/// itself, or an Optional, an Array, a tuple or a dictionary's values of such types.
fn erasable_result(t: &Type, erased: &[String]) -> bool {
    match &t.kind {
        TypeKind::SelfType => true,
        TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && erased.contains(&segs[0].name.name) => true,
        TypeKind::Path(segs) if segs.len() == 2 && segs[0].name.name == "Self" && erased.contains(&segs[1].name.name) => true,
        TypeKind::Optional(x) | TypeKind::Array(x) => erasable_result(x, erased),
        TypeKind::Dictionary(k, v) => !super::mentions_self(k) && !names_in(k, erased) && erasable_result(v, erased),
        TypeKind::Tuple(xs, _) if xs.len() >= 2 => xs.iter().all(|x| erasable_result(x, erased)),
        _ => !super::mentions_self(t) && !names_in(t, erased),
    }
}

/// Does `t` name one of `names` (anywhere, an `any`/`some` included)?
fn names_in(t: &Type, names: &[String]) -> bool {
    match &t.kind {
        TypeKind::Path(segs) => segs.iter().any(|s| names.contains(&s.name.name) || s.generic_args.iter().any(|a| names_in(a, names))),
        TypeKind::Array(e) | TypeKind::Optional(e) | TypeKind::Suppressed(e) => names_in(e, names),
        TypeKind::Dictionary(k, v) => names_in(k, names) || names_in(v, names),
        TypeKind::Tuple(ts, _) | TypeKind::Some(ts) | TypeKind::Any(ts) | TypeKind::Composition(ts) => ts.iter().any(|t| names_in(t, names)),
        TypeKind::Function { params, ret, .. } => params.iter().any(|t| names_in(t, names)) || names_in(ret, names),
        _ => false,
    }
}
