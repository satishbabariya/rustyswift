//! Class hierarchies (`docs/design/proposals/class-inheritance.md`, step 1).
//!
//! [`Hierarchy`] records each class's superclass and subclasses and classifies the classes
//! (section 2.1 of the proposal): a *plain* class (no superclass, no subclass, not `open`) is
//! lowered exactly as before; a *dispatch* class (one with a subclass, or `open`) and a *leaf*
//! (a subclass without subclasses) get the inheritance lowering.
//!
//! [`check`] reports Swift's declaration errors for hierarchies before anything is lowered: a
//! superclass that is not first, several superclasses, a `final` superclass, a cycle, a struct
//! or enum inheriting from a class, actor inheritance, and the `override` rules (a missing or
//! extraneous `override`, overriding a `final` member, a member declared in an extension, a
//! changed property type, a read-only override of a mutable property, and a different return
//! type, which rustyswift does not support yet).

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::ast::*;
use rustyswift_syntax::{Diagnostic, Span};

use crate::index::type_head_name;
use crate::overloads::type_text;

/// How a class is lowered (proposal, section 2.1). The lowering starts using it in step 2.
#[cfg_attr(not(test), allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClassKind {
    /// no superclass, no subclass, not `open`: today's lowering, unchanged
    Plain,
    /// has a subclass, or is `open`: its type is a trait object over its dispatch trait
    Dispatch,
    /// has a superclass, no subclass, not `open`: a concrete, final class
    Leaf,
}

/// The classes of the crate (and of imported interfaces) and how they inherit.
#[derive(Clone, Debug, Default)]
pub struct Hierarchy {
    /// class → its superclass
    pub superclass: HashMap<String, String>,
    /// class → its direct subclasses, in declaration order
    pub subclasses: HashMap<String, Vec<String>>,
    /// `final class`
    pub final_classes: HashSet<String>,
    /// `open class`
    pub open_classes: HashSet<String>,
    /// a generic class → its type parameters' names
    pub generics: HashMap<String, Vec<String>>,
    /// class → the type arguments of its superclass (`class IntBox: Box<Int>` → `[Int]`), in
    /// terms of its own type parameters
    pub super_args: HashMap<String, Vec<Type>>,
    /// the classes of the hierarchies with overridable type members (a `class func`, a
    /// computed `class var` or a `required init`), which get metatypes (`lower/meta.rs`)
    pub meta: HashSet<String>,
    /// a class of `meta` → the Rust names of its computed type members (functions by their
    /// mangled name, a property's getter by its name and its setter as `ts_set_<name>`), each
    /// with whether it is a new overridable member (a slot of the class's metatype trait)
    pub meta_members: HashMap<String, Vec<(String, bool)>>,
    /// a class of `meta` → the mangled names of its `required` initializers
    pub meta_inits: HashMap<String, Vec<String>>,
}

impl Hierarchy {
    pub fn build(items: &[Item]) -> Hierarchy {
        let classes = class_names(items);
        let mut h = Hierarchy::default();
        for it in items {
            let ItemKind::Class(s) = &it.kind else { continue };
            let name = s.name.name.clone();
            if it.mods.is_final {
                h.final_classes.insert(name.clone());
            }
            if it.mods.subclassing_mod("open").is_some() {
                h.open_classes.insert(name.clone());
            }
            if !s.generics.params.is_empty() {
                h.generics.insert(name.clone(), s.generics.params.iter().map(|p| p.name.name.clone()).collect());
            }
            if let Some(t) = s.inherits.iter().find(|t| type_head_name(t).is_some_and(|n| classes.contains(&n) && n != name))
                && let Some(sup) = type_head_name(t)
            {
                if let TypeKind::Path(segs) = &t.kind
                    && let Some(last) = segs.last()
                    && !last.generic_args.is_empty()
                {
                    h.super_args.insert(name.clone(), last.generic_args.clone());
                }
                h.subclasses.entry(sup.clone()).or_default().push(name.clone());
                h.superclass.insert(name, sup);
            }
        }
        h.meta = h.meta_classes(items);
        for it in items {
            let ItemKind::Class(s) = &it.kind else { continue };
            if !h.meta.contains(&s.name.name) {
                continue;
            }
            let mut members = vec![];
            let mut inits = vec![];
            // the class's own members, then those of its extensions: a type member of an
            // extension cannot be overridden (Swift's rule), but `Self` in it is still the class
            // it was called on, so it is a body taking the metatype, with no slot
            let exts = items.iter().filter_map(|x| match &x.kind {
                ItemKind::Extension(x) if type_head_name(&x.ty).as_deref() == Some(s.name.name.as_str()) => Some(x.members.iter().map(|m| (m, true))),
                _ => None,
            });
            for (m, in_ext) in s.members.iter().map(|m| (m, false)).chain(exts.flatten()) {
                let slot = !in_ext && m.mods.is_class && !m.mods.is_final && m.mods.subclassing_mod("override").is_none();
                match &m.kind {
                    ItemKind::Func(f) if m.mods.is_static => {
                        let slot = slot && type_member_slot(f);
                        members.push((crate::index::mangle(&f.name.name, &crate::index::param_labels(&f.params)), slot));
                    }
                    ItemKind::Var(v) if m.mods.is_static && v.getter.is_some() => {
                        if let PatternKind::Ident(id) = &v.pattern.kind {
                            members.push((id.name.clone(), slot));
                            if v.setter.is_some() {
                                members.push((format!("ts_set_{}", id.name), slot));
                            }
                        }
                    }
                    ItemKind::Init(i) if !in_ext && m.mods.subclassing_mod("required").is_some() && i.generics.params.is_empty() => {
                        inits.push(crate::index::init_mangled(i));
                    }
                    _ => {}
                }
            }
            h.meta_members.insert(s.name.name.clone(), members);
            h.meta_inits.insert(s.name.name.clone(), inits);
        }
        h
    }

    /// The classes of the non-generic hierarchies (a dispatch root and its subclasses) in
    /// which a class declares a `class func`, a computed `class var` that is not `final`, or a
    /// `required init`, and of those with an `open` root.
    fn meta_classes(&self, items: &[Item]) -> HashSet<String> {
        let dynamic = |m: &Item| match &m.kind {
            ItemKind::Func(f) => m.mods.is_class && !m.mods.is_final && type_member_slot(f),
            ItemKind::Var(v) => m.mods.is_class && !m.mods.is_final && v.getter.is_some(),
            ItemKind::Init(_) => m.mods.subclassing_mod("required").is_some(),
            _ => false,
        };
        let has: HashSet<&str> = items
            .iter()
            .filter_map(|it| match &it.kind {
                ItemKind::Class(s) if s.members.iter().any(dynamic) => Some(s.name.name.as_str()),
                _ => None,
            })
            .collect();
        let mut out = HashSet::default();
        for it in items {
            let ItemKind::Class(s) = &it.kind else { continue };
            let root = &s.name.name;
            if self.superclass.contains_key(root) || self.kind(root) != ClassKind::Dispatch {
                continue;
            }
            let mut tree = vec![root.clone()];
            let mut i = 0;
            while i < tree.len() {
                tree.extend(self.subclasses.get(&tree[i]).cloned().unwrap_or_default());
                i += 1;
            }
            // (an `open` root always: a library and its clients see the same metatypes, whatever
            // classes either one adds)
            if (self.open_classes.contains(root) || tree.iter().any(|c| has.contains(c.as_str()))) && !tree.iter().any(|c| self.generics.contains_key(c)) {
                out.extend(tree);
            }
        }
        out
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn kind(&self, class: &str) -> ClassKind {
        if self.subclasses.contains_key(class) || self.open_classes.contains(class) {
            ClassKind::Dispatch
        } else if self.superclass.contains_key(class) {
            ClassKind::Leaf
        } else {
            ClassKind::Plain
        }
    }

    /// The type arguments of ancestor `a` as seen from `class`, in terms of `class`'s own type
    /// parameters (`class Sub<U>: Box<[U]>` → `Box`'s are `[[U]]`); empty when `a` is not generic.
    pub fn ancestor_args(&self, class: &str, a: &str) -> Vec<Type> {
        let mut at = class.to_string();
        // the substitution from `at`'s parameters to `class`'s terms
        let mut map: HashMap<String, Type> = HashMap::default();
        let mut seen = HashSet::default();
        while let Some(sup) = self.superclass.get(&at).cloned() {
            if !seen.insert(at.clone()) {
                break;
            }
            let args: Vec<Type> = self.super_args.get(&at).map(|v| v.iter().map(|t| crate::lower::tyenv::subst(t, &map, None)).collect()).unwrap_or_default();
            map = self.generics.get(&sup).map(|ps| ps.iter().cloned().zip(args.iter().cloned()).collect()).unwrap_or_default();
            if sup == a {
                return args;
            }
            at = sup;
        }
        vec![]
    }

    /// The map from ancestor `a`'s type parameters to their arguments as seen from `class`.
    pub fn ancestor_subst(&self, class: &str, a: &str) -> HashMap<String, Type> {
        let args = self.ancestor_args(class, a);
        self.generics.get(a).map(|ps| ps.iter().cloned().zip(args).collect()).unwrap_or_default()
    }

    /// Is `class` or one of its superclasses generic?
    pub fn generic_chain(&self, class: &str) -> bool {
        self.generics.contains_key(class) || self.ancestors(class).iter().any(|a| self.generics.contains_key(a))
    }

    /// The superclass chain of `class`, nearest first (stops at a cycle).
    pub fn ancestors(&self, class: &str) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        let mut at = class;
        while let Some(s) = self.superclass.get(at) {
            if s == class || out.contains(s) {
                break;
            }
            out.push(s.clone());
            at = s;
        }
        out
    }
}

