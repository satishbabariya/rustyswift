//! Same-type requirements between a function's generic parameter and another type (#296):
//! `func f<T, U>(…) where T == U`, `where A == First` (a parameter of the enclosing type),
//! `where T == Int`. Rust has no type-equality bound, so the parameter is replaced by the other
//! type throughout the function (signature, `where` clause and body), as Swift's generic
//! signature minimization does, and its bounds move to what replaced it. Callers are unchanged:
//! Swift infers one type for both, and so does rustc.
//!
//! Requirements between associated types (`A.Element == B.Element`, `T == S.Element`) are not
//! rewritten here; the lowering turns them into associated-type bindings (`lower/ty.rs`).
//!
//! Concrete constrained extensions (#304): `extension Array where Element == Int`,
//! `extension Box where T == String`, `extension Pair where First == Second`, and the
//! `extension Box<String>` / `extension [Int]` spellings, which become the `where` form here.
//! The members' and the remaining requirements' mentions of the parameter are replaced by its
//! type, and the requirement stays on the extension, so the lowering implements the members
//! for that instantiation only (`impl Box<String>`, an extension trait implemented for
//! `Vec<i64>`); see [`ext_substitution`].

use crate::fx::HashMap;

use rustyswift_syntax::ast::*;

use crate::module::Unit;

pub fn rewrite(units: &mut [Unit], externals: &mut [Unit]) {
    composition_aliases(units, externals);
    // the generic parameters of every type the module can extend
    let mut params: HashMap<String, Vec<String>> = HashMap::default();
    for u in units.iter().chain(externals.iter()) {
        for it in &u.file.items {
            let (name, g) = match &it.kind {
                ItemKind::Struct(s) | ItemKind::Class(s) => (&s.name.name, &s.generics),
                ItemKind::Enum(e) => (&e.name.name, &e.generics),
                ItemKind::Protocol(p) => {
                    params.insert(p.name.name.clone(), vec![]);
                    continue;
                }
                _ => continue,
            };
            params.insert(name.clone(), g.params.iter().map(|p| p.name.name.clone()).collect());
        }
    }
    let std_sequence = !params.contains_key("Sequence");
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for it in &mut u.file.items {
            extension(it, &params);
            if std_sequence {
                each_func(it, &mut opaque_sequence_params);
            }
            item(it);
        }
    }
}

fn each_func(it: &mut Item, f: &mut impl FnMut(&mut Item)) {
    match &mut it.kind {
        ItemKind::Func(_) | ItemKind::Init(_) => f(it),
        ItemKind::Struct(s) | ItemKind::Class(s) => s.members.iter_mut().for_each(|m| each_func(m, f)),
        ItemKind::Enum(e) => e.members.iter_mut().for_each(|m| each_func(m, f)),
        ItemKind::Extension(x) => x.members.iter_mut().for_each(|m| each_func(m, f)),
        _ => {}
    }
}

/// `_ xs: some Sequence<Int>` is an anonymous generic parameter, as in Swift:
/// `<__Some0: Sequence>(_ xs: __Some0) where __Some0.Element == Int`. The function then treats it
/// as any `S: Sequence` (its algorithms, `for x in xs`, a `borrow` argument;
/// docs/design/proposals/stdlib-in-rustyswift.md §5.2).
fn opaque_sequence_params(it: &mut Item) {
    let (generics, params) = match &mut it.kind {
        ItemKind::Func(f) => (&mut f.generics, &mut f.params),
        ItemKind::Init(f) => (&mut f.generics, &mut f.params),
        _ => return,
    };
    for p in params.iter_mut() {
        if !matches!(p.mode, ParamMode::Owned | ParamMode::Consuming) {
            continue;
        }
        let TypeKind::Some(ps) = &p.ty.kind else { continue };
        let [proto] = ps.as_slice() else { continue };
        let TypeKind::Path(segs) = &proto.kind else { continue };
        let [seg] = segs.as_slice() else { continue };
        if seg.name.name != "Sequence" || seg.generic_args.len() > 1 {
            continue;
        }
        let name = format!("__Some{}", generics.params.len());
        let span = p.ty.span;
        generics.params.push(GenericParam { name: Ident { name: name.clone(), span }, bounds: vec![path_ty("Sequence", span)] });
        if let [elem] = seg.generic_args.as_slice() {
            let assoc = Type {
                kind: TypeKind::Path(vec![
                    PathSegment { name: Ident { name: name.clone(), span }, generic_args: vec![] },
                    PathSegment { name: Ident { name: "Element".into(), span }, generic_args: vec![] },
                ]),
                span,
            };
            generics.where_clause.push(Requirement::SameType(assoc, elem.clone()));
        }
        p.ty = path_ty(&name, span);
    }
}

