//! File-private top-level names that more than one file of a module declares (#240).
//!
//! Swift lets two files each declare `private let limit` (or a private function, type or
//! global variable) with the same name. Each file is its own Rust module (`module.rs`), but the
//! index and the lowering see the whole module as one file, keyed by name. So, before the files
//! are combined, such a declaration is renamed `limit__file1` (the file's index) together with
//! every use of the name in its file. The output strips the suffix again: printed type names,
//! trap messages (`source_name`) and rustc's diagnostics (`diagnostics::text::demangle`).
//!
//! The rename is consistent within the file: every identifier in a value or type position with
//! that name is renamed, local bindings and parameters included, so shadowing keeps its meaning.
//! Members, argument labels and enum cases are not names of this kind and are left alone, and
//! so are the bodies of a type (and of its extensions) that has a member of the same name, where
//! the bare name means `self.name`.

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::ast::*;

use crate::module::Unit;

const SUFFIX: &str = "__file";

/// `limit__file1` → `limit`; any other name unchanged.
pub fn source_name(n: &str) -> &str {
    match n.rsplit_once(SUFFIX) {
        Some((base, i)) if !base.is_empty() && !i.is_empty() && i.bytes().all(|b| b.is_ascii_digit()) => base,
        _ => n,
    }
}

/// The name a top-level item declares.
fn declared(it: &Item) -> Option<&str> {
    match &it.kind {
        ItemKind::Func(f) => Some(&f.name.name),
        ItemKind::Var(v) => match &v.pattern.kind {
            PatternKind::Ident(id) => Some(&id.name),
            PatternKind::Typed(p, _) => match &p.kind {
                PatternKind::Ident(id) => Some(&id.name),
                _ => None,
            },
            _ => None,
        },
        ItemKind::Struct(s) | ItemKind::Class(s) => Some(&s.name.name),
        ItemKind::Enum(e) => Some(&e.name.name),
        ItemKind::Protocol(p) => Some(&p.name.name),
        ItemKind::TypeAlias(t) => Some(&t.name.name),
        _ => None,
    }
}

/// The member names of each type, over every file (declarations and extensions).
pub(crate) fn members_by_type<'a>(units: impl IntoIterator<Item = &'a Unit>) -> HashMap<String, HashSet<String>> {
    let mut out: HashMap<String, HashSet<String>> = HashMap::default();
    for u in units {
        for it in &u.file.items {
            let (ty, members, cases): (Option<&str>, &[Item], &[EnumCase]) = match &it.kind {
                ItemKind::Struct(s) | ItemKind::Class(s) => (Some(&s.name.name), &s.members, &[]),
                ItemKind::Enum(e) => (Some(&e.name.name), &e.members, &e.cases),
                ItemKind::Protocol(p) => (Some(&p.name.name), &p.members, &[]),
                ItemKind::Extension(x) => match &x.ty.kind {
                    TypeKind::Path(segs) => (segs.last().map(|s| s.name.name.as_str()), &x.members, &[]),
                    _ => (None, &[], &[]),
                },
                _ => (None, &[], &[]),
            };
            let Some(ty) = ty else { continue };
            let set = out.entry(ty.to_string()).or_default();
            set.extend(members.iter().filter_map(declared).map(str::to_string));
            set.extend(cases.iter().map(|c| c.name.name.clone()));
        }
    }
    out
}

/// Rename the file-private declarations that clash with another file's top-level name.
pub fn mangle(units: &mut [Unit]) {
    if units.len() < 2 {
        return;
    }
    // how many files declare each top-level name
    let mut files_declaring: HashMap<String, usize> = HashMap::default();
    for u in units.iter() {
        let names: HashSet<&str> = u.file.items.iter().filter_map(declared).collect();
        for n in names {
            *files_declaring.entry(n.to_string()).or_default() += 1;
        }
    }
    let members = members_by_type(units.iter());
    for (i, u) in units.iter_mut().enumerate() {
        let map: HashMap<String, String> = u
            .file
            .items
            .iter()
            .filter(|it| matches!(it.vis, Visibility::Private | Visibility::FilePrivate))
            .filter_map(declared)
            .filter(|n| files_declaring.get(*n).is_some_and(|c| *c > 1))
            .map(|n| (n.to_string(), format!("{n}{SUFFIX}{i}")))
            .collect();
        if map.is_empty() {
            continue;
        }
        let mut r = Renamer { map: &map, members: &members, skip: HashSet::default(), strip: &HashSet::default(), stripped: HashMap::default(), types: None, statics: None, self_ty: vec![], self_members: None, super_subs: None, existential: false, labeled_subs: None };
        for it in &mut u.file.items {
            r.item(it, false);
        }
    }
}