fn class_names(items: &[Item]) -> HashSet<String> {
    items
        .iter()
        .filter_map(|it| match &it.kind {
            ItemKind::Class(s) => Some(s.name.name.clone()),
            _ => None,
        })
        .collect()
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum MemberKind {
    Method,
    Property,
    Init,
    Subscript,
}

/// What the override rules need to know about a class member.
#[derive(Clone, Debug)]
struct Member {
    kind: MemberKind,
    name: String,
    labels: Vec<Option<String>>,
    params: Vec<String>,
    ret: Option<String>,
    /// the parameter and result types, for a generic superclass's substitution
    param_tys: Vec<Type>,
    ret_ty: Option<Type>,
    is_static: bool,
    /// a `class` type member (overridable unless `final`)
    is_class: bool,
    is_final: bool,
    /// declared in an extension of the class
    in_extension: bool,
    /// a stored property
    stored: bool,
    /// a property that can be assigned (a stored `var`, or a computed one with a setter)
    settable: bool,
    convenience: bool,
    /// a generic or `async` function
    generic: bool,
    is_async: bool,
    /// an `async` function with an `inout` parameter, which a metatype slot (a boxed future
    /// that borrows only the metatype) cannot take
    async_inout: bool,
    span: Span,
    mods: Modifiers,
}

/// Whether a `class func` gets a slot in its class's metatype trait (`lower/meta.rs`), so
/// that a subclass can override it: not a generic one, and not an `async` one with an `inout`
/// parameter (its slot returns a boxed future that borrows only the metatype).
pub fn type_member_slot(f: &FuncDecl) -> bool {
    f.generics.params.is_empty() && !(f.effects.is_async && f.params.iter().any(|p| matches!(p.mode, ParamMode::Inout)))
}

impl Member {
    fn describe(&self) -> &'static str {
        match self.kind {
            MemberKind::Method if self.is_class => "class method",
            MemberKind::Method if self.is_static => "static method",
            MemberKind::Method => "instance method",
            MemberKind::Property if self.is_class => "class property",
            MemberKind::Property if self.is_static => "static property",
            MemberKind::Property => "property",
            MemberKind::Init => "initializer",
            MemberKind::Subscript => "subscript",
        }
    }

    fn signature(&self) -> String {
        match self.kind {
            MemberKind::Property => self.name.clone(),
            _ => crate::overloads::signature(&self.name, &self.labels),
        }
    }

    /// This member of a generic class as a subclass sees it (`T` replaced by the arguments).
    fn substituted(&self, map: &HashMap<String, Type>) -> Member {
        if map.is_empty() {
            return self.clone();
        }
        let mut m = self.clone();
        m.param_tys = self.param_tys.iter().map(|t| crate::lower::tyenv::subst(t, map, None)).collect();
        m.params = m.param_tys.iter().zip(&self.params).map(|(t, old)| format!("{}{}", type_text(t), if old.ends_with("...") { "..." } else { "" })).collect();
        m.ret_ty = self.ret_ty.as_ref().map(|t| crate::lower::tyenv::subst(t, map, None));
        if let Some(t) = &m.ret_ty {
            m.ret = Some(type_text(t));
        }
        m
    }

    /// Why this `class` member cannot be overridden by rustyswift: generic, or `async` with an
    /// `inout` parameter (`type_member_slot`).
    fn not_overridable_type_member(&self) -> Option<(&'static str, &'static str)> {
        if self.generic {
            Some(("generic", ""))
        } else if self.async_inout {
            Some(("`async`", " with an `inout` parameter"))
        } else {
            None
        }
    }

    /// The same declaration as `other` for overriding: kind, name, labels and parameter types.
    fn same_slot(&self, other: &Member) -> bool {
        self.kind == other.kind && self.name == other.name && (self.kind == MemberKind::Property || (self.labels == other.labels && self.params == other.params))
    }
}

fn members_of(items: &[Item], in_extension: bool) -> Vec<Member> {
    let mut out = vec![];
    for m in items {
        let base = |kind, name: String, params: &[Param], ret: Option<String>| Member {
            kind,
            name,
            labels: params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect(),
            params: params.iter().map(|p| format!("{}{}", type_text(&p.ty), if p.variadic { "..." } else { "" })).collect(),
            ret,
            param_tys: params.iter().map(|p| p.ty.clone()).collect(),
            ret_ty: None,
            is_static: m.mods.is_static,
            is_class: m.mods.is_class,
            is_final: m.mods.is_final,
            in_extension,
            stored: false,
            settable: false,
            convenience: m.mods.is_convenience,
            generic: false,
            is_async: false,
            async_inout: false,
            span: m.span,
            mods: m.mods.clone(),
        };
        match &m.kind {
            ItemKind::Func(f) => {
                let mut x = base(MemberKind::Method, f.name.name.clone(), &f.params, Some(f.ret.as_ref().map_or("()".to_string(), type_text)));
                x.ret_ty = f.ret.clone();
                x.span = f.name.span;
                x.generic = !f.generics.params.is_empty();
                x.is_async = f.effects.is_async;
                x.async_inout = f.effects.is_async && !type_member_slot(f);
                out.push(x);
            }
            ItemKind::Init(i) => {
                let mut x = base(MemberKind::Init, "init".into(), &i.params, None);
                x.span = i.kw_span;
                out.push(x);
            }
            ItemKind::Subscript(s) => {
                let mut x = base(MemberKind::Subscript, "subscript".into(), &s.params, Some(type_text(&s.ret)));
                x.ret_ty = Some(s.ret.clone());
                x.span = s.kw_span;
                x.settable = s.setter.is_some();
                out.push(x);
            }
            ItemKind::Var(v) => {
                let stored = v.getter.is_none();
                for (n, ty) in stored_names(&v.pattern, v.ty.as_ref()) {
                    // `var size = 0`: the initializer's literal or constructed type
                    let ty = ty.or_else(|| v.init.as_ref().and_then(|e| crate::index::swift_literal_type(e).or_else(|| crate::index::constructed_type(e))));
                    let mut x = base(MemberKind::Property, n, &[], ty.as_ref().map(type_text));
                    x.ret_ty = ty.clone();
                    if let PatternKind::Ident(id) = &v.pattern.kind {
                        x.span = id.span;
                    }
                    // an observer-only override (`override var x: T { didSet { … } }`) keeps the
                    // stored property it overrides
                    x.stored = stored && !(m.mods.subclassing_mod("override").is_some() && (v.will_set.is_some() || v.did_set.is_some()));
                    x.settable = (stored && !v.is_let) || v.setter.is_some();
                    out.push(x);
                }
            }
            _ => {}
        }
    }
    out
}

fn stored_names(p: &Pattern, ty: Option<&Type>) -> Vec<(String, Option<Type>)> {
    match &p.kind {
        PatternKind::Ident(id) => vec![(id.name.clone(), ty.cloned())],
        PatternKind::Typed(inner, t) => stored_names(inner, Some(t)),
        _ => vec![],
    }
}

/// The hierarchy passes (`subscripts_to_methods`, `virtualize_overridden_stored`,
/// `synthesize_inits`, `redirect_statics`), over the crate's items and its libraries' interfaces
/// together. A library ran the same passes on its own classes, so a client sees them as the
/// library compiled them (their inherited inits, subscript methods, virtual properties) and its
/// own subclasses of them get the inherited members. Only the crate's own diagnostics are kept.
pub fn rewrite_with_externals(file: &mut File, externals: &mut [crate::module::Unit]) -> Vec<Diagnostic> {
    if externals.is_empty() {
        let mut diags = vec![];
        subscripts_to_methods(file);
        diags.extend(virtualize_overridden_stored(file));
        diags.extend(synthesize_inits(file));
        redirect_statics(file);
        return diags;
    }
    let own = file.items.len();
    let counts: Vec<usize> = externals.iter().map(|u| u.file.items.len()).collect();
    let mut all = File { items: std::mem::take(&mut file.items), span: file.span, inactive: vec![], actor_fn_types: file.actor_fn_types };
    for u in externals.iter_mut() {
        all.items.append(&mut u.file.items);
    }
    let mut diags = vec![];
    subscripts_to_methods(&mut all);
    diags.extend(virtualize_overridden_stored(&mut all));
    diags.extend(synthesize_inits(&mut all));
    redirect_statics(&mut all);
    let mut rest = all.items.split_off(own);
    file.items = all.items;
    for (u, n) in externals.iter_mut().zip(counts) {
        let tail = rest.split_off(n);
        u.file.items = rest;
        rest = tail;
    }
    let ours = |sp: Span| file.items.iter().any(|it| it.span.lo <= sp.lo && sp.hi <= it.span.hi);
    diags.retain(|d| ours(d.span));
    diags
}

