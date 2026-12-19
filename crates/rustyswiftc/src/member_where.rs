//! A member's own `where` clause on its type's parameters (SE-0267):
//! `struct Pair<First, Second> { func same() -> Bool where First == Second, First: Equatable }`,
//! `extension Array { func sum() -> Int where Element == Int }`,
//! `subscript(i: Int) -> First where First == Second`, `init(both: First) where First == Second`.
//!
//! Rust has no equality bound, and a subscript is reached through the runtime's
//! `SubscriptGet` impl, which cannot carry a bound of one accessor. So such a member moves into an
//! extension of its type that carries the requirements, as if it had been written
//! `extension Pair where First == Second, First: Equatable { func same() -> Bool }`; the
//! constrained-extension path then lowers it (`same_type.rs` puts `First` for `Second`, the
//! lowering implements it for `Pair<First, First>` only). The requirements that mention the
//! member's own generic parameters stay on it.
//!
//! A conformance bound alone (`func f() where First: Hashable` on a method or initializer)
//! needs no move: it is a Rust `where` clause on the method.

use rustyswift_syntax::ast::*;

use rustyswift_syntax::Diagnostic;

use crate::fx::HashMap;
use crate::index::mentions_any;
use crate::module::Unit;

/// The `@_bodyInit` marker on a struct whose own body declared an initializer that moved to an
/// extension: the struct still has no memberwise initializer, as in Swift.
pub const BODY_INIT_ATTR: &str = "_bodyInit";

pub fn hoist(units: &mut [Unit], externals: &mut [Unit]) -> Vec<Diagnostic> {
    let mut diags = check_witnesses(units, externals);
    // a class's initializer sets its storage in the class: it cannot move
    for u in units.iter() {
        for it in &u.file.items {
            let ItemKind::Class(c) = &it.kind else { continue };
            for m in &c.members {
                if let ItemKind::Init(i) = &m.kind
                    && let Some(Requirement::SameType(a, _)) = i.generics.where_clause.iter().find(|r| matches!(r, Requirement::SameType(..)) && is_outer(r, &i.generics.params.iter().map(|p| p.name.name.clone()).collect::<Vec<_>>()))
                {
                    diags.push(
                        Diagnostic::error(a.span, "an initializer of a class with a same-type `where` clause on the class's parameters is not supported yet")
                            .with_note("a method can have one (`func f() where T == Int`); a struct's initializer can too"),
                    );
                }
            }
        }
    }
    for u in units.iter_mut().chain(externals.iter_mut()) {
        let mut i = 0;
        while i < u.file.items.len() {
            let moved = hoist_from(&mut u.file.items[i]);
            let n = moved.len();
            for (k, it) in moved.into_iter().enumerate() {
                u.file.items.insert(i + 1 + k, it);
            }
            i += 1 + n;
        }
    }
    diags
}