/// A program with top-level statements and a top-level `func main()`: in Swift that `main` is an
/// ordinary function (the top-level code is the entry point), so it is renamed `main__swift`
/// throughout, away from Rust's entry point.
pub fn rename_main_beside_top_level(units: &mut [Unit]) {
    let top_level = units.iter().any(|u| u.file.items.iter().any(|it| matches!(it.kind, ItemKind::Stmt(_))));
    let has_main = units.iter().any(|u| u.file.items.iter().any(|it| matches!(&it.kind, ItemKind::Func(f) if f.name.name == "main" && f.params.is_empty())));
    if !top_level || !has_main {
        return;
    }
    let map: HashMap<String, String> = HashMap::from_iter([("main".to_string(), "main__swift".to_string())]);
    for u in units.iter_mut() {
        rename_scoped(&mut [], &mut u.file.items, &map);
    }
}

/// Rename `map`'s names in `stmts` and `items` (local types hoisted out of a block, #294).
pub(crate) fn rename_scoped(stmts: &mut [Stmt], items: &mut [Item], map: &HashMap<String, String>) {
    let members = HashMap::default();
    let strip = HashSet::default();
    let mut r = Renamer { map, members: &members, skip: HashSet::default(), strip: &strip, stripped: HashMap::default(), types: None, statics: None, self_ty: vec![], self_members: None, super_subs: None, existential: false, labeled_subs: None };
    for s in stmts {
        r.stmt(s);
    }
    for it in items {
        r.item(it, false);
    }
}

struct Renamer<'a> {
    map: &'a HashMap<String, String>,
    members: &'a HashMap<String, HashSet<String>>,
    /// names that mean a member of the type being walked (`self.name`)
    skip: HashSet<String>,
    /// module names whose qualification is dropped (`Swift.min` → `min`, #265)
    strip: &'a HashSet<String>,
    /// where a qualification was dropped: the name's span start
    /// the names whose module qualifier was dropped: their start, the module and the name
    stripped: HashMap<u32, (String, String)>,
    /// type names replaced by a whole type (`Element` → `[Int]`, #304)
    types: Option<&'a HashMap<String, Type>>,
    /// class → inherited static member → the superclass declaring it (`inherit.rs`)
    statics: Option<&'a HashMap<String, HashMap<String, String>>>,
    /// the types whose bodies are being walked, innermost last
    self_ty: Vec<Option<String>>,
    /// `self.<name>` renames (`rename_stored_in_init`)
    self_members: Option<&'a HashMap<String, String>>,
    /// class → its superclass's subscripts: (index labels, getter, setter) (`super[i]`)
    super_subs: Option<&'a SuperSubscripts>,
    /// `types` holds the protocols written as types without `any`: they are left alone where
    /// a protocol is a constraint (conformance lists, bounds, `where`, extension heads, casts)
    existential: bool,
    /// labeled subscripts of extensions of standard types (`subscript(safe i: Index)`), by their
    /// labels: the method each became (`labeled_extension_subscripts`)
    labeled_subs: Option<&'a HashMap<Vec<Option<String>>, String>>,
}

/// class → the subscripts of its superclass: (index labels, getter method, setter method)
pub type SuperSubscripts = HashMap<String, Vec<(Vec<Option<String>>, String, Option<String>)>>;