/// Swift's declaration errors for class hierarchies. `externals` are imported interfaces: their
/// classes may be superclasses.
pub fn check(file: &File, externals: &[&File]) -> Vec<Diagnostic> {
    let all: Vec<Item> = file.items.iter().chain(externals.iter().flat_map(|f| f.items.iter())).cloned().collect();
    let h = Hierarchy::build(&all);
    let classes = class_names(&all);
    let extern_classes: HashSet<String> = externals.iter().flat_map(|f| class_names(&f.items)).collect();
    let mut diags = vec![];
    // Swift's rule for a class's methods: `Self` only as the whole result, or `Self?`
    let actor_names: HashSet<&str> = all.iter().filter_map(|it| match &it.kind {
        ItemKind::Class(s) if it.mods.is_actor => Some(s.name.name.as_str()),
        _ => None,
    }).collect();
    let class_members = file.items.iter().flat_map(|it| match &it.kind {
        ItemKind::Class(s) if !it.mods.is_actor => s.members.iter().collect::<Vec<_>>(),
        ItemKind::Extension(x) if type_head_name(&x.ty).is_some_and(|n| classes.contains(&n) && !actor_names.contains(n.as_str())) => x.members.iter().collect(),
        _ => vec![],
    });
    for m in class_members {
        if let ItemKind::Func(f) = &m.kind
            && let Some(r) = &f.ret
            && crate::lower::mentions_self_value(r)
            && !matches!(&r.kind, TypeKind::SelfType)
            && !matches!(&r.kind, TypeKind::Optional(w) if matches!(w.kind, TypeKind::SelfType))
        {
            diags.push(Diagnostic::error(f.name.span, "covariant 'Self' or 'Self?' can only appear at the top level of method result type"));
        }
    }
    self_conformances(file, &all, &h, &classes, &mut diags);
    // each class's members: its body, then its extensions
    let mut members: HashMap<String, Vec<Member>> = HashMap::default();
    let mut actors: HashSet<String> = HashSet::default();
    for it in &all {
        match &it.kind {
            ItemKind::Class(s) => {
                // a class without a designated init whose properties all have initial values has
                // Swift's implicit `init()`
                let mut ms = s.members.clone();
                // (a subclass without one inherits its superclass's inits instead, which the
                // override check finds by walking up)
                if !h.superclass.contains_key(&s.name.name)
                    && !ms.iter().any(|m| matches!(m.kind, ItemKind::Init(_)) && !m.mods.is_convenience)
                    && props_have_defaults(&ms)
                {
                    let sp = s.name.span;
                    let decl = InitDecl { failable: false, generics: Generics::default(), params: vec![], effects: Effects::default(), body: None, kw_span: sp, rust_base: None };
                    ms.push(Item { attrs: vec![], vis: it.vis, mods: Modifiers::default(), kind: ItemKind::Init(decl), span: sp });
                }
                members.entry(s.name.name.clone()).or_default().extend(members_of(&ms, false));
                if it.mods.is_actor {
                    actors.insert(s.name.name.clone());
                }
            }
            ItemKind::Extension(x) => {
                if let Some(n) = type_head_name(&x.ty).filter(|n| classes.contains(n)) {
                    members.entry(n).or_default().extend(members_of(&x.members, true));
                }
            }
            _ => {}
        }
    }
    let ours = |sp: Span| file.items.iter().any(|it| it.span.lo <= sp.lo && sp.hi <= it.span.hi);
    for it in &file.items {
        if let ItemKind::Class(s) = &it.kind {
            let name = &s.name.name;
            // the inheritance clause
            let supers: Vec<(usize, &Type, String)> = s.inherits.iter().enumerate().filter_map(|(i, t)| type_head_name(t).filter(|n| classes.contains(n)).map(|n| (i, t, n))).collect();
            if let [(_, _, a), (_, t, b), ..] = supers.as_slice() {
                diags.push(Diagnostic::error(t.span, format!("multiple inheritance from classes '{a}' and '{b}'")));
            }
            // `class H<T>: T`
            for t in &s.inherits {
                if let Some(n) = type_head_name(t).filter(|n| s.generics.params.iter().any(|p| &p.name.name == n)) {
                    diags.push(Diagnostic::error(t.span, format!("inheritance from non-protocol, non-class type '{n}'")));
                }
            }
            if let Some((i, t, sup)) = supers.first() {
                // the superclass's type arguments: as many as its parameters
                let got = match &t.kind {
                    TypeKind::Path(segs) => segs.last().map_or(0, |s| s.generic_args.len()),
                    _ => 0,
                };
                let want = h.generics.get(sup).map_or(0, Vec::len);
                if got != want {
                    let msg = if want == 0 {
                        format!("cannot specialize non-generic type '{sup}'")
                    } else if got == 0 {
                        format!("reference to generic type '{sup}' requires arguments in <...>")
                    } else {
                        let more = if got > want { "many" } else { "few" };
                        format!("generic type '{sup}' specialized with too {more} type parameters (got {got}, but expected {want})")
                    };
                    diags.push(Diagnostic::error(t.span, msg));
                    continue;
                }
                if *i > 0 {
                    diags.push(Diagnostic::error(t.span, format!("superclass '{sup}' must appear first in the inheritance clause")));
                }
                if actors.contains(name) || actors.contains(sup) {
                    diags.push(Diagnostic::error(t.span, "actor types do not support inheritance"));
                } else if h.final_classes.contains(sup) {
                    diags.push(Diagnostic::error(t.span, format!("inheritance from a final class '{sup}'")));
                } else if extern_classes.contains(sup) && !h.open_classes.contains(sup) {
                    // Swift's access rule: only an `open` class is subclassed outside its module
                    diags.push(Diagnostic::error(t.span, format!("cannot inherit from non-open class '{sup}' outside of its defining module")));
                } else if h.open_classes.contains(name) && !extern_classes.contains(sup) && !h.open_classes.contains(sup) {
                    diags.push(Diagnostic::error(t.span, format!("superclass '{sup}' of open class '{name}' must be open")));
                }
                if sup == name || h.ancestors(sup).contains(name) {
                    diags.push(Diagnostic::error(s.name.span, format!("'{name}' inherits from itself")));
                    continue;
                }
            }
            check_members(name, &h, &members, &extern_classes, &mut diags);
        }
        // a struct or enum cannot inherit from a class, and its members cannot be `override`
        let (tname, inherits, ms): (&Ident, &[Type], &[Item]) = match &it.kind {
            ItemKind::Struct(s) => (&s.name, &s.inherits, &s.members),
            ItemKind::Enum(e) => (&e.name, &e.inherits, &e.members),
            _ => continue,
        };
        for t in inherits {
            if let Some(n) = type_head_name(t).filter(|n| classes.contains(n)) {
                diags.push(Diagnostic::error(t.span, format!("non-class type '{}' cannot inherit from class '{n}'", tname.name)));
            }
        }
        for m in ms {
            non_class_mods(m, &tname.name, &mut diags);
        }
    }
    // `override` / `required` on a top-level declaration or in a struct or enum extension
    for it in &file.items {
        match &it.kind {
            ItemKind::Extension(x) if !type_head_name(&x.ty).is_some_and(|n| classes.contains(&n)) => {
                let owner = type_head_name(&x.ty).unwrap_or_default();
                for m in &x.members {
                    non_class_mods(m, &owner, &mut diags);
                }
            }
            ItemKind::Func(_) | ItemKind::Var(_) => {
                if let Some(sp) = it.mods.subclassing_mod("override") {
                    diags.push(Diagnostic::error(sp, "'override' can only be specified on class members"));
                }
            }
            _ => {}
        }
    }
    // `open`: only a class and its overridable members
    const NOT_OPEN: &str = "only classes and overridable class members can be declared 'open'; use 'public'";
    for it in &file.items {
        let members: &[Item] = match &it.kind {
            ItemKind::Class(s) => &s.members,
            ItemKind::Struct(s) => &s.members,
            ItemKind::Enum(e) => &e.members,
            // (a class extension's members cannot be overridden: the override check reports it)
            ItemKind::Extension(x) if !type_head_name(&x.ty).is_some_and(|n| classes.contains(&n)) => &x.members,
            _ => &[],
        };
        if let Some(sp) = it.mods.subclassing_mod("open")
            && (!matches!(it.kind, ItemKind::Class(_)) || it.mods.is_final || it.mods.is_actor)
        {
            diags.push(Diagnostic::error(sp, NOT_OPEN));
        }
        let class = matches!(it.kind, ItemKind::Class(_)) && !it.mods.is_actor;
        for m in members {
            let Some(sp) = m.mods.subclassing_mod("open") else { continue };
            if matches!(&m.kind, ItemKind::Var(v) if v.is_let) && class {
                diags.push(Diagnostic::error(sp, "'let' properties are implicitly 'final'; use 'public' instead of 'open'"));
            } else if !class || (m.mods.is_static && !m.mods.is_class) || m.mods.is_final || !matches!(m.kind, ItemKind::Func(_) | ItemKind::Var(_) | ItemKind::Subscript(_)) {
                diags.push(Diagnostic::error(sp, NOT_OPEN));
            }
        }
    }
    diags.retain(|d| ours(d.span));
    diags
}

fn non_class_mods(m: &Item, owner: &str, diags: &mut Vec<Diagnostic>) {
    if let Some(sp) = m.mods.subclassing_mod("override") {
        diags.push(Diagnostic::error(sp, "'override' can only be specified on class members"));
    }
    if let Some(sp) = m.mods.subclassing_mod("required") {
        diags.push(Diagnostic::error(sp, format!("'required' initializer in non-class type '{owner}'")));
    }
}

