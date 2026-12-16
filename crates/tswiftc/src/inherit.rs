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
//! type, which tswift does not support yet).

use std::collections::{HashMap, HashSet};

use tswift_syntax::ast::*;
use tswift_syntax::{Diagnostic, Span};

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
            if let Some(sup) = s.inherits.iter().filter_map(type_head_name).find(|n| classes.contains(n) && *n != name) {
                h.subclasses.entry(sup.clone()).or_default().push(name.clone());
                h.superclass.insert(name, sup);
            }
        }
        h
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
    is_static: bool,
    is_final: bool,
    /// declared in an extension of the class
    in_extension: bool,
    /// a stored property
    stored: bool,
    /// a property that can be assigned (a stored `var`, or a computed one with a setter)
    settable: bool,
    convenience: bool,
    span: Span,
    mods: Modifiers,
}

impl Member {
    fn describe(&self) -> &'static str {
        match self.kind {
            MemberKind::Method if self.is_static => "static method",
            MemberKind::Method => "instance method",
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
            is_static: m.mods.is_static,
            is_final: m.mods.is_final,
            in_extension,
            stored: false,
            settable: false,
            convenience: m.mods.is_convenience,
            span: m.span,
            mods: m.mods.clone(),
        };
        match &m.kind {
            ItemKind::Func(f) => {
                let mut x = base(MemberKind::Method, f.name.name.clone(), &f.params, Some(f.ret.as_ref().map_or("()".to_string(), type_text)));
                x.span = f.name.span;
                out.push(x);
            }
            ItemKind::Init(i) => {
                let mut x = base(MemberKind::Init, "init".into(), &i.params, None);
                x.span = i.kw_span;
                out.push(x);
            }
            ItemKind::Subscript(s) => {
                let mut x = base(MemberKind::Subscript, "subscript".into(), &s.params, Some(type_text(&s.ret)));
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

/// Swift's declaration errors for class hierarchies. `externals` are imported interfaces: their
/// classes may be superclasses.
pub fn check(file: &File, externals: &[&File]) -> Vec<Diagnostic> {
    let all: Vec<Item> = file.items.iter().chain(externals.iter().flat_map(|f| f.items.iter())).cloned().collect();
    let h = Hierarchy::build(&all);
    let classes = class_names(&all);
    let mut diags = vec![];
    // each class's members: its body, then its extensions
    let mut members: HashMap<String, Vec<Member>> = HashMap::new();
    let mut actors: HashSet<String> = HashSet::new();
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
        match &it.kind {
            ItemKind::Class(s) => {
                let name = &s.name.name;
                // the inheritance clause
                let supers: Vec<(usize, &Type, String)> = s.inherits.iter().enumerate().filter_map(|(i, t)| type_head_name(t).filter(|n| classes.contains(n)).map(|n| (i, t, n))).collect();
                if let [(_, _, a), (_, t, b), ..] = supers.as_slice() {
                    diags.push(Diagnostic::error(t.span, format!("multiple inheritance from classes '{a}' and '{b}'")));
                }
                if let Some((i, t, sup)) = supers.first() {
                    if *i > 0 {
                        diags.push(Diagnostic::error(t.span, format!("superclass '{sup}' must appear first in the inheritance clause")));
                    }
                    if actors.contains(name) || actors.contains(sup) {
                        diags.push(Diagnostic::error(t.span, "actor types do not support inheritance"));
                    } else if h.final_classes.contains(sup) {
                        diags.push(Diagnostic::error(t.span, format!("inheritance from a final class '{sup}'")));
                    }
                    if sup == name || h.ancestors(sup).contains(name) {
                        diags.push(Diagnostic::error(s.name.span, format!("'{name}' inherits from itself")));
                        continue;
                    }
                }
                check_members(name, &h, &members, &mut diags);
            }
            _ => {}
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

fn check_members(class: &str, h: &Hierarchy, members: &HashMap<String, Vec<Member>>, diags: &mut Vec<Diagnostic>) {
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
        // the overridden declaration: the nearest ancestor's (an init: the superclass's own)
        let found: Option<(&String, &Member)> = if m.kind == MemberKind::Init {
            // the superclass's own inits, or (when it declares no designated init) those it inherits
            let has_designated = |c: &String| members.get(c).is_some_and(|ms| ms.iter().any(|x| x.kind == MemberKind::Init && !x.convenience));
            let from = direct.and_then(|d| if has_designated(d) { Some(d) } else { ancestors.iter().find(|a| has_designated(a)) });
            from.and_then(|d| members.get(d).and_then(|ms| ms.iter().find(|x| x.same_slot(m)).map(|x| (d, x))))
        } else {
            ancestors.iter().find_map(|a| members.get(a).and_then(|ms| ms.iter().find(|x| x.same_slot(m) && x.is_static == m.is_static)).map(|x| (a, x)))
        };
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
        if m.kind == MemberKind::Init && base.convenience {
            diags.push(Diagnostic::error(osp, "initializer does not override a designated initializer from its superclass"));
            continue;
        }
        if m.is_static {
            diags.push(Diagnostic::error(osp, format!("overriding the static or `class` member `{}` is not supported in tswift", m.signature())).with_note("tswift has no metatypes, which `class` members dispatch on"));
            continue;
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
                if m.ret != base.ret {
                    diags.push(
                        Diagnostic::error(m.span, format!("overriding `{}` with a different return type is not supported in tswift", m.signature()))
                            .with_note(format!("the override must return `{}`, as the overridden {} does (covariant overrides: #350)", base.ret.as_deref().unwrap_or("()"), base.describe())),
                    );
                }
            }
            MemberKind::Init => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hierarchy(src: &str) -> Hierarchy {
        let (file, diags) = tswift_syntax::parse_file(src);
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
    let inner = match &e.kind {
        ExprKind::Try(_, i) => &**i,
        _ => e,
    };
    matches!(&inner.kind, ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Member(b, n) if matches!(b.kind, ExprKind::Super) && n.name == "init"))
}

fn is_self_init(s: &Stmt) -> bool {
    let StmtKind::Expr(e) = &s.kind else { return false };
    let inner = match &e.kind {
        ExprKind::Try(_, i) => &**i,
        _ => e,
    };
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
    if h.superclass.is_empty() {
        return vec![];
    }
    let mut diags = vec![];
    let mut classes: Vec<String> = h.superclass.keys().chain(h.subclasses.keys()).cloned().collect::<HashSet<_>>().into_iter().collect();
    classes.sort_by_key(|c| (h.ancestors(c).len(), c.clone()));
    // class → (designated, convenience) inits, after this pass
    let mut designated: HashMap<String, Vec<(InitDecl, Modifiers)>> = HashMap::new();
    let mut convenience: HashMap<String, Vec<(InitDecl, Modifiers)>> = HashMap::new();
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
        let sup_d = designated.get(&sup).cloned().unwrap_or_default();
        let sup_c = convenience.get(&sup).cloned().unwrap_or_default();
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
                if d.params.iter().any(|p| p.variadic) || !d.generics.params.is_empty() {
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
                    generics: Generics::default(),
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