/// Drops module qualification: `Swift.min(a, b)` is `min(a, b)`, `Swift.Int` is `Int`, and
/// `JSONKit.parse(s)` in a client of the library `JSONKit` is `parse(s)` (#265). A name that the
/// program declares, or that is in `taken` (the imported libraries' types), is not a qualifier.
/// `libraries` are the imported rustyswift libraries.
pub fn strip_module_qualifiers(file: &mut File, libraries: &[String], taken: &HashSet<String>) -> HashMap<u32, (String, String)> {
    // `Swift` and every imported rustyswift library (not a Rust crate: `serde_json.Error` stays a
    // path), unless the program uses the name for something else
    let mut modules: HashSet<String> = HashSet::from_iter(["Swift".to_string()]);
    modules.extend(libraries.iter().cloned());
    for it in &file.items {
        if let Some(n) = declared(it) {
            modules.remove(n);
        }
    }
    modules.retain(|m| !taken.contains(m));
    if modules.is_empty() {
        return HashMap::default();
    }
    let modules = &modules;
    let (map, members) = (HashMap::default(), HashMap::default());
    let mut r = Renamer { map: &map, members: &members, skip: HashSet::default(), strip: modules, stripped: HashMap::default(), types: None, statics: None, self_ty: vec![], self_members: None, super_subs: None, existential: false, labeled_subs: None };
    for it in &mut file.items {
        r.item(it, false);
    }
    r.stripped
}

/// Rename identifiers by `map` throughout one item: its signature, `where` clause and body
/// (`same_type.rs`, #296).
pub fn rename_in(it: &mut Item, map: &HashMap<String, String>) {
    let (members, strip) = (HashMap::default(), HashSet::default());
    let mut r = Renamer { map, members: &members, skip: HashSet::default(), strip: &strip, stripped: HashMap::default(), types: None, statics: None, self_ty: vec![], self_members: None, super_subs: None, existential: false, labeled_subs: None };
    r.item(it, true);
}

/// In a designated initializer of the class declaring stored property `p` that a subclass
/// overrides: `p` / `self.p` → its storage (`inherit::virtualize_overridden_stored`). The
/// initializer's parameters shadow bare names.
pub fn rename_stored_in_init(init: &mut InitDecl, map: &HashMap<String, String>) {
    let (members, strip) = (HashMap::default(), HashSet::default());
    let skip: HashSet<String> = init.params.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
    let mut r = Renamer { map, members: &members, skip, strip: &strip, stripped: HashMap::default(), types: None, statics: None, self_ty: vec![], self_members: Some(map), super_subs: None, existential: false, labeled_subs: None };
    if let Some(b) = &mut init.body {
        r.block(b);
    }
}

/// In a block (a property observer's body): `p` / `self.p` → its storage, except the names in
/// `skip` (the observer's own `newValue`/`oldValue`) (`observed_props.rs`).
pub fn rename_stored_in_block(b: &mut Block, map: &HashMap<String, String>, skip: HashSet<String>) {
    let (members, strip) = (HashMap::default(), HashSet::default());
    let mut r = Renamer { map, members: &members, skip, strip: &strip, stripped: HashMap::default(), types: None, statics: None, self_ty: vec![], self_members: Some(map), super_subs: None, existential: false, labeled_subs: None };
    r.block(b);
}

/// `super[i]` → `super.__subscript_get_A0(i)` and `super[i] = v` → `super.__subscript_set_A0(i, v)`
/// in the classes of `subs` (`inherit::subscripts_to_methods`).
pub fn super_subscripts_in(items: &mut [Item], subs: &SuperSubscripts) {
    let (map, members, strip) = (HashMap::default(), HashMap::default(), HashSet::default());
    let mut r = Renamer { map: &map, members: &members, skip: HashSet::default(), strip: &strip, stripped: HashMap::default(), types: None, statics: None, self_ty: vec![], self_members: None, super_subs: Some(subs), existential: false, labeled_subs: None };
    for it in items {
        r.item(it, false);
    }
}

/// `Sub.make()` / `Self.make()` (in `Sub`) → `Base.make()` for the static members a class
/// inherits (`inherit::redirect_statics`).
pub fn redirect_statics_in(items: &mut [Item], statics: &HashMap<String, HashMap<String, String>>) {
    let (map, members, strip) = (HashMap::default(), HashMap::default(), HashSet::default());
    let mut r = Renamer { map: &map, members: &members, skip: HashSet::default(), strip: &strip, stripped: HashMap::default(), types: None, statics: Some(statics), self_ty: vec![], self_members: None, super_subs: None, existential: false, labeled_subs: None };
    for it in items {
        r.item(it, false);
    }
}