fn check_members(class: &str, h: &Hierarchy, members: &HashMap<String, Vec<Member>>, extern_classes: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    let Some(own) = members.get(class) else { return };
    let ancestors = h.ancestors(class);
    let direct = ancestors.first();
    for m in own {
        if let Some(sp) = m.mods.subclassing_mod("required")
            && m.kind != MemberKind::Init
        {
            diags.push(Diagnostic::error(sp, "'required' may only be used on 'init' declarations"));
        }
        let overriding = m.mods.subclassing_mod("override");
        // a generic ancestor's members as this class sees them
        let seen = |a: &String| -> Vec<Member> {
            let map = h.ancestor_subst(class, a);
            members.get(a).map(|ms| ms.iter().map(|x| x.substituted(&map)).collect()).unwrap_or_default()
        };
        // the overridden declaration: the nearest ancestor's (an init: the superclass's own)
        let found: Option<(&String, Member)> = if m.kind == MemberKind::Init {
            // the superclass's own inits, or (when it declares no designated init) those it inherits
            let has_designated = |c: &String| members.get(c).is_some_and(|ms| ms.iter().any(|x| x.kind == MemberKind::Init && !x.convenience));
            let from = direct.and_then(|d| if has_designated(d) { Some(d) } else { ancestors.iter().find(|a| has_designated(a)) });
            from.and_then(|d| seen(d).into_iter().find(|x| x.same_slot(m)).map(|x| (d, x)))
        } else {
            ancestors.iter().find_map(|a| seen(a).into_iter().find(|x| x.same_slot(m) && x.is_static == m.is_static).map(|x| (a, x)))
        };
        let found = found.as_ref().map(|(a, x)| (*a, x));
        let Some(osp) = overriding else {
            // no `override`: it must not redeclare an inherited member
            if let Some((_, base)) = found {
                // (`required` on an init implies `override`)
                if m.kind == MemberKind::Init && (base.convenience || m.convenience || m.mods.subclassing_mod("required").is_some()) {
                    continue;
                }
                if m.kind == MemberKind::Property && m.stored {
                    diags.push(Diagnostic::error(m.span, format!("cannot override with a stored property '{}'", m.name)));
                } else {
                    diags.push(Diagnostic::error(m.span, "overriding declaration requires an 'override' keyword").with_label(base.span, format!("overridden declaration `{}` is here", base.signature())));
                }
            }
            continue;
        };
        let Some((owner, base)) = found else {
            let what = match m.kind {
                MemberKind::Method => "method does not override any method from its superclass",
                MemberKind::Property => "property does not override any property from its superclass",
                MemberKind::Init => "initializer does not override a designated initializer from its superclass",
                MemberKind::Subscript => "subscript does not override any subscript from its superclass",
            };
            diags.push(Diagnostic::error(osp, what));
            continue;
        };
        if m.in_extension {
            diags.push(Diagnostic::error(osp, "overriding non-@objc declarations from extensions is not supported"));
            continue;
        }
        if base.in_extension {
            diags.push(
                Diagnostic::error(osp, format!("non-@objc {} '{}' is declared in extension of '{owner}' and cannot be overridden", base.describe(), base.signature()))
                    .with_label(base.span, "declared here"),
            );
            continue;
        }
        if base.is_final {
            let d = base.describe();
            diags.push(Diagnostic::error(osp, format!("{d} overrides a 'final' {d}")).with_label(base.span, format!("`{}` declared `final` here", base.signature())));
            continue;
        }
        if m.kind != MemberKind::Init && extern_classes.contains(owner.as_str()) && base.mods.subclassing_mod("open").is_none() {
            // Swift's access rule: only an `open` member is overridden outside its module
            let what = if m.kind == MemberKind::Property { "property" } else { base.describe() };
            diags.push(Diagnostic::error(osp, format!("overriding non-open {what} outside of its defining module")));
            continue;
        }
        if m.kind == MemberKind::Init && base.convenience {
            diags.push(Diagnostic::error(osp, "initializer does not override a designated initializer from its superclass"));
            continue;
        }
        if m.is_static {
            // `static` is `final class`: Swift's error
            if !base.is_class {
                let what = if m.kind == MemberKind::Property { "property" } else { "method" };
                diags.push(Diagnostic::error(osp, format!("cannot override static {what}")).with_label(base.span, "overridden declaration is here"));
                continue;
            }
            // a generic `class func`, or an `async` one with an `inout` parameter: not in the
            // metatype's trait (`type_member_slot`)
            if let Some((what, with)) = base.not_overridable_type_member() {
                diags.push(
                    Diagnostic::error(osp, format!("overriding the {what} `class func` `{}`{with} is not supported in rustyswift yet", m.signature()))
                        .with_note("such a class method is called statically; make it `static`, or an instance method"),
                );
                continue;
            }
            // a generic class's: no metatype (`Hierarchy::meta`)
            if !h.meta.contains(class) {
                diags.push(Diagnostic::error(osp, format!("overriding the {} `{}` in a generic class hierarchy is not supported in rustyswift yet", base.describe(), m.signature())));
                continue;
            }
        }
        match m.kind {
            MemberKind::Property => {
                if m.stored {
                    diags.push(Diagnostic::error(m.span, format!("cannot override with a stored property '{}'", m.name)));
                } else if let (Some(a), Some(b)) = (&m.ret, &base.ret)
                    && a != b
                {
                    diags.push(Diagnostic::error(m.span, format!("property '{}' with type '{a}' cannot override a property with type '{b}'", m.name)));
                } else if base.settable && !m.settable {
                    diags.push(Diagnostic::error(m.span, format!("cannot override mutable property with read-only property '{}'", m.name)));
                }
            }
            MemberKind::Method | MemberKind::Subscript => {
                if m.kind == MemberKind::Method && m.ret != base.ret && !covariant(h, base.ret.as_deref(), m.ret.as_deref()) {
                    // Swift: a method returning another type is another method
                    diags.push(Diagnostic::error(osp, "method does not override any method from its superclass").with_label(base.span, format!("`{}` returns `{}`", base.signature(), base.ret.as_deref().unwrap_or("()"))));
                } else if m.kind == MemberKind::Subscript && m.ret != base.ret {
                    diags.push(
                        Diagnostic::error(m.span, format!("overriding `{}` with a different return type is not supported in rustyswift", m.signature()))
                            .with_note(format!("the override must return `{}`, as the overridden {} does", base.ret.as_deref().unwrap_or("()"), base.describe())),
                    );
                }
            }
            MemberKind::Init => {}
        }
    }
}

/// Can an override return `over` where the overridden method returns `base` (#350)? A subclass
/// of the class it returns, and a value where it returns an optional of it (`Dog` for `Animal?`).
pub fn covariant(h: &Hierarchy, base: Option<&str>, over: Option<&str>) -> bool {
    let (Some(b), Some(o)) = (base, over) else { return false };
    let plain = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_alphanumeric() || c == '_');
    // an ancestor as `o` names it (`Box<Int>` for `IntBox: Box<Int>`)
    let spelled = |o: &str, a: &str| {
        let args = h.ancestor_args(o, a);
        if args.is_empty() { a.to_string() } else { format!("{a}<{}>", args.iter().map(type_text).collect::<Vec<_>>().join(", ")) }
    };
    let sub = |o: &str, b: &str| o == b || (plain(o) && h.ancestors(o).iter().any(|a| spelled(o, a) == b));
    match (b.strip_suffix('?'), o.strip_suffix('?')) {
        (Some(bi), Some(oi)) => sub(oi, bi),
        (Some(bi), None) => sub(o, bi),
        (None, Some(_)) => false,
        (None, None) => sub(o, b),
    }
}

/// The parameter signature of an initializer: labels and parameter types.
fn init_signature(i: &InitDecl) -> String {
    let parts: Vec<String> = i.params.iter().map(|p| format!("{}:{}", p.label.as_ref().map_or("_", |l| l.name.as_str()), type_text(&p.ty))).collect();
    parts.join(",")
}

/// `init(a:b:)`
fn init_display(i: &InitDecl) -> String {
    crate::overloads::signature("init", &i.params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect::<Vec<_>>())
}

fn is_super_init(s: &Stmt) -> bool {
    let StmtKind::Expr(e) = &s.kind else { return false };
    let mut inner = e;
    while let ExprKind::Try(_, i) | ExprKind::Await(i) = &inner.kind {
        inner = i;
    }
    matches!(&inner.kind, ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Member(b, n) if matches!(b.kind, ExprKind::Super) && n.name == "init"))
}

fn is_self_init(s: &Stmt) -> bool {
    let StmtKind::Expr(e) = &s.kind else { return false };
    let mut inner = e;
    while let ExprKind::Try(_, i) | ExprKind::Await(i) = &inner.kind {
        inner = i;
    }
    matches!(&inner.kind, ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) && n.name == "init"))
}

/// Does every stored instance property of these members have an initial value (or is an
/// optional `var`, which starts as `nil`)?
fn props_have_defaults(members: &[Item]) -> bool {
    members.iter().all(|m| match &m.kind {
        ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => {
            let optional = matches!(v.ty.as_ref().or(match &v.pattern.kind {
                PatternKind::Typed(_, t) => Some(t),
                _ => None,
            }).map(|t| &t.kind), Some(TypeKind::Optional(_)));
            v.init.is_some() || (optional && !v.is_let)
        }
        _ => true,
    })
}

/// The prefix of the storage of a stored property that a subclass overrides
/// (`virtualize_overridden_stored`); the diagnostics show the property's name.
pub const STORED_PREFIX: &str = "__stored_";

