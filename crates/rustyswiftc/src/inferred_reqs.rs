//! Requirements Swift infers from a function's signature.
//!
//! `func count<K, V>(_ d: [K: V])` uses `K` as a Dictionary key, so Swift infers `K: Hashable`
//! (a `Set<T>` element likewise). A parameter used as the argument of a generic type of the
//! program's own takes that type's bounds: `func top<A, B>(_ ps: [Pair<A, B>])` with
//! `struct Pair<A: Comparable, B>` has `A: Comparable`. The pass adds those bounds to the generic
//! parameter, so the lowering sees the same requirements it would see written out.

use rustyswift_syntax::ast::*;

use crate::fx::HashMap;
use crate::module::Unit;

/// A generic type's parameters' written bounds (by position), by the type's name.
type TypeBounds = HashMap<String, Vec<Vec<Type>>>;

pub fn infer(units: &mut [Unit], externals: &mut [Unit]) {
    implied_conformances(units, externals);
    let mut types = TypeBounds::default();
    for u in units.iter().chain(externals.iter()) {
        u.file.items.iter().for_each(|i| collect_types(i, &mut types));
    }
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for item in &mut u.file.items {
            item_reqs(item, &types);
        }
    }
}

fn collect_types(item: &Item, out: &mut TypeBounds) {
    let (name, g, members) = match &item.kind {
        ItemKind::Struct(d) | ItemKind::Class(d) => (&d.name, &d.generics, &d.members),
        ItemKind::Enum(d) => (&d.name, &d.generics, &d.members),
        _ => return,
    };
    if g.params.iter().any(|p| !p.bounds.is_empty()) {
        let bounds = g.params.iter().map(|p| p.bounds.iter().filter(|b| single(b).is_some()).cloned().collect()).collect();
        // (two types of one name in different scopes: neither is used)
        if out.insert(name.name.clone(), bounds).is_some() {
            out.insert(name.name.clone(), vec![]);
        }
    }
    members.iter().for_each(|m| collect_types(m, out));
}

fn item_reqs(item: &mut Item, types: &TypeBounds) {
    match &mut item.kind {
        ItemKind::Func(f) => {
            let tys: Vec<&Type> = f.params.iter().map(|p| &p.ty).chain(f.ret.as_ref()).collect();
            let hashed = hashed_params(&f.generics, &tys);
            let inherited = inherited_bounds(&f.generics, &tys, types);
            add_hashable(&mut f.generics, &hashed);
            add_bounds(&mut f.generics, inherited);
        }
        ItemKind::Init(i) => {
            let tys: Vec<&Type> = i.params.iter().map(|p| &p.ty).collect();
            let hashed = hashed_params(&i.generics, &tys);
            let inherited = inherited_bounds(&i.generics, &tys, types);
            add_hashable(&mut i.generics, &hashed);
            add_bounds(&mut i.generics, inherited);
        }
        ItemKind::Struct(d) | ItemKind::Class(d) => d.members.iter_mut().for_each(|m| item_reqs(m, types)),
        ItemKind::Enum(d) => d.members.iter_mut().for_each(|m| item_reqs(m, types)),
        ItemKind::Extension(d) => d.members.iter_mut().for_each(|m| item_reqs(m, types)),
        _ => {}
    }
}

/// The bounds `g`'s parameters take from the generic types whose arguments they are in `tys`.
fn inherited_bounds(g: &Generics, tys: &[&Type], types: &TypeBounds) -> Vec<(String, Type)> {
    if g.params.is_empty() || types.is_empty() {
        return vec![];
    }
    let mut out = vec![];
    for t in tys {
        bound_uses(t, types, &mut out);
    }
    out.retain(|(n, _)| g.params.iter().any(|p| &p.name.name == n));
    out
}