/// Replace the type names in `types` by their types, and rename identifiers by `map` (the
/// replacements that are simple names, for expressions such as `Element.self`), throughout
/// some items and requirements (`same_type.rs`, #304).
pub fn substitute_in(items: &mut [Item], reqs: &mut [Requirement], map: &HashMap<String, String>, types: &HashMap<String, Type>) {
    let (members, strip) = (HashMap::default(), HashSet::default());
    let mut r = Renamer { map, members: &members, skip: HashSet::default(), strip: &strip, stripped: HashMap::default(), types: Some(types), statics: None, self_ty: vec![], self_members: None, super_subs: None, existential: false, labeled_subs: None };
    for it in items {
        r.item(it, true);
    }
    r.requirements(reqs);
}

/// A protocol written as a type without `any` (`let ledger: Ledger`, `func show(_ s: Shape)`) is
/// the existential `any Ledger`, as in Swift 5. Only protocols of `units` without associated
/// types; constraint positions and casts keep the bare name.
pub fn bare_protocol_existentials(units: &mut [Unit], externals: &mut [Unit]) {
    let mut protos: HashMap<String, Type> = HashMap::default();
    let mut other: HashSet<String> = HashSet::default();
    fn collect(items: &[Item], protos: &mut HashMap<String, Type>, other: &mut HashSet<String>) {
        for it in items {
            match &it.kind {
                ItemKind::Protocol(p) if !p.members.iter().any(|m| matches!(m.kind, ItemKind::AssociatedType(_))) => {
                    let path = Type { kind: TypeKind::Path(vec![PathSegment { name: p.name.clone(), generic_args: vec![] }]), span: p.name.span };
                    protos.insert(p.name.name.clone(), Type { kind: TypeKind::Any(vec![path]), span: p.name.span });
                }
                ItemKind::Protocol(p) => {
                    other.insert(p.name.name.clone());
                }
                ItemKind::Struct(s) | ItemKind::Class(s) => {
                    other.insert(s.name.name.clone());
                }
                ItemKind::Enum(e) => {
                    other.insert(e.name.name.clone());
                }
                ItemKind::TypeAlias(t) => {
                    other.insert(t.name.name.clone());
                }
                _ => {}
            }
        }
    }
    for u in units.iter().chain(externals.iter()) {
        collect(&u.file.items, &mut protos, &mut other);
    }
    protos.retain(|n, _| !other.contains(n));
    // `any CustomStringConvertible` (`[CustomStringConvertible]`): an `Any`, which prints the
    // value it holds, and whose `description` is that text
    const CSC: &str = "CustomStringConvertible";
    if !protos.contains_key(CSC) && !other.contains(CSC) && units.iter().chain(externals.iter()).any(|u| u.src.contains(CSC)) {
        protos.insert(CSC.into(), Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Any".into(), span: rustyswift_syntax::Span::DUMMY }, generic_args: vec![] }]), span: rustyswift_syntax::Span::DUMMY });
    }
    if protos.is_empty() {
        return;
    }
    let (map, members, strip) = (HashMap::default(), HashMap::default(), HashSet::default());
    let mut r = Renamer { map: &map, members: &members, skip: HashSet::default(), strip: &strip, stripped: HashMap::default(), types: Some(&protos), statics: None, self_ty: vec![], self_members: None, super_subs: None, existential: true, labeled_subs: None };
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for it in &mut u.file.items {
            r.item(it, false);
        }
    }
}