/// A protocol requirement cannot be satisfied by a member with its own `where` clause on the
/// type's parameters, as in Swift: `struct S<T>: P { func g() where T: Equatable }` is "type
/// `S<T>` does not conform to protocol `P`" (unless the protocol has a default for it).
fn check_witnesses(units: &[Unit], externals: &[Unit]) -> Vec<Diagnostic> {
    let items = || units.iter().chain(externals.iter()).flat_map(|u| u.file.items.iter());
    // protocol → (its requirements, the protocols it refines)
    let mut protocols: HashMap<String, (Vec<String>, Vec<String>)> = HashMap::default();
    // the requirements a protocol extension implements by default
    let mut defaults: HashMap<String, Vec<String>> = HashMap::default();
    // a type's conformances declared by unconstrained extensions
    let mut ext_conformances: HashMap<String, Vec<String>> = HashMap::default();
    for it in items() {
        match &it.kind {
            ItemKind::Protocol(p) => {
                let reqs = p.members.iter().filter_map(member_key).collect();
                let parents = p.inherits.iter().filter_map(head_name).collect();
                protocols.insert(p.name.name.clone(), (reqs, parents));
            }
            ItemKind::Extension(x) if x.where_clause.is_empty() => {
                if let Some(n) = head_name(&x.ty) {
                    defaults.entry(n.clone()).or_default().extend(x.members.iter().filter_map(member_key));
                    ext_conformances.entry(n).or_default().extend(x.inherits.iter().filter_map(head_name));
                }
            }
            _ => {}
        }
    }
    let mut diags = vec![];
    for it in items() {
        let (name, generics, inherits, members) = match &it.kind {
            ItemKind::Struct(s) | ItemKind::Class(s) => (&s.name, &s.generics, &s.inherits, &s.members),
            ItemKind::Enum(e) => (&e.name, &e.generics, &e.inherits, &e.members),
            _ => continue,
        };
        if generics.params.is_empty() {
            continue;
        }
        // the protocols the type conforms to, with the ones they refine
        let mut conforms: Vec<String> = inherits.iter().filter_map(head_name).collect();
        conforms.extend(ext_conformances.get(&name.name).into_iter().flatten().cloned());
        let mut i = 0;
        while i < conforms.len() {
            if let Some((_, parents)) = protocols.get(&conforms[i]) {
                for p in parents {
                    if !conforms.contains(p) {
                        conforms.push(p.clone());
                    }
                }
            }
            i += 1;
        }
        let shown = format!("{}<{}>", name.name, generics.params.iter().map(|p| p.name.name.as_str()).collect::<Vec<_>>().join(", "));
        for m in members {
            let Some(key) = member_key(m) else { continue };
            let g = match &m.kind {
                ItemKind::Func(f) => &f.generics,
                ItemKind::Init(f) => &f.generics,
                ItemKind::Subscript(s) => &s.generics,
                _ => continue,
            };
            let own: Vec<String> = g.params.iter().map(|p| p.name.name.clone()).collect();
            let Some(req) = g.where_clause.iter().find(|r| is_outer(r, &own)) else { continue };
            let Some(proto) = conforms.iter().find(|p| {
                protocols.get(*p).is_some_and(|(reqs, _)| reqs.contains(&key)) && !defaults.get(*p).is_some_and(|d| d.contains(&key))
            }) else {
                continue;
            };
            let would = match req {
                Requirement::SameType(a, b) => format!("`{}` was the same type as `{}`", show(a), show(b)),
                Requirement::Conforms(t, ps) => format!("`{}` conformed to `{}`", show(t), ps.iter().map(show).collect::<Vec<_>>().join(" & ")),
            };
            diags.push(
                Diagnostic::error(m.span, format!("type `{shown}` does not conform to protocol `{proto}`"))
                    .with_note(format!("`{key}` would satisfy the requirement if {would}; a protocol requirement cannot be met by a member with its own `where` clause")),
            );
        }
    }
    diags
}

/// `func f(x:)` → `f(x:)`, `init(both:)`, `subscript(_:)`, a property by its name.
fn member_key(m: &Item) -> Option<String> {
    let labels = |ps: &[Param]| ps.iter().map(|p| format!("{}:", p.label.as_ref().map_or("_", |l| l.name.as_str()))).collect::<String>();
    match &m.kind {
        ItemKind::Func(f) => Some(format!("{}({})", f.name.name, labels(&f.params))),
        ItemKind::Init(f) => Some(format!("init({})", labels(&f.params))),
        ItemKind::Subscript(s) => Some(format!("subscript({})", labels(&s.params))),
        _ => None,
    }
}

fn head_name(t: &Type) -> Option<String> {
    match &t.kind {
        TypeKind::Path(segs) => segs.last().map(|s| s.name.name.clone()),
        _ => None,
    }
}

/// A type as written, for a message (`First`, `T.Element`, `[Int]`).
fn show(t: &Type) -> String {
    match &t.kind {
        TypeKind::Path(segs) => segs
            .iter()
            .map(|s| if s.generic_args.is_empty() { s.name.name.clone() } else { format!("{}<{}>", s.name.name, s.generic_args.iter().map(show).collect::<Vec<_>>().join(", ")) })
            .collect::<Vec<_>>()
            .join("."),
        TypeKind::SelfType => "Self".into(),
        TypeKind::Array(e) => format!("[{}]", show(e)),
        TypeKind::Optional(e) => format!("{}?", show(e)),
        TypeKind::Dictionary(k, v) => format!("[{}: {}]", show(k), show(v)),
        _ => "_".into(),
    }
}