/// A stored property that a subclass overrides (with observers, or with a computed getter and
/// setter) becomes virtual in its declaring class `A`:
/// - `var p: T = v` → the storage `var __stored_p: T = v` plus `var p: T { get { self.__stored_p }
///   set { self.__stored_p = newValue } }`, an overridable computed property;
/// - in `A`'s designated initializers, `p` / `self.p` name the storage (Swift sets a property
///   directly in its own class's initializers, without dispatch or observers);
/// - an override with observers becomes a computed override:
///   `get { super.p } set { let oldValue = super.p; willSet; super.p = newValue; didSet }`.
pub fn virtualize_overridden_stored(file: &mut File) -> Vec<Diagnostic> {
    let h = Hierarchy::build(&file.items);
    let mut diags = vec![];
    if h.superclass.is_empty() && h.open_classes.is_empty() {
        return diags;
    }
    let class_idx = |items: &[Item], c: &str| items.iter().position(|it| matches!(&it.kind, ItemKind::Class(s) if s.name.name == c));
    let var_name = |m: &Item| match &m.kind {
        ItemKind::Var(v) => match &v.pattern.kind {
            PatternKind::Ident(id) => Some(id.name.clone()),
            _ => None,
        },
        _ => None,
    };
    let is_stored = |m: &Item| matches!(&m.kind, ItemKind::Var(v) if v.getter.is_none() && v.setter.is_none() && v.will_set.is_none() && v.did_set.is_none()) && !m.mods.is_static && m.mods.subclassing_mod("override").is_none();
    // (declaring class, property) of the stored properties that are overridden
    let mut virt: Vec<(String, String)> = vec![];
    let mut classes: Vec<&String> = h.superclass.keys().collect();
    classes.sort();
    for c in classes {
        let Some(ci) = class_idx(&file.items, c) else { continue };
        let ItemKind::Class(s) = &file.items[ci].kind else { continue };
        for m in &s.members {
            if m.mods.subclassing_mod("override").is_none() || m.mods.is_static {
                continue;
            }
            let Some(p) = var_name(m) else { continue };
            for a in h.ancestors(c) {
                let Some(ai) = class_idx(&file.items, &a) else { break };
                let ItemKind::Class(sa) = &file.items[ai].kind else { break };
                let Some(d) = sa.members.iter().find(|x| var_name(x).as_deref() == Some(p.as_str()) && !x.mods.is_static) else { continue };
                if is_stored(d) && !virt.contains(&(a.clone(), p.clone())) {
                    virt.push((a.clone(), p.clone()));
                }
                break;
            }
        }
    }
    // an `open var` of an `open class` can be overridden in another module: virtual too, so
    // that the library and its clients agree
    let mut opens: Vec<&String> = h.open_classes.iter().collect();
    opens.sort();
    for c in opens {
        let Some(ci) = class_idx(&file.items, c) else { continue };
        let ItemKind::Class(s) = &file.items[ci].kind else { continue };
        for m in &s.members {
            if m.mods.subclassing_mod("open").is_some()
                && is_stored(m)
                && let Some(p) = var_name(m)
                && !virt.contains(&(c.clone(), p.clone()))
            {
                virt.push((c.clone(), p));
            }
        }
    }
    // the declaring classes: storage + virtual property, and their designated inits
    for (a, p) in &virt {
        let Some(ai) = class_idx(&file.items, a) else { continue };
        let ItemKind::Class(s) = &mut file.items[ai].kind else { continue };
        let Some(mi) = s.members.iter().position(|x| var_name(x).as_deref() == Some(p.as_str()) && is_stored(x)) else { continue };
        let m = s.members[mi].clone();
        let ItemKind::Var(v) = &m.kind else { continue };
        let PatternKind::Ident(id) = &v.pattern.kind else { continue };
        let sp = id.span;
        if v.is_let || m.mods.ownership.is_some() {
            // Swift's own errors (`let`) come from the checks; `weak`/`unowned` are not virtual yet
            if m.mods.ownership.is_some() {
                diags.push(Diagnostic::error(sp, format!("overriding a `weak` or `unowned` property ('{p}') is not supported in rustyswift yet")));
            }
            continue;
        }
        let ty = v.ty.clone().or_else(|| v.init.as_ref().and_then(|e| crate::index::swift_literal_type(e).or_else(|| crate::index::constructed_type(e))));
        let Some(ty) = ty else {
            diags.push(Diagnostic::error(sp, format!("write the type of '{p}' (`var {p}: T = …`): a subclass overrides it, and rustyswift needs its type")));
            continue;
        };
        let store = format!("{STORED_PREFIX}{p}");
        let self_store = || Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), Ident { name: store.clone(), span: sp }), span: sp };
        let mut storage = m.clone();
        if let ItemKind::Var(sv) = &mut storage.kind {
            sv.pattern = Pattern { kind: PatternKind::Ident(Ident { name: store.clone(), span: sp }), span: sp };
            sv.ty = Some(ty.clone());
        }
        storage.vis = m.vis;
        let new_value = Expr { kind: ExprKind::Ident(Ident { name: "newValue".into(), span: sp }, vec![]), span: sp };
        let getter = Block { stmts: vec![Stmt { kind: StmtKind::Expr(self_store()), span: sp }], span: sp };
        let setter = Block { stmts: vec![Stmt { kind: StmtKind::Expr(Expr { kind: ExprKind::Assign(AssignOp::Assign, Box::new(self_store()), Box::new(new_value)), span: sp }), span: sp }], span: sp };
        let prop = Item {
            attrs: vec![],
            vis: m.vis,
            mods: m.mods.clone(),
            kind: ItemKind::Var(VarDecl { is_let: false, pattern: v.pattern.clone(), ty: Some(ty), init: None, getter: Some(getter), setter: Some(Accessor { param: None, body: setter, span: sp }), will_set: None, did_set: None, settable: false }),
            span: m.span,
        };
        s.members[mi] = storage;
        s.members.insert(mi + 1, prop);
        let map: HashMap<String, String> = [(p.clone(), store.clone())].into_iter().collect();
        for x in s.members.iter_mut() {
            if let ItemKind::Init(i) = &mut x.kind
                && !x.mods.is_convenience
            {
                crate::file_private::rename_stored_in_init(i, &map);
            }
        }
    }
    // the overrides with observers: computed overrides
    for it in file.items.iter_mut() {
        let ItemKind::Class(s) = &mut it.kind else { continue };
        if !h.superclass.contains_key(&s.name.name) {
            continue;
        }
        for m in s.members.iter_mut() {
            if m.mods.subclassing_mod("override").is_none() {
                continue;
            }
            let ItemKind::Var(v) = &mut m.kind else { continue };
            if v.will_set.is_none() && v.did_set.is_none() {
                continue;
            }
            let PatternKind::Ident(id) = &v.pattern.kind else { continue };
            let sp = id.span;
            let name = id.clone();
            let ident = |n: &str| Expr { kind: ExprKind::Ident(Ident { name: n.into(), span: sp }, vec![]), span: sp };
            let sup = || Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::Super, span: sp }), name.clone()), span: sp };
            let let_stmt = |n: &str, init: Expr| Stmt {
                kind: StmtKind::Item(Box::new(Item {
                    attrs: vec![],
                    vis: Visibility::Internal,
                    mods: Modifiers::default(),
                    kind: ItemKind::Var(VarDecl { is_let: true, pattern: Pattern { kind: PatternKind::Ident(Ident { name: n.into(), span: sp }), span: sp }, ty: v.ty.clone(), init: Some(init), getter: None, setter: None, will_set: None, did_set: None, settable: false }),
                    span: sp,
                })),
                span: sp,
            };
            let mut stmts = vec![];
            if let Some(d) = &v.did_set {
                let old = d.param.as_ref().map_or("oldValue".to_string(), |p| p.name.clone());
                // bound only when the body names it (an unread `oldValue` is no warning in Swift)
                if format!("{:?}", d.body).contains(&format!("name: {old:?}")) {
                    stmts.push(let_stmt(&old, sup()));
                }
            }
            if let Some(w) = v.will_set.take() {
                let mut body = vec![];
                if let Some(pn) = &w.param {
                    body.push(let_stmt(&pn.name, ident("newValue")));
                }
                body.extend(w.body.stmts);
                stmts.push(Stmt { kind: StmtKind::Do { body: Block { stmts: body, span: w.body.span }, catches: vec![] }, span: sp });
            }
            stmts.push(Stmt { kind: StmtKind::Expr(Expr { kind: ExprKind::Assign(AssignOp::Assign, Box::new(sup()), Box::new(ident("newValue"))), span: sp }), span: sp });
            if let Some(d) = v.did_set.take() {
                stmts.push(Stmt { kind: StmtKind::Do { body: d.body, catches: vec![] }, span: sp });
            }
            v.getter = Some(Block { stmts: vec![Stmt { kind: StmtKind::Expr(sup()), span: sp }], span: sp });
            v.setter = Some(Accessor { param: None, body: Block { stmts, span: sp }, span: sp });
        }
    }
    diags
}

/// The prefix of the methods a subscript of a class hierarchy becomes
/// (`subscripts_to_methods`); the diagnostics show `subscript`.
pub const SUBSCRIPT_PREFIX: &str = "__subscript_";