/// A subscript with a labeled index that the program's extension of a standard type declares
/// (`extension Collection { subscript(safe i: Index) -> Element? { … } }`), read-only: a method
/// `__subscript_safe(safe:)`, and each `x[safe: i]` its call. (The standard types' own
/// subscripts take one unlabeled index, so the label tells the program's apart.)
pub fn labeled_extension_subscripts(units: &mut [Unit], externals: &mut [Unit]) {
    let mut own: HashSet<String> = HashSet::default();
    for u in units.iter().chain(externals.iter()) {
        for it in &u.file.items {
            if let Some(n) = declared(it) {
                own.insert(n.to_string());
            }
        }
    }
    // (an extension of `Swift.Array` extends `Array`)
    let foreign = |it: &Item| match &it.kind {
        ItemKind::Extension(x) => match &x.ty.kind {
            TypeKind::Path(segs) => match segs.as_slice() {
                [t] => !own.contains(&t.name.name),
                [m, _] => m.name.name == "Swift",
                _ => false,
            },
            _ => true,
        },
        _ => false,
    };
    fn members_of(it: &mut Item) -> Option<&mut Vec<Item>> {
        match &mut it.kind {
            ItemKind::Extension(x) => Some(&mut x.members),
            ItemKind::Struct(s) | ItemKind::Class(s) => Some(&mut s.members),
            ItemKind::Enum(e) => Some(&mut e.members),
            ItemKind::Protocol(p) => Some(&mut p.members),
            _ => None,
        }
    }
    let labels_of = |d: &SubscriptDecl| -> Vec<Option<String>> { d.params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect() };
    let convertible = |d: &SubscriptDecl| labels_of(d).first().is_some_and(|l| l.is_some()) && d.setter.is_none() && d.getter.is_some();
    // the labels some other subscript uses (a type's own, a settable one): without the
    // receiver's type, a use with them stays a subscript, and so do the extensions' getters
    let mut other: HashSet<Vec<Option<String>>> = HashSet::default();
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for it in &mut u.file.items {
            let f = foreign(it);
            let Some(ms) = members_of(it) else { continue };
            for m in ms.iter() {
                if let ItemKind::Subscript(d) = &m.kind
                    && !(f && convertible(d))
                {
                    other.insert(labels_of(d));
                }
            }
        }
    }
    let mut subs: HashMap<Vec<Option<String>>, String> = HashMap::default();
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for it in &mut u.file.items {
            if !foreign(it) {
                continue;
            }
            let Some(ms) = members_of(it) else { continue };
            for m in ms.iter_mut() {
                let ItemKind::Subscript(d) = &m.kind else { continue };
                let labels = labels_of(d);
                if !convertible(d) || other.contains(&labels) {
                    continue;
                }
                let name = format!("__subscript_{}", labels.iter().map(|l| l.as_deref().unwrap_or("_")).collect::<Vec<_>>().join("_"));
                let ItemKind::Subscript(d) = std::mem::replace(&mut m.kind, ItemKind::Deinit(Block { stmts: vec![], span: m.span })) else { unreachable!() };
                m.kind = ItemKind::Func(FuncDecl { name: Ident { name: name.clone(), span: d.kw_span }, generics: d.generics, params: d.params, effects: Effects::default(), ret: Some(d.ret), body: d.getter });
                subs.insert(labels, name);
            }
        }
    }
    if subs.is_empty() {
        return;
    }
    let (map, members, strip) = (HashMap::default(), HashMap::default(), HashSet::default());
    let mut r = Renamer { map: &map, members: &members, skip: HashSet::default(), strip: &strip, stripped: HashMap::default(), types: None, statics: None, self_ty: vec![], self_members: None, super_subs: None, existential: false, labeled_subs: Some(&subs) };
    for u in units.iter_mut().chain(externals.iter_mut()) {
        for it in &mut u.file.items {
            r.item(it, false);
        }
    }
}