fn bound_uses(t: &Type, types: &TypeBounds, out: &mut Vec<(String, Type)>) {
    match &t.kind {
        TypeKind::Path(segs) => {
            for s in segs {
                if let Some(bs) = types.get(&s.name.name)
                    && bs.len() == s.generic_args.len()
                {
                    for (a, b) in s.generic_args.iter().zip(bs) {
                        if let Some(n) = single(a) {
                            out.extend(b.iter().map(|b| (n.to_string(), b.clone())));
                        }
                    }
                }
                s.generic_args.iter().for_each(|a| bound_uses(a, types, out));
            }
        }
        TypeKind::Dictionary(k, v) => {
            bound_uses(k, types, out);
            bound_uses(v, types, out);
        }
        TypeKind::Array(e) | TypeKind::Optional(e) => bound_uses(e, types, out),
        TypeKind::Tuple(ts, _) => ts.iter().for_each(|t| bound_uses(t, types, out)),
        TypeKind::Function { params, ret, .. } => {
            params.iter().for_each(|t| bound_uses(t, types, out));
            bound_uses(ret, types, out);
        }
        _ => {}
    }
}

/// Adds each `(param, bound)` the parameter (or a `where` requirement on it) doesn't name yet.
fn add_bounds(g: &mut Generics, bounds: Vec<(String, Type)>) {
    for (n, b) in bounds {
        let Some(bn) = single(&b).map(str::to_string) else { continue };
        let in_where = g.where_clause.iter().any(|r| matches!(r, Requirement::Conforms(t, bs) if single(t) == Some(n.as_str()) && bs.iter().any(|x| single(x) == Some(bn.as_str()))));
        if let Some(p) = g.params.iter_mut().find(|p| p.name.name == n)
            && !in_where
            && !p.bounds.iter().any(|x| single(x) == Some(bn.as_str()))
        {
            p.bounds.push(b);
        }
    }
}

/// The generic parameters `g` declares that `tys` use as a Dictionary key or a Set element, and
/// that are not already `Hashable` by a written bound or `where` requirement.
fn hashed_params(g: &Generics, tys: &[&Type]) -> Vec<String> {
    if g.params.is_empty() {
        return vec![];
    }
    let mut used = vec![];
    for t in tys {
        hashed_uses(t, &mut used);
    }
    g.params
        .iter()
        .filter(|p| used.contains(&p.name.name))
        .filter(|p| !p.bounds.iter().any(names_hashable))
        .filter(|p| {
            !g.where_clause.iter().any(|r| {
                matches!(r, Requirement::Conforms(t, bs) if single(t) == Some(p.name.name.as_str()) && bs.iter().any(names_hashable))
            })
        })
        .map(|p| p.name.name.clone())
        .collect()
}

