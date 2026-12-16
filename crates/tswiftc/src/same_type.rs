//! Same-type requirements between a function's generic parameter and another type (#296):
//! `func f<T, U>(…) where T == U`, `where A == First` (a parameter of the enclosing type),
//! `where T == Int`. Rust has no type-equality bound, so the parameter is replaced by the other
//! type throughout the function (signature, `where` clause and body), as Swift's generic
//! signature minimization does, and its bounds move to what replaced it. Callers are unchanged:
//! Swift infers one type for both, and so does rustc.
//!
//! Requirements between associated types (`A.Element == B.Element`, `T == S.Element`) are not
//! rewritten here; the lowering turns them into associated-type bindings (`lower/ty.rs`).

use std::collections::HashMap;

use tswift_syntax::ast::*;

use crate::module::Unit;

pub fn rewrite(units: &mut [Unit]) {
    for u in units {
        for it in &mut u.file.items {
            item(it);
        }
    }
}

fn item(it: &mut Item) {
    match &mut it.kind {
        ItemKind::Func(_) | ItemKind::Init(_) => func(it),
        ItemKind::Struct(s) | ItemKind::Class(s) => s.members.iter_mut().for_each(item),
        ItemKind::Enum(e) => e.members.iter_mut().for_each(item),
        ItemKind::Extension(x) => x.members.iter_mut().for_each(item),
        _ => {}
    }
}

/// A simple type name (`T`, `Int`, `Point`): the only replacements that are a rename.
fn simple(t: &Type) -> Option<&str> {
    match &t.kind {
        TypeKind::Path(segs) => match segs.as_slice() {
            [s] if s.generic_args.is_empty() => Some(&s.name.name),
            _ => None,
        },
        _ => None,
    }
}

fn generics_mut(it: &mut Item) -> Option<&mut Generics> {
    match &mut it.kind {
        ItemKind::Func(f) => Some(&mut f.generics),
        ItemKind::Init(f) => Some(&mut f.generics),
        _ => None,
    }
}

fn func(it: &mut Item) {
    let Some(g) = generics_mut(it) else { return };
    let mut map: HashMap<String, String> = HashMap::new();
    let mut i = 0;
    while i < g.where_clause.len() {
        let Requirement::SameType(a, b) = &g.where_clause[i] else {
            i += 1;
            continue;
        };
        let (Some(a), Some(b)) = (simple(a), simple(b)) else {
            i += 1;
            continue;
        };
        // an earlier requirement may have replaced either side already
        let root = |n: &str| map.get(n).cloned().unwrap_or_else(|| n.to_string());
        let (a, b) = (root(a), root(b));
        let (a, b) = (a.as_str(), b.as_str());
        let own = |n: &str| g.params.iter().position(|p| p.name.name == n);
        // keep the parameter declared first; replace the other one (or the only own one)
        let (gone, keep) = match (own(a), own(b)) {
            (Some(x), Some(y)) if x <= y => (b, a),
            (Some(_), Some(_)) => (a, b),
            (Some(_), None) => (a, b),
            (None, Some(_)) => (b, a),
            (None, None) => {
                i += 1;
                continue;
            }
        };
        let (gone, keep) = (gone.to_string(), keep.to_string());
        g.where_clause.remove(i);
        if gone == keep {
            continue;
        }
        // the bounds of the replaced parameter apply to what replaces it
        let at = own(&gone).unwrap();
        let p = g.params.remove(at);
        if let Some(k) = g.params.iter_mut().find(|q| q.name.name == keep) {
            k.bounds.extend(p.bounds);
        } else if !p.bounds.is_empty() {
            let ty = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: keep.clone(), span: p.name.span }, generic_args: vec![] }]), span: p.name.span };
            g.where_clause.push(Requirement::Conforms(ty, p.bounds));
        }
        for v in map.values_mut() {
            if *v == gone {
                *v = keep.clone();
            }
        }
        map.insert(gone, keep);
    }
    if !map.is_empty() {
        crate::file_private::rename_in(it, &map);
    }
}