impl Renamer<'_> {
    /// Walk constraint positions (`: P`, `where T: P`, `extension P`): an existential rewrite
    /// leaves them alone.
    fn constraints(&mut self, f: impl FnOnce(&mut Self)) {
        let saved = self.types;
        if self.existential {
            self.types = None;
        }
        f(self);
        self.types = saved;
    }

    fn id(&self, i: &mut Ident) {
        if !self.skip.contains(&i.name)
            && let Some(n) = self.map.get(&i.name)
        {
            i.name = n.clone();
        }
    }

    /// Walk the members of the type `ty` with its own member names shadowing ours.
    fn type_body(&mut self, ty: Option<&str>, members: &mut [Item]) {
        let saved = self.skip.clone();
        if let Some(ms) = ty.and_then(|t| self.members.get(t)) {
            self.skip.extend(ms.iter().filter(|m| self.map.contains_key(*m)).cloned());
        }
        self.self_ty.push(ty.map(str::to_string));
        for m in members {
            self.item(m, true);
        }
        self.self_ty.pop();
        self.skip = saved;
    }

    /// `member`: the item is a member of a type (its own name is not renamed).
    fn item(&mut self, it: &mut Item, member: bool) {
        match &mut it.kind {
            ItemKind::Import(_) => {}
            ItemKind::Func(f) => {
                if !member {
                    self.id(&mut f.name);
                }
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
                if !member {
                    self.pattern(&mut v.pattern);
                } else if let PatternKind::Typed(_, t) = &mut v.pattern.kind {
                    self.ty(t);
                }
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
                let ty = s.name.name.clone();
                if !member {
                    self.id(&mut s.name);
                }
                self.generics(&mut s.generics);
                self.constraints(|r| r.types(&mut s.inherits));
                self.type_body(Some(&ty), &mut s.members);
            }
            ItemKind::Enum(e) => {
                let ty = e.name.name.clone();
                if !member {
                    self.id(&mut e.name);
                }
                self.generics(&mut e.generics);
                self.constraints(|r| r.types(&mut e.inherits));
                for c in &mut e.cases {
                    for p in c.payload.iter_mut().flatten() {
                        self.ty(&mut p.ty);
                    }
                    if let Some(v) = &mut c.raw_value {
                        self.expr(v);
                    }
                }
                self.type_body(Some(&ty), &mut e.members);
            }
            ItemKind::Protocol(p) => {
                let ty = p.name.name.clone();
                if !member {
                    self.id(&mut p.name);
                }
                self.constraints(|r| {
                    r.types(&mut p.inherits);
                    r.requirements(&mut p.where_clause);
                });
                self.type_body(Some(&ty), &mut p.members);
            }
            ItemKind::Extension(x) => {
                let ty = match &x.ty.kind {
                    TypeKind::Path(segs) => segs.last().map(|s| s.name.name.clone()),
                    _ => None,
                };
                self.constraints(|r| {
                    r.ty(&mut x.ty);
                    r.types(&mut x.inherits);
                    r.requirements(&mut x.where_clause);
                });
                self.type_body(ty.as_deref(), &mut x.members);
            }
            ItemKind::TypeAlias(t) => {
                if !member {
                    self.id(&mut t.name);
                }
                self.generics(&mut t.generics);
                self.ty(&mut t.ty);
            }
            ItemKind::AssociatedType(a) => {
                self.constraints(|r| r.types(&mut a.bounds));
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
            self.constraints(|r| r.types(&mut p.bounds));
        }
        self.constraints(|r| r.requirements(&mut g.where_clause));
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

    fn segments(&mut self, segs: &mut [PathSegment]) {
        if let Some(first) = segs.first_mut() {
            self.id(&mut first.name);
        }
        for s in segs {
            self.types(&mut s.generic_args);
        }
    }

    fn ty(&mut self, t: &mut Type) {
        if let Some(types) = self.types
            && let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && seg.generic_args.is_empty()
            && let Some(to) = types.get(&seg.name.name)
        {
            let sp = t.span;
            *t = to.clone();
            if matches!(t.kind, TypeKind::Path(_)) {
                t.span = sp;
            }
            return;
        }
        // `any P` written out, where P's existential is another type (`Any`)
        if self.existential
            && let Some(types) = self.types
            && let TypeKind::Any(ps) = &t.kind
            && let [Type { kind: TypeKind::Path(segs), .. }] = ps.as_slice()
            && let [seg] = segs.as_slice()
            && seg.generic_args.is_empty()
            && let Some(to) = types.get(&seg.name.name)
            && matches!(to.kind, TypeKind::Path(_))
        {
            let sp = t.span;
            *t = to.clone();
            t.span = sp;
            return;
        }
        if let TypeKind::Path(segs) = &mut t.kind
            && segs.len() > 1
            && segs[0].generic_args.is_empty()
            && self.strip.contains(&segs[0].name.name)
        {
            let q = segs.remove(0);
            self.stripped.insert(segs[0].name.span.lo, (q.name.name, segs[0].name.name.clone()));
        }
        match &mut t.kind {
            TypeKind::Path(segs) => self.segments(segs),
            TypeKind::Array(a) | TypeKind::Optional(a) | TypeKind::Suppressed(a) => self.ty(a),
            TypeKind::Dictionary(k, v) => {
                self.ty(k);
                self.ty(v);
            }
            TypeKind::Some(ts) | TypeKind::Any(ts) | TypeKind::Composition(ts) => self.constraints(|r| r.types(ts)),
            TypeKind::Tuple(ts, _) => self.types(ts),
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
        if let ExprKind::Member(b, n) = &e.kind
            && let ExprKind::Ident(q, g) = &b.kind
            && g.is_empty()
            && self.strip.contains(&q.name)
        {
            self.stripped.insert(n.span.lo, (q.name.clone(), n.name.clone()));
            // a construction's path (`Lib.Point(…)`) starts where the qualifier did
            self.stripped.entry(e.span.lo).or_insert_with(|| (q.name.clone(), n.name.clone()));
            e.kind = ExprKind::Ident(n.clone(), vec![]);
        }
        // `Swift.Dictionary<String, Int>()` (#442)
        if let ExprKind::Specialize(m, g) = &e.kind
            && let ExprKind::Member(b, n) = &m.kind
            && let ExprKind::Ident(q, qg) = &b.kind
            && qg.is_empty()
            && self.strip.contains(&q.name)
        {
            self.stripped.insert(n.span.lo, (q.name.clone(), n.name.clone()));
            // a construction's path (`Lib.Point(…)`) starts where the qualifier did
            self.stripped.entry(e.span.lo).or_insert_with(|| (q.name.clone(), n.name.clone()));
            e.kind = ExprKind::Ident(n.clone(), g.clone());
        }
        if let Some(subs) = self.super_subs
            && let Some(list) = self.self_ty.last().cloned().flatten().and_then(|c| subs.get(&c))
        {
            let find = |args: &[Arg]| {
                let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                list.iter().find(|(l, ..)| *l == labels).cloned()
            };
            let call = |name: String, sup: &Expr, mut args: Vec<Arg>, span| {
                for a in &mut args {
                    a.label = None;
                }
                let callee = Expr { kind: ExprKind::Member(Box::new(sup.clone()), Ident { name, span: sup.span }), span: sup.span };
                ExprKind::Call(Box::new(Expr { kind: callee.kind, span }), args)
            };
            match &e.kind {
                ExprKind::Assign(AssignOp::Assign, l, rhs)
                    if let ExprKind::Subscript(b, args) = &l.kind
                        && matches!(b.kind, ExprKind::Super)
                        && let Some((_, _, Some(set))) = find(args) =>
                {
                    let mut a = args.clone();
                    a.push(Arg { label: None, value: (**rhs).clone(), span: rhs.span });
                    e.kind = call(set, b, a, l.span);
                }
                ExprKind::Subscript(b, args) if matches!(b.kind, ExprKind::Super) && let Some((_, get, _)) = find(args) => {
                    e.kind = call(get, b, args.clone(), e.span);
                }
                _ => {}
            }
        }
        if let Some(subs) = self.labeled_subs
            && let ExprKind::Subscript(b, args) = &e.kind
            && let Some(name) = subs.get(&args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect::<Vec<_>>())
        {
            let callee = Expr { kind: ExprKind::Member(b.clone(), Ident { name: name.clone(), span: b.span }), span: b.span };
            e.kind = ExprKind::Call(Box::new(callee), args.clone());
        }
        if let Some(m) = self.self_members
            && let ExprKind::Member(b, n) = &mut e.kind
            && matches!(b.kind, ExprKind::SelfValue)
            && let Some(to) = m.get(&n.name)
        {
            n.name = to.clone();
        }
        if let Some(statics) = self.statics
            && let ExprKind::Member(b, n) = &mut e.kind
        {
            let owner = match &b.kind {
                ExprKind::Ident(q, g) if g.is_empty() => Some(q.name.clone()),
                ExprKind::SelfType => self.self_ty.last().cloned().flatten(),
                _ => None,
            };
            if let Some(a) = owner.and_then(|o| statics.get(&o)).and_then(|m| m.get(&n.name)) {
                b.kind = ExprKind::Ident(Ident { name: a.clone(), span: b.span }, vec![]);
            }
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
                self.constraints(|r| r.ty(t));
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
                    self.segments(segs);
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
            PatternKind::Typed(p, t) => {
                self.pattern(p);
                self.ty(t);
            }
            PatternKind::Cast(p, t) => {
                self.pattern(p);
                self.constraints(|r| r.ty(t));
            }
            PatternKind::Is(t) => self.constraints(|r| r.ty(t)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::source_name;

    #[test]
    fn strips_the_file_suffix() {
        assert_eq!(source_name("limit__file1"), "limit");
        assert_eq!(source_name("Point__file12"), "Point");
        assert_eq!(source_name("limit"), "limit");
        assert_eq!(source_name("__file1"), "__file1");
        assert_eq!(source_name("a__filex"), "a__filex");
    }
}
