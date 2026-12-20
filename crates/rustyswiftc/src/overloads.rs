//! Overloading by parameter type (#266).
//!
//! Rust has no overloading, and rustyswift's Rust names come from a function's base name and argument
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
//!
//! Functions with one signature and different result types (`func value() -> Int` and
//! `func value() -> String`) overload each other too: only they hash their result type into the
//! name as well, and a call is resolved by the type its context expects (`Candidate::ret`).
//!
//! Initializers (#326) are overloaded the same way: `InitDecl::rust_base` becomes `init_ts` and
//! the hash, and a construction is resolved like a call (`overload_set`'s constructor callees).

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::{Diagnostic, Span};
use rustyswift_syntax::ast::*;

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
    /// the result type of a function overloaded by its result type only (`func value() -> Int`
    /// and `func value() -> String`), which the call's context chooses; `None` otherwise
    pub ret: Option<Type>,
}

/// (owner type, or `None` at the top level; static; base name; argument labels) → the set.
pub type Key = (Option<String>, bool, String, Vec<Option<String>>);
pub type Overloads = HashMap<Key, Vec<Candidate>>;

fn labels(f: &FuncDecl) -> Vec<Option<String>> {
    f.params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect()
}

/// `f(_:)` and `f(_:_:)`: two label lists with no labels get the same Rust name (the base
/// name), so they are renamed as an overload set too.
fn same_rust_name(a: &[Option<String>], b: &[Option<String>]) -> bool {
    a.iter().all(Option::is_none) && b.iter().all(Option::is_none)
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
    signature_of(&f.params, &f.generics)
}

fn signature_of(params: &[Param], generics: &Generics) -> String {
    let gs: Vec<String> = generics
        .params
        .iter()
        .map(|g| format!("{}:{}", g.name.name, g.bounds.iter().map(type_text).collect::<Vec<_>>().join("&")))
        .chain(generics.where_clause.iter().map(|r| match r {
            Requirement::Conforms(t, ps) => format!("{}:{}", type_text(t), ps.iter().map(type_text).collect::<Vec<_>>().join("&")),
            Requirement::SameType(a, b) => format!("{}=={}", type_text(a), type_text(b)),
        }))
        .collect();
    let ps: Vec<String> = params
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
    candidate_of(name, &f.params, &f.generics)
}

fn candidate_of(name: String, params: &[Param], generics: &Generics) -> Candidate {
    let element = |p: &Param| match (&p.ty.kind, p.variadic) {
        (TypeKind::Array(e), true) => (**e).clone(),
        _ => p.ty.clone(),
    };
    Candidate {
        name,
        params: params.iter().map(element).collect(),
        shape: params.iter().map(|p| (p.label.as_ref().map(|l| l.name.clone()), p.default.is_some(), p.variadic)).collect(),
        generics: generics
            .params
            .iter()
            .map(|g| {
                let mut ps: Vec<String> = g.bounds.iter().filter_map(crate::index::type_head_name).collect();
                for r in &generics.where_clause {
                    if let Requirement::Conforms(t, bs) = r
                        && type_text(t) == g.name.name
                    {
                        ps.extend(bs.iter().filter_map(crate::index::type_head_name));
                    }
                }
                (g.name.name.clone(), ps)
            })
            .collect(),
        ret: None,
    }
}

/// A function's result type as text (`()` for none), for telling overloads apart by it.
fn ret_text(f: &FuncDecl) -> String {
    f.ret.as_ref().map_or_else(|| "()".to_string(), type_text)
}