/// A requirement on the context's parameters: it mentions none of the member's own.
fn is_outer(r: &Requirement, own: &[String]) -> bool {
    match r {
        Requirement::Conforms(t, ps) => !mentions_any(t, own) && !ps.iter().any(|p| mentions_any(p, own)),
        Requirement::SameType(a, b) => !mentions_any(a, own) && !mentions_any(b, own),
    }
}

/// The extensions holding the members of `it` that move.
fn hoist_from(it: &mut Item) -> Vec<Item> {
    let span = it.span;
    let is_struct = matches!(it.kind, ItemKind::Struct(_));
    let is_class = matches!(it.kind, ItemKind::Class(_));
    let (ty, members, ext_where, ext_vis): (Type, &mut Vec<Item>, Vec<Requirement>, Visibility) = match &mut it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) if !s.generics.params.is_empty() => (path_ty(&s.name), &mut s.members, vec![], Visibility::Internal),
        ItemKind::Enum(e) if !e.generics.params.is_empty() => (path_ty(&e.name), &mut e.members, vec![], Visibility::Internal),
        // (a protocol's extension too: `extension Sequence { func sum() -> Int where Element == Int }`)
        ItemKind::Extension(x) => (x.ty.clone(), &mut x.members, x.where_clause.clone(), it.vis),
        _ => return vec![],
    };
    let mut out = vec![];
    let mut moved_init = false;
    let mut k = 0;
    while k < members.len() {
        // a class's designated initializer stays in the class (its storage is set there)
        let Some(reqs) = outer_requirements(&mut members[k], is_class) else {
            k += 1;
            continue;
        };
        let m = members.remove(k);
        moved_init |= matches!(m.kind, ItemKind::Init(_));
        let mut where_clause = ext_where.clone();
        where_clause.extend(reqs);
        let ext = ExtensionDecl { ty: ty.clone(), inherits: vec![], where_clause, members: vec![m] };
        out.push(Item { attrs: vec![], vis: ext_vis, mods: Modifiers::default(), kind: ItemKind::Extension(ext), span });
    }
    if moved_init && is_struct {
        it.attrs.push(Attribute { name: Ident { name: BODY_INIT_ATTR.into(), span }, path: vec![Ident { name: BODY_INIT_ATTR.into(), span }], args: vec![], meta: None, call_args: None, generic_args: vec![], span });
    }
    out
}

/// The requirements of a member on its context's parameters, taken off the member, when they
/// make it move: a same-type requirement (`First == Second`, `Element == Int`), or any
/// requirement of a subscript. `None` leaves the member as it is.
fn outer_requirements(m: &mut Item, is_class: bool) -> Option<Vec<Requirement>> {
    let (g, subscript) = match &mut m.kind {
        ItemKind::Func(f) => (&mut f.generics, false),
        ItemKind::Init(f) if !is_class => (&mut f.generics, false),
        ItemKind::Subscript(s) => (&mut s.generics, true),
        _ => return None,
    };
    let own: Vec<String> = g.params.iter().map(|p| p.name.name.clone()).collect();
    let outer = |r: &Requirement| is_outer(r, &own);
    let moves = g.where_clause.iter().any(|r| outer(r) && (subscript || matches!(r, Requirement::SameType(..))));
    if !moves {
        return None;
    }
    let (out, keep): (Vec<Requirement>, Vec<Requirement>) = std::mem::take(&mut g.where_clause).into_iter().partition(outer);
    g.where_clause = keep;
    Some(out)
}

fn path_ty(name: &Ident) -> Type {
    Type { kind: TypeKind::Path(vec![PathSegment { name: name.clone(), generic_args: vec![] }]), span: name.span }
}
