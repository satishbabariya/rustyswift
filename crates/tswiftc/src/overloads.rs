//! Overloading by parameter type (#266).
//!
//! Rust has no overloading, and tswift's Rust names come from a function's base name and argument
//! labels. Functions of one scope (the top level, or one type's members and extensions) that
//! share a base name and labels, and differ only in their parameter types, are renamed here
//! before indexing: `describe(_: Int)` and `describe(_: String)` become `describe_ts` and a
//! hash of each signature. Each call is then resolved by its argument types (`Lcx::resolve_overload`),
//! and the call is lowered as a call of the chosen function.
//!
//! Supported (#301): functions and methods, generic ones, ones with default or variadic
//! parameters, and `public` ones. The new name is `name_ts` and a hash of the signature
//! (labels, parameter types, generic constraints), so a library's client renames the overloads
//! of its interface to the names the library compiled. An overload set of a protocol
//! requirement's name is reported with a Swift-worded error (a witness is found by name), as are
//! two declarations with the same signature.

use std::collections::{HashMap, HashSet};

use tswift_syntax::{Diagnostic, Span};
use tswift_syntax::ast::*;

/// One function of an overload set: its new base name and its parameter types.
#[derive(Clone, Debug)]
pub struct Candidate {
    pub name: String,
    /// the parameter types (a variadic parameter: its element type)
    pub params: Vec<Type>,
    /// each parameter's label, whether it has a default, whether it is variadic
    pub shape: Vec<(Option<String>, bool, bool)>,
    /// the function's own generic parameters, with the protocols each is constrained to
    pub generics: Vec<(String, Vec<String>)>,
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

/// The signature that names an overload: labels, parameter types and generic constraints.
fn signature_text(f: &FuncDecl) -> String {
    let gs: Vec<String> = f
        .generics
        .params
        .iter()
        .map(|g| format!("{}:{}", g.name.name, g.bounds.iter().map(type_text).collect::<Vec<_>>().join("&")))
        .chain(f.generics.where_clause.iter().map(|r| match r {
            Requirement::Conforms(t, ps) => format!("{}:{}", type_text(t), ps.iter().map(type_text).collect::<Vec<_>>().join("&")),
            Requirement::SameType(a, b) => format!("{}=={}", type_text(a), type_text(b)),
        }))
        .collect();
    let ps: Vec<String> = f
        .params
        .iter()
        .map(|p| format!("{}:{}{}", p.label.as_ref().map_or("_", |l| l.name.as_str()), type_text(&p.ty), if p.variadic { "..." } else { "" }))
        .collect();
    format!("<{}>({})", gs.join(","), ps.join(","))
}

/// FNV-1a: stable across compilers and runs (a library and its client must agree).
fn fnv(s: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in s.bytes() {
        h ^= b as u32;
        h = h.wrapping_mul(0x0100_0193);
    }
    h
}

/// `describe_ts1a2b3c4d` → `describe`, also inside a mangled name (`describe_ts1a2b3c4d__x`)
/// or a message (`'add_ts1a2b3c4d(_:)'`), for diagnostics.
pub fn source_name(n: &str) -> String {
    let b = n.as_bytes();
    let mut out = String::new();
    let mut i = 0;
    while i < n.len() {
        if i > 0
            && n[i..].starts_with("_ts")
            && i + 11 <= n.len()
            && b[i + 3..i + 11].iter().all(|c| c.is_ascii_digit() || (b'a'..=b'f').contains(c))
            && (i + 11 == n.len() || !b[i + 11].is_ascii_alphanumeric())
            && b[i - 1].is_ascii_alphanumeric()
        {
            i += 11;
            continue;
        }
        let c = n[i..].chars().next().unwrap();
        out.push(c);
        i += c.len_utf8();
    }
    out
}

fn candidate(name: String, f: &FuncDecl) -> Candidate {
    let element = |p: &Param| match (&p.ty.kind, p.variadic) {
        (TypeKind::Array(e), true) => (**e).clone(),
        _ => p.ty.clone(),
    };
    Candidate {
        name,
        params: f.params.iter().map(element).collect(),
        shape: f.params.iter().map(|p| (p.label.as_ref().map(|l| l.name.clone()), p.default.is_some(), p.variadic)).collect(),
        generics: f
            .generics
            .params
            .iter()
            .map(|g| {
                let mut ps: Vec<String> = g.bounds.iter().filter_map(crate::index::type_head_name).collect();
                for r in &f.generics.where_clause {
                    if let Requirement::Conforms(t, bs) = r
                        && type_text(t) == g.name.name
                    {
                        ps.extend(bs.iter().filter_map(crate::index::type_head_name));
                    }
                }
                (g.name.name.clone(), ps)
            })
            .collect(),
    }
}

/// The arguments each parameter takes, by argument labels: a defaulted parameter may be left
/// out, a variadic one takes its labeled argument and the unlabeled ones after it.
pub fn bind(shape: &[(Option<String>, bool, bool)], args: &[Option<String>]) -> Option<Vec<Vec<usize>>> {
    let mut out = vec![];
    let mut ai = 0;
    for (pi, (l, default, variadic)) in shape.iter().enumerate() {
        let matches = |i: usize| i < args.len() && args[i] == *l;
        if *variadic {
            let mut v = vec![];
            if matches(ai) {
                v.push(ai);
                ai += 1;
                // the unlabeled arguments that follow, short of what the next parameters need
                let rest_unlabeled = shape[pi + 1..].iter().filter(|(l, d, _)| l.is_none() && !d).count();
                while ai < args.len() && args[ai].is_none() && args[ai..].iter().filter(|a| a.is_none()).count() > rest_unlabeled {
                    v.push(ai);
                    ai += 1;
                }
            }
            out.push(v);
        } else if matches(ai) {
            out.push(vec![ai]);
            ai += 1;
        } else if *default {
            out.push(vec![]);
        } else {
            return None;
        }
    }
    (ai == args.len()).then_some(out)
}

/// Whether one call's labels can name both functions (default and variadic parameters make
/// a function take several label lists): the two then overload each other by type.
fn overlap(a: &Candidate, b: &Candidate) -> bool {
    let calls = |c: &Candidate| -> [Vec<Option<String>>; 2] {
        let required = c.shape.iter().filter(|(_, d, v)| !d && !v).map(|(l, ..)| l.clone()).collect();
        let full = c.shape.iter().map(|(l, ..)| l.clone()).collect();
        [required, full]
    };
    calls(a).iter().any(|ls| bind(&b.shape, ls).is_some()) || calls(b).iter().any(|ls| bind(&a.shape, ls).is_some())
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
/// The protocol requirements of `more_protocols` (the imported libraries' interfaces) count
/// too.
pub fn rename_with(file: &mut File, diags: &mut Vec<Diagnostic>, more_protocols: &[&File]) -> Overloads {
    // protocol requirements are found by name: overloads of one are not renamed
    let mut required: HashSet<String> = HashSet::new();
    for it in file.items.iter().chain(more_protocols.iter().flat_map(|f| f.items.iter())) {
        if let ItemKind::Protocol(p) = &it.kind {
            for m in &p.members {
                if let ItemKind::Func(f) = &m.kind {
                    required.insert(f.name.name.clone());
                }
            }
        }
    }
    // the generic parameters of each generic type: its members' parameter types may name them
    let mut type_generics: HashMap<String, Vec<(String, Vec<String>)>> = HashMap::new();
    for it in &file.items {
        let g = match &it.kind {
            ItemKind::Struct(s) | ItemKind::Class(s) => Some((&s.name, &s.generics)),
            ItemKind::Enum(e) => Some((&e.name, &e.generics)),
            _ => None,
        };
        if let Some((n, g)) = g
            && !g.params.is_empty()
        {
            let ps = g.params.iter().map(|p| (p.name.name.clone(), p.bounds.iter().filter_map(crate::index::type_head_name).collect())).collect();
            type_generics.insert(n.name.clone(), ps);
        }
    }
    // 1. group the functions by key, over all scopes (a type's extensions join its declaration)
    let mut groups: HashMap<Key, Vec<(usize, usize, Span)>> = HashMap::new();
    let mut infos: HashMap<(usize, usize), (bool, String, FuncDecl)> = HashMap::new();
    {
        let mut visit = |scope: usize, owner: &Option<String>, items: &[Item]| {
            for (i, it) in items.iter().enumerate() {
                let ItemKind::Func(f) = &it.kind else { continue };
                if !is_identifier(&f.name.name) || f.body.is_none() {
                    continue;
                }
                let key = (owner.clone(), it.mods.is_static, f.name.name.clone(), labels(f));
                groups.entry(key).or_default().push((scope, i, f.name.span));
                let simple = !required.contains(&f.name.name);
                let sig = if it.mods.is_static { format!("static {}", signature_text(f)) } else { signature_text(f) };
                infos.insert((scope, i), (simple, sig, f.clone()));
            }
        };
        visit(0, &None, &file.items);
        let mut n = 1;
        for (owner, members) in scopes(file) {
            visit(n, &owner, members);
            n += 1;
        }
    }
    // initializers are named by their labels too, and are not overloaded by type (#317)
    {
        let mut seen: HashMap<(String, Vec<Option<String>>), (Span, Vec<String>)> = HashMap::new();
        for (owner, members) in scopes(file) {
            let Some(owner) = owner else { continue };
            let owner = owner.split(' ').next().unwrap_or_default().to_string();
            for m in members.iter() {
                let ItemKind::Init(init) = &m.kind else { continue };
                let labels: Vec<Option<String>> = init.params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect();
                let types: Vec<String> = init.params.iter().map(|p| type_text(&p.ty)).collect();
                let shown = signature("init", &labels);
                if let Some((prev, prev_types)) = seen.insert((owner.clone(), labels), (init.kw_span, types.clone())) {
                    let d = if prev_types == types {
                        Diagnostic::error(init.kw_span, format!("invalid redeclaration of `{shown}`")).with_label(prev, format!("`{shown}` previously declared here"))
                    } else {
                        Diagnostic::error(init.kw_span, format!("initializers `{shown}` of `{owner}` that differ only in parameter types are not supported"))
                            .with_label(prev, format!("`{shown}` previously declared here"))
                            .with_note("give the initializers different argument labels, or add a `static func` that builds the value")
                    };
                    diags.push(d);
                }
            }
        }
    }
    // functions whose label lists differ but that one call can name (`f(_:)` and
    // `f(_:precise:)` with a default) overload each other too (#301)
    let mut linked: HashSet<Key> = HashSet::new();
    {
        let infos = &infos;
        let all: Vec<(&Key, Candidate)> = groups
            .iter()
            .flat_map(|(k, fs)| fs.iter().map(move |(s, i, _)| (k, candidate(String::new(), &infos[&(*s, *i)].2))))
            .collect();
        for (x, (ka, a)) in all.iter().enumerate() {
            for (kb, b) in &all[x + 1..] {
                // a `static func` and an instance method of one name share the type's Rust
                // namespace: they need names of their own too
                let same_scope = ka.0 == kb.0 && ka.2 == kb.2;
                let by_labels = ka.1 == kb.1 && ka.3 != kb.3 && overlap(a, b);
                let by_static = ka.1 != kb.1 && ka.3 == kb.3;
                if same_scope && (by_labels || by_static) {
                    linked.insert((*ka).clone());
                    linked.insert((*kb).clone());
                }
            }
        }
    }
    // 2. decide each set: renamed, or reported
    let mut renames: HashMap<(usize, usize), String> = HashMap::new();
    let mut out = Overloads::new();
    let mut keys: Vec<&Key> = groups.keys().collect();
    keys.sort();
    for key in keys {
        let fs = &groups[key];
        if fs.len() < 2 && !(linked.contains(key) && infos[&(fs[0].0, fs[0].1)].0) {
            continue;
        }
        let shown = signature(&key.2, &key.3);
        let mut seen: HashMap<String, Span> = HashMap::new();
        let mut dup = false;
        for (s, i, sp) in fs {
            if let Some(prev) = seen.insert(infos[&(*s, *i)].1.clone(), *sp) {
                diags.push(Diagnostic::error(*sp, format!("invalid redeclaration of `{shown}`")).with_label(prev, format!("`{shown}` previously declared here")));
                dup = true;
            }
        }
        if dup {
            continue;
        }
        if let Some((_, _, sp)) = fs.iter().find(|(s, i, _)| !infos[&(*s, *i)].0) {
            let why = "a protocol requirement's witness is found by its name, so overloads of a requirement's name are not supported";
            diags.push(Diagnostic::error(*sp, format!("overloads of `{shown}` differ only in parameter types")).with_note(why).with_note("give the overloads different argument labels"));
            continue;
        }
        let mut cands = vec![];
        for (s, i, _) in fs {
            let (_, sig, f) = &infos[&(*s, *i)];
            let name = format!("{}_ts{:08x}", key.2, fnv(sig));
            renames.insert((*s, *i), name.clone());
            let mut c = candidate(name, f);
            // `static func of(_ x: T)` in `Stack<T>`: `T` is the type's (#317)
            if let Some(gs) = key.0.as_ref().and_then(|o| type_generics.get(o)) {
                for g in gs {
                    if !c.generics.iter().any(|(n, _)| *n == g.0) {
                        c.generics.push(g.clone());
                    }
                }
            }
            cands.push(c);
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