fn add_hashable(g: &mut Generics, names: &[String]) {
    for p in &mut g.params {
        if names.contains(&p.name.name) {
            let span = p.name.span;
            p.bounds.push(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Hashable".into(), span }, generic_args: vec![] }]), span });
        }
    }
}

fn names_hashable(t: &Type) -> bool {
    single(t) == Some("Hashable")
}

/// A plain one-segment name (`K`), without generic arguments.
fn single(t: &Type) -> Option<&str> {
    match &t.kind {
        TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() => Some(segs[0].name.name.as_str()),
        _ => None,
    }
}

/// Names used directly as a Dictionary key or a Set element anywhere in `t`.
fn hashed_uses(t: &Type, out: &mut Vec<String>) {
    match &t.kind {
        TypeKind::Dictionary(k, v) => {
            out.extend(single(k).map(str::to_string));
            hashed_uses(k, out);
            hashed_uses(v, out);
        }
        TypeKind::Path(segs) => {
            for s in segs {
                if matches!(s.name.name.as_str(), "Set" | "Dictionary") && let Some(k) = s.generic_args.first() {
                    out.extend(single(k).map(str::to_string));
                }
                s.generic_args.iter().for_each(|a| hashed_uses(a, out));
            }
        }
        TypeKind::Array(e) | TypeKind::Optional(e) => hashed_uses(e, out),
        TypeKind::Tuple(ts, _) => ts.iter().for_each(|t| hashed_uses(t, out)),
        TypeKind::Function { params, ret, .. } => {
            params.iter().for_each(|t| hashed_uses(t, out));
            hashed_uses(ret, out);
        }
        _ => {}
    }
}

/// A conformance to `LosslessStringConvertible` (which refines `CustomStringConvertible`) is a
/// conformance to `CustomStringConvertible` too, when the type doesn't state that one anywhere.
fn implied_conformances(units: &mut [Unit], externals: &mut [Unit]) {
    // (the core library declares `LosslessStringConvertible`; the program's or a library's own
    // protocol of that name is just that protocol)
    let is_core = |u: &Unit| u.path.file_stem().and_then(|s| s.to_str()).is_some_and(|s| s.contains(crate::stdlib_core::CRATE));
    let all = || units.iter().chain(externals.iter());
    let declares = |name: &str, protocols_only: bool| {
        all().filter(|u| !is_core(u)).flat_map(|u| u.file.items.iter()).any(|i| match &i.kind {
            ItemKind::Protocol(p) => p.name.name == name,
            ItemKind::Struct(d) | ItemKind::Class(d) if !protocols_only => d.name.name == name,
            ItemKind::Enum(d) if !protocols_only => d.name.name == name,
            _ => false,
        })
    };
    if declares("LosslessStringConvertible", true) || declares("CustomStringConvertible", false) {
        return;
    }
    // a type is known by its name, and by its file when it is `private` there (two files'
    // private `Foo`s are different types)
    let private_names = |u: &Unit| -> Vec<String> {
        u.file
            .items
            .iter()
            .filter(|i| matches!(i.vis, Visibility::Private | Visibility::FilePrivate))
            .filter_map(|i| match &i.kind {
                ItemKind::Struct(d) | ItemKind::Class(d) => Some(d.name.name.clone()),
                ItemKind::Enum(d) => Some(d.name.name.clone()),
                _ => None,
            })
            .collect()
    };
    let key = |ui: usize, private: &[String], name: String| if private.contains(&name) { (Some(ui), name) } else { (None, name) };
    let stated = |i: &Item| -> Option<(String, bool, bool)> {
        let (name, inherits) = match &i.kind {
            ItemKind::Struct(d) | ItemKind::Class(d) => (d.name.name.clone(), &d.inherits),
            ItemKind::Enum(d) => (d.name.name.clone(), &d.inherits),
            ItemKind::Extension(d) => (single(&d.ty)?.to_string(), &d.inherits),
            _ => return None,
        };
        let has = |p: &str| inherits.iter().any(|t| single(t) == Some(p));
        Some((name, has("LosslessStringConvertible"), has("CustomStringConvertible")))
    };
    let mut lossless = vec![];
    let mut described = vec![];
    for (ui, u) in all().enumerate() {
        let private = private_names(u);
        for i in &u.file.items {
            let Some((name, l, d)) = stated(i) else { continue };
            if l {
                lossless.push(key(ui, &private, name.clone()));
            }
            if d {
                described.push(key(ui, &private, name));
            }
        }
    }
    lossless.retain(|k| !described.contains(k));
    if lossless.is_empty() {
        return;
    }
    for (ui, u) in units.iter_mut().chain(externals.iter_mut()).enumerate() {
        let private = private_names(u);
        for i in &mut u.file.items {
            let name = match &i.kind {
                ItemKind::Struct(d) | ItemKind::Class(d) => d.name.name.clone(),
                ItemKind::Enum(d) => d.name.name.clone(),
                ItemKind::Extension(d) => match single(&d.ty) {
                    Some(n) => n.to_string(),
                    None => continue,
                },
                _ => continue,
            };
            let k = key(ui, &private, name);
            let inherits = match &mut i.kind {
                ItemKind::Struct(d) | ItemKind::Class(d) => &mut d.inherits,
                ItemKind::Enum(d) => &mut d.inherits,
                ItemKind::Extension(d) => &mut d.inherits,
                _ => continue,
            };
            if let Some(at) = inherits.iter().position(|t| single(t) == Some("LosslessStringConvertible"))
                && let Some(pos) = lossless.iter().position(|x| x == &k)
            {
                lossless.remove(pos);
                let span = inherits[at].span;
                inherits.push(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "CustomStringConvertible".into(), span }, generic_args: vec![] }]), span });
            }
        }
    }
}
