//! Metatypes of class hierarchies with overridable type members: `class func`, computed
//! `class var`, and `required init` called through a metatype (`docs/design/classes.md`,
//! section 14, "Type members").
//!
//! A hierarchy gets metatypes when one of its classes declares such a member
//! (`Hierarchy::meta`). Each class `C` of it then has
//! - `trait C__Meta: P__Meta` (`: ::rustyswift_rt::ClassMeta` for the root), with a slot per
//!   overridable type member `C` introduces (`fn make(&self) -> String`) and one per `required`
//!   initializer (`fn __init_C_init(&self) -> Rc<dyn C__Class>`);
//! - `struct C__Type;`, the metatype object, implementing `A__Meta` for each class `A` of its
//!   chain: a slot calls the nearest body (`Sub::__Sub__make(&Sub__Type)`), an initializer slot
//!   constructs a `C`;
//! - its type members as bodies taking the metatype they were called on,
//!   `fn __C__make(__meta: &'static dyn C__Meta) -> String`, where `Self.m()` and a bare `m()`
//!   are calls through `__meta`, so an inherited member sees the subclass's overrides;
//! - in its dispatch trait, `fn __meta_C(&self) -> &'static dyn C__Meta`: an object's dynamic
//!   class (`type(of: obj)`, `Self` in an instance method).
//!
//! A metatype value (`Base.Type`) is `::rustyswift_rt::ClassType<dyn Base__Meta>`, a
//! `&'static dyn Base__Meta` that prints as the class name. A call through a type names the
//! slot (`Base__Meta::make(&Sub__Type)`), or, for a `static` or `final` member, the body
//! (`Base::__Base__count(&Sub__Type)`).

use crate::fx::HashSet;
use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::ast::*;

use super::{ClassSelf, Lcx};
use super::expr::{Callee, TypeRef, rename_method};
use super::item::FnKind;
use crate::rb::PExpr;

/// What the end-of-crate impls need of a class's metatype (`HierClass::meta`).
#[derive(Default)]
pub struct MetaClass {
    /// the slots the class adds to its `C__Meta`: its new overridable type members
    slots: Vec<Box<r::Fn>>,
    /// the type members it declares a body for (`C::__C__m`), by Rust name
    bodies: HashSet<String>,
    /// the slots of `slots` that are `async`: each returns a boxed future
    async_slots: HashSet<String>,
    /// the slots of its `required` initializers, with each initializer's Rust name and shape
    inits: Vec<(Box<r::Fn>, String, InitShape)>,
}

/// What a `required` initializer's slot converts its result through (#553): `init?` gives an
/// `Option`, `throws` a `Result`, `async` a boxed future.
#[derive(Clone, Copy, Default)]
pub struct InitShape {
    failable: bool,
    throws: bool,
    is_async: bool,
}

/// What a type member is called on (`meta_base`).
pub enum MetaRecv {
    /// a class named in the source (`Sub.make()`): `&Sub__Type`
    Type(String),
    /// `Self` / `self` in a type member: its `__meta`
    Meta,
    /// an object's class (`type(of: obj)`, `Self` in an instance method) of a class with
    /// subclasses: `obj.__meta_C()`
    Object(Expr, String),
    /// a metatype value (`t: Base.Type`): `t.0`
    Value(Expr),
    /// the class of an object of a class without subclasses: `{ let _ = &obj; &Leaf__Type }`
    Leaf(Expr, String),
    /// a generic parameter constrained to a class (`V: Vehicle`, `t: V.Type`), and that class:
    /// `V::__ts_meta_Vehicle()` (`C__MetaOf`)
    Generic(String, String),
}

