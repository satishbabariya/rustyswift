//! Overloading by parameter type (#266).
//!
//! Rust has no overloading, and tswift's Rust names come from a function's base name and argument
//! labels. Functions of one scope (the top level, or one type's members and extensions) that
//! share a base name and labels, and differ only in their parameter types, are renamed here
//! before indexing: `describe(_: Int)` and `describe(_: String)` become `describe_ts0` and
//! `describe_ts1`. Each call is then resolved by its argument types (`Lcx::resolve_overload`),
//! and the call is lowered as a call of the chosen function.
//!
//! Supported: non-generic, non-`public` functions and methods without default or variadic
//! parameters, whose name is not a protocol requirement. Other overload sets are reported with a
//! Swift-worded error, as are two declarations with the same parameter types.

use std::collections::{HashMap, HashSet};

use tswift_syntax::{Diagnostic, Span};
use tswift_syntax::ast::*;

/// One function of an overload set: its new base name and its parameter types.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub name: String,
    pub params: Vec<Type>,
}

/// (owner type, or `None` at the top level; static; base name; argument labels) → the set.
pub type Key = (Option<String>, bool, String, Vec<Option<String>>);
pub type Overloads = HashMap<Key, Vec<Candidate>>;

fn labels(f: &FuncDecl) -> Vec<Option<String>> {
    f.params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect()
}

/// The way `f(_:)` is written in diagnostics.
pub fn signature(base: &str, labels: &[Option<String>]) -> String {
    let ls: String = labels.iter().map(|l| format!("{}:", l.as_deref().unwrap_or("_"))).collect();
    format!("{base}({ls})")
}

/// A type as source text, for comparing parameter types.
pub fn type_text(t: &Type) -> String {
    let list = |ts: &[Type]| ts.iter().map(type_text).collect::<Vec<_>>().join(", ");
    match &t.kind {
        TypeKind::Path(segs) => segs
            .iter()
            .map(|s| if s.generic_args.is_empty() { s.name.name.clone() } else { format!("{}<{}>", s.name.name, list(&s.generic_args)) })
            .collect::<Vec<_>>()
            .join("."),
        TypeKind::Array(e) => format!("[{}]", type_text(e)),
        TypeKind::Optional(e) => format!("{}?", type_text(e)),
        TypeKind::Dictionary(k, v) => format!("[{}: {}]", type_text(k), type_text(v)),
        TypeKind::Tuple(ts, _) => format!("({})", list(ts)),
        TypeKind::Function { params, ret, .. } => format!("({}) -> {}", list(params), type_text(ret)),
        TypeKind::Any(ts) => format!("any {}", ts.iter().map(type_text).collect::<Vec<_>>().join(" & ")),
        TypeKind::Some(ts) => format!("some {}", ts.iter().map(type_text).collect::<Vec<_>>().join(" & ")),
        TypeKind::Composition(ts) => ts.iter().map(type_text).collect::<Vec<_>>().join(" & "),
        TypeKind::Suppressed(e) => format!("~{}", type_text(e)),
        TypeKind::SelfType => "Self".into(),
        TypeKind::Infer => "_".into(),
    }
}

fn is_identifier(n: &str) -> bool {
    n.starts_with(|c: char| c.is_alphabetic() || c == '_')
}

/// The members of each scope: `None` for the top level, else the type they belong to.
fn scopes(file: &mut File) -> Vec<(Option<String>, &mut Vec<Item>)> {
    let mut out: Vec<(Option<String>, &mut Vec<Item>)> = vec![];
    let mut top: Vec<&mut Item> = vec![];
    for it in &mut file.items {
        top.push(it);
    }
    // the top level is handled through `file.items` directly by the caller; here the types
    let mut rest = vec![];
    for it in top {
        match &mut it.kind {
            ItemKind::Struct(s) | ItemKind::Class(s) => rest.push((Some(s.name.name.clone()), &mut s.members)),
            ItemKind::Enum(e) => rest.push((Some(e.name.name.clone()), &mut e.members)),
            ItemKind::Extension(x) => {
                if let TypeKind::Path(segs) = &x.ty.kind
                    && segs.len() == 1
                {
                    // `extension Array where Element == Int` and `… == String` are separate
                    // scopes: their members are for different types (#304)
                    let mut owner = segs[0].name.name.clone();
                    for r in &x.where_clause {
                        if let Requirement::SameType(a, b) = r {
                            owner.push_str(&format!(" {} == {}", type_text(a), type_text(b)));
                        }
                    }
                    rest.push((Some(owner), &mut x.members));
                }
            }
            _ => {}
        }
    }
    out.extend(rest);
    out
}