/// The implicit generic parameters of a standard type an extension can constrain.
pub fn std_params(head: &str) -> &'static [&'static str] {
    match head {
        "Array" | "Set" | "Sequence" | "Collection" => &["Element"],
        "Dictionary" => &["Key", "Value"],
        "Optional" => &["Wrapped"],
        _ => &[],
    }
}

fn path_ty(name: &str, span: rustyswift_syntax::Span) -> Type {
    Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: name.to_string(), span }, generic_args: vec![] }]), span }
}

/// The parameters fixed by an extension's same-type requirements (`Element == Int`,
/// `Second == First`), and the other requirements. A parameter equal to another parameter is
/// replaced by the one declared first.
pub fn ext_substitution(params: &[String], reqs: &[Requirement]) -> (HashMap<String, Type>, Vec<Requirement>) {
    let mut subst: HashMap<String, Type> = HashMap::default();
    let mut rest = vec![];
    let pos = |n: &str| params.iter().position(|p| p == n);
    for r in reqs {
        let Requirement::SameType(a, b) = r else {
            rest.push(r.clone());
            continue;
        };
        let (pa, pb) = (simple(a).and_then(|n| pos(n)), simple(b).and_then(|n| pos(n)));
        let (gone, to) = match (pa, pb) {
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) if x < y => (simple(b).unwrap().to_string(), a.clone()),
            (Some(_), _) => (simple(a).unwrap().to_string(), b.clone()),
            (None, Some(_)) => (simple(b).unwrap().to_string(), a.clone()),
            (None, None) => {
                rest.push(r.clone());
                continue;
            }
        };
        // through the parameters fixed before
        let to = match simple(&to).and_then(|n| subst.get(n)) {
            Some(t) => t.clone(),
            None => to,
        };
        if subst.contains_key(&gone) || simple(&to) == Some(gone.as_str()) {
            rest.push(r.clone());
            continue;
        }
        for t in subst.values_mut() {
            if simple(t) == Some(gone.as_str()) {
                *t = to.clone();
            }
        }
        subst.insert(gone, to);
    }
    (subst, rest)
}

/// `extension Box<String>`, `extension [Int]`: the `where` form. Then the members use the fixed
/// parameters' types.
fn extension(it: &mut Item, params: &HashMap<String, Vec<String>>) {
    let ItemKind::Extension(x) = &mut it.kind else { return };
    let sp = x.ty.span;
    let (head, args): (String, Vec<Type>) = match &x.ty.kind {
        TypeKind::Path(segs) if segs.len() == 1 => (segs[0].name.name.clone(), segs[0].generic_args.clone()),
        TypeKind::Array(e) => ("Array".into(), vec![(**e).clone()]),
        TypeKind::Dictionary(k, v) => ("Dictionary".into(), vec![(**k).clone(), (**v).clone()]),
        TypeKind::Optional(w) => ("Optional".into(), vec![(**w).clone()]),
        _ => return,
    };
    let names: Vec<String> = match params.get(&head) {
        Some(ps) => ps.clone(),
        None => std_params(&head).iter().map(|s| s.to_string()).collect(),
    };
    if names.is_empty() {
        return;
    }
    if !args.is_empty() {
        if args.len() != names.len() {
            return;
        }
        let mut reqs: Vec<Requirement> = names.iter().zip(&args).map(|(n, t)| Requirement::SameType(path_ty(n, sp), t.clone())).collect();
        reqs.append(&mut x.where_clause);
        x.where_clause = reqs;
        x.ty = path_ty(&head, sp);
    }
    let (subst, mut rest) = ext_substitution(&names, &x.where_clause);
    if subst.is_empty() {
        return;
    }
    let map: HashMap<String, String> = subst.iter().filter_map(|(k, t)| simple(t).map(|n| (k.clone(), n.to_string()))).collect();
    // the bare name of a generic type is the type with its parameters (`-> Pair` is
    // `Pair<First, First>` in `extension Pair where Second == First`)
    let mut types = subst.clone();
    if params.get(&head).is_some_and(|p| !p.is_empty()) {
        let args = names.iter().map(|n| subst.get(n).cloned().unwrap_or_else(|| path_ty(n, sp))).collect();
        types.insert(head.clone(), Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: head.clone(), span: sp }, generic_args: args }]), span: sp });
    }
    crate::file_private::substitute_in(&mut x.members, &mut rest, &map, &types);
    // the same-type requirements stay first, unchanged, for the lowering
    let mut reqs: Vec<Requirement> = x
        .where_clause
        .iter()
        .filter(|r| matches!(r, Requirement::SameType(a, b) if [a, b].iter().any(|t| simple(t).is_some_and(|n| subst.contains_key(n)))))
        .cloned()
        .collect();
    reqs.extend(rest);
    x.where_clause = reqs;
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
    let mut map: HashMap<String, String> = HashMap::default();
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

