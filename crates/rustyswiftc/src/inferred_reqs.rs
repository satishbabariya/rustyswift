//! Requirements Swift infers from a function's signature.
//!
//! `func count<K, V>(_ d: [K: V])` uses `K` as a Dictionary key, so Swift infers `K: Hashable`
//! (a `Set<T>` element likewise). The pass adds that bound to the generic parameter, so the
//! lowering sees the same requirement it would see written out.

use rustyswift_syntax::ast::*;

use crate::module::Unit;

pub fn infer(units: &mut [Unit], externals: &mut [Unit]) {
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for item in &mut u.file.items {
            item_reqs(item);
        }
    }
}

fn item_reqs(item: &mut Item) {
    match &mut item.kind {
        ItemKind::Func(f) => {
            let tys: Vec<&Type> = f.params.iter().map(|p| &p.ty).chain(f.ret.as_ref()).collect();
            let hashed = hashed_params(&f.generics, &tys);
            add_hashable(&mut f.generics, &hashed);
        }
        ItemKind::Init(i) => {
            let tys: Vec<&Type> = i.params.iter().map(|p| &p.ty).collect();
            let hashed = hashed_params(&i.generics, &tys);
            add_hashable(&mut i.generics, &hashed);
        }
        ItemKind::Struct(d) | ItemKind::Class(d) => d.members.iter_mut().for_each(item_reqs),
        ItemKind::Enum(d) => d.members.iter_mut().for_each(item_reqs),
        ItemKind::Extension(d) => d.members.iter_mut().for_each(item_reqs),
        _ => {}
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