impl Lcx<'_> {
    /// Is `c` a class with a metatype?
    pub fn is_meta_class(&self, c: &str) -> bool {
        self.ix.hierarchy.meta.contains(c)
    }

    /// Is member `m` of class `c` lowered as a body taking the metatype (a computed type
    /// member of a class with a metatype)?
    pub fn is_meta_member_item(&self, c: &str, m: &Item) -> bool {
        // (the class's own, not an extension's: `Hierarchy::meta_members`)
        self.is_meta_class(c)
            && m.mods.is_static
            && (matches!(m.kind, ItemKind::Func(_)) || matches!(&m.kind, ItemKind::Var(v) if v.getter.is_some()))
            && super::item::member_key(m).is_some_and(|k| self.ix.hierarchy.meta_members.get(c).is_some_and(|v| v.iter().any(|(n, _)| *n == k)))
    }

    /// Does class `c` get a `C__MetaOf` trait, through which a generic parameter constrained to
    /// it (`V: C`) reaches its metatype (`V.wheels`, `t.init()` with `t: V.Type`)? A class with
    /// subclasses and a metatype, in a hierarchy of the crate's own classes without generics.
    pub fn has_meta_of(&self, c: &str) -> bool {
        self.is_meta_class(c)
            && self.is_dispatch_class(c)
            && !self.ix.hierarchy.generic_chain(c)
            && std::iter::once(c.to_string()).chain(self.ix.hierarchy.ancestors(c)).all(|a| !self.ix.external.contains(&a))
    }

    /// The class a generic parameter `v` in scope is constrained to, when it has a `C__MetaOf`.
    pub fn generic_meta_class(&self, v: &str) -> Option<String> {
        if !self.is_generic_name(v) {
            return None;
        }
        self.generic_protocols(v).into_iter().find(|c| self.has_meta_of(c))
    }

    /// `trait C__MetaOf: P__MetaOf { fn __ts_meta_C() -> &'static dyn C__Meta; fn
    /// __ts_init_C_<key>(params…) -> Self; }`: a class reference type's metatype and its plain
    /// `required` initializers, as static functions a generic parameter's bound provides.
    pub fn meta_of_items(&self, c: &str, public: bool, meta: &MetaClass, sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        if !self.has_meta_of(c) {
            return ThinVec::new();
        }
        let vis = if public { "pub " } else { "" };
        let parent = match self.ix.hierarchy.superclass.get(c) {
            Some(p) if self.has_meta_of(p) => format!(": {p}__MetaOf"),
            _ => String::new(),
        };
        let src = format!("{vis}trait {c}__MetaOf{parent} {{ fn __ts_meta_{c}() -> &'static dyn {c}__Meta; }}");
        let mut items: ThinVec<Box<r::Item>> = crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect();
        if let Some(r::ItemKind::Trait(t)) = items.first_mut().map(|i| &mut i.kind) {
            for (slot, key, shape) in &meta.inits {
                if shape.failable || shape.throws || shape.is_async {
                    continue;
                }
                let mut f = slot.clone();
                let fsp = f.sig.span;
                f.sig.decl.inputs.remove(0);
                f.ident = self.rb.ident(&format!("__ts_init_{c}_{key}"), fsp);
                f.sig.decl.output = r::FnRetTy::Ty(self.rb.ty_name("Self", fsp));
                t.items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, fsp));
            }
        }
        items
    }

    /// `impl D__MetaOf for <x's reference type>` for each class `D` of `x`'s chain (`up`: `x`
    /// first) that has one (`meta_of_items`).
    pub fn meta_of_impls(&mut self, x: &str, up: &[String], sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        let mut out = ThinVec::new();
        let target = if self.is_dispatch_class(x) { format!("::std::rc::Rc<dyn {x}__Class>") } else { format!("::std::rc::Rc<{x}>") };
        for d in up.iter().filter(|d| self.has_meta_of(d)) {
            let Some(h) = self.hier_class(d) else { continue };
            let inits = h.meta.inits.clone();
            let mut items = ThinVec::new();
            for (slot, key, shape) in inits {
                if shape.failable || shape.throws || shape.is_async {
                    continue;
                }
                let fsp = slot.sig.span;
                let args: Vec<String> = forwarded_args(&self.rb, &slot, 1, fsp).iter().map(|a| rustc_ast_pretty::pprust::expr_to_string(a)).collect();
                let mut f = slot.clone();
                f.sig.decl.inputs.remove(0);
                f.ident = self.rb.ident(&format!("__ts_init_{d}_{key}"), fsp);
                f.sig.decl.output = r::FnRetTy::Ty(self.rb.ty_name("Self", fsp));
                let src = format!("fn __t() {{ {x}::{key}({}) }}", args.join(", "));
                f.body = match crate::tokens::parse_items(&self.sess.psess, &src, fsp).pop().map(|i| i.kind) {
                    Some(r::ItemKind::Fn(g)) => g.body,
                    _ => None,
                };
                items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, fsp));
            }
            let src = format!("impl {d}__MetaOf for {target} {{ fn __ts_meta_{d}() -> &'static dyn {d}__Meta {{ &{x}__Type }} }}");
            let Some(mut imp) = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop() else { continue };
            if let r::ItemKind::Impl(i) = &mut imp.kind {
                i.items.extend(items);
            }
            out.push(imp);
        }
        out
    }

    /// The members `C__Meta` gives an object's dispatch trait: `fn __meta_C(&self) -> …;`.
    pub fn meta_accessor_decl(&self, c: &str) -> String {
        if self.is_meta_class(c) { format!("fn __meta_{c}(&self) -> &'static dyn {c}__Meta;") } else { String::new() }
    }

    /// `fn __meta_C(&self) -> … { <value> }` in an impl of `C__Class`.
    pub fn meta_accessor_impl(&self, c: &str, value: &str) -> String {
        if self.is_meta_class(c) { format!("fn __meta_{c}(&self) -> &'static dyn {c}__Meta {{ {value} }}") } else { String::new() }
    }

    /// A type member of class `c`: its body `__c__n(__meta, …)` into `inherent`, and its slot
    /// into `meta` when it is a new overridable member.
    pub fn meta_member(&mut self, c: &str, m: &Item, public: bool, wrappers: bool, inherent: &mut ThinVec<Box<r::AssocItem>>, meta: &mut MetaClass) {
        let saved = self.meta_self.replace(c.to_string());
        let mut tmp = ThinVec::new();
        self.member_into(m, &mut tmp, FnKind::Method, false);
        self.meta_self = saved;
        let slots: HashSet<String> = self.ix.hierarchy.meta_members.get(c).into_iter().flatten().filter(|(_, s)| *s).map(|(n, _)| rename_method(n).to_string()).collect();
        let mut wrapped = ThinVec::new();
        for mut a in tmp {
            let r::AssocItemKind::Fn(f) = &mut a.kind else {
                inherent.push(a);
                continue;
            };
            let sp = f.sig.span;
            let n = f.ident.name.to_string();
            if slots.contains(&n) {
                let mut slot = f.clone();
                slot.body = None;
                slot.sig.decl.inputs.insert(0, self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), sp));
                // an `async` one: a boxed future, which keeps the trait dyn-compatible
                if slot.sig.header.coroutine_marker.take().is_some() {
                    self.box_future_output(&mut slot, sp);
                    meta.async_slots.insert(n.clone());
                }
                meta.slots.push(slot);
            }
            // `C::n(…)` keeps its meaning: the member called on `C` (what a call that does not
            // go through `meta_type_call` names, such as `C.n` as a function value)
            if wrappers {
                let mut w = f.clone();
                let mut args = thin_vec![self.rb.addr_of(false, self.rb.expr_ident(&format!("{c}__Type"), sp), sp)];
                args.extend(forwarded_args(&self.rb, &w, 0, sp));
                let callee = match self.meta_target(c, &n) {
                    Some((Some(slot), _)) => self.rb.expr_path(self.rb.path(&[&format!("{slot}__Meta"), &n], sp)),
                    _ => self.rb.expr_path(self.rb.path(&[c, &format!("__{c}__{n}")], sp)),
                };
                let call = self.rb.call(callee, args, sp);
                let call = if w.sig.header.coroutine_marker.is_some() { self.rb.await_(call, sp) } else { call };
                w.body = Some(self.rb.block_of_expr(call));
                let mut wa = self.rb.assoc(r::AssocItemKind::Fn(w), false, sp);
                wa.vis = a.vis.clone();
                wa.attrs = a.attrs.clone();
                wrapped.push(wa);
            }
            f.ident = self.rb.ident(&format!("__{c}__{n}"), f.ident.span);
            let meta_ty = self.meta_dyn_ref(c, sp);
            f.sig.decl.inputs.insert(0, self.rb.param(self.rb.pat_ident("__meta", false, sp), meta_ty, sp));
            meta.bodies.insert(n);
            // (public in a public class: another module's subclass's metatype calls it)
            if public {
                a.vis = self.rb.vis(true, sp);
                a.attrs.push(self.rb.attr_list(self.sess, "doc", &["hidden"], false, sp));
            }
            inherent.push(a);
        }
        inherent.extend(wrapped);
    }

    /// `&'static dyn C__Meta`
    fn meta_dyn_ref(&self, c: &str, sp: rustc_span::Span) -> Box<r::Ty> {
        let b = self.rb.trait_bound(self.rb.path(&[&format!("{c}__Meta")], sp), false);
        let d = self.rb.ty_dyn(thin_vec![b], sp);
        self.rb.ty_static_ref(d, sp)
    }

    /// `::rustyswift_rt::ClassType<dyn C__Meta>`: the type of `C.Type`.
    pub fn meta_value_ty(&self, c: &str, sp: rustc_span::Span) -> Box<r::Ty> {
        let b = self.rb.trait_bound(self.rb.path(&[&format!("{c}__Meta")], sp), false);
        let d = self.rb.ty_dyn(thin_vec![b], sp);
        self.rb.ty_global_generic(&["rustyswift_rt", "ClassType"], thin_vec![d], sp)
    }

    /// The items of class `c`'s metatype: `trait C__Meta` (with the slots of `meta` and of the
    /// class's `required` initializers, among `members`), `struct C__Type` and its `ClassMeta`.
    pub fn meta_items(&mut self, c: &str, dispatch: bool, public: bool, members: &[&Item], meta: &mut MetaClass, sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        meta.inits = self.meta_init_slots(c, dispatch, members);
        let vis = if public { "pub " } else { "" };
        let parent = match self.ix.hierarchy.superclass.get(c) {
            Some(p) => format!("{p}__Meta"),
            None => "::rustyswift_rt::ClassMeta".to_string(),
        };
        let src = format!(
            "{vis}trait {c}__Meta: {parent} {{}} {vis}struct {c}__Type; impl ::rustyswift_rt::ClassMeta for {c}__Type {{ fn ts_class_name(&self) -> &'static str {{ <{c} as ::rustyswift_rt::Class>::NAME }} }}"
        );
        let mut items: ThinVec<Box<r::Item>> = crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect();
        if let Some(r::ItemKind::Trait(t)) = items.first_mut().map(|i| &mut i.kind) {
            for f in meta.slots.iter().chain(meta.inits.iter().map(|(f, _, _)| f)) {
                t.items.push(self.rb.assoc(r::AssocItemKind::Fn(f.clone()), false, f.sig.span));
            }
        }
        items
    }

    /// The slots of class `c`'s `required` initializers (among `members`):
    /// `fn __init_C_<key>(&self, params…) -> Rc<dyn C__Class>` (`Rc<C>` for a class without
    /// subclasses), with each initializer's Rust name. An `init?` returns an `Option` of it, one
    /// that `throws` a `Result`, and an `async` one a boxed future of that
    /// (`Pin<Box<dyn Future<Output = …> + '_>>`), since a trait object's method cannot be `async`.
    pub fn meta_init_slots(&mut self, c: &str, _dispatch: bool, members: &[&Item]) -> Vec<(Box<r::Fn>, String, InitShape)> {
        let keys = self.ix.hierarchy.meta_inits.get(c).cloned().unwrap_or_default();
        let mut out = vec![];
        for m in members {
            let ItemKind::Init(i) = &m.kind else { continue };
            let key = crate::index::init_mangled(i);
            if !keys.contains(&key) || out.iter().any(|(_, k, _)| *k == key) {
                continue;
            }
            // the parameters, lowered as a static function's, and the result: the class (its
            // `Rc`, or `Rc<dyn C__Class>`), optional for an `init?`, in a `Result` for one that
            // throws
            let span = i.kw_span;
            let class_ty = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: c.to_string(), span }, generic_args: vec![] }]), span };
            let ret = if i.failable { Type { kind: TypeKind::Optional(Box::new(class_ty)), span } } else { class_ty };
            let shape = InitShape { failable: i.failable, throws: i.effects.throws.is_some(), is_async: i.effects.is_async };
            let f = FuncDecl {
                name: Ident { name: "__init".into(), span: i.kw_span },
                generics: Generics::default(),
                params: i.params.clone(),
                effects: Effects { is_async: false, ..i.effects.clone() },
                ret: Some(ret),
                body: Some(Block { stmts: vec![], span: i.kw_span }),
            };
            let item = Item { attrs: vec![], vis: m.vis, mods: Modifiers { is_static: true, ..Default::default() }, kind: ItemKind::Func(f), span: m.span };
            let mut tmp = ThinVec::new();
            let saved = self.meta_self.take();
            self.member_into(&item, &mut tmp, FnKind::Method, false);
            self.meta_self = saved;
            let Some(r::AssocItemKind::Fn(slot)) = tmp.pop().map(|a| a.kind) else { continue };
            let mut slot = slot;
            let fsp = slot.sig.span;
            slot.body = None;
            slot.ident = self.rb.ident(&format!("__init_{c}_{key}"), fsp);
            slot.sig.decl.inputs.insert(0, self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), fsp));
            if shape.is_async {
                self.box_future_output(&mut slot, fsp);
            }
            out.push((slot, key, shape));
        }
        out
    }

    /// The metatype of a library's class `c` (its type members' slots and bodies, and its
    /// initializer slots), as the library lowered it.
    pub fn extern_meta(&mut self, c: &str, members: &[Item]) -> MetaClass {
        let mut meta = MetaClass::default();
        if !self.is_meta_class(c) {
            return meta;
        }
        let empty = |b: &Block| Block { stmts: vec![], span: b.span };
        for m in members {
            if !self.is_meta_member_item(c, m) {
                continue;
            }
            let mut m = m.clone();
            match &mut m.kind {
                ItemKind::Func(f) => {
                    if let Some(b) = &mut f.body {
                        *b = empty(b);
                    }
                }
                ItemKind::Var(v) => {
                    if let Some(g) = &mut v.getter {
                        *g = empty(g);
                    }
                    if let Some(a) = &mut v.setter {
                        a.body = empty(&a.body);
                    }
                }
                _ => continue,
            }
            let mut dummy = ThinVec::new();
            self.meta_member(c, &m, false, false, &mut dummy, &mut meta);
        }
        let refs: Vec<&Item> = members.iter().collect();
        meta.inits = self.meta_init_slots(c, true, &refs);
        meta
    }

    /// `-> T` to `-> Pin<Box<dyn Future<Output = T> + '_>>`: an `async` slot of a metatype.
    fn box_future_output(&self, f: &mut r::Fn, sp: rustc_span::Span) {
        let out = match &f.sig.decl.output {
            r::FnRetTy::Ty(t) => rustc_ast_pretty::pprust::ty_to_string(t),
            r::FnRetTy::Default(_) => "()".to_string(),
        };
        f.sig.decl.output = r::FnRetTy::Ty(self.parse_ty(&format!("::std::pin::Pin<::std::boxed::Box<dyn ::std::future::Future<Output = {out}> + '_>>"), sp));
    }

    fn parse_ty(&self, src: &str, sp: rustc_span::Span) -> Box<r::Ty> {
        match crate::tokens::parse_items(&self.sess.psess, &format!("type __T = {src};"), sp).pop().map(|i| i.kind) {
            Some(r::ItemKind::TyAlias(t)) => t.ty.expect("a type"),
            _ => self.rb.ty_infer(sp),
        }
    }

    /// `impl A__Meta for X__Type` for each class `A` of `x`'s chain (`up`: `x` first): each slot
    /// calls the nearest body, each initializer slot constructs an `x`.
    pub fn meta_impls(&mut self, x: &str, up: &[String], sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        let mut out = ThinVec::new();
        if !self.is_meta_class(x) {
            return out;
        }
        for d in up.iter().rev() {
            let Some(h) = self.hier_class(d) else { continue };
            let (slots, inits, async_slots) = (h.meta.slots.clone(), h.meta.inits.clone(), h.meta.async_slots.clone());
            let mut items = ThinVec::new();
            for slot in slots {
                let n = slot.ident.name.to_string();
                let Some(y) = up.iter().find(|y| self.hier_class(y).is_some_and(|h| h.meta.bodies.contains(&n))) else { continue };
                let fsp = slot.sig.span;
                let mut args = thin_vec![self.rb.addr_of(false, self.rb.expr_ident(&format!("{x}__Type"), fsp), fsp)];
                args.extend(forwarded_args(&self.rb, &slot, 1, fsp));
                let callee = self.rb.expr_path(self.rb.path(&[y, &format!("__{y}__{n}")], fsp));
                let call = self.rb.call(callee, args, fsp);
                let e = rustc_ast_pretty::pprust::expr_to_string(&call);
                let mut f = slot.clone();
                f.body = Some(self.rb.block_of_expr(call));
                if async_slots.contains(&n) {
                    // `Box::pin(async move { Y::__Y__n(&X__Type, …).await })`
                    let src = format!("fn __t() {{ ::std::boxed::Box::pin(async move {{ {e}.await }}) }}");
                    f.body = match crate::tokens::parse_items(&self.sess.psess, &src, fsp).pop().map(|i| i.kind) {
                        Some(r::ItemKind::Fn(g)) => g.body,
                        _ => None,
                    };
                }
                items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, fsp));
            }
            for (slot, key, shape) in inits {
                let fsp = slot.sig.span;
                let args: Vec<String> = forwarded_args(&self.rb, &slot, 1, fsp).iter().map(|a| rustc_ast_pretty::pprust::expr_to_string(a)).collect();
                // the object, upcast to the slot's class: Rust coerces a returned `Rc<X>`, but
                // not one inside an `Option` or a `Result`
                let obj = if self.is_dispatch_class(d) { format!("::std::rc::Rc<dyn {d}__Class>") } else { format!("::std::rc::Rc<{d}>") };
                let up = format!("|__v| -> {obj} {{ __v }}");
                let mut e = format!("{x}::{key}({})", args.join(", "));
                if shape.is_async {
                    e.push_str(".await");
                }
                e = match (shape.throws, shape.failable) {
                    (false, false) if shape.is_async => format!("{{ let __v: {obj} = {e}; __v }}"),
                    (false, false) => e,
                    (true, true) => format!("{e}.map(|__o| __o.map({up}))"),
                    _ => format!("{e}.map({up})"),
                };
                if shape.is_async {
                    e = format!("::std::boxed::Box::pin(async move {{ {e} }})");
                }
                let mut f = slot.clone();
                let src = format!("fn __t() {{ {e} }}");
                f.body = match crate::tokens::parse_items(&self.sess.psess, &src, fsp).pop().map(|i| i.kind) {
                    Some(r::ItemKind::Fn(g)) => g.body,
                    _ => None,
                };
                items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, fsp));
            }
            let src = format!("impl {d}__Meta for {x}__Type {{}}");
            let Some(mut imp) = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop() else { continue };
            if let r::ItemKind::Impl(i) = &mut imp.kind {
                i.items.extend(items);
            }
            out.push(imp);
        }
        out
    }

    /// The class whose slot dispatches type member `n` (by Rust name) of class `x`, if it is
    /// overridable, and the class whose body it runs when called on `x`; `None` when `n` is not
    /// a type member of a class with a metatype.
    pub fn meta_target(&self, x: &str, n: &str) -> Option<(Option<String>, String)> {
        if !self.is_meta_class(x) {
            return None;
        }
        let chain: Vec<String> = std::iter::once(x.to_string()).chain(self.ix.hierarchy.ancestors(x)).collect();
        let has = |c: &String, slot: bool| self.ix.hierarchy.meta_members.get(c).is_some_and(|v| v.iter().any(|(k, s)| rename_method(k) == n && (*s || !slot)));
        let body = chain.iter().find(|c| has(c, false))?.clone();
        let slot = chain.iter().find(|c| has(c, true)).cloned();
        Some((slot, body))
    }

    /// The nearest ancestor of `c` (not `c`) whose body of type member `n` `super.n` runs.
    pub fn meta_super_body(&self, c: &str, n: &str) -> Option<String> {
        self.ix.hierarchy.ancestors(c).into_iter().find(|a| self.ix.hierarchy.meta_members.get(a).is_some_and(|v| v.iter().any(|(k, _)| rename_method(k) == n)))
    }

    /// The class and the metatype that a member access on `base` is a type member access of,
    /// for a class with a metatype: `Sub.m`, `Self.m` / `self.m` in a type member, `Self.m` in
    /// an instance method, `type(of: obj).m`, `t.m` with `t: Base.Type`.
    pub fn meta_base(&self, base: &Expr) -> Option<(String, MetaRecv)> {
        match &base.kind {
            ExprKind::SelfType | ExprKind::SelfValue if let Some(c) = self.meta_self.clone() => Some((c, MetaRecv::Meta)),
            ExprKind::SelfType => {
                let c = self.self_type_name().filter(|c| self.is_meta_class(c))?;
                // (`self.init(…)` in an initializer delegates to the class's own)
                if self.fns.iter().any(|f| f.init.is_some() || f.class_init.is_some() || f.hier_part.is_some()) {
                    return None;
                }
                if self.fns.last().is_some_and(|f| f.is_static) {
                    return Some((c.clone(), MetaRecv::Type(c)));
                }
                Some((c.clone(), self.object_recv(Expr { kind: ExprKind::SelfValue, span: base.span }, &c)))
            }
            ExprKind::Call(callee, args)
                if let ExprKind::Ident(id, g) = &callee.kind
                    && id.name == "type"
                    && g.is_empty()
                    && !self.ix.funcs_by_base.contains_key("type")
                    && let [a] = args.as_slice()
                    && a.label.as_ref().is_some_and(|l| l.name == "of") =>
            {
                let c = self.type_of(&a.value).and_then(|t| self.class_of_type(&t)).filter(|c| self.is_meta_class(c))?;
                Some((c.clone(), self.object_recv(a.value.clone(), &c)))
            }
            ExprKind::Ident(id, g) if g.is_empty() && !self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) && self.is_meta_class(&id.name) && self.ix.types.contains(&id.name) => {
                Some((id.name.clone(), MetaRecv::Type(id.name.clone())))
            }
            // `V.wheels` / `V()` with `V: Vehicle`
            ExprKind::Ident(id, g) if g.is_empty() && let Some(c) = self.generic_meta_class(&id.name) => Some((c.clone(), MetaRecv::Generic(id.name.clone(), c))),
            ExprKind::SelfValue | ExprKind::Super => None,
            _ => {
                let t = self.type_of(base)?;
                // `t.wheels` / `t.init()` with `t: V.Type`
                if let TypeKind::Path(segs) = &self.norm_ty(&t).kind
                    && let [v, last] = segs.as_slice()
                    && last.name.name == "Type"
                    && v.generic_args.is_empty()
                    && let Some(c) = self.generic_meta_class(&v.name.name)
                {
                    return Some((c.clone(), MetaRecv::Generic(v.name.name.clone(), c)));
                }
                let c = self.metatype_class(&t)?;
                Some((c, MetaRecv::Value(base.clone())))
            }
        }
    }

    pub fn object_recv(&self, obj: Expr, c: &str) -> MetaRecv {
        if self.is_dispatch_class(c) { MetaRecv::Object(obj, c.to_string()) } else { MetaRecv::Leaf(obj, c.to_string()) }
    }

    /// The metatype both `a` and `b` (metatypes of classes with a metatype) convert to: that of
    /// their nearest common superclass, when they differ.
    pub fn metatype_join(&self, a: &Expr, b: &Expr) -> Option<Type> {
        let x = self.metatype_class(&self.type_of(a)?)?;
        let y = self.metatype_class(&self.type_of(b)?)?;
        if x == y {
            return None;
        }
        let ys: Vec<String> = std::iter::once(y.clone()).chain(self.ix.hierarchy.ancestors(&y)).collect();
        let j = std::iter::once(x.clone()).chain(self.ix.hierarchy.ancestors(&x)).find(|c| ys.contains(c))?;
        Some(metatype_of(&j))
    }

    /// `C` of a type `C.Type`, for a class `C` with a metatype.
    pub fn metatype_class(&self, t: &Type) -> Option<String> {
        let t = self.norm_ty(t);
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [c, last] = segs.as_slice() else { return None };
        (last.name.name == "Type" && last.generic_args.is_empty() && c.generic_args.is_empty() && self.is_meta_class(&c.name.name)).then(|| c.name.name.clone())
    }

    /// The `&'static dyn …__Meta` (or `&X__Type`) of a `MetaRecv`.
    pub fn meta_recv_expr(&mut self, recv: &MetaRecv, sp: rustc_span::Span) -> PExpr {
        match recv {
            MetaRecv::Type(x) => self.rb.addr_of(false, self.rb.expr_ident(&format!("{x}__Type"), sp), sp),
            MetaRecv::Meta => self.rb.expr_ident("__meta", sp),
            // `Self.x` / `type(of: self)` in a member: the storage itself, without a new strong
            // reference (which a `deinit` cannot make)
            MetaRecv::Object(e, c) if matches!(e.kind, ExprKind::SelfValue) && matches!(self.class_self(), Some(ClassSelf::Strong(n)) if n == "self") => {
                let p = self.rb.path(&[&format!("{c}__Class"), &format!("__meta_{c}")], sp);
                self.rb.call(self.rb.expr_path(p), thin_vec![self.rb.expr_ident("self", sp)], sp)
            }
            MetaRecv::Object(e, c) => {
                let v = if super::expr::is_place_like(e) { self.place(e, false) } else { self.expr(e) };
                let p = self.rb.path(&[&format!("{c}__Class"), &format!("__meta_{c}")], sp);
                let d = self.rb.deref(v, sp);
                let r_ = self.rb.addr_of(false, d, sp);
                self.rb.call(self.rb.expr_path(p), thin_vec![r_], sp)
            }
            MetaRecv::Value(e) => {
                let v = self.expr(e);
                self.rb.field(v, "0", sp, sp)
            }
            MetaRecv::Generic(v, c) => self.rb.call(self.rb.expr_path(self.rb.path(&[v, &format!("__ts_meta_{c}")], sp)), ThinVec::new(), sp),
            MetaRecv::Leaf(e, c) if matches!(e.kind, ExprKind::SelfValue) && matches!(self.class_self(), Some(ClassSelf::Strong(n)) if n == "self") => self.rb.addr_of(false, self.rb.expr_ident(&format!("{c}__Type"), sp), sp),
            MetaRecv::Leaf(e, c) => {
                let v = if super::expr::is_place_like(e) { self.place(e, false) } else { self.expr(e) };
                let st = self.rb.local(self.rb.pat_wild(sp), None, Some(self.rb.addr_of(false, v, sp)), None, sp);
                let t = self.rb.addr_of(false, self.rb.expr_ident(&format!("{c}__Type"), sp), sp);
                self.rb.block_expr(self.rb.block(thin_vec![st, self.rb.tail(t)], sp), None)
            }
        }
    }

    /// `ClassType(<recv>)`: the metatype as a value (`Sub.self`, `type(of: obj)`).
    pub fn meta_value(&mut self, recv: &MetaRecv, sp: rustc_span::Span) -> PExpr {
        let r_ = self.meta_recv_expr(recv, sp);
        self.rb.call_global(&["rustyswift_rt", "ClassType"], thin_vec![r_], sp)
    }

    /// The function a call of type member `n` of class `x` names: the slot
    /// (`S__Meta::n`) or the body (`Y::__Y__n`); its first argument is the metatype.
    pub fn meta_callee(&self, x: &str, n: &str, sp: rustc_span::Span) -> Option<PExpr> {
        let (slot, body) = self.meta_target(x, n)?;
        let p = match slot {
            Some(s) => self.rb.path(&[&format!("{s}__Meta"), n], sp),
            None => self.rb.path(&[&body, &format!("__{body}__{n}")], sp),
        };
        Some(self.rb.expr_path(p))
    }

    /// `C__Meta::__init_C_<key>`: the initializer slot a construction through a metatype of
    /// class `c` calls, for initializer `key`.
    pub fn meta_init_callee(&self, c: &str, key: &str, sp: rustc_span::Span) -> Option<PExpr> {
        if !self.ix.hierarchy.meta_inits.get(c).is_some_and(|v| v.iter().any(|k| k == key)) {
            return None;
        }
        Some(self.rb.expr_path(self.rb.path(&[&format!("{c}__Meta"), &format!("__init_{c}_{key}")], sp)))
    }

    /// `x.name(args)` where `x` is a type member access of a class with a metatype
    /// (`meta_base`): the call through the slot or body, the metatype first; also
    /// `t.init(args)` / `Self.init(args)` (`meta_init_call`).
    pub fn meta_type_call(&mut self, base: &Expr, name: &Ident, args: &[Arg], callee_span: rustyswift_syntax::Span, sp: rustc_span::Span) -> Option<PExpr> {
        if self.ix.hierarchy.meta.is_empty() {
            return None;
        }
        let (x, recv) = self.meta_base(base)?;
        if name.name == "init" {
            return self.meta_init_call(&x, &recv, args, callee_span, sp);
        }
        let y = self.static_declarer(&x, &name.name)?;
        self.static_owner_args = None;
        let (mname, lowered, info) = self.resolve_args(&name.name, args, Callee::Static(y.clone()));
        if info.is_none() {
            self.label_mismatch(&name.name, args, &Callee::Static(y.clone()), sp);
        }
        let mname = rename_method(&mname).to_string();
        let nsp = self.sp(name.span);
        let c = match self.meta_callee(&x, &mname, nsp) {
            Some(callee) => {
                let mut a = thin_vec![self.meta_recv_expr(&recv, sp)];
                a.extend(lowered);
                self.rb.call(callee, a, sp)
            }
            // a type member that is not one of the metatype's (declared in an extension)
            None => self.rb.call(self.rb.expr_path(self.rb.path(&[&y, &mname], nsp)), lowered, sp),
        };
        Some(self.finish_type_call(c, info.as_ref(), sp))
    }

    /// The `await`, `try` and `rethrows` of a type member call.
    fn finish_type_call(&mut self, c: PExpr, info: Option<&crate::index::FuncInfo>, sp: rustc_span::Span) -> PExpr {
        let rethrows = info.is_some_and(|f| f.rethrows) && !self.fns.last().is_some_and(|f| f.any_try > 0);
        let throws = info.is_some_and(|f| f.throws) && self.in_known_try();
        self.async_callees = info.iter().map(|f| (f.owner.clone(), f.mangled.clone())).collect();
        let c = self.awaited(c, info.is_some_and(|f| f.is_async), sp);
        if throws {
            self.apply_try_inner(c, sp)
        } else if rethrows {
            self.rb.method(c, "unwrap", sp, ThinVec::new(), sp)
        } else {
            c
        }
    }

    /// The nearest class of `x`'s chain that declares a type method `name`.
    pub fn static_declarer(&self, x: &str, name: &str) -> Option<String> {
        let v = self.ix.methods_by_base.get(name)?;
        std::iter::once(x.to_string()).chain(self.ix.hierarchy.ancestors(x)).find(|c| v.iter().any(|(o, f)| o == c && f.is_static))
    }

    /// A construction through a metatype of class `x` (`t.init()`, `Self()` in a type member,
    /// `type(of: obj).init()`): the `required` initializer's slot.
    pub fn meta_init_call(&mut self, x: &str, recv: &MetaRecv, args: &[Arg], callee_span: rustyswift_syntax::Span, sp: rustc_span::Span) -> Option<PExpr> {
        let mut built = self.construct(&TypeRef::Named(x.to_string(), vec![]), args, callee_span, sp);
        // `t.init(…)` with `t: V.Type`, `V: Vehicle`: `V::__ts_init_<D>_<key>(…)`, through the
        // bound's `D__MetaOf` (`D`: the nearest class of the chain declaring the plain initializer)
        if let MetaRecv::Generic(v, _) = recv {
            let mut g = GenericInitCall { x, lcx: self, v, done: false };
            r::mut_visit::MutVisitor::visit_expr(&mut g, &mut built);
            if !g.done {
                self.err(callee_span, format!("constructing an object through a generic parameter's metatype needs a 'required' initializer of '{x}' that is not failable, throwing or async"));
                return Some(self.rb.err_expr(sp));
            }
            return Some(built);
        }
        // the call of `x`'s initializer (`X::init(…)`), maybe inside the handling of an `init?`,
        // a `throws` or an `async` one: it becomes a call of the initializer's slot
        let recv = self.meta_recv_expr(recv, sp);
        let mut v = InitCall { x, lcx: self, recv: Some(recv), missing: None };
        r::mut_visit::MutVisitor::visit_expr(&mut v, &mut built);
        let generic = v.missing.as_ref().is_some_and(|k| self.ix.inits.get(x).is_some_and(|fs| fs.iter().any(|f| f.mangled == *k && !f.generics.is_empty())));
        if generic {
            self.err(callee_span, format!("constructing an object through a metatype with a generic 'required' initializer is not supported in rustyswift yet {}", super::hier::IN_PROGRESS));
            return Some(self.rb.err_expr(sp));
        }
        if v.missing.is_some() || v.recv.is_some() {
            self.err(
                callee_span,
                format!("constructing an object of class type '{x}' with a metatype value must use a 'required' initializer"),
            );
            return Some(self.rb.err_expr(sp));
        }
        Some(built)
    }

    /// `x.name` where `x` is a type member access of a class with a metatype: `Sub.self`
    /// (the metatype value), or the getter of a computed type property.
    pub fn meta_type_read(&mut self, base: &Expr, name: &Ident, sp: rustc_span::Span) -> Option<PExpr> {
        if self.ix.hierarchy.meta.is_empty() {
            return None;
        }
        let (x, recv) = self.meta_base(base)?;
        if name.name == "self" {
            return Some(self.meta_value(&recv, sp));
        }
        let callee = self.meta_callee(&x, rename_method(&name.name), self.sp(name.span))?;
        let r_ = self.meta_recv_expr(&recv, sp);
        Some(self.rb.call(callee, thin_vec![r_], sp))
    }

    /// The setter call of an assignment to a computed type property of a class with a metatype
    /// (`Self.count = v`, `Sub.count = v`, a bare `count = v` in a type member): the setter
    /// and the metatype.
    pub fn meta_setter(&self, l: &Expr) -> Option<(PExpr, MetaRecv)> {
        if self.ix.hierarchy.meta.is_empty() {
            return None;
        }
        let (base, name) = match &l.kind {
            ExprKind::Member(b, n) => ((**b).clone(), n.clone()),
            ExprKind::Ident(id, g) if g.is_empty() && self.meta_self.is_some() => (Expr { kind: ExprKind::SelfType, span: id.span.shrink_to_lo() }, id.clone()),
            _ => return None,
        };
        let (x, recv) = self.meta_base(&base)?;
        let callee = self.meta_callee(&x, &format!("ts_set_{}", name.name), self.sp(name.span))?;
        Some((callee, recv))
    }

    /// `super.m(…)` / `super.p` in a type member of class `c` with a metatype: the
    /// superclass's body, with this member's metatype.
    pub fn meta_super(&mut self, e: &Expr) -> Option<PExpr> {
        let c = self.meta_self.clone()?;
        let sp = self.sp(e.span);
        match &e.kind {
            ExprKind::Member(b, n) if matches!(b.kind, ExprKind::Super) => {
                let n = rename_method(&n.name);
                let y = self.meta_super_body(&c, n)?;
                let f = self.rb.expr_path(self.rb.path(&[&y, &format!("__{y}__{n}")], sp));
                Some(self.rb.call(f, thin_vec![self.rb.expr_ident("__meta", sp)], sp))
            }
            ExprKind::Call(callee, args) if let ExprKind::Member(b, n) = &callee.kind && matches!(b.kind, ExprKind::Super) => {
                let sup = self.ix.hierarchy.superclass.get(&c)?.clone();
                let d = self.static_declarer(&sup, &n.name)?;
                let (mname, lowered, info) = self.resolve_args(&n.name, args, Callee::Static(d));
                let mname = rename_method(&mname).to_string();
                let y = self.meta_super_body(&c, &mname)?;
                let f = self.rb.expr_path(self.rb.path(&[&y, &format!("__{y}__{mname}")], sp));
                let mut a = thin_vec![self.rb.expr_ident("__meta", sp)];
                a.extend(lowered);
                let call = self.rb.call(f, a, sp);
                Some(self.finish_type_call(call, info.as_ref(), sp))
            }
            _ => None,
        }
    }
}