/// A subscript of a class in a hierarchy dispatches like a method: each one becomes a getter
/// method `__subscript_get_A0(i) -> R` (and a setter `__subscript_set_A0(i, newValue)`), named
/// after the class `A` that declares it; an `override subscript` overrides those methods. Every
/// class from `A` down keeps a forwarding subscript (`get { self.__subscript_get_A0(i) }`), which
/// the lowering turns into the `SubscriptGet` / `SubscriptSet` impls of that class's type.
pub fn subscripts_to_methods(file: &mut File) {
    let h = Hierarchy::build(&file.items);
    if h.superclass.is_empty() && h.open_classes.is_empty() {
        return;
    }
    let mut classes: Vec<String> = h.superclass.keys().chain(h.subclasses.keys()).chain(h.open_classes.iter()).cloned().collect::<HashSet<_>>().into_iter().collect();
    classes.sort_by_key(|c| (h.ancestors(c).len(), c.clone()));
    let sig = |s: &SubscriptDecl| {
        let ps: Vec<String> = s.params.iter().map(|p| format!("{}:{}", p.label.as_ref().map_or("_", |l| l.name.as_str()), type_text(&p.ty))).collect();
        format!("({})->{}", ps.join(","), type_text(&s.ret))
    };
    // class → its subscripts, own and inherited: (signature, method stem, the declaration)
    let mut subs: HashMap<String, Vec<(String, String, SubscriptDecl)>> = HashMap::default();
    for c in &classes {
        let mut have: Vec<(String, String, SubscriptDecl)> = h.superclass.get(c).and_then(|p| subs.get(p)).cloned().unwrap_or_default();
        let Some(idx) = file.items.iter().position(|it| matches!(&it.kind, ItemKind::Class(s) if s.name.name == *c)) else { continue };
        let ItemKind::Class(cd) = &mut file.items[idx].kind else { continue };
        let mut members = vec![];
        let mut own = 0;
        for m in std::mem::take(&mut cd.members) {
            let ItemKind::Subscript(sd) = &m.kind else {
                members.push(m);
                continue;
            };
            if m.mods.is_static || !sd.generics.params.is_empty() {
                // not yet: the lowering reports it
                members.push(m);
                continue;
            }
            let key = sig(sd);
            let is_override = m.mods.subclassing_mod("override").is_some();
            let stem = match have.iter().position(|(k, ..)| *k == key) {
                Some(i) if is_override => {
                    let stem = have[i].1.clone();
                    have[i].2 = sd.clone();
                    stem
                }
                // the checks report a missing or extraneous `override`
                Some(_) | None if is_override => continue,
                _ => {
                    let stem = format!("{c}{own}");
                    own += 1;
                    have.push((key, stem.clone(), sd.clone()));
                    stem
                }
            };
            let sp = sd.kw_span;
            let params: Vec<Param> = sd
                .params
                .iter()
                .enumerate()
                .map(|(j, p)| Param { label: None, name: Some(p.name.clone().unwrap_or(Ident { name: format!("__i{j}"), span: p.span })), ..p.clone() })
                .collect();
            let mut mods = m.mods.clone();
            mods.subclassing.retain(|(k, _)| k != "required");
            if let Some(g) = &sd.getter {
                let f = FuncDecl { name: Ident { name: format!("{SUBSCRIPT_PREFIX}get_{stem}"), span: sp }, generics: Generics::default(), params: params.clone(), effects: Effects::default(), ret: Some(sd.ret.clone()), body: Some(g.clone()) };
                members.push(Item { attrs: m.attrs.clone(), vis: m.vis, mods: mods.clone(), kind: ItemKind::Func(f), span: m.span });
            }
            if let Some(set) = &sd.setter {
                let mut ps = params.clone();
                let pname = set.param.clone().unwrap_or(Ident { name: "newValue".into(), span: set.span });
                ps.push(Param { label: None, name: Some(pname), mode: ParamMode::Owned, ty: sd.ret.clone(), default: None, variadic: false, escaping: false, autoclosure: false, builder: None, isolated: false, sending: false, span: set.span });
                let f = FuncDecl { name: Ident { name: format!("{SUBSCRIPT_PREFIX}set_{stem}"), span: sp }, generics: Generics::default(), params: ps, effects: Effects::default(), ret: None, body: Some(set.body.clone()) };
                members.push(Item { attrs: vec![], vis: m.vis, mods, kind: ItemKind::Func(f), span: m.span });
            }
        }
        // the forwarding subscripts: every subscript the class has
        for (_, stem, sd) in &have {
            let sp = sd.kw_span;
            let args: Vec<Arg> = sd
                .params
                .iter()
                .enumerate()
                .map(|(j, p)| {
                    let n = p.name.clone().map_or(format!("__i{j}"), |n| n.name);
                    Arg { label: None, value: Expr { kind: ExprKind::Ident(Ident { name: n, span: sp }, vec![]), span: sp }, span: sp }
                })
                .collect();
            let call = |name: String, args: Vec<Arg>| {
                let callee = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), Ident { name, span: sp }), span: sp };
                Block { stmts: vec![Stmt { kind: StmtKind::Expr(Expr { kind: ExprKind::Call(Box::new(callee), args), span: sp }), span: sp }], span: sp }
            };
            let params: Vec<Param> = sd
                .params
                .iter()
                .enumerate()
                .map(|(j, p)| Param { name: Some(p.name.clone().unwrap_or(Ident { name: format!("__i{j}"), span: p.span })), ..p.clone() })
                .collect();
            let getter = Some(call(format!("{SUBSCRIPT_PREFIX}get_{stem}"), args.clone()));
            let setter = sd.setter.as_ref().map(|_| {
                let mut a = args.clone();
                a.push(Arg { label: None, value: Expr { kind: ExprKind::Ident(Ident { name: "newValue".into(), span: sp }, vec![]), span: sp }, span: sp });
                Accessor { param: None, body: call(format!("{SUBSCRIPT_PREFIX}set_{stem}"), a), span: sp }
            });
            let shell = SubscriptDecl { generics: Generics::default(), params, ret: sd.ret.clone(), getter, setter, settable_requirement: false, kw_span: sp };
            members.push(Item { attrs: vec![], vis: file.items[idx].vis, mods: Modifiers::default(), kind: ItemKind::Subscript(shell), span: sp });
        }
        let ItemKind::Class(cd) = &mut file.items[idx].kind else { continue };
        cd.members = members;
        subs.insert(c.clone(), have);
    }
    // `super[i]` in a subclass: the superclass's subscript methods
    let mut supers: crate::file_private::SuperSubscripts = HashMap::default();
    for (c, p) in &h.superclass {
        let Some(list) = subs.get(p).filter(|l| !l.is_empty()) else { continue };
        let entry = list
            .iter()
            .map(|(_, stem, sd)| {
                let labels = sd.params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect();
                (labels, format!("{SUBSCRIPT_PREFIX}get_{stem}"), sd.setter.as_ref().map(|_| format!("{SUBSCRIPT_PREFIX}set_{stem}")))
            })
            .collect();
        supers.insert(c.clone(), entry);
    }
    if !supers.is_empty() {
        crate::file_private::super_subscripts_in(&mut file.items, &supers);
    }
}

/// Static members are inherited: `Sub.make()` and `Self.make()` in `Sub` name the nearest
/// superclass that declares `make` (`Base.make()`). Static dispatch on the named type, as Swift
/// does for a `static` member (a `class` member overridden in a subclass is that subclass's).
pub fn redirect_statics(file: &mut File) {
    let h = Hierarchy::build(&file.items);
    if h.superclass.is_empty() {
        return;
    }
    // class → its own static member names (the class body and its extensions)
    let mut own: HashMap<String, HashSet<String>> = HashMap::default();
    for it in &file.items {
        let (name, members) = match &it.kind {
            ItemKind::Class(s) => (s.name.name.clone(), &s.members),
            ItemKind::Extension(x) => match type_head_name(&x.ty) {
                Some(n) => (n, &x.members),
                None => continue,
            },
            _ => continue,
        };
        // (the computed type members of a class of a hierarchy with metatypes, its extensions'
        // too, are found by the lowering, which keeps the type they are called on: `lower/meta.rs`)
        let meta = h.meta.contains(&name);
        let set = own.entry(name).or_default();
        for m in members_of(members, false) {
            if m.is_static && m.kind != MemberKind::Init && !(meta && !m.stored) {
                set.insert(m.name);
            }
        }
    }
    let mut map: HashMap<String, HashMap<String, String>> = HashMap::default();
    for c in h.superclass.keys() {
        let mut found: HashMap<String, String> = HashMap::default();
        for a in h.ancestors(c) {
            for m in own.get(&a).into_iter().flatten() {
                if !own.get(c).is_some_and(|o| o.contains(m)) {
                    found.entry(m.clone()).or_insert_with(|| a.clone());
                }
            }
        }
        if !found.is_empty() {
            map.insert(c.clone(), found);
        }
    }
    if !map.is_empty() {
        crate::file_private::redirect_statics_in(&mut file.items, &map);
    }
}