/// The result type of `f` (`Void` for none).
fn ret_type(f: &FuncDecl) -> Type {
    f.ret.clone().unwrap_or_else(|| crate::index::named_type("Void"))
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
        // (an `extension Substring` is an `extension String` by now, `main.rs`, and a scope of its own)
        let text = crate::index::text_extension_owner(it, "String").filter(|o| o != "String");
        match &mut it.kind {
            ItemKind::Struct(s) | ItemKind::Class(s) => rest.push((Some(s.name.name.clone()), &mut s.members)),
            ItemKind::Enum(e) => rest.push((Some(e.name.name.clone()), &mut e.members)),
            ItemKind::Extension(x) => {
                if let TypeKind::Path(segs) = &x.ty.kind
                    && segs.len() == 1
                {
                    // `extension Array where Element == Int` and `… == String` are separate
                    // scopes: their members are for different types (#304)
                    let mut owner = text.unwrap_or_else(|| segs[0].name.name.clone());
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
    let mut required: HashSet<String> = HashSet::default();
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
    let mut type_generics: HashMap<String, Vec<(String, Vec<String>)>> = HashMap::default();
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
    let mut groups: HashMap<Key, Vec<(usize, usize, Span)>> = HashMap::default();
    let mut infos: HashMap<(usize, usize), (bool, String, FuncDecl)> = HashMap::default();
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
    // initializers overloaded by parameter type (#326): one type's inits with one label list (or
    // label lists one call can name both of, through defaults) are renamed `init_ts` + the hash
    // of their signature, and resolved at each construction like functions
    let mut init_renames: HashMap<(usize, usize), String> = HashMap::default();
    let mut init_sets: Overloads = Overloads::default();
    {
        // a protocol's init requirement is witnessed by its labels: each type's required label
        // lists, through the protocols it (or an extension) conforms to
        let mut proto_inits: HashMap<String, (Vec<String>, Vec<Vec<Option<String>>>)> = HashMap::default();
        let mut conforms: HashMap<String, Vec<String>> = HashMap::default();
        for it in file.items.iter().chain(more_protocols.iter().flat_map(|f| f.items.iter())) {
            match &it.kind {
                ItemKind::Protocol(p) => {
                    let inits = p.members.iter().filter_map(|m| match &m.kind {
                        ItemKind::Init(i) => Some(i.params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect()),
                        _ => None,
                    });
                    proto_inits.insert(p.name.name.clone(), (p.inherits.iter().filter_map(crate::index::type_head_name).collect(), inits.collect()));
                }
                ItemKind::Struct(d) | ItemKind::Class(d) => conforms.entry(d.name.name.clone()).or_default().extend(d.inherits.iter().filter_map(crate::index::type_head_name)),
                ItemKind::Enum(d) => conforms.entry(d.name.name.clone()).or_default().extend(d.inherits.iter().filter_map(crate::index::type_head_name)),
                ItemKind::Extension(x) => {
                    if let Some(n) = crate::index::type_head_name(&x.ty) {
                        conforms.entry(n).or_default().extend(x.inherits.iter().filter_map(crate::index::type_head_name));
                    }
                }
                _ => {}
            }
        }
        let required_inits = |owner: &str| -> HashSet<Vec<Option<String>>> {
            let mut out = HashSet::default();
            let mut todo: Vec<String> = conforms.get(owner).cloned().unwrap_or_default();
            let mut seen = HashSet::default();
            while let Some(p) = todo.pop() {
                if !seen.insert(p.clone()) {
                    continue;
                }
                if let Some((parents, inits)) = proto_inits.get(&p) {
                    out.extend(inits.iter().cloned());
                    todo.extend(parents.iter().cloned());
                }
            }
            out
        };
        type InitKey = (String, Vec<Option<String>>);
        let mut groups: HashMap<InitKey, Vec<(usize, usize)>> = HashMap::default();
        let mut decls: HashMap<(usize, usize), InitDecl> = HashMap::default();
        for (n, (owner, members)) in scopes(file).into_iter().enumerate() {
            let Some(owner) = owner else { continue };
            let owner = owner.split(' ').next().unwrap_or_default().to_string();
            for (i, m) in members.iter().enumerate() {
                let ItemKind::Init(init) = &m.kind else { continue };
                if init.body.is_none() {
                    continue;
                }
                let labels: Vec<Option<String>> = init.params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect();
                groups.entry((owner.clone(), labels)).or_default().push((n, i));
                decls.insert((n, i), init.clone());
            }
        }
        let mut linked: HashSet<InitKey> = HashSet::default();
        {
            // only one type's initializers can overload each other: compare within each type
            let mut by_owner: HashMap<&str, Vec<(&InitKey, Candidate)>> = HashMap::default();
            for (k, v) in &groups {
                for at in v {
                    by_owner.entry(k.0.as_str()).or_default().push((k, candidate_of(String::new(), &decls[at].params, &decls[at].generics)));
                }
            }
            for all in by_owner.values() {
                for (x, (ka, a)) in all.iter().enumerate() {
                    for (kb, b) in &all[x + 1..] {
                        if ka.1 != kb.1 && (overlap(a, b) || same_rust_name(&ka.1, &kb.1)) {
                            linked.insert((*ka).clone());
                            linked.insert((*kb).clone());
                        }
                    }
                }
            }
        }
        let mut keys: Vec<&InitKey> = groups.keys().collect();
        keys.sort();
        for key in keys {
            let fs = &groups[key];
            if fs.len() < 2 && !linked.contains(key) {
                continue;
            }
            let (owner, labels) = key;
            let shown = signature("init", labels);
            let mut seen: HashMap<String, Span> = HashMap::default();
            let mut dup = false;
            for at in fs {
                let d = &decls[at];
                if let Some(prev) = seen.insert(signature_of(&d.params, &d.generics), d.kw_span) {
                    diags.push(Diagnostic::error(d.kw_span, format!("invalid redeclaration of `{shown}`")).with_label(prev, format!("`{shown}` previously declared here")));
                    dup = true;
                }
            }
            if dup {
                continue;
            }
            if required_inits(owner).contains(labels) {
                if fs.len() > 1 {
                    let d = &decls[&fs[1]];
                    diags.push(
                        Diagnostic::error(d.kw_span, format!("initializers `{shown}` of `{owner}` differ only in parameter types"))
                            .with_note("a protocol's `init` requirement is witnessed by its labels, so initializers with a required init's labels are not overloaded")
                            .with_note("give the initializers different argument labels"),
                    );
                }
                continue;
            }
            let mut cands = vec![];
            for at in fs {
                let d = &decls[at];
                let base = format!("init_ts{:08x}", fnv(&signature_of(&d.params, &d.generics)));
                init_renames.insert(*at, base.clone());
                let mut c = candidate_of(base, &d.params, &d.generics);
                if let Some(gs) = type_generics.get(owner) {
                    for g in gs {
                        if !c.generics.iter().any(|(n, _)| *n == g.0) {
                            c.generics.push(g.clone());
                        }
                    }
                }
                cands.push(c);
            }
            init_sets.insert((Some(owner.clone()), true, "init".to_string(), labels.clone()), cands);
        }
    }
    // functions whose label lists differ but that one call can name (`f(_:)` and
    // `f(_:precise:)` with a default) overload each other too (#301)
    let mut linked: HashSet<Key> = HashSet::default();
    {
        let infos = &infos;
        // only functions of one scope and base name can link: compare within each such bucket
        // (comparing every pair of the module's functions was quadratic in the module's size)
        let mut buckets: HashMap<(&Option<String>, &str), Vec<(&Key, Candidate)>> = HashMap::default();
        for (k, fs) in &groups {
            for (s, i, _) in fs {
                buckets.entry((&k.0, k.2.as_str())).or_default().push((k, candidate(String::new(), &infos[&(*s, *i)].2)));
            }
        }
        for all in buckets.values() {
            for (x, (ka, a)) in all.iter().enumerate() {
                for (kb, b) in &all[x + 1..] {
                    // a `static func` and an instance method of one name share the type's Rust
                    // namespace: they need names of their own too
                    let by_labels = ka.1 == kb.1 && ka.3 != kb.3 && (overlap(a, b) || same_rust_name(&ka.3, &kb.3));
                    let by_static = ka.1 != kb.1 && ka.3 == kb.3;
                    if by_labels || by_static {
                        linked.insert((*ka).clone());
                        linked.insert((*kb).clone());
                    }
                }
            }
        }
    }
    // 2. decide each set: renamed, or reported
    let mut renames: HashMap<(usize, usize), String> = HashMap::default();
    let mut out = Overloads::default();
    let mut keys: Vec<&Key> = groups.keys().collect();
    keys.sort();
    for key in keys {
        let fs = &groups[key];
        if fs.len() < 2 && !(linked.contains(key) && infos[&(fs[0].0, fs[0].1)].0) {
            continue;
        }
        let shown = signature(&key.2, &key.3);
        // functions with one signature are overloads by result type when their results differ
        // (`func value() -> Int` and `func value() -> String`): their names also hash the result
        let mut seen: HashMap<String, Span> = HashMap::default();
        let mut by_ret: HashSet<String> = HashSet::default();
        let mut dup = false;
        for (s, i, sp) in fs {
            let (_, sig, f) = &infos[&(*s, *i)];
            if fs.iter().any(|(s2, i2, _)| (s2, i2) != (s, i) && infos[&(*s2, *i2)].1 == *sig && ret_text(&infos[&(*s2, *i2)].2) != ret_text(f)) {
                by_ret.insert(sig.clone());
            }
            if let Some(prev) = seen.insert(format!("{sig} -> {}", ret_text(f)), *sp) {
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
            let by_ret = by_ret.contains(sig);
            let name = if by_ret { format!("{}_ts{:08x}", key.2, fnv(&format!("{sig} -> {}", ret_text(f)))) } else { format!("{}_ts{:08x}", key.2, fnv(sig)) };
            renames.insert((*s, *i), name.clone());
            let mut c = candidate(name, f);
            if by_ret {
                c.ret = Some(ret_type(f));
            }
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
    for (n, (_, members)) in scopes(file).into_iter().enumerate() {
        for (i, m) in members.iter_mut().enumerate() {
            if let Some(b) = init_renames.get(&(n, i))
                && let ItemKind::Init(init) = &mut m.kind
            {
                init.rust_base = Some(b.clone());
            }
        }
    }
    out.extend(init_sets);
    out
}