/// Replaces the first call of an initializer of class `x` (`X::init(…)`) with the call of its slot
/// through the metatype `recv` (`meta_init_call`); `missing` (the initializer's Rust name) when
/// it has none (it is not `required`, or generic).
struct InitCall<'a, 'b> {
    x: &'a str,
    lcx: &'a Lcx<'b>,
    recv: Option<PExpr>,
    missing: Option<String>,
}

impl r::mut_visit::MutVisitor for InitCall<'_, '_> {
    fn visit_expr(&mut self, e: &mut r::Expr) {
        if self.recv.is_some()
            && let r::ExprKind::Call(f, args) = &mut e.kind
            && let r::ExprKind::Path(None, p) = &f.kind
            && let [owner, key] = p.segments.as_slice()
            && owner.ident.name.as_str() == self.x
        {
            let key = key.ident.name.to_string();
            match self.lcx.meta_init_callee(self.x, &key, f.span) {
                Some(callee) => {
                    *f = callee;
                    args.insert(0, self.recv.take().expect("recv"));
                }
                None => {
                    self.missing = Some(key);
                    self.recv = None;
                }
            }
            return;
        }
        r::mut_visit::walk_expr(self, e);
    }
}

/// Replaces the call of an initializer of class `x` (`X::init(…)`) with that of the plain
/// `required` initializer a generic parameter `v`'s `D__MetaOf` bound gives (`meta_init_call`).
struct GenericInitCall<'a, 'b> {
    x: &'a str,
    lcx: &'a Lcx<'b>,
    v: &'a str,
    done: bool,
}