/// Swift's initializer rules for class hierarchies (proposal section 4, step 3), applied to
/// the AST before it is indexed, so the initializers they produce are ordinary members:
///
/// - a root class with subclasses, no `init` and every stored property initialized gets its
///   default `init() {}`;
/// - a designated `init` of a subclass that does not call `super.init` calls `super.init()` at its
///   end, when the superclass has a designated `init()` that cannot fail or throw;
/// - **rule 1:** a subclass that declares no designated `init`, and whose new stored properties
///   all have initial values, inherits every designated `init` of its superclass (a forwarder
///   `init(x:) { super.init(x: x) }`);
/// - **rule 2:** a subclass that has every designated `init` of its superclass (declared or
///   inherited) inherits its convenience inits (a copy, whose `self.init(…)` names the
///   subclass's own);
/// - a `required init` must be provided (or inherited) by every subclass, marked `required`.
pub fn synthesize_inits(file: &mut File) -> Vec<Diagnostic> {
    let h = Hierarchy::build(&file.items);
    if h.superclass.is_empty() && h.open_classes.is_empty() {
        return vec![];
    }
    let mut diags = vec![];
    let mut classes: Vec<String> = h.superclass.keys().chain(h.subclasses.keys()).chain(h.open_classes.iter()).cloned().collect::<HashSet<_>>().into_iter().collect();
    classes.sort_by_key(|c| (h.ancestors(c).len(), c.clone()));
    // class → (designated, convenience) inits, after this pass
    let mut designated: HashMap<String, Vec<(InitDecl, Modifiers)>> = HashMap::default();
    let mut convenience: HashMap<String, Vec<(InitDecl, Modifiers)>> = HashMap::default();
    for c in &classes {
        let Some(idx) = file.items.iter().position(|it| matches!(&it.kind, ItemKind::Class(s) if s.name.name == *c)) else { continue };
        // convenience inits declared in extensions are inherited too
        let ext_conv: Vec<(InitDecl, Modifiers)> = file
            .items
            .iter()
            .filter_map(|it| match &it.kind {
                ItemKind::Extension(x) if type_head_name(&x.ty).as_deref() == Some(c.as_str()) => Some(x),
                _ => None,
            })
            .flat_map(|x| x.members.iter())
            .filter_map(|m| match &m.kind {
                ItemKind::Init(i) if m.mods.is_convenience => Some((i.clone(), m.mods.clone())),
                _ => None,
            })
            .collect();
        let (vis, span, sup) = (file.items[idx].vis, file.items[idx].span, h.superclass.get(c).cloned());
        let ItemKind::Class(s) = &mut file.items[idx].kind else { continue };
        let own_conv: Vec<(InitDecl, Modifiers)> =
            s.members.iter().filter_map(|m| match &m.kind {
                ItemKind::Init(i) if m.mods.is_convenience => Some((i.clone(), m.mods.clone())),
                _ => None,
            }).chain(ext_conv).collect();
        let has_designated = s.members.iter().any(|m| matches!(m.kind, ItemKind::Init(_)) && !m.mods.is_convenience);
        let Some(sup) = sup else {
            // the root: its default `init()`
            if !has_designated && own_conv.is_empty() && props_have_defaults(&s.members) {
                let decl = InitDecl { failable: false, generics: Generics::default(), params: vec![], effects: Effects::default(), body: Some(Block { stmts: vec![], span: s.name.span }), kw_span: s.name.span, rust_base: None };
                s.members.push(Item { attrs: vec![], vis, mods: Modifiers::default(), kind: ItemKind::Init(decl), span: s.name.span });
            }
            let d = s.members.iter().filter_map(|m| match &m.kind {
                ItemKind::Init(i) if !m.mods.is_convenience => Some((i.clone(), m.mods.clone())),
                _ => None,
            }).collect();
            designated.insert(c.clone(), d);
            convenience.insert(c.clone(), own_conv);
            continue;
        };
        // a generic superclass's inits as this class sees them (`init(value: T)` → `init(value: Int)`)
        let map = h.ancestor_subst(c, &sup);
        let subst_init = |(i, m): &(InitDecl, Modifiers)| {
            let mut i = i.clone();
            for p in i.params.iter_mut() {
                p.ty = crate::lower::tyenv::subst(&p.ty, &map, None);
            }
            (i, m.clone())
        };
        let sup_d: Vec<(InitDecl, Modifiers)> = designated.get(&sup).map(|v| v.iter().map(subst_init).collect()).unwrap_or_default();
        let sup_c: Vec<(InitDecl, Modifiers)> = convenience.get(&sup).map(|v| v.iter().map(subst_init).collect()).unwrap_or_default();
        // the implicit `super.init()`
        let zero = sup_d.iter().any(|(i, _)| i.params.is_empty() && !i.failable && i.effects.throws.is_none() && !i.effects.is_async);
        if zero {
            for m in s.members.iter_mut() {
                if m.mods.is_convenience {
                    continue;
                }
                if let ItemKind::Init(i) = &mut m.kind
                    && let Some(b) = &mut i.body
                    && !b.stmts.iter().any(|s| is_super_init(s) || is_self_init(s))
                {
                    let sp = Span::new(b.span.hi.saturating_sub(1), b.span.hi.saturating_sub(1));
                    let callee = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::Super, span: sp }), Ident { name: "init".into(), span: sp }), span: sp };
                    let call = Expr { kind: ExprKind::Call(Box::new(callee), vec![]), span: sp };
                    b.stmts.push(Stmt { kind: StmtKind::Expr(call), span: sp });
                }
            }
        }
        // rule 1: inherited designated inits
        if !has_designated && props_have_defaults(&s.members) {
            for (d, mods) in &sup_d {
                if d.params.iter().any(|p| p.variadic) {
                    continue;
                }
                let sp = d.kw_span;
                let mut params = d.params.clone();
                let mut args = vec![];
                for (k, p) in params.iter_mut().enumerate() {
                    let name = p.name.clone().unwrap_or(Ident { name: format!("__arg{k}"), span: p.span });
                    p.name = Some(name.clone());
                    // the default is the superclass's to apply: pass it on
                    let value = Expr { kind: ExprKind::Ident(name, vec![]), span: p.span };
                    let value = match p.mode {
                        ParamMode::Inout => Expr { kind: ExprKind::InOut(Box::new(value)), span: p.span },
                        _ => value,
                    };
                    args.push(Arg { label: p.label.clone(), value, span: p.span });
                }
                let callee = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::Super, span: sp }), Ident { name: "init".into(), span: sp }), span: sp };
                let mut call = Expr { kind: ExprKind::Call(Box::new(callee), args), span: sp };
                if d.effects.throws.is_some() {
                    call = Expr { kind: ExprKind::Try(TryKind::Plain, Box::new(call)), span: sp };
                }
                if d.effects.is_async {
                    call = Expr { kind: ExprKind::Await(Box::new(call)), span: sp };
                }
                let decl = InitDecl {
                    failable: d.failable,
                    // (a generic one's type parameters are the subclass's initializer's too)
                    generics: d.generics.clone(),
                    params,
                    effects: d.effects.clone(),
                    body: Some(Block { stmts: vec![Stmt { kind: StmtKind::Expr(call), span: sp }], span: sp }),
                    kw_span: sp,
                    rust_base: None,
                };
                let mut m = Modifiers::default();
                if let Some(r) = mods.subclassing_mod("required") {
                    m.subclassing.push(("required".into(), r));
                }
                s.members.push(Item { attrs: vec![], vis, mods: m, kind: ItemKind::Init(decl), span: sp });
            }
        }
        let own_d: Vec<(InitDecl, Modifiers)> = s.members.iter().filter_map(|m| match &m.kind {
            ItemKind::Init(i) if !m.mods.is_convenience => Some((i.clone(), m.mods.clone())),
            _ => None,
        }).collect();
        let sigs: HashSet<String> = own_d.iter().map(|(i, _)| init_signature(i)).collect();
        // rule 2: inherited convenience inits
        let mut conv = own_conv.clone();
        if sup_d.iter().all(|(i, _)| sigs.contains(&init_signature(i))) {
            let declared: HashSet<String> = sigs.iter().cloned().chain(own_conv.iter().map(|(i, _)| init_signature(i))).collect();
            for (ci, cm) in &sup_c {
                if declared.contains(&init_signature(ci)) {
                    continue;
                }
                let mut ci = ci.clone();
                ci.rust_base = None;
                s.members.push(Item { attrs: vec![], vis, mods: cm.clone(), kind: ItemKind::Init(ci.clone()), span: ci.kw_span });
                conv.push((ci, cm.clone()));
            }
        }
        // `required init`
        for (r, rm) in sup_d.iter().chain(sup_c.iter()) {
            if rm.subclassing_mod("required").is_none() {
                continue;
            }
            let sig = init_signature(r);
            match own_d.iter().chain(conv.iter()).find(|(i, _)| init_signature(i) == sig) {
                Some((i, m)) if m.subclassing_mod("required").is_none() => {
                    diags.push(Diagnostic::error(i.kw_span, "'required' modifier must be present on all overrides of a required initializer"));
                }
                Some(_) => {}
                None => diags.push(Diagnostic::error(s.name.span, format!("'required' initializer '{}' must be provided by subclass of '{sup}'", init_display(r)))),
            }
        }
        let _ = span;
        designated.insert(c.clone(), own_d);
        convenience.insert(c.clone(), conv);
    }
    diags
}