/// Renames the functions of every supported overload set, and reports the unsupported ones.
pub fn rename(file: &mut File, diags: &mut Vec<Diagnostic>) -> Overloads {
    // protocol requirements are found by name: overloads of one are not renamed
    let mut required: HashSet<String> = HashSet::new();
    for it in &file.items {
        if let ItemKind::Protocol(p) = &it.kind {
            for m in &p.members {
                if let ItemKind::Func(f) = &m.kind {
                    required.insert(f.name.name.clone());
                }
            }
        }
    }
    // 1. group the functions by key, over all scopes (a type's extensions join its declaration)
    let mut groups: HashMap<Key, Vec<(usize, usize, Span)>> = HashMap::new();
    let mut infos: HashMap<(usize, usize), (bool, bool, Vec<Type>)> = HashMap::new();
    {
        let mut visit = |scope: usize, owner: &Option<String>, items: &[Item]| {
            for (i, it) in items.iter().enumerate() {
                let ItemKind::Func(f) = &it.kind else { continue };
                if !is_identifier(&f.name.name) || f.body.is_none() {
                    continue;
                }
                let key = (owner.clone(), it.mods.is_static, f.name.name.clone(), labels(f));
                groups.entry(key).or_default().push((scope, i, f.name.span));
                let simple = f.generics.params.is_empty()
                    && it.vis != Visibility::Public
                    && f.params.iter().all(|p| p.default.is_none() && !p.variadic)
                    && !required.contains(&f.name.name);
                infos.insert((scope, i), (simple, it.vis == Visibility::Public, f.params.iter().map(|p| p.ty.clone()).collect()));
            }
        };
        visit(0, &None, &file.items);
        let mut n = 1;
        for (owner, members) in scopes(file) {
            visit(n, &owner, members);
            n += 1;
        }
    }
    // 2. decide each set: renamed, or reported
    let mut renames: HashMap<(usize, usize), String> = HashMap::new();
    let mut out = Overloads::new();
    let mut keys: Vec<&Key> = groups.keys().collect();
    keys.sort();
    for key in keys {
        let fs = &groups[key];
        if fs.len() < 2 {
            continue;
        }
        let shown = signature(&key.2, &key.3);
        let mut seen: HashMap<Vec<String>, Span> = HashMap::new();
        let mut dup = false;
        for (s, i, sp) in fs {
            let texts: Vec<String> = infos[&(*s, *i)].2.iter().map(type_text).collect();
            if let Some(prev) = seen.insert(texts, *sp) {
                diags.push(Diagnostic::error(*sp, format!("invalid redeclaration of `{shown}`")).with_label(prev, format!("`{shown}` previously declared here")));
                dup = true;
            }
        }
        if dup {
            continue;
        }
        if let Some((s, i, sp)) = fs.iter().find(|(s, i, _)| !infos[&(*s, *i)].0) {
            let public = infos[&(*s, *i)].1;
            let why = if public {
                "a `public` function's Rust name comes from its labels, so its overloads must differ in argument labels"
            } else {
                "tswift overloads by parameter type only non-generic functions without default or variadic parameters that are not protocol requirements"
            };
            diags.push(Diagnostic::error(*sp, format!("overloads of `{shown}` differ only in parameter types")).with_note(why).with_note("give the overloads different argument labels"));
            continue;
        }
        let mut cands = vec![];
        for (n, (s, i, _)) in fs.iter().enumerate() {
            let name = format!("{}_ts{n}", key.2);
            renames.insert((*s, *i), name.clone());
            cands.push(Candidate { name, params: infos[&(*s, *i)].2.clone() });
        }
        out.insert(key.clone(), cands);
    }
    // 3. rename
    let apply = |scope: usize, items: &mut [Item]| {
        for (i, it) in items.iter_mut().enumerate() {
            if let Some(n) = renames.get(&(scope, i))
                && let ItemKind::Func(f) = &mut it.kind
            {
                f.name.name = n.clone();
            }
        }
    };
    apply(0, &mut file.items);
    let mut n = 1;
    for (_, members) in scopes(file) {
        apply(n, members);
        n += 1;
    }
    out
}