impl r::mut_visit::MutVisitor for GenericInitCall<'_, '_> {
    fn visit_expr(&mut self, e: &mut r::Expr) {
        if !self.done
            && let r::ExprKind::Call(f, _) = &mut e.kind
            && let r::ExprKind::Path(None, p) = &f.kind
            && let [owner, key] = p.segments.as_slice()
            && owner.ident.name.as_str() == self.x
        {
            let key = key.ident.name.to_string();
            let lcx = self.lcx;
            let d = std::iter::once(self.x.to_string()).chain(lcx.ix.hierarchy.ancestors(self.x)).find(|d| {
                lcx.has_meta_of(d)
                    && lcx.ix.hierarchy.meta_inits.get(d).is_some_and(|ks| ks.contains(&key))
                    && lcx.ix.inits.get(d).is_some_and(|fs| fs.iter().any(|f| f.mangled == key && !f.failable && !f.throws && !f.is_async && f.generics.is_empty()))
            });
            if let Some(d) = d {
                *f = lcx.rb.expr_path(lcx.rb.path(&[self.v, &format!("__ts_init_{d}_{key}")], f.span));
                self.done = true;
            }
            return;
        }
        r::mut_visit::walk_expr(self, e);
    }
}

/// `C.Type`
pub fn metatype_of(c: &str) -> Type {
    let seg = |n: &str| PathSegment { name: Ident { name: n.to_string(), span: rustyswift_syntax::Span::DUMMY }, generic_args: vec![] };
    Type { kind: TypeKind::Path(vec![seg(c), seg("Type")]), span: rustyswift_syntax::Span::DUMMY }
}

/// The parameters of `f` after its receiver, as arguments.
fn forwarded_args(rb: &crate::rb::Rb, f: &r::Fn, skip: usize, sp: rustc_span::Span) -> ThinVec<PExpr> {
    let mut args = ThinVec::new();
    for p in f.sig.decl.inputs.iter().skip(skip) {
        if let r::PatKind::Ident(_, id, _) = &p.pat.kind {
            args.push(rb.expr_ident(id.name.as_str(), sp));
        }
    }
    args
}