/// Swift's rules for a class that may have subclasses conforming to a protocol whose
/// requirements produce `Self` (`lower/self_reqs.rs`): its method meeting a requirement returning
/// `Self` (or `Self?`) must return `Self`, and its initializer meeting an initializer requirement
/// must be `required` (declared in the class itself, as `required` cannot be in an extension).
fn self_conformances(file: &File, all: &[Item], h: &Hierarchy, classes: &HashSet<String>, diags: &mut Vec<Diagnostic>) {
    let protocols: HashMap<&str, &ProtocolDecl> = all
        .iter()
        .filter_map(|it| match &it.kind {
            ItemKind::Protocol(p) => Some((p.name.name.as_str(), p)),
            _ => None,
        })
        .collect();
    if protocols.is_empty() {
        return;
    }
    // a protocol and those it refines, each once
    fn with_parents<'a>(n: &str, protocols: &HashMap<&str, &'a ProtocolDecl>, out: &mut Vec<&'a ProtocolDecl>) {
        let Some(p) = protocols.get(n) else { return };
        if out.iter().any(|q| q.name.name == n) {
            return;
        }
        out.push(p);
        for t in &p.inherits {
            if let Some(m) = type_head_name(t) {
                with_parents(&m, protocols, out);
            }
        }
    }
    let labels = |ps: &[Param]| ps.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect::<Vec<_>>();
    let self_result = |t: &Option<Type>| match t.as_ref().map(|t| &t.kind) {
        Some(TypeKind::SelfType) => true,
        Some(TypeKind::Optional(w)) => matches!(w.kind, TypeKind::SelfType),
        _ => false,
    };
    for it in &file.items {
        let ItemKind::Class(c) = &it.kind else { continue };
        let name = &c.name.name;
        if it.mods.is_actor || h.final_classes.contains(name) {
            continue;
        }
        // the class's members (with whether each is in an extension) and the protocols it adopts
        let mut members: Vec<(&Item, bool)> = c.members.iter().map(|m| (m, false)).collect();
        let mut adopted: Vec<&Type> = c.inherits.iter().collect();
        for x in &file.items {
            if let ItemKind::Extension(x) = &x.kind
                && type_head_name(&x.ty).as_deref() == Some(name.as_str())
            {
                members.extend(x.members.iter().map(|m| (m, true)));
                adopted.extend(x.inherits.iter());
            }
        }
        // `Self(…)` constructs the dynamic class: only a `required` initializer is sure to exist
        // in every subclass
        let mut inits: Vec<(Vec<Option<String>>, bool)> = vec![];
        let mut chain = vec![name.clone()];
        chain.extend(h.ancestors(name));
        for k in &chain {
            for x in all {
                let ms: &[Item] = match &x.kind {
                    ItemKind::Class(d) if &d.name.name == k => &d.members,
                    ItemKind::Extension(d) if type_head_name(&d.ty).as_deref() == Some(k.as_str()) => &d.members,
                    _ => continue,
                };
                for m in ms {
                    if let ItemKind::Init(i) = &m.kind {
                        inits.push((labels(&i.params), m.mods.subclassing_mod("required").is_some()));
                    }
                }
            }
        }
        for (m, _) in &members {
            let bodies: Vec<&Block> = match &m.kind {
                ItemKind::Func(f) => f.body.iter().collect(),
                ItemKind::Var(v) => v.getter.iter().collect(),
                _ => vec![],
            };
            for b in bodies {
                crate::lower::walk_block(b, &mut |e| {
                    if let ExprKind::Call(callee, args) = &e.kind
                        && matches!(callee.kind, ExprKind::SelfType)
                    {
                        let want: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                        let found: Vec<bool> = inits.iter().filter(|(l, _)| *l == want).map(|(_, r)| *r).collect();
                        if !found.is_empty() && !found.iter().any(|r| *r) {
                            diags.push(Diagnostic::error(e.span, "constructing an object of class type 'Self' with a metatype value must use a 'required' initializer"));
                        }
                    }
                    true
                });
            }
        }
        // (a member of that name in the class or a superclass)
        let chain_has = |n: &str| {
            chain.iter().any(|k| {
                all.iter().any(|x| {
                    let ms: &[Item] = match &x.kind {
                        ItemKind::Class(d) if &d.name.name == k => &d.members,
                        ItemKind::Extension(d) if type_head_name(&d.ty).as_deref() == Some(k.as_str()) => &d.members,
                        _ => return false,
                    };
                    ms.iter().any(|m| match &m.kind {
                        ItemKind::Func(f) => f.name.name == n,
                        ItemKind::Var(v) => matches!(&v.pattern.kind, PatternKind::Ident(i) if i.name == n),
                        _ => false,
                    })
                })
            })
        };
        let mut protos = vec![];
        for t in adopted {
            if let Some(n) = type_head_name(t).filter(|n| !classes.contains(n)) {
                with_parents(&n, &protocols, &mut protos);
            }
        }
        for p in protos {
            for req in &p.members {
                match &req.kind {
                    ItemKind::Func(rf) if self_result(&rf.ret) => {
                        let want = labels(&rf.params);
                        for (m, _) in &members {
                            if let ItemKind::Func(f) = &m.kind
                                && f.name.name == rf.name.name
                                && m.mods.is_static == req.mods.is_static
                                && labels(&f.params) == want
                                && !f.ret.as_ref().is_some_and(crate::lower::mentions_self_value)
                            {
                                // (Swift names a method whose parameters are all unlabeled by its base name)
                                let sig = if !want.is_empty() && want.iter().all(Option::is_none) { f.name.name.clone() } else { crate::overloads::signature(&f.name.name, &want) };
                                diags.push(Diagnostic::error(f.name.span, format!("method '{sig}' in non-final class '{name}' must return 'Self' to conform to protocol '{}'", p.name.name)));
                            }
                        }
                    }
                    // `func all() -> [Self]`, `var peers: [Self] { get }`: a subclass would have
                    // to return an array of itself
                    ItemKind::Func(rf) if !req.mods.is_static && !self_result(&rf.ret) && rf.ret.as_ref().is_some_and(crate::lower::mentions_self_value) => {
                        let want = labels(&rf.params);
                        let sig = if !want.is_empty() && want.iter().all(Option::is_none) { rf.name.name.clone() } else { crate::overloads::signature(&rf.name.name, &want) };
                        // (met by a protocol extension's implementation: reported at the class)
                        if !chain_has(&rf.name.name) {
                            diags.push(Diagnostic::error(c.name.span, format!("protocol '{}' requirement '{sig}' cannot be satisfied by a non-final class ('{name}') because it uses 'Self' in a non-parameter, non-result type position", p.name.name)));
                        }
                        for (m, _) in &members {
                            if let ItemKind::Func(f) = &m.kind
                                && f.name.name == rf.name.name
                                && !m.mods.is_static
                                && labels(&f.params) == want
                            {
                                // (Swift names a method whose parameters are all unlabeled by its base name)
                                let sig = if !want.is_empty() && want.iter().all(Option::is_none) { rf.name.name.clone() } else { crate::overloads::signature(&rf.name.name, &want) };
                                diags.push(Diagnostic::error(f.name.span, format!("protocol '{}' requirement '{sig}' cannot be satisfied by a non-final class ('{name}') because it uses 'Self' in a non-parameter, non-result type position", p.name.name)));
                            }
                        }
                    }
                    // `var next: Self? { get }` (or `{ get set }`) met by `var next: B?`
                    ItemKind::Var(rv) if !req.mods.is_static && self_result(&rv.ty) => {
                        let PatternKind::Ident(rn) = &rv.pattern.kind else { continue };
                        for (m, _) in &members {
                            if let ItemKind::Var(v) = &m.kind
                                && !m.mods.is_static
                                && let PatternKind::Ident(n) = &v.pattern.kind
                                && n.name == rn.name
                                && !v.ty.as_ref().is_some_and(crate::lower::mentions_self_value)
                            {
                                diags.push(Diagnostic::error(n.span, format!("property '{}' in non-final class '{name}' must specify type 'Self' to conform to protocol '{}'", rn.name, p.name.name)));
                            }
                        }
                    }
                    ItemKind::Var(rv) if !req.mods.is_static && !self_result(&rv.ty) && rv.ty.as_ref().is_some_and(crate::lower::mentions_self_value) => {
                        let PatternKind::Ident(rn) = &rv.pattern.kind else { continue };
                        for (m, _) in &members {
                            if let ItemKind::Var(v) = &m.kind
                                && !m.mods.is_static
                                && let PatternKind::Ident(n) = &v.pattern.kind
                                && n.name == rn.name
                            {
                                diags.push(Diagnostic::error(n.span, format!("protocol '{}' requirement '{}' cannot be satisfied by a non-final class ('{name}') because it uses 'Self' in a non-parameter, non-result type position", p.name.name, rn.name)));
                            }
                        }
                    }
                    ItemKind::Init(ri) => {
                        let want = labels(&ri.params);
                        for (m, in_ext) in &members {
                            if let ItemKind::Init(i) = &m.kind
                                && labels(&i.params) == want
                                && m.mods.subclassing_mod("required").is_none()
                            {
                                // (one in an extension: reported at the class, where a `required` one must be)
                                let (where_, at) = if *in_ext { ("in the definition of non-final class", c.name.span) } else { ("in non-final class", i.kw_span) };
                                diags.push(Diagnostic::error(at, format!("initializer requirement '{}' can only be satisfied by a 'required' initializer {where_} '{name}'", init_display(ri))));
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hierarchy(src: &str) -> Hierarchy {
        let (file, diags) = rustyswift_syntax::parse_file(src);
        assert!(diags.is_empty(), "{diags:?}");
        Hierarchy::build(&file.items)
    }

    #[test]
    fn kinds() {
        let h = hierarchy("class A {}\nclass B: A {}\nfinal class C: B {}\nclass D: P {}\nprotocol P {}\nfinal class E {}\n");
        assert_eq!(h.kind("A"), ClassKind::Dispatch);
        assert_eq!(h.kind("B"), ClassKind::Dispatch);
        assert_eq!(h.kind("C"), ClassKind::Leaf);
        assert_eq!(h.kind("D"), ClassKind::Plain);
        assert_eq!(h.kind("E"), ClassKind::Plain);
        assert_eq!(h.ancestors("C"), vec!["B".to_string(), "A".to_string()]);
        assert_eq!(h.subclasses["A"], vec!["B".to_string()]);
    }

    #[test]
    fn cycles_end() {
        let h = hierarchy("class A: B {}\nclass B: A {}\n");
        assert_eq!(h.ancestors("A"), vec!["B".to_string()]);
    }
}