/// `typealias Codec = Serializable & Deserializable`, as Swift's `Codable` is: a conformance to
/// the alias (`extension Int: Codec`, `protocol Model: Codec`) or a constraint by it
/// (`T: Codec`, `where T: Codec`) is to each of its protocols. Those uses are expanded here and
/// the alias goes away; as a value's type (`any Codec`) it is the composition.
fn composition_aliases(units: &mut [Unit], externals: &mut [Unit]) {
    let mut aliases: HashMap<String, Vec<Type>> = HashMap::default();
    for u in units.iter().chain(externals.iter()) {
        for it in &u.file.items {
            if let ItemKind::TypeAlias(t) = &it.kind
                && t.generics.params.is_empty()
                && let TypeKind::Composition(ps) = &t.ty.kind
            {
                aliases.insert(t.name.name.clone(), ps.clone());
            }
        }
    }
    if aliases.is_empty() {
        return;
    }
    let expand = |ts: &mut Vec<Type>| {
        let mut out = Vec::with_capacity(ts.len());
        for t in ts.drain(..) {
            match &t.kind {
                TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && aliases.contains_key(&segs[0].name.name) => {
                    out.extend(aliases[&segs[0].name.name].iter().map(|p| Type { kind: p.kind.clone(), span: t.span }));
                }
                _ => out.push(t),
            }
        }
        *ts = out;
    };
    fn generics(g: &mut Generics, expand: &impl Fn(&mut Vec<Type>)) {
        for p in &mut g.params {
            expand(&mut p.bounds);
        }
        reqs(&mut g.where_clause, expand);
    }
    fn reqs(rs: &mut [Requirement], expand: &impl Fn(&mut Vec<Type>)) {
        for r in rs {
            if let Requirement::Conforms(_, ps) = r {
                expand(ps);
            }
        }
    }
    fn walk(it: &mut Item, expand: &impl Fn(&mut Vec<Type>)) {
        match &mut it.kind {
            ItemKind::Struct(d) | ItemKind::Class(d) => {
                expand(&mut d.inherits);
                generics(&mut d.generics, expand);
                d.members.iter_mut().for_each(|m| walk(m, expand));
            }
            ItemKind::Enum(e) => {
                expand(&mut e.inherits);
                generics(&mut e.generics, expand);
                e.members.iter_mut().for_each(|m| walk(m, expand));
            }
            ItemKind::Protocol(p) => {
                expand(&mut p.inherits);
                reqs(&mut p.where_clause, expand);
            }
            ItemKind::Extension(x) => {
                expand(&mut x.inherits);
                reqs(&mut x.where_clause, expand);
                x.members.iter_mut().for_each(|m| walk(m, expand));
            }
            ItemKind::Func(f) => generics(&mut f.generics, expand),
            ItemKind::Init(f) => generics(&mut f.generics, expand),
            _ => {}
        }
    }
    for u in units.iter_mut().chain(externals.iter_mut()) {
        u.file.items.retain(|it| !matches!(&it.kind, ItemKind::TypeAlias(t) if aliases.contains_key(&t.name.name) && t.generics.params.is_empty()));
        for it in &mut u.file.items {
            walk(it, &expand);
        }
        // and a value's type, `any Codec` (or a bare `Codec`): the composition itself
        let types: HashMap<String, Type> = aliases.iter().map(|(n, ps)| (n.clone(), Type { kind: TypeKind::Composition(ps.clone()), span: rustyswift_syntax::Span::DUMMY })).collect();
        crate::file_private::substitute_in(&mut u.file.items, &mut [], &HashMap::default(), &types);
    }
}
