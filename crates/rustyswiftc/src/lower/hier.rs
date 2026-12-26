//! Class hierarchies: classes with a superclass or subclasses (`docs/design/proposals/class-inheritance.md`).
//!
//! A *plain* class (no superclass, no subclass) never reaches this module: `class.rs` lowers it
//! as before. For a hierarchy `class Animal { … }`, `class Dog: Animal { … }`:
//!
//! - **Fields.** A class with subclasses (a *dispatch* class) keeps its stored properties in
//!   `Animal__Fields`. A concrete storage embeds its ancestors' field structs, one per level
//!   (`struct Dog { __rustyswift_self, __f_Animal: Animal__Fields, __f_Dog: Dog__Fields }`); a
//!   subclass without subclasses (a *leaf*) keeps its own properties as plain fields. A property
//!   is reached through its declaring class's accessor: `x.__f_Animal().legs`.
//! - **Dispatch.** Each dispatch class has a trait `Animal__Class` (the root's supertrait is
//!   `ClassObject`, a subclass's is its superclass's trait). The Swift type `Animal` is
//!   `Rc<dyn Animal__Class>`. Every instance member is a *body* method `__Animal__m` (a default
//!   method of the trait), and every member a class introduces is a *slot* `m` whose default
//!   calls the body. A concrete class implements each ancestor trait and overrides a slot when
//!   its nearest declaration is a subclass's: `fn m(&self) { self.__Dog__m() }`.
//!   `super.m()` calls the body of the nearest ancestor that declares `m`.
//! - **Initializers.** A designated `init` of a dispatch class is a *part* function in
//!   continuation form: it runs phase 1, then calls `super.init`'s part function (or, at the
//!   root, `alloc_`) with a closure that adds this level's fields, and runs phase 2 on the
//!   finished object. The constructor (`Animal(name:)`) passes a closure that allocates the
//!   concrete storage. A leaf's designated `init` is its constructor alone.
//!
//! The trait impls of the concrete classes need every class of the hierarchy, so they are
//! emitted after all items ([`Lcx::hier_impls`]).

use crate::fx::{HashMap, HashSet};

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::ast::*;

use super::item::FnKind;
use super::ty::TyPos;
use super::{ClassSelf, FnCtx, InitCtx, Lcx};
use crate::index::{ClassInfo, PropKind, type_head_name};
use crate::inherit::ClassKind;
use crate::rb::PExpr;

/// What the end-of-crate impls need to know about a class of a hierarchy.
pub struct HierClass {
    kind: ClassKind,
    /// the slots this (dispatch) class introduces: trait methods whose default calls the body
    slots: Vec<Box<r::Fn>>,
    /// the members this class declares a body for (`__C__m`), by Rust name
    bodies: HashSet<String>,
    /// the members (and stored-property getters) that witness a protocol requirement: no slot,
    /// the protocol's method is the slot; each concrete class's `impl P` calls the nearest body
    witnesses: Vec<Box<r::Fn>>,
    /// the class conforms to `CustomStringConvertible` (itself, or through a protocol)
    custom_description: bool,
    has_deinit: bool,
    /// the associated types it gives the protocols with associated types it conforms to
    /// (`push_inferred_assoc_types`), by protocol: the `impl P for X` of its class and
    /// subclasses (`hier_static_protocol_impls`)
    assoc_types: Vec<(String, Box<r::AssocItem>)>,
    sp: rustc_span::Span,
    /// the class name's span, for errors found at the end of the crate
    name_span: rustyswift_syntax::Span,
    /// the class's type parameters with their bounds, as an impl header (`<T: Clone + 'static>`),
    /// and as arguments (`<T>`); empty for a class that is not generic
    pub generics_text: String,
    pub params_text: String,
    /// the same generics, lowered (`where` predicates on the parameters moved onto them)
    pub generics: r::Generics,
    /// a library class's trait methods (slots and bodies), for the erasure of their closure
    /// parameters (`dyncompat.rs`); empty for the crate's own classes
    pub extern_sigs: Vec<Box<r::Fn>>,
    /// a slot renamed by `slot_alias`: its member's Rust name (that of its bodies)
    slot_members: HashMap<String, String>,
    /// the return types of the methods the class declares, by Rust name (a covariant
    /// override's slots convert its body's result, #350)
    rets: HashMap<String, Option<Type>>,
    /// the members that meet a requirement of a protocol with generic or `async` requirements
    /// (`static_protocol`): the requirement's signature, and the method that dispatches it (a
    /// slot, an entry or a body); the `impl P for X`s call it
    static_wits: Vec<(Box<r::Fn>, String)>,
    /// the metatype (`lower/meta.rs`): the slots this class adds to its `C__Meta` (its new
    /// overridable type members), the type members it declares a body for (`C::__C__m`), by
    /// Rust name, and the slots of its `required` initializers with each one's Rust name
    pub meta: super::meta::MetaClass,
}

/// The note on an error for a shape of class inheritance that rustyswift does not implement yet.
pub(super) const IN_PROGRESS: &str = "(see \"Inheritance\" in docs/book/reference/classes.md)";

/// `self.<name>(args…)` forwarding to another method with the signature of `f`.
fn forward_body(rb: &crate::rb::Rb, f: &r::Fn, target: &str, sp: rustc_span::Span) -> Box<r::Block> {
    let mut args = ThinVec::new();
    for p in f.sig.decl.inputs.iter().skip(1) {
        if let r::PatKind::Ident(_, id, _) = &p.pat.kind {
            args.push(rb.expr_ident(id.name.as_str(), sp));
        }
    }
    let call = rb.method(rb.expr_ident("self", sp), target, sp, args, sp);
    rb.block_of_expr(call)
}

/// `Trait::name(&**self, args…)` forwarding to the object behind a reference (`Rc<X>`), with the
/// signature of `f`.
fn deref_forward_body(rb: &crate::rb::Rb, f: &r::Fn, tr: &str, sp: rustc_span::Span) -> Box<r::Block> {
    let this = rb.deref(rb.deref(rb.expr_ident("self", sp), sp), sp);
    let mut args = thin_vec![rb.addr_of(false, this, sp)];
    for p in f.sig.decl.inputs.iter().skip(1) {
        if let r::PatKind::Ident(_, id, _) = &p.pat.kind {
            args.push(rb.expr_ident(id.name.as_str(), sp));
        }
    }
    let callee = rb.expr_path(rb.path(&[tr, f.ident.name.as_str()], sp));
    rb.block_of_expr(rb.call(callee, args, sp))
}

/// `Box::pin(self.<target>(args…))`: a boxed-future slot forwarding to the `async` body
/// `target`, with the signature of `f`.
fn boxed_forward_body(rb: &crate::rb::Rb, f: &r::Fn, target: &str, sp: rustc_span::Span) -> Box<r::Block> {
    let call = rb.block_expr(forward_body(rb, f, target, sp), None);
    rb.block_of_expr(rb.call_global(&["std", "boxed", "Box", "pin"], thin_vec![call], sp))
}

/// Is a lowered method `async` with no generics of its own and no `impl` type in its signature?
/// Declared `open`, it gets a boxed-future slot, so that another module's subclass can
/// override it (`async_slot`).
pub(super) fn plain_async(f: &r::Fn) -> bool {
    let impl_ty = |t: &r::Ty| matches!(t.kind, r::TyKind::ImplTrait(..)) || matches!(&t.kind, r::TyKind::Ref(_, m, _) if matches!(m.kind, r::TyKind::ImplTrait(..)));
    f.sig.header.coroutine_marker.is_some()
        && f.generics.params.is_empty()
        && !f.sig.decl.inputs.iter().any(|p| impl_ty(&p.ty))
        && !matches!(&f.sig.decl.output, r::FnRetTy::Ty(t) if impl_ty(t))
}

/// The name of the boxed-future slot of an `open` `async` method `n` (`async_slot`).
pub(super) fn async_slot_name(n: &str) -> String {
    format!("__ts_async_{n}")
}

/// How a type parameter of an `open` generic method is passed to the method's slot (#423).
#[derive(Clone, Debug)]
pub(super) enum Erasure {
    /// `T: P`: as `any P` (`Box<dyn P>`), which conforms to `P` (`impl P for Box<dyn P>`)
    Protocol(String),
    /// `T: CustomStringConvertible`: as `::rustyswift_rt::AnyDescription`
    Description,
}

/// The slot of an `open` generic method `n` whose type parameters are erased (`gen_plan`).
pub(super) fn gen_slot_name(n: &str) -> String {
    format!("__ts_gen_{n}")
}

/// Does Swift type `t` name `n` anywhere (`n`, `[n]`, `n?`, `(n) -> Int`)?
fn type_mentions(t: &Type, n: &str) -> bool {
    crate::overloads::type_text(t).split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == n)
}

/// Does Swift type `t` contain a function type, an opaque or existential type, or `Self`?
fn type_unerasable(t: &Type) -> bool {
    match &t.kind {
        TypeKind::Function { .. } | TypeKind::Some(_) | TypeKind::SelfType => true,
        TypeKind::Array(e) | TypeKind::Optional(e) | TypeKind::Suppressed(e) => type_unerasable(e),
        TypeKind::Dictionary(k, v) => type_unerasable(k) || type_unerasable(v),
        TypeKind::Tuple(ts, _) | TypeKind::Any(ts) | TypeKind::Composition(ts) => ts.iter().any(type_unerasable),
        TypeKind::Path(segs) => segs.iter().any(|s| s.name.name == "Self" || s.generic_args.iter().any(type_unerasable)),
        TypeKind::Infer => false,
    }
}

/// Is the lowered type `t` the bare type parameter `n`?
fn ty_is_param(t: &r::Ty, n: &str) -> bool {
    matches!(&t.kind, r::TyKind::Path(None, p) if p.segments.len() == 1 && p.segments[0].args.is_none() && p.segments[0].ident.name.as_str() == n)
}

/// Does a lowered method use `impl Trait` (a closure parameter, an opaque result) or generic
/// parameters? Then it cannot be a method of a dyn-compatible trait.
fn not_dyn_compatible(f: &r::Fn) -> bool {
    // closure parameters and results are erased after lowering (`dyncompat.rs`, #360)
    !super::dyncompat::erasable(f)
}

impl<'a> Lcx<'a> {
    // ───────────────────────────────────────────── queries

    /// Does class `c` have subclasses (its type is a trait object)?
    pub fn is_dispatch_class(&self, c: &str) -> bool {
        self.is_class(c) && self.ix.hierarchy.kind(c) == ClassKind::Dispatch
    }

    /// Is class `c` part of a hierarchy (a superclass or a subclass)?
    pub fn in_hierarchy(&self, c: &str) -> bool {
        self.is_class(c) && self.ix.hierarchy.kind(c) != ClassKind::Plain
    }

    /// The class whose members are being lowered, when it has subclasses and `self` is the
    /// receiver of one of its trait's default methods.
    pub fn self_dispatch_class(&self) -> Option<String> {
        let c = self.self_types.last()?;
        (self.is_dispatch_class(c) && self.fns.last().is_some_and(|f| f.self_ref)).then(|| c.clone())
    }

    /// `Rc<dyn C__Class>`; for a generic class, with its own parameters (`Rc<dyn C__Class<T>>`,
    /// in its own members)
    pub fn dispatch_ty(&self, c: &str, sp: rustc_span::Span) -> Box<r::Ty> {
        let args = self.own_param_tys(c, sp);
        self.dispatch_ty_with(c, args, sp)
    }

    /// `Rc<dyn C__Class<args…>>`
    pub fn dispatch_ty_with(&self, c: &str, args: ThinVec<Box<r::Ty>>, sp: rustc_span::Span) -> Box<r::Ty> {
        let b = self.rb.trait_bound(self.path_with_args(&format!("{c}__Class"), args, sp), false);
        let d = self.rb.ty_dyn(thin_vec![b], sp);
        self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![d], sp)
    }

    /// `dyn C__Class<…>` for the Swift type `t` (`Box<Int>`), whose class has subclasses
    pub fn dyn_class_ty_of(&mut self, c: &str, t: &Type, sp: rustc_span::Span) -> Box<r::Ty> {
        let mut rc = self.dispatch_ty_of(c, t, sp);
        match &mut rc.kind {
            r::TyKind::Path(_, p) => match p.segments.last_mut().and_then(|s| s.args.take()).map(|a| *a) {
                Some(r::GenericArgs::AngleBracketed(mut a)) => match a.args.pop() {
                    Some(r::AngleBracketedArg::Arg(r::GenericArg::Type(t))) => t,
                    _ => self.rb.ty_infer(sp),
                },
                _ => self.rb.ty_infer(sp),
            },
            _ => self.rb.ty_infer(sp),
        }
    }

    /// `Rc<dyn C__Class<…>>` for the Swift type `t` (`Box<Int>`), whose class has subclasses
    pub fn dispatch_ty_of(&mut self, c: &str, t: &Type, sp: rustc_span::Span) -> Box<r::Ty> {
        let args: Vec<Type> = match &t.kind {
            TypeKind::Path(segs) => segs.last().map(|s| s.generic_args.clone()).unwrap_or_default(),
            _ => vec![],
        };
        if args.is_empty() && self.ix.hierarchy.generics.contains_key(c) {
            if self.self_types.last().is_some_and(|s| s == c) {
                // `Box` in its own members is `Box<T>`
                return self.dispatch_ty(c, sp);
            }
            // `Box` without its arguments (inferred in Swift): inferred here too
            let n = self.ix.hierarchy.generics[c].len();
            let tys = (0..n).map(|_| self.rb.ty_infer(sp)).collect();
            return self.dispatch_ty_with(c, tys, sp);
        }
        let tys = args.iter().map(|a| self.ty(a, TyPos::Other)).collect();
        self.dispatch_ty_with(c, tys, sp)
    }

    /// `name<args…>` (`name` when there are none)
    fn path_with_args(&self, name: &str, args: ThinVec<Box<r::Ty>>, sp: rustc_span::Span) -> r::Path {
        let args = if args.is_empty() { None } else { Some(args) };
        self.rb.path_from_segments(thin_vec![self.rb.segment(name, sp, args)], sp)
    }

    /// A generic class's own parameters as types (`T`, `U`).
    fn own_param_tys(&self, c: &str, sp: rustc_span::Span) -> ThinVec<Box<r::Ty>> {
        self.ix.hierarchy.generics.get(c).map(|ps| ps.iter().map(|p| self.rb.ty_name(p, sp)).collect()).unwrap_or_default()
    }

    /// `name<T…>` with the own parameters of class `c` (`Box<T>`, `Box__Fields<T>`)
    fn own_ty(&self, c: &str, name: &str, sp: rustc_span::Span) -> Box<r::Ty> {
        let args = self.own_param_tys(c, sp);
        self.rb.ty_path(self.path_with_args(name, args, sp))
    }

    /// The type arguments of ancestor `a` as class `c` sees them, lowered (`[i64]` for
    /// `class IntBox: Box<Int>`).
    fn ancestor_arg_tys(&mut self, c: &str, a: &str, _sp: rustc_span::Span) -> ThinVec<Box<r::Ty>> {
        let args = self.ix.hierarchy.ancestor_args(c, a);
        args.iter().map(|t| self.ty(t, TyPos::Other)).collect()
    }

    /// `{a}{suffix}<args…>` for ancestor `a` of `c` (`Box__Fields<i64>`)
    fn ancestor_ty(&mut self, c: &str, a: &str, suffix: &str, sp: rustc_span::Span) -> Box<r::Ty> {
        let args = self.ancestor_arg_tys(c, a, sp);
        self.rb.ty_path(self.path_with_args(&format!("{a}{suffix}"), args, sp))
    }

    /// `<i64, String>` (empty when there are none), for generated source text
    fn args_text(&mut self, c: &str, a: &str, sp: rustc_span::Span) -> String {
        if c == a {
            return self.hier_class(c).map(|h| h.params_text.clone()).unwrap_or_else(|| {
                self.ix.hierarchy.generics.get(c).map(|ps| format!("<{}>", ps.join(", "))).unwrap_or_default()
            });
        }
        let tys = self.ancestor_arg_tys(c, a, sp);
        if tys.is_empty() {
            return String::new();
        }
        format!("<{}>", tys.iter().map(|t| rustc_ast_pretty::pprust::ty_to_string(t)).collect::<Vec<_>>().join(", "))
    }

    /// The impl header generics and the arguments of class `x` as source text (`<T: … +
    /// 'static>`, `<T>`); both empty for a non-generic class.
    fn gp(&self, x: &str) -> (String, String) {
        self.hier_class(x).map(|h| (h.generics_text.clone(), h.params_text.clone())).unwrap_or_default()
    }

    /// The lowered generics of class `c` of a hierarchy (empty when it is not generic).
    pub(super) fn hier_generics(&self, c: &str) -> Option<r::Generics> {
        self.hier_class(c).map(|h| h.generics.clone())
    }

    /// Substitutes the parameters of ancestor `d` with its arguments as `x` sees them, in a
    /// slot or witness signature of `d` (`fn get(&self) -> T` → `-> i64` for `IntBox: Box<Int>`).
    fn subst_fn(&mut self, x: &str, d: &str, f: &mut r::Fn) {
        if x == d {
            return;
        }
        let Some(ps) = self.ix.hierarchy.generics.get(d).cloned() else { return };
        let sp = f.sig.span;
        let args = self.ancestor_arg_tys(x, d, sp);
        let map: HashMap<String, Box<r::Ty>> = ps.into_iter().zip(args).collect();
        if map.iter().all(|(k, v)| matches!(&v.kind, r::TyKind::Path(None, p) if p.segments.len() == 1 && p.segments[0].args.is_none() && p.segments[0].ident.name.as_str() == k)) {
            return;
        }
        r::mut_visit::MutVisitor::visit_fn_decl(&mut TySubst { map }, &mut f.sig.decl);
    }

    /// The field of stored property `prop` declared by `class`, on a receiver: `recv.prop`, or
    /// `recv.__f_C().prop` when `class` has subclasses.
    pub fn class_field(&mut self, recv: PExpr, class: &str, prop: &str, nsp: rustc_span::Span, sp: rustc_span::Span) -> PExpr {
        // a boxed variable (`boxes.rs`): the local `Rc<Field<T>>` itself
        if class == super::boxes::BOX_CLASS {
            return self.rb.expr_ident(prop, nsp);
        }
        if !class.is_empty() && self.is_dispatch_class(class) {
            let f = self.rb.method(recv, &format!("__f_{class}"), nsp, ThinVec::new(), sp);
            return self.rb.field(f, prop, nsp, sp);
        }
        self.rb.field(recv, prop, nsp, sp)
    }

    /// The nearest common superclass of the classes of `es`, when they are different classes of
    /// one hierarchy (Swift's join: `[Dog(), Cat()]` is `[Animal]`).
    pub fn class_join_of(&self, es: &[&Expr]) -> Option<String> {
        if self.ix.hierarchy.superclass.is_empty() || es.len() < 2 || es.iter().any(|e| matches!(e.kind, ExprKind::Nil)) {
            return None;
        }
        let mut classes = vec![];
        for e in es {
            let c = self.class_of_expr(e)?;
            if !self.in_hierarchy(&c) {
                return None;
            }
            classes.push(c);
        }
        if classes.iter().all(|c| *c == classes[0]) {
            return None;
        }
        let up = |c: &String| -> Vec<String> { std::iter::once(c.clone()).chain(self.ix.hierarchy.ancestors(c)).collect() };
        up(&classes[0]).into_iter().find(|j| classes.iter().all(|c| up(c).contains(j)))
    }

    /// Several classes of hierarchies with no common superclass in an array literal without a
    /// type: Swift's error.
    pub fn check_class_join(&mut self, es: &[Expr], span: rustyswift_syntax::Span) -> bool {
        if self.ix.hierarchy.superclass.is_empty() {
            return true;
        }
        let refs: Vec<&Expr> = es.iter().collect();
        if refs.len() < 2 || self.class_join_of(&refs).is_some() {
            return true;
        }
        let classes: Option<Vec<String>> = refs.iter().map(|e| self.class_of_expr(e)).collect();
        let Some(classes) = classes else { return true };
        if classes.iter().all(|c| *c == classes[0]) || !classes.iter().any(|c| self.in_hierarchy(c)) {
            return true;
        }
        self.err_with_note(
            span,
            "heterogeneous collection literal could only be inferred to '[AnyObject]'; add explicit type annotation if this is intentional",
            "the classes have no common superclass",
        );
        false
    }

    /// The crate protocols class `c` conforms to, its superclasses' included (and the protocols
    /// those refine).
    pub fn chain_protocols(&self, c: &str) -> Vec<String> {
        self.ix.owners_for(c).into_iter().skip(1).filter(|p| (self.ix.protocols.contains_key(p) || self.is_core_shared_protocol(p)) && !self.is_class(p)).collect()
    }

    /// The crate protocols any class of `c`'s hierarchy conforms to (its subclasses' too): a
    /// stored property may witness a requirement of a protocol a subclass adopts.
    fn hierarchy_protocols(&self, c: &str) -> Vec<String> {
        let root = self.ix.hierarchy.ancestors(c).pop().unwrap_or_else(|| c.to_string());
        let mut out: Vec<String> = vec![];
        let mut seen: HashSet<String> = HashSet::default();
        let mut work = vec![root];
        while let Some(x) = work.pop() {
            if !seen.insert(x.clone()) {
                continue;
            }
            for p in self.chain_protocols(&x) {
                if !out.contains(&p) {
                    out.push(p);
                }
            }
            work.extend(self.ix.hierarchy.subclasses.get(&x).cloned().unwrap_or_default());
        }
        out
    }

    /// The Rust name of the dispatch slot for member `key` (a method's mangled name or a
    /// property's name) on a receiver of class `c`, when it is not `key` (#378). That is when
    /// the class that declares the member, `D`, does not adopt a protocol requiring it, but a
    /// class of its hierarchy does (`class Dog: Animal, Speaker` with `speak()` declared in
    /// `Animal`). `Dog__Class` then has two methods `speak`, `Animal__Class`'s slot and
    /// `Speaker`'s, and Rust calls `dog.speak()` ambiguous. So the slot is `ts_Animal_speak`, the
    /// calls on the hierarchy's classes use it, and `impl Speaker` forwards to it.
    ///
    /// Only the classes of `D`'s own crate count, so a library and its clients agree on the name.
    pub fn slot_alias(&self, c: &str, key: &str) -> Option<String> {
        if !self.in_hierarchy(c) {
            return None;
        }
        let mut up = self.ix.hierarchy.ancestors(c);
        up.reverse();
        up.push(c.to_string());
        let d = up.into_iter().find(|d| self.ix.type_members.get(d).is_some_and(|ms| ms.contains_key(key)))?;
        if !self.is_dispatch_class(&d) {
            return None;
        }
        let external = self.ix.external.contains(&d);
        let wit = |ps: &[String]| ps.iter().any(|p| self.ix.protocols.get(p).is_some_and(|pi| pi.is_witness(key)));
        let chain = self.chain_protocols(&d);
        // a requirement of a protocol with generic or `async` requirements, which is not a
        // supertrait (`static_protocol`): the member keeps a slot (or an entry), renamed
        if chain.iter().any(|p| self.static_protocol(p) && self.ix.protocols.get(p).is_some_and(|pi| pi.is_witness(key))) {
            return Some(format!("ts_{d}_{key}"));
        }
        if wit(&chain) {
            return None;
        }
        // the protocols the classes of `d`'s subtree adopt (of `d`'s crate)
        let mut work = self.ix.hierarchy.subclasses.get(&d).cloned().unwrap_or_default();
        let mut seen: HashSet<String> = HashSet::default();
        while let Some(x) = work.pop() {
            if !seen.insert(x.clone()) || self.ix.external.contains(&x) != external {
                continue;
            }
            if wit(&self.chain_protocols(&x)) {
                return Some(format!("ts_{d}_{key}"));
            }
            work.extend(self.ix.hierarchy.subclasses.get(&x).cloned().unwrap_or_default());
        }
        None
    }

    /// Why a generic or `async` method `m` (lowered `f`) of class `c` cannot be lowered, if it
    /// cannot.
    fn ext_member_unsupported(&self, c: &str, m: &Item, f: &r::Fn, witness: bool) -> Option<String> {
        let what = if f.sig.header.coroutine_marker.is_some() { "an `async`" } else { "a generic" };
        if !matches!(m.kind, ItemKind::Func(_)) || matches!(&f.sig.decl.output, r::FnRetTy::Ty(t) if matches!(t.kind, r::TyKind::ImplTrait(..))) {
            return Some(format!("a member of a class in a hierarchy cannot be generic, `async` or return `some` type in rustyswift yet {IN_PROGRESS}"));
        }
        if witness {
            return Some(format!("{what} method of a class in a hierarchy that meets a protocol requirement is not supported in rustyswift yet {IN_PROGRESS}"));
        }
        let key = super::item::member_key(m)?;
        let origin = self.ix.hierarchy.ancestors(c).into_iter().rev().find(|a| self.ix.type_members.get(a).is_some_and(|ms| ms.contains_key(&key)));
        if m.mods.subclassing_mod("override").is_some()
            && let Some(o) = &origin
            && let Some(plan) = self.gen_plan(o, &key)
        {
            // an `open` generic method: its slot dispatches, in any module (#423)
            match plan {
                Ok(_) => return None,
                Err(why) if self.ix.external.contains(o) => {
                    return Some(format!("overriding a generic method of another module's class is not supported in rustyswift yet when {why} {IN_PROGRESS}"));
                }
                Err(_) => {}
            }
        }
        if m.mods.subclassing_mod("override").is_some()
            && !plain_async(f)
            && let Some(o) = &origin
            && !self.ix.external.contains(o)
            && self.ext_downcast_args(c, o, &key).is_none()
        {
            // the entry downcasts the object to `c`, which it names with its own parameters
            return Some(format!(
                "overriding a generic method that uses its class's type parameters, in a subclass that fixes them, is not supported in rustyswift yet {IN_PROGRESS}"
            ));
        }
        if m.mods.subclassing_mod("override").is_some()
            && let Some(o) = self.ix.hierarchy.ancestors(c).into_iter().find(|a| self.ix.type_members.get(a).is_some_and(|ms| ms.contains_key(&key)))
            && self.ix.external.contains(&o)
        {
            // an `open` `async` method dispatches through its boxed-future slot (`async_slot`)
            if plain_async(f) {
                return None;
            }
            return Some(format!("overriding {what} method of another module's class is not supported in rustyswift yet {IN_PROGRESS}"));
        }
        None
    }

    /// The boxed-future slot of an `open` `async` method (lowered `f`, `plain_async`) that class
    /// `c` declares: `fn __ts_async_m(&self, args…) -> Pin<Box<dyn Future<Output = R> + '_>>`,
    /// whose default boxes `c`'s body. A trait object cannot have an `async` method, but it can
    /// have this one, so the method dispatches on the object's class like a slot, to the
    /// overrides of other modules' subclasses too. The entry (`m` in `C__Ext`) awaits it.
    fn async_slot(&self, c: &str, f: &r::Fn) -> Box<r::Fn> {
        let n = f.ident.name.to_string();
        let sp = f.sig.span;
        let out = match &f.sig.decl.output {
            r::FnRetTy::Ty(t) => rustc_ast_pretty::pprust::ty_to_string(t),
            r::FnRetTy::Default(_) => "()".to_string(),
        };
        let src = format!("fn __t() -> ::std::pin::Pin<::std::boxed::Box<dyn ::std::future::Future<Output = {out}> + '_>> {{}}");
        let ty = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop().and_then(|i| match i.kind {
            r::ItemKind::Fn(g) => Some(g.sig.decl.output.clone()),
            _ => None,
        });
        let mut slot = Box::new(f.clone());
        slot.sig.header.coroutine_marker = None;
        if let Some(ty) = ty {
            slot.sig.decl.output = ty;
        }
        slot.ident = self.rb.ident(&async_slot_name(&n), f.ident.span);
        slot.body = Some(boxed_forward_body(&self.rb, f, &format!("__{c}__{n}"), sp));
        slot
    }

    // ───────────────────────────────────────────── `open` generic methods (#423)

    /// Records the `open` generic methods of the classes of the crate and of its imports
    /// (`open_generics`), the protocols whose `any P` can stand for a type parameter
    /// (`erasable_protos`), and those of this crate that some `open` generic method here may
    /// erase to (`erased_protos`), which get `impl P for Box<dyn P>`. Run before lowering, since
    /// a protocol can come before the classes that use it.
    pub fn compute_open_generics(&mut self, file: &File) {
        fn walk<'f>(items: &'f [Item], local: bool, out: &mut Vec<(&'f Item, bool)>) {
            for it in items {
                out.push((it, local));
            }
        }
        let extern_items = std::mem::take(&mut self.extern_items);
        let mut all = vec![];
        walk(&file.items, true, &mut all);
        walk(&extern_items, false, &mut all);
        let mut bounds_here: HashSet<String> = HashSet::default();
        for (it, local) in &all {
            let (owner, members) = match &it.kind {
                ItemKind::Class(d) => (d.name.name.clone(), &d.members),
                ItemKind::Extension(x) => (type_head_name(&x.ty).unwrap_or_default(), &x.members),
                ItemKind::Protocol(p) => {
                    let ok_ty = |t: &Type| !type_unerasable(t);
                    let member_ok = |m: &Item| match &m.kind {
                        ItemKind::Func(f) => {
                            !m.mods.is_static && f.generics.params.is_empty() && !f.effects.is_async && f.params.iter().all(|q| ok_ty(&q.ty)) && f.ret.as_ref().is_none_or(ok_ty)
                        }
                        ItemKind::Var(v) => !m.mods.is_static && v.ty.as_ref().is_some_and(ok_ty),
                        _ => false,
                    };
                    let inherits_ok = p.inherits.iter().all(|t| type_head_name(t).as_deref() == Some("CustomStringConvertible"));
                    if inherits_ok && p.primary.is_empty() && p.where_clause.is_empty() && p.members.iter().all(member_ok) {
                        self.erasable_protos.insert(p.name.name.clone());
                    }
                    continue;
                }
                _ => continue,
            };
            for m in members {
                let ItemKind::Func(f) = &m.kind else { continue };
                if f.generics.params.is_empty() || m.mods.is_static || m.mods.subclassing_mod("open").is_none() || m.mods.subclassing_mod("override").is_some() {
                    continue;
                }
                let Some(key) = super::item::member_key(m) else { continue };
                if *local {
                    for b in f.generics.params.iter().flat_map(|g| g.bounds.iter()).chain(f.generics.where_clause.iter().flat_map(|r| match r {
                        Requirement::Conforms(_, ps) => ps.iter(),
                        _ => [].iter(),
                    })) {
                        bounds_here.extend(type_head_name(b));
                    }
                }
                self.open_generics.insert((owner.clone(), key), m.clone());
            }
        }
        self.extern_items = extern_items;
        self.erased_protos = bounds_here.into_iter().filter(|p| self.erasable_protos.contains(p) && self.clone_protos.contains(p) && !self.ix.external.contains(p)).collect();
    }

    /// The imported library that declares type `n`, if one does.
    fn extern_crate_of(&self, n: &str) -> Option<String> {
        self.extern_items.iter().zip(&self.extern_crates).find_map(|(it, k)| {
            let name = match &it.kind {
                ItemKind::Class(d) | ItemKind::Struct(d) => &d.name.name,
                ItemKind::Protocol(p) => &p.name.name,
                _ => return None,
            };
            (name == n).then(|| k.clone())
        })
    }

    /// How the type parameters of the `open` generic method `key` (mangled) that class `o`
    /// declares are erased in the method's slot (#423), or why they cannot be: each must be
    /// constrained by one protocol, `CustomStringConvertible` or one of `o`'s module whose
    /// `any P` exists, and be the whole type of parameters passed by value. Then the method has
    /// a slot `__ts_gen_m` taking `any P` (`AnyDescription`) in place of each, so a subclass of
    /// another module overrides it like any method. `None` when `o` declares no such method:
    /// one that is not `open` keeps the closed-world entry (`ext_entry`).
    pub(super) fn gen_plan(&self, o: &str, key: &str) -> Option<Result<Vec<(String, Erasure)>, String>> {
        let m = self.open_generics.get(&(o.to_string(), key.to_string()))?;
        let ItemKind::Func(f) = &m.kind else { return None };
        Some(self.gen_plan_of(o, f))
    }

    fn gen_plan_of(&self, o: &str, f: &FuncDecl) -> Result<Vec<(String, Erasure)>, String> {
        if f.effects.is_async {
            return Err("it is `async`".into());
        }
        let names: Vec<String> = f.generics.params.iter().map(|g| g.name.name.clone()).collect();
        let mut bounds: Vec<Vec<Type>> = f.generics.params.iter().map(|g| g.bounds.clone()).collect();
        for r in &f.generics.where_clause {
            match r {
                Requirement::Conforms(t, ps) if let Some(i) = names.iter().position(|n| matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].generic_args.is_empty() && s[0].name.name == *n)) => {
                    bounds[i].extend(ps.iter().cloned())
                }
                _ => return Err("its `where` clause constrains more than its type parameters' conformances".into()),
            }
        }
        let crate_of = |n: &str| if self.ix.external.contains(n) { self.extern_crate_of(n) } else { None };
        let mut plan = vec![];
        for (n, bs) in names.iter().zip(&bounds) {
            let flat: Vec<&Type> = bs.iter().flat_map(|b| match &b.kind {
                TypeKind::Composition(ts) => ts.iter().collect::<Vec<_>>(),
                _ => vec![b],
            }).collect();
            let [b] = flat.as_slice() else {
                return Err(format!("its type parameter `{n}` is not constrained by exactly one protocol"));
            };
            let p = type_head_name(b).unwrap_or_default();
            let e = if p == "CustomStringConvertible" && !self.ix.protocols.contains_key(&p) {
                Erasure::Description
            } else if self.ix.protocols.contains_key(&p)
                && !self.ix.class_protocols.contains(&p)
                && self.clone_protos.contains(&p)
                && self.erasable_protos.contains(&p)
                && self.ix.external.contains(&p) == self.ix.external.contains(o)
                && crate_of(&p) == crate_of(o)
            {
                Erasure::Protocol(p)
            } else {
                return Err(format!(
                    "its type parameter `{n}` is constrained by `{}`, which is not `CustomStringConvertible` or a protocol of the class's module whose `any` type conforms to it",
                    crate::overloads::type_text(b)
                ));
            };
            plan.push((n.clone(), e));
        }
        for q in &f.params {
            if type_unerasable(&q.ty) {
                return Err("it takes a closure, an opaque type or `Self`".into());
            }
            for n in &names {
                if type_mentions(&q.ty, n) {
                    let bare = matches!(&q.ty.kind, TypeKind::Path(s) if s.len() == 1 && s[0].generic_args.is_empty() && s[0].name.name == *n);
                    if !bare || q.mode != ParamMode::Owned || q.variadic {
                        return Err(format!("its type parameter `{n}` is not only the type of parameters passed by value (`_ x: {n}`)"));
                    }
                }
            }
        }
        if let Some(r) = &f.ret {
            if type_unerasable(r) {
                return Err("it returns a closure, an opaque type or `Self`".into());
            }
            if let Some(n) = names.iter().find(|n| type_mentions(r, n)) {
                return Err(format!("its result's type mentions its type parameter `{n}`"));
            }
        }
        Ok(plan)
    }

    /// `gen_plan` for member `m` that class `c` declares, when the method has a slot.
    fn gen_plan_ok(&self, c: &str, m: &Item) -> Option<Vec<(String, Erasure)>> {
        if m.mods.subclassing_mod("override").is_some() {
            return None;
        }
        self.gen_plan(c, &super::item::member_key(m)?)?.ok()
    }

    /// The lowered type a type parameter is erased to.
    fn erased_ty(&mut self, e: &Erasure, sp: rustc_span::Span) -> Box<r::Ty> {
        match e {
            Erasure::Description => self.rb.ty_path(self.rb.global_path(&["rustyswift_rt", "AnyDescription"], sp)),
            Erasure::Protocol(p) => {
                let span = rustyswift_syntax::Span::default();
                let t = Type { kind: TypeKind::Any(vec![Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: p.clone(), span }, generic_args: vec![] }]), span }]), span };
                self.ty(&t, TyPos::Other)
            }
        }
    }

    /// The slot of an `open` generic method `f` (lowered) that class `c` declares (`gen_plan`):
    /// `fn __ts_gen_m(&self, t: Box<dyn P>, …) -> R`, whose default calls `c`'s body with
    /// `T = Box<dyn P>`. A trait object cannot have a generic method, but it can have this one.
    fn gen_slot(&mut self, c: &str, f: &r::Fn, plan: &[(String, Erasure)]) -> Box<r::Fn> {
        let n = f.ident.name.to_string();
        let sp = f.sig.span;
        let mut slot = Box::new(f.clone());
        let erased = |name: &str| plan.iter().any(|(t, _)| t == name);
        slot.generics.params.retain(|p| !erased(p.ident.name.as_str()));
        slot.generics.where_clause.predicates.retain(|w| match &w.kind {
            r::WherePredicateKind::BoundPredicate(b) => !plan.iter().any(|(t, _)| ty_is_param(&b.bounded_ty, t)),
            _ => true,
        });
        for i in 1..slot.sig.decl.inputs.len() {
            if let Some((_, e)) = plan.iter().find(|(t, _)| ty_is_param(&slot.sig.decl.inputs[i].ty, t)) {
                slot.sig.decl.inputs[i].ty = self.erased_ty(e, sp);
            }
        }
        slot.ident = self.rb.ident(&gen_slot_name(&n), f.ident.span);
        slot.body = Some(forward_body(&self.rb, f, &format!("__{c}__{n}"), sp));
        slot
    }

    /// The body of the entry of an `open` generic method `f` with a slot: the slot, called with
    /// each erased argument boxed (`Box::new(t) as Box<dyn P>`, `AnyDescription::new(t)`).
    fn gen_entry(&mut self, f: &r::Fn, plan: &[(String, Erasure)]) -> Box<r::Block> {
        let sp = f.sig.span;
        let mut args = ThinVec::new();
        for p in f.sig.decl.inputs.iter().skip(1) {
            let r::PatKind::Ident(_, id, _) = &p.pat.kind else { continue };
            let v = self.rb.expr_ident(id.name.as_str(), sp);
            let v = match plan.iter().find(|(t, _)| ty_is_param(&p.ty, t)).map(|(_, e)| e.clone()) {
                Some(Erasure::Description) => self.rb.call_global(&["rustyswift_rt", "AnyDescription", "new"], thin_vec![v], sp),
                Some(e @ Erasure::Protocol(_)) => {
                    let t = self.erased_ty(&e, sp);
                    let b = self.rb.call_global(&["std", "boxed", "Box", "new"], thin_vec![v], sp);
                    self.rb.paren(self.rb.cast(b, t, sp), sp)
                }
                None => v,
            };
            args.push(v);
        }
        let call = self.rb.method(self.rb.expr_ident("self", sp), &gen_slot_name(f.ident.name.as_str()), sp, args, sp);
        self.rb.block_of_expr(call)
    }

    /// `impl P for Box<dyn P>` for a protocol an `open` generic method erases a type parameter
    /// to (`erased_protos`): each requirement forwards to the object, so the bodies of the
    /// method run with `T = any P`.
    pub fn erased_protocol_impl(&self, p: &str, reqs: &[Box<r::Fn>], sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        let mut items = ThinVec::new();
        for req in reqs {
            let mut f = req.clone();
            let fsp = f.sig.span;
            let mutable = f.sig.decl.inputs.first().and_then(|q| q.to_self()).is_some_and(|s| matches!(s.node, r::SelfKind::Region(_, r::Mutability::Mut)));
            let this = self.rb.deref(self.rb.deref(self.rb.expr_ident("self", fsp), fsp), fsp);
            let mut args = thin_vec![self.rb.addr_of(mutable, this, fsp)];
            for q in f.sig.decl.inputs.iter().skip(1) {
                if let r::PatKind::Ident(_, id, _) = &q.pat.kind {
                    args.push(self.rb.expr_ident(id.name.as_str(), fsp));
                }
            }
            let callee = self.rb.expr_path(self.rb.path(&[p, f.ident.name.as_str()], fsp));
            f.body = Some(self.rb.block_of_expr(self.rb.call(callee, args, fsp)));
            items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, fsp));
        }
        let src = format!("impl {p} for ::std::boxed::Box<dyn {p}> {{}}");
        let mut out: ThinVec<Box<r::Item>> = crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect();
        if let Some(r::ItemKind::Impl(i)) = out.first_mut().map(|it| &mut it.kind) {
            i.items = items;
        }
        out
    }

    /// The parameters of class `o` that the signature of its method `key` (mangled) mentions.
    fn class_params_used(&self, o: &str, key: &str) -> Vec<String> {
        let ops = self.ix.hierarchy.generics.get(o).cloned().unwrap_or_default();
        if ops.is_empty() {
            return vec![];
        }
        let Some(base) = self.ix.methods.get(key).and_then(|v| v.first()).map(|f| f.base.clone()) else { return ops };
        let Some((_, f)) = self.ix.methods_by_base.get(&base).and_then(|v| v.iter().find(|(c, f)| c == o && f.mangled == key && !f.is_static)) else {
            return ops;
        };
        let mut words: HashSet<String> = HashSet::default();
        for t in f.param_types.iter().chain(f.ret.iter()) {
            let text = crate::overloads::type_text(t);
            words.extend(text.split(|c: char| !c.is_alphanumeric() && c != '_').map(str::to_string));
        }
        ops.into_iter().filter(|p| words.contains(p) && !f.generics.contains(p)).collect()
    }

    /// The arguments that name subclass `d` with the parameters of its ancestor `o`, in the entry
    /// of a generic method `key` that `o` declares (`<T>` for `class Labeled<T>: Box<T>`, empty
    /// for a class without parameters). Each of `d`'s parameters must be passed to `o` as is,
    /// and each parameter of `o` that the method's signature mentions must be one of `d`'s, its
    /// own: then `d`'s body has the entry's signature. `None` otherwise (`IntBox: Box<Int>` for
    /// a method that mentions `T`, `Wrap<U>: Box<[U]>`): the entry cannot call `d`'s body.
    fn ext_downcast_args(&self, d: &str, o: &str, key: &str) -> Option<String> {
        let dps = self.ix.hierarchy.generics.get(d).cloned().unwrap_or_default();
        let ops = self.ix.hierarchy.generics.get(o).cloned().unwrap_or_default();
        let args = self.ix.hierarchy.ancestor_args(d, o);
        let used = self.class_params_used(o, key);
        // the parameter of `d` each argument is, if it is one
        let bare: Vec<Option<String>> = (0..ops.len())
            .map(|i| match args.get(i).map(|a| &a.kind) {
                Some(TypeKind::Path(segs)) => match segs.as_slice() {
                    [seg] if seg.generic_args.is_empty() && dps.contains(&seg.name.name) => Some(seg.name.name.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        let mut mapped: Vec<String> = vec![];
        for p in &dps {
            let at: Vec<usize> = (0..ops.len()).filter(|i| bare[*i].as_ref() == Some(p)).collect();
            let pick = at.iter().copied().find(|i| used.contains(&ops[*i])).or(at.first().copied())?;
            mapped.push(ops[pick].clone());
        }
        for (i, q) in ops.iter().enumerate() {
            if used.contains(q) {
                let p = bare[i].as_ref()?;
                // `d`'s parameter stands for `q` in the call
                if mapped.get(dps.iter().position(|x| x == p)?) != Some(q) {
                    return None;
                }
            }
        }
        Some(if mapped.is_empty() { String::new() } else { format!("<{}>", mapped.join(", ")) })
    }

    /// The body of the entry of a generic or `async` method `m` (lowered `f`) that class `c`
    /// declares: the body of the nearest override for the object's class, which it asks for
    /// with a downcast to each class of the crate that overrides it, most derived first, then
    /// `c`'s own body. Swift dispatches the method on the object's class; a trait object cannot
    /// have a generic or `async` method.
    fn ext_entry(&self, c: &str, m: &Item, f: &r::Fn, sp: rustc_span::Span) -> Box<r::Block> {
        let key = super::item::member_key(m).unwrap_or_default();
        let n = f.ident.name.to_string();
        let mut over: Vec<String> = vec![];
        let mut work = self.ix.hierarchy.subclasses.get(c).cloned().unwrap_or_default();
        while let Some(x) = work.pop() {
            if self.ix.external.contains(&x) || over.contains(&x) {
                continue;
            }
            if self.ix.type_members.get(&x).is_some_and(|ms| ms.contains_key(&key)) {
                over.push(x.clone());
            }
            work.extend(self.ix.hierarchy.subclasses.get(&x).cloned().unwrap_or_default());
        }
        over.sort_by_key(|x| std::cmp::Reverse(self.ix.hierarchy.ancestors(x).len()));
        let args: Vec<String> = f.sig.decl.inputs.iter().skip(1).filter_map(|p| match &p.pat.kind {
            r::PatKind::Ident(_, id, _) => Some(id.name.to_string()),
            _ => None,
        }).collect();
        let args = args.join(", ");
        let aw = if f.sig.header.coroutine_marker.is_some() { ".await" } else { "" };
        let mut src = String::new();
        for o in &over {
            let a = self.ext_downcast_args(o, c, &key).unwrap_or_default();
            let cast = if self.is_dispatch_class(o) {
                format!("::rustyswift_rt::ts_downcast_dyn::<dyn {o}__Class{a}, _>(&__obj)")
            } else {
                format!("::rustyswift_rt::ts_downcast::<{o}{a}, _>(&__obj)")
            };
            src.push_str(&format!("if let ::std::option::Option::Some(__o) = {cast} {{ return __o.__{o}__{n}({args}){aw}; }} "));
        }
        let pre = if over.is_empty() { String::new() } else { format!("let __obj = self.__self_{c}(); ") };
        let src = format!("trait __T {{ fn __t(&self) {{ {pre}{src}self.__{c}__{n}({args}){aw} }} }}");
        let body = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop().and_then(|i| match i.kind {
            r::ItemKind::Trait(t) => t.items.into_iter().next().and_then(|a| match a.kind {
                r::AssocItemKind::Fn(f) => f.body,
                _ => None,
            }),
            _ => None,
        });
        body.unwrap_or_else(|| self.rb.block(ThinVec::new(), sp))
    }

    /// The return type of the method `key` (mangled) that class `c` itself declares.
    fn own_method_ret(&self, c: &str, key: &str) -> Option<Option<Type>> {
        let base = self.ix.methods.get(key)?.first()?.base.clone();
        let (_, f) = self.ix.methods_by_base.get(&base)?.iter().find(|(o, f)| o == c && f.mangled == key && !f.is_static)?;
        Some(f.ret.clone())
    }

    /// Does class `c`'s declaration of method `key` return another type than the method it
    /// overrides at the root of the hierarchy (a covariant override, #350)? The root's
    /// return type is read with `c`'s arguments for a generic ancestor.
    fn narrows(&self, c: &str, key: &str) -> bool {
        let Some(own) = self.own_method_ret(c, key) else { return false };
        let Some((root, ret)) = self.ix.hierarchy.ancestors(c).into_iter().rev().find_map(|a| self.own_method_ret(&a, key).map(|r| (a, r))) else {
            return false;
        };
        let map = self.ix.hierarchy.ancestor_subst(c, &root);
        let ret = ret.map(|t| super::tyenv::subst(&t, &map, None));
        ret.as_ref().map(crate::overloads::type_text) != own.as_ref().map(crate::overloads::type_text)
    }

    /// The typed slot of a covariant override `m` (Rust name `n`) in class `c` (`copy__Dog`).
    fn typed_slot(&self, c: &str, m: &Item, n: &str) -> Option<String> {
        let ItemKind::Func(_) = &m.kind else { return None };
        let key = super::item::member_key(m)?;
        self.narrows(c, &key).then(|| format!("{n}__{c}"))
    }

    /// The method a call of `key` on a value of class `c` uses when the nearest declaration
    /// narrows the result (#350): the typed slot of a class with subclasses (`copy__Dog`), or a
    /// leaf's own body (`__Puppy__copy`). Its result has the type that declaration returns.
    pub fn covariant_method(&self, c: &str, key: &str) -> Option<String> {
        let y = std::iter::once(c.to_string()).chain(self.ix.hierarchy.ancestors(c)).find(|y| self.own_method_ret(y, key).is_some())?;
        if !self.narrows(&y, key) {
            return None;
        }
        let n = super::expr::rename_method(key);
        Some(if self.is_dispatch_class(&y) { format!("{n}__{y}") } else { format!("__{y}__{n}") })
    }

    /// A body's result `from` as a slot returning `to`: the same expression where Rust coerces
    /// it (a subclass reference), `Some(…)` for a value where an optional is returned, and each
    /// case rebuilt for an optional of a subclass.
    fn covariant_result(&self, body: Box<r::Block>, to: &Type, from: &Type, sp: rustc_span::Span) -> Box<r::Block> {
        let opt = |t: &Type| matches!(t.kind, TypeKind::Optional(_));
        let e = self.rb.block_expr(body, None);
        let out = match (opt(to), opt(from)) {
            (true, false) => self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![e], sp),
            (true, true) => {
                // `match … { Some(__v) => Some(__v), _ => None }`: `Some(__v)` coerces
                let some = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![self.rb.expr_ident("__v", sp)], sp);
                let none = self.rb.expr_global(&["std", "option", "Option", "None"], sp);
                let arms = thin_vec![self.rb.arm(self.rb.pat_some(self.rb.pat_ident("__v", false, sp), sp), None, some, sp), self.rb.arm(self.rb.pat_wild(sp), None, none, sp)];
                self.rb.match_(e, arms, sp)
            }
            _ => e,
        };
        self.rb.block_of_expr(out)
    }

    /// `slot_alias` for a call or property read of member `key` on `base`, a value of a class of
    /// a hierarchy or of a generic `T: Base`.
    pub fn receiver_slot(&self, base: &Expr, key: &str) -> Option<String> {
        if self.ix.hierarchy.superclass.is_empty() || (self.super_call && matches!(base.kind, ExprKind::SelfValue)) {
            return None;
        }
        let c = self.class_of_expr(base).or_else(|| self.generic_class_of(base))?;
        self.slot_alias(&c, key).or_else(|| self.covariant_method(&c, key))
    }

    /// `slot_alias` for the lowered function `n` of member `m`: the method, or a computed
    /// property's getter (its setter keeps its name; a protocol requiring the setter is
    /// reported by `hier_protocol_impls`).
    fn slot_alias_of(&self, c: &str, m: &Item, n: &str) -> Option<String> {
        let key = super::item::member_key(m)?;
        if n != key && n != super::expr::rename_method(&key) {
            return None;
        }
        self.slot_alias(c, &key)
    }

    /// The protocol of `protos` a member witnesses a requirement of, among those that can be
    /// supertraits of a dispatch trait (not `static_protocol`).
    fn witness_of(&self, protos: &[String], m: &Item) -> Option<String> {
        let k = super::item::member_key(m)?;
        protos.iter().find(|p| !self.static_protocol(p) && self.ix.protocols.get(*p).is_some_and(|pi| pi.is_witness(&k))).cloned()
    }

    /// Does protocol `p` (or one it refines) have a generic or `async` requirement? Then it is
    /// not dyn-compatible, so it cannot be a supertrait of a class's dispatch trait. A class of
    /// a hierarchy conforms to it through `impl P for X` (`hier_static_protocol_impls`),
    /// whose requirements call the members' slots or entries.
    pub fn static_protocol(&self, p: &str) -> bool {
        // (a protocol with associated types too: `dyn C__Class` cannot name them)
        self.generic_req_protocol(p) || self.ix.owners_for(p).iter().any(|q| self.protocol_info(q).is_some_and(|pi| !pi.assoc_types.is_empty()))
    }

    /// Does protocol `p` (or one it refines) have a generic or `async` requirement?
    pub fn generic_req_protocol(&self, p: &str) -> bool {
        self.ix.owners_for(p).iter().any(|q| {
            let Some(pi) = self.ix.protocols.get(q) else { return false };
            pi.methods.iter().any(|k| {
                pi.is_witness(k)
                    && self.ix.methods.get(k).and_then(|v| v.first()).map(|f| f.base.clone()).is_some_and(|base| {
                        self.ix.methods_by_base.get(&base).is_some_and(|v| {
                            v.iter().any(|(o, f)| o == q && f.mangled == *k && !f.is_static && (f.is_async || !f.generics.is_empty()))
                        })
                    })
            })
        })
    }

    /// Is the `any P` companion of class protocol `p` (`assoc_exist.rs`) a supertrait of the
    /// dispatch traits of the classes that adopt it? For a class protocol with a generic
    /// requirement, which is not dyn-compatible itself.
    pub fn companion_supertrait(&self, p: &str) -> bool {
        self.generic_req_protocol(p) && self.pat_exist.get(p).is_some_and(|i| i.class_generic && i.unsupported.is_none())
    }

    /// Does member `m` of class `c` meet a requirement of a `static_protocol` that a class of
    /// `c`'s hierarchy adopts?
    fn static_witness(&self, c: &str, m: &Item) -> bool {
        let Some(k) = super::item::member_key(m) else { return false };
        self.hierarchy_protocols(c).iter().any(|p| self.static_protocol(p) && self.ix.protocols.get(p).is_some_and(|pi| pi.is_witness(&k)))
    }

    /// The superclasses of `c`, root first.
    pub(super) fn root_first(&self, c: &str) -> Vec<String> {
        let mut v = self.ix.hierarchy.ancestors(c);
        v.reverse();
        v
    }

    /// `self` as a value in the part function of a designated init: the object upcast to the
    /// class (`__self_obj` is an `Rc<__S>`).
    pub fn hier_part_self(&mut self, sp: rustc_span::Span) -> Option<PExpr> {
        let c = self.fns.last()?.hier_part.clone()?;
        let r_ = self.rb.addr_of(false, self.rb.expr_ident("__self_obj", sp), sp);
        let v = self.rb.call_global(&["std", "rc", "Rc", "clone"], thin_vec![r_], sp);
        let t = self.dispatch_ty(&c, sp);
        let c = self.rb.cast(v, t, sp);
        Some(self.rb.paren(c, sp))
    }

    // ───────────────────────────────────────────── upcasts

    /// An Array of a subclass where an Array of its superclass is expected (`let es: [Entity] =
    /// players`, a `[Entity]` parameter, `players as [Entity]`): a new Array of the elements
    /// upcast. A generic superclass's arguments are inferred, except in an `explicit` cast,
    /// which uses the written ones.
    pub fn hier_array_upcast(&mut self, e: &Expr, expected: &Type, explicit: bool, sp: rustc_span::Span) -> Option<PExpr> {
        // `bikes + cars` into `[Vehicle]`: each operand upcast, then joined
        if let ExprKind::Binary(BinOp::Add, l, r) = &e.kind
            && (self.is_array_operand(l) || self.is_array_operand(r))
            && let TypeKind::Array(target_el) = &self.norm_cow(expected).kind
            && (self.class_of_type(target_el).is_some_and(|c| self.is_dispatch_class(&c)) || matches!(target_el.kind, TypeKind::Any(_)))
        {
            return Some(self.binary_op_add(BinOp::Add, l, r, Some(expected), sp));
        }
        if let TypeKind::Array(target_el) = &self.norm_cow(expected).kind
            && let Some(TypeKind::Array(src_el)) = self.type_of(e).map(|t| self.norm_ty(&t).kind)
            && let (Some(target), Some(src)) = (self.class_of_type(target_el), self.class_of_type(&src_el))
            && src != target
            && self.is_dispatch_class(&target)
            && self.ix.hierarchy.ancestors(&src).contains(&target)
            && !matches!(e.kind, ExprKind::Array(_))
        {
            let t = match self.ix.hierarchy.generics.get(&target) {
                // (an explicit cast's written arguments: `children as [Base<Int>]`)
                Some(_) if explicit => self.ty(target_el, TyPos::Other),
                Some(ps) => {
                    let tys = ps.iter().map(|_| self.rb.ty_infer(sp)).collect();
                    self.dispatch_ty_with(&target, tys, sp)
                }
                None => self.dispatch_ty(&target, sp),
            };
            // (the elements are references: the source Array stays usable, as in Swift)
            let v = self.place(e, false);
            let o = self.gensym("o");
            let param = self.rb.param(self.rb.pat_ident(&o, false, sp), self.rb.ty_infer(sp), sp);
            let cloned = self.rb.method(self.rb.expr_ident(&o, sp), "clone", sp, ThinVec::new(), sp);
            let body = self.rb.block_expr(self.rb.block_of_expr(cloned), None);
            let clo = self.rb.closure(thin_vec![param], Some(t), body, false, sp);
            let it = self.rb.method(v, "iter", sp, ThinVec::new(), sp);
            let mapped = self.rb.method(it, "map", sp, thin_vec![clo], sp);
            Some(self.rb.call_global(&["std", "vec", "Vec", "from_iter"], thin_vec![mapped], sp))
        } else {
            self.existential_array_upcast(e, expected, sp)
        }
    }

    /// An Array of a class (or of a class existential) where an Array of a class existential is
    /// expected (`let objs: [AnyObject] = boxes`, `[any Shape]`, a parameter, `boxes as
    /// [AnyObject]`): a new Array of the elements, each coerced as `class_upcast` does (`Rc<C>`
    /// to `Rc<dyn P>`, `Rc<dyn P>` to `Rc<dyn ClassObject>`).
    fn existential_array_upcast(&mut self, e: &Expr, expected: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        let TypeKind::Array(target_el) = &self.norm_cow(expected).kind else { return None };
        let target_el = (**target_el).clone();
        let Some(TypeKind::Array(src_el)) = self.type_of(e).map(|t| self.norm_ty(&t).kind) else { return None };
        if matches!(e.kind, ExprKind::Array(_)) || matches!(self.norm_cow(&target_el).kind, TypeKind::Optional(_)) {
            return None;
        }
        // `[X]` into `[any P]` (`P` not a class protocol): each element is erased as one value
        // is (`Box::new(x) as Box<dyn P>`)
        if !self.is_class_existential(&target_el) {
            return self.plain_existential_array_upcast(e, &src_el, &target_el, sp);
        }
        match self.class_of_type(&src_el) {
            // (a `Sendable` class is an `Arc`: only an `Arc<dyn P>` holds one, `class_upcast`)
            Some(src) if self.is_sendable_class(&src) && !self.is_arc_existential(&target_el) => return None,
            Some(_) => {}
            // `shapes as [AnyObject]`: from another class existential (trait upcasting)
            None => {
                let (s, t) = (super::globals::type_source(&src_el), super::globals::type_source(&self.norm_cow(&target_el)));
                if !self.is_class_existential(&src_el) || s == t || self.is_arc_existential(&src_el) != self.is_arc_existential(&target_el) {
                    return None;
                }
            }
        }
        let t = self.ty(&target_el, TyPos::Other);
        let v = self.place(e, false);
        let o = self.gensym("o");
        let param = self.rb.param(self.rb.pat_ident(&o, false, sp), self.rb.ty_infer(sp), sp);
        let cloned = self.rb.method(self.rb.expr_ident(&o, sp), "clone", sp, ThinVec::new(), sp);
        let cast = self.rb.cast(cloned, t.clone(), sp);
        let body = self.rb.block_expr(self.rb.block_of_expr(cast), None);
        let clo = self.rb.closure(thin_vec![param], Some(t), body, false, sp);
        let it = self.rb.method(v, "iter", sp, ThinVec::new(), sp);
        let mapped = self.rb.method(it, "map", sp, thin_vec![clo], sp);
        Some(self.rb.call_global(&["std", "vec", "Vec", "from_iter"], thin_vec![mapped], sp))
    }

    /// `xs` (`[X]`, `X` a concrete conformer) where a `[any P]` is expected:
    /// `Vec::from_iter(xs.iter().map(|o| <o as any P>))`, each element erased by the
    /// single-value coercion (the source Array stays usable, as in Swift).
    fn plain_existential_array_upcast(&mut self, e: &Expr, src_el: &Type, target_el: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        let p = self.plain_existential(target_el)?;
        // (an element that is already an existential, or a generic one, keeps the old path)
        if self.plain_existential(src_el).is_some() || matches!(self.norm_cow(src_el).kind, TypeKind::Any(_) | TypeKind::Infer) || super::tyenv::mentions(src_el, &self.generic_names.iter().flatten().cloned().collect::<Vec<_>>()) {
            return None;
        }
        let conforms = crate::index::type_head_name(src_el).is_some_and(|n| self.ix.owners_for(&n).contains(&p));
        if !conforms {
            return None;
        }
        let o = self.gensym("o");
        let v = self.place(e, false);
        self.fcx().vars.insert(o.clone(), src_el.clone());
        let el = Expr { kind: ExprKind::Ident(Ident { name: o.clone(), span: e.span }, vec![]), span: e.span };
        let erased = self.expr_with(&el, Some(target_el));
        self.fcx().vars.remove(&o);
        let t = self.ty(target_el, TyPos::Other);
        let param = self.rb.param(self.rb.pat_ident(&o, false, sp), self.rb.ty_infer(sp), sp);
        let body = self.rb.block_expr(self.rb.block_of_expr(erased), None);
        let clo = self.rb.closure(thin_vec![param], Some(t), body, false, sp);
        // (copies of the elements: the source Array stays usable, as in Swift)
        let it = self.rb.method(v, "iter", sp, ThinVec::new(), sp);
        let it = self.rb.method(it, "cloned", sp, ThinVec::new(), sp);
        let mapped = self.rb.method(it, "map", sp, thin_vec![clo], sp);
        Some(self.rb.call_global(&["std", "vec", "Vec", "from_iter"], thin_vec![mapped], sp))
    }

    /// A class reference flowing into a superclass type (an annotated `let`, an argument, an
    /// element of `[Animal]`): `(v) as Rc<dyn Animal__Class>`, Rust's unsizing coercion or trait
    /// upcasting; into `Animal?`, the same inside the optional.
    pub fn hier_upcast(&mut self, e: &Expr, expected: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        if matches!(e.kind, ExprKind::Nil) {
            return None;
        }
        if let Some(v) = self.hier_array_upcast(e, expected, false, sp) {
            return Some(v);
        }
        // a metatype (`Sub.self` where a `Base.Type` is expected): `(v) as ClassType<dyn
        // Base__Meta>` (`meta.rs`)
        if let Some(target) = self.metatype_class(expected)
            && (matches!(&e.kind, ExprKind::Member(_, n) if n.name == "self") || self.type_of(e).is_some_and(|t| self.metatype_class(&t).is_some_and(|c| c != target)))
        {
            let v = self.expr_with(e, None);
            let p = self.rb.paren(v, sp);
            let t = self.meta_value_ty(&target, sp);
            return Some(self.rb.cast(p, t, sp));
        }
        let (target_ty, opt) = match self.norm_ty(expected).kind {
            TypeKind::Optional(i) => (*i, true),
            _ => (expected.clone(), false),
        };
        let target = self.class_of_type(&target_ty)?;
        if !self.is_dispatch_class(&target) {
            return None;
        }
        let et = self.type_of(e)?;
        let (src_ty, src_opt) = match self.norm_ty(&et).kind {
            TypeKind::Optional(i) => (*i, true),
            t => (Type { kind: t, span: et.span }, false),
        };
        let src = self.class_of_type(&src_ty)?;
        if src == target || !self.ix.hierarchy.ancestors(&src).contains(&target) {
            return None;
        }
        // a generic superclass's arguments are inferred (from the one impl of the source's
        // class): the expected type may name a callee's parameters (`func f<T>(_: Box<T>)`)
        let t = match self.ix.hierarchy.generics.get(&target) {
            Some(ps) => {
                let tys = ps.iter().map(|_| self.rb.ty_infer(sp)).collect();
                self.dispatch_ty_with(&target, tys, sp)
            }
            None => self.dispatch_ty(&target, sp),
        };
        match (opt, src_opt) {
            (false, false) => {
                let v = self.expr_with(e, None);
                let p = self.rb.paren(v, sp);
                Some(self.rb.cast(p, t, sp))
            }
            (true, false) => {
                let v = self.expr_with(e, None);
                let p = self.rb.paren(v, sp);
                let c = self.rb.cast(p, t, sp);
                Some(self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![c], sp))
            }
            (true, true) => {
                let v = self.expr_with(e, None);
                let o = self.gensym("o");
                let param = self.rb.param(self.rb.pat_ident(&o, false, sp), self.rb.ty_infer(sp), sp);
                let body = self.rb.block_expr(self.rb.block_of_expr(self.rb.expr_ident(&o, sp)), None);
                let clo = self.rb.closure(thin_vec![param], Some(t), body, false, sp);
                Some(self.rb.method(v, "map", sp, thin_vec![clo], sp))
            }
            (false, true) => None,
        }
    }

    // ───────────────────────────────────────────── downcasts

    /// `x as? Animal`, `x is Animal`, `x as! Animal` for a class with subclasses:
    /// `::rustyswift_rt::ts_downcast_dyn::<dyn Animal__Class, _>(&x)`, which asks the object's class
    /// (`Class::ts_cast`). When `x` is statically an `Animal` or a subclass, it is an upcast, and
    /// Swift's warning.
    pub fn dispatch_cast(&mut self, inner: &Expr, kind: CastKind, target: &str, ty: &Type, sp: rustc_span::Span) -> PExpr {
        let src = self.class_of_expr(inner);
        if let Some(s) = src.clone().filter(|s| s == target || self.ix.hierarchy.ancestors(s).iter().any(|a| a == target)) {
            let warn = match kind {
                CastKind::AsOptional => Some(format!("conditional cast from '{s}' to '{target}' always succeeds")),
                CastKind::Is => Some("'is' test is always true".to_string()),
                CastKind::AsForce => Some(format!("forced cast from '{s}' to '{target}' always succeeds; did you mean to use 'as'?")),
                CastKind::As => None,
            };
            if let Some(w) = warn {
                self.diags.push(rustyswift_syntax::Diagnostic::warning(ty.span, w));
            }
            // a cast reads its operand: the upcast is of a new reference (`as` moves, as an
            // assignment does)
            let v = if kind == CastKind::As {
                self.expr_with(inner, None)
            } else {
                let r_ = self.cast_source(inner, sp);
                self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r_], sp)
            };
            let p = self.rb.paren(v, sp);
            let t = self.dispatch_ty_of(target, ty, sp);
            let up = self.rb.cast(p, t, sp);
            return match kind {
                CastKind::AsOptional => self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![up], sp),
                CastKind::Is => {
                    let some = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![up], sp);
                    self.rb.method(some, "is_some", sp, ThinVec::new(), sp)
                }
                CastKind::AsForce | CastKind::As => up,
            };
        }
        if kind == CastKind::As {
            let s = src.unwrap_or_else(|| "value".into());
            self.err(ty.span, format!("'{s}' is not convertible to '{target}'; did you mean to use 'as!' to force downcast?"));
            return self.rb.err_expr(sp);
        }
        let r_ = self.cast_source(inner, sp);
        let Some(dt) = self.dispatch_cast_ty(target, ty, sp) else {
            return self.rb.err_expr(sp);
        };
        let mut path = self.rb.global_path(&["rustyswift_rt", "ts_downcast_dyn"], sp);
        path.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
            span: sp,
            args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(dt)), r::AngleBracketedArg::Arg(r::GenericArg::Type(self.rb.ty_infer(sp)))],
        })));
        let d = self.rb.call(self.rb.expr_path(path), thin_vec![r_], sp);
        match kind {
            CastKind::Is => self.rb.method(d, "is_some", sp, ThinVec::new(), sp),
            CastKind::AsForce | CastKind::As => {
                let msg = format!("Could not cast value to '{}.{target}'", self.module_name());
                self.rb.method(d, "expect", sp, thin_vec![self.rb.str_lit(&msg, sp)], sp)
            }
            CastKind::AsOptional => d,
        }
    }

    /// `dyn C__Class<Args>`, the type a downcast to the dispatch class `ty` asks for; `None`
    /// (reported) when a generic class is named without its arguments.
    pub fn dispatch_cast_ty(&mut self, target: &str, ty: &Type, sp: rustc_span::Span) -> Option<Box<r::Ty>> {
        let args = match &self.norm_cow(ty).kind {
            TypeKind::Path(segs) => segs.last().map(|s| s.generic_args.clone()).unwrap_or_default(),
            _ => vec![],
        };
        if args.is_empty() && self.ix.hierarchy.generics.contains_key(target) {
            let t = self.ix.hierarchy.generics[target].first().cloned().unwrap_or_default();
            self.err(ty.span, format!("generic parameter '{t}' could not be inferred in cast to '{target}'"));
            return None;
        }
        let args = args.iter().map(|a| self.ty(a, TyPos::Other)).collect();
        let b = self.rb.trait_bound(self.path_with_args(&format!("{target}__Class"), args, sp), false);
        Some(self.rb.ty_dyn(thin_vec![b], sp))
    }

    /// The operand of a downcast, as `&Rc<…>`. A value of a class with subclasses may be a
    /// `borrowing` parameter (`&dyn S__Class`), so it is reached through its strong reference:
    /// `&x.__self_S()`.
    pub fn cast_source(&mut self, inner: &Expr, sp: rustc_span::Span) -> PExpr {
        let v = self.place(inner, false);
        if let Some(s) = self.class_of_expr(inner).filter(|s| self.is_dispatch_class(s)) {
            // (method syntax: the receiver may be `&dyn S__Class`, `Rc<…>` or `&Rc<…>`)
            let strong = self.rb.method(v, &format!("__self_{s}"), sp, ThinVec::new(), sp);
            return self.rb.addr_of(false, strong, sp);
        }
        self.rb.addr_of(false, v, sp)
    }

    // ───────────────────────────────────────────── super

    /// `super.m(…)` / `super.p` in a member of a subclass: the call (or read) on `self`, of the
    /// body of the nearest superclass that declares the member (`self.__Animal__m(…)`).
    pub fn super_member(&mut self, e: &Expr, expected: Option<&Type>) -> Option<PExpr> {
        // in a type member of a class with a metatype: the superclass's body (`meta.rs`)
        if self.meta_self.is_some()
            && let Some(v) = self.meta_super(e)
        {
            return Some(v);
        }
        if let ExprKind::Assign(op, l, rhs) = &e.kind
            && let ExprKind::Member(b, n) = &l.kind
            && matches!(b.kind, ExprKind::Super)
        {
            return Some(self.super_assign(e, *op, b, n, rhs));
        }
        let (member, rewritten) = match &e.kind {
            ExprKind::Member(b, n) if matches!(b.kind, ExprKind::Super) => (n.clone(), Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: b.span }), n.clone()), span: e.span }),
            ExprKind::Call(c, args) if let ExprKind::Member(b, n) = &c.kind && matches!(b.kind, ExprKind::Super) => {
                let callee = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: b.span }), n.clone()), span: c.span };
                (n.clone(), Expr { kind: ExprKind::Call(Box::new(callee), args.clone()), span: e.span })
            }
            _ => return None,
        };
        let sp = self.sp(e.span);
        if member.name == "init" {
            if self.self_type_name().filter(|c| self.is_class(c)).is_none() {
                self.err(e.span, "'super' cannot be used outside of class members");
            } else {
                self.err(e.span, "'super.init' can only be called as a statement of a designated initializer, before `self` is used");
            }
            return Some(self.rb.err_expr(sp));
        }
        let Some((owner, kind)) = self.super_owner(e, &member) else {
            return Some(self.rb.err_expr(sp));
        };
        if kind == crate::index::MemberKind::Method && !matches!(rewritten.kind, ExprKind::Call(..)) {
            self.err(e.span, format!("a reference to a superclass method (`super.{}`) is not supported in rustyswift yet; call it", member.name));
            return Some(self.rb.err_expr(sp));
        }
        // (`SuperRename` renames the member's own name, not a `slot_alias`)
        let outer = std::mem::replace(&mut self.super_call, true);
        let mut v = self.expr_with(&rewritten, expected);
        self.super_call = outer;
        if matches!(kind, crate::index::MemberKind::Method | crate::index::MemberKind::Computed) {
            let mut r = SuperRename { owner, done: false };
            r.expr(&mut v);
            if !r.done {
                self.err(e.span, format!("`super.{}` is not supported here in rustyswift yet {IN_PROGRESS}", member.name));
            }
        }
        Some(v)
    }

    /// The nearest class (from `cls`'s superclass up) that declares `member`, with the
    /// member's kind; `None` (with the error) when there is none.
    fn super_owner(&mut self, e: &Expr, member: &Ident) -> Option<(String, crate::index::MemberKind)> {
        let Some(cls) = self.self_type_name().filter(|c| self.is_class(c)) else {
            self.err(e.span, "'super' cannot be used outside of class members");
            return None;
        };
        let Some(sup) = self.ix.hierarchy.superclass.get(&cls).cloned() else {
            self.err(e.span, format!("'super' members cannot be referenced in a root class ('{cls}' has no superclass)"));
            return None;
        };
        let mut at = Some(sup.clone());
        while let Some(c) = at {
            if let Some(k) = self.ix.type_members.get(&c).and_then(|m| m.get(&member.name)) {
                return Some((c.clone(), *k));
            }
            at = self.ix.hierarchy.superclass.get(&c).cloned();
        }
        self.err(member.span, format!("value of type '{sup}' has no member '{}'", member.name));
        None
    }

    /// `super.p = v` / `super.p op= v`: the assignment to `self.p`, with the superclass's
    /// accessors (`__Owner__p`, `__Owner__ts_set_p`) in place of the dynamically dispatched
    /// ones. The right side is evaluated first, into a local, so that its own `self.p` reads
    /// stay dynamically dispatched.
    fn super_assign(&mut self, e: &Expr, op: AssignOp, sup: &Expr, member: &Ident, rhs: &Expr) -> PExpr {
        let sp = self.sp(e.span);
        let Some((owner, kind)) = self.super_owner(e, member) else {
            return self.rb.err_expr(sp);
        };
        if kind == crate::index::MemberKind::Method {
            self.err(member.span, format!("cannot assign to value: '{}' is a method", member.name));
            return self.rb.err_expr(sp);
        }
        let lhs = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sup.span }), member.clone()), span: e.span };
        if kind != crate::index::MemberKind::Computed {
            // a stored property: the storage is the same, `self.p`
            let assign = Expr { kind: ExprKind::Assign(op, Box::new(lhs), Box::new(rhs.clone())), span: e.span };
            return self.expr(&assign);
        }
        let mut st = ThinVec::new();
        let lt = self.type_of(&lhs);
        let ctx = match op {
            AssignOp::Shl | AssignOp::Shr => None,
            _ => Some(lt.clone().unwrap_or_else(super::tyenv::infer_ty)),
        };
        let v = self.expr_expect(rhs, ctx.as_ref());
        let vt = if op == AssignOp::Assign { lt.or_else(|| self.type_of(rhs)) } else { self.type_of(rhs).or(ctx) };
        let h = self.hoist_value(v, vt, &mut st, rhs.span);
        let assign = Expr { kind: ExprKind::Assign(op, Box::new(lhs), Box::new(h)), span: e.span };
        // in the override's own accessors, `self.p` is still the property (not its storage)
        let observing = self.observing.take();
        let mut v = self.expr(&assign);
        self.observing = observing;
        let mut r = AccessorRename { owner, names: [member.name.clone(), format!("ts_set_{}", member.name)], done: false };
        r::mut_visit::MutVisitor::visit_expr(&mut r, &mut v);
        if !r.done {
            self.err(e.span, format!("`super.{}` is not supported here in rustyswift yet {IN_PROGRESS}", member.name));
        }
        st.push(self.rb.tail(v));
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    // ───────────────────────────────────────────── declarations

    /// A class of a hierarchy (`class.rs` has run the checks shared with plain classes, and
    /// pushed the class's `Self` and generics).
    pub fn hier_class_item(&mut self, it: &Item, s: &StructDecl, all_members: &[&Item], conformances: &[&Type], has_conditional: bool) -> ThinVec<Box<r::Item>> {
        let sp = self.sp(it.span);
        let name = &s.name;
        let cname = name.name.clone();
        let nsp = self.sp(name.span);
        let public = it.vis == Visibility::Public;
        let info: ClassInfo = self.ix.classes.get(&cname).cloned().unwrap_or_default();
        let kind = self.ix.hierarchy.kind(&cname);
        let dispatch = kind == ClassKind::Dispatch;
        let sup = self.ix.hierarchy.superclass.get(&cname).cloned();
        let mut out = ThinVec::new();

        let sup_ty = sup.as_ref().and_then(|n| s.inherits.iter().find(|t| type_head_name(t).as_deref() == Some(n.as_str())));
        // a generic class, or a subclass of one (step 7): its type parameters, and the type
        // arguments of its ancestors (`class IntBox: Box<Int>`)
        let generic_chain = self.ix.hierarchy.generic_chain(&cname);
        // `<T: Clone + 'static>` (a class object is `'static`)
        let mut g = self.generics(&s.generics, vec![]);
        for p in g.params.iter_mut() {
            let lsp = p.ident.span;
            p.bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, lsp) }));
        }
        // `where T: P` is `T: P` on the parameter, so that the impls of the end of the crate,
        // which are written as text, carry it (`generics_texts`)
        if generic_chain && !merge_where_into_params(&mut g) {
            self.err(name.span, format!("a `where` clause on a generic class in a hierarchy that constrains more than its type parameters (`T: P`) is not supported in rustyswift yet {IN_PROGRESS}"));
            return out;
        }
        let (generics_text, params_text) = generics_texts(&g);
        let g_lowered = g.clone();
        let mut custom_description = false;
        for c in conformances {
            if sup_ty.is_some_and(|t| std::ptr::eq(t, *c)) {
                continue;
            }
            let n = type_head_name(c).unwrap_or_default();
            match n.as_str() {
                "CustomStringConvertible" if !self.ix.protocols.contains_key(&n) => custom_description = true,
                "CustomDebugStringConvertible" if !self.ix.protocols.contains_key(&n) => {}
                // (`class_eq_impls`)
                "Equatable" | "Hashable" | "Comparable" if !self.ix.protocols.contains_key(&n) => {}
                // markers: nothing to lower
                "Identifiable" | "Sendable" | "Codable" | "Encodable" | "Decodable" if !self.ix.protocols.contains_key(&n) => {}
                // the core's (`stdlib/Identifiable.swift`): `hier_static_protocol_impls`
                _ if self.is_core_shared_protocol(&n) => {}
                // a thrown class object is a `ClassError` (`class_error_value`)
                "Error" if !self.ix.protocols.contains_key(&n) => {}
                _ if self.ix.protocols.contains_key(&n) && !self.is_class(&n) => {
                    if self.ix.owners_for(&n).iter().any(|p| p == "CustomStringConvertible") {
                        custom_description = true;
                    }
                }
                _ => self.err(c.span, format!("the conformance of a class in a hierarchy to '{n}' is not supported in rustyswift yet {IN_PROGRESS}")),
            }
        }
        let chain_protos = self.chain_protocols(&cname);
        let mut witnesses: Vec<Box<r::Fn>> = vec![];
        let mut static_wits: Vec<(Box<r::Fn>, String)> = vec![];
        if has_conditional {
            self.err(name.span, format!("conditional extensions of a class in a hierarchy, and its members with a same-type `where` clause on the class's parameters (`func f() where T == Int`), are not supported in rustyswift yet {IN_PROGRESS}"));
        }

        // the fields: `C__Fields` for a dispatch class, plain fields for a leaf
        let mut own = ThinVec::new();
        for p in &info.props {
            let psp = self.sp(p.span);
            let ty = self.prop_storage_ty(p);
            own.push(self.rb.field_def(Some(self.rb.ident(&p.name, psp)), ty, public, psp));
        }
        let mut fields = ThinVec::new();
        let self_ty = self.own_ty(&cname, &cname, nsp);
        let selfref = self.rb.ty_global_generic(&["rustyswift_rt", "SelfRef"], thin_vec![self_ty.clone()], nsp);
        fields.push(self.rb.field_def(Some(self.rb.ident("__rustyswift_self", nsp)), selfref, false, nsp));
        for a in self.root_first(&cname) {
            let t = self.ancestor_ty(&cname, &a, "__Fields", nsp);
            fields.push(self.rb.field_def(Some(self.rb.ident(&format!("__f_{a}"), nsp)), t, false, nsp));
        }
        if dispatch {
            if !g.params.is_empty() {
                // the parameters may be used by a subclass only (`class Named<B>: Pair<String, B>`)
                let ps: ThinVec<Box<r::Ty>> = self.own_param_tys(&cname, nsp);
                let tup = self.rb.ty_tuple(ps, nsp);
                let ph = self.rb.ty_global_generic(&["std", "marker", "PhantomData"], thin_vec![tup], nsp);
                own.push(self.rb.field_def(Some(self.rb.ident("__ts_params", nsp)), ph, false, nsp));
            }
            let fs = r::ItemKind::Struct(self.rb.ident(&format!("{cname}__Fields"), nsp), g.clone(), r::VariantData::Struct { fields: own, recovered: r::Recovered::No });
            out.push(self.rb.item(fs, r::AttrVec::new(), public, sp));
            let t = self.own_ty(&cname, &format!("{cname}__Fields"), nsp);
            fields.push(self.rb.field_def(Some(self.rb.ident(&format!("__f_{cname}"), nsp)), t, false, nsp));
        } else {
            fields.extend(own);
            if !g.params.is_empty() {
                // a parameter that no field uses (`class Leaf<X>: Base`)
                let ps: ThinVec<Box<r::Ty>> = self.own_param_tys(&cname, nsp);
                let tup = self.rb.ty_tuple(ps, nsp);
                let ph = self.rb.ty_global_generic(&["std", "marker", "PhantomData"], thin_vec![tup], nsp);
                fields.push(self.rb.field_def(Some(self.rb.ident("__ts_params", nsp)), ph, false, nsp));
            }
        }
        let st = r::ItemKind::Struct(self.ident(name), g.clone(), r::VariantData::Struct { fields, recovered: r::Recovered::No });
        out.push(self.rb.item(st, r::AttrVec::new(), public, sp));

        // (`impl ::rustyswift_rt::Class for C` needs the whole hierarchy: `hier_impls`)
        out.push(self.class_debug_impl(&g, &self_ty, sp));

        // members
        let mut trait_items: ThinVec<Box<r::AssocItem>> = ThinVec::new();
        let mut inherent: ThinVec<Box<r::AssocItem>> = ThinVec::new();
        let mut slots = vec![];
        let mut slot_members = HashMap::default();
        let mut rets = HashMap::default();
        let mut bodies = HashSet::default();
        let mut has_deinit = false;
        // the generic and `async` methods of a class with subclasses (`C__Ext`)
        let mut ext_items: ThinVec<Box<r::AssocItem>> = ThinVec::new();
        if dispatch {
            let src = format!(
                "trait __T {{ fn __f_{cname}(&self) -> &{cname}__Fields{params_text}; fn __self_{cname}(&self) -> ::std::rc::Rc<dyn {cname}__Class{params_text}>; {} }}",
                self.meta_accessor_decl(&cname)
            );
            if let Some(r::ItemKind::Trait(t)) = crate::tokens::parse_items(&self.sess.psess, &src, nsp).pop().map(|i| i.kind) {
                trait_items.extend(t.items);
            }
        }
        let has_init = all_members.iter().any(|m| matches!(m.kind, ItemKind::Init(_)));
        let mut meta = super::meta::MetaClass::default();
        for m in all_members {
            let msp = self.sp(m.span);
            let is_override = m.mods.subclassing_mod("override").is_some();
            match &m.kind {
                ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => continue, // stored: a field
                ItemKind::Init(init) => {
                    if m.mods.is_convenience {
                        if let Some(f) = self.class_init(m, init) {
                            inherent.push(self.rb.assoc(r::AssocItemKind::Fn(f), true, msp));
                        }
                    } else {
                        for f in self.hier_designated_init(m, init) {
                            // a part function is public for subclasses in other modules only
                            let part = public && f.ident.name.as_str().starts_with("__part_");
                            let mut a = self.rb.assoc(r::AssocItemKind::Fn(f), true, msp);
                            if part {
                                a.attrs.push(self.rb.attr_list(self.sess, "doc", &["hidden"], false, msp));
                            }
                            inherent.push(a);
                        }
                    }
                }
                ItemKind::Deinit(b) => {
                    has_deinit = true;
                    self.fns.push(FnCtx { self_ref: true, class_self: Some(ClassSelf::Strong("self".into())), ..Default::default() });
                    let body = self.fn_body(b, None, false);
                    self.fns.pop();
                    let f = self.rb.fn_(
                        self.rb.ident(&format!("__{cname}__deinit"), msp),
                        self.rb.generics(ThinVec::new(), ThinVec::new(), msp),
                        thin_vec![self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), msp)],
                        None,
                        Some(body),
                        false,
                        msp,
                    );
                    let a = self.rb.assoc(r::AssocItemKind::Fn(f), false, msp);
                    if dispatch { trait_items.push(a) } else { inherent.push(a) }
                }
                ItemKind::Subscript(sd) => out.extend(self.hier_subscript_impls(&cname, dispatch, sd, (&generics_text, &params_text))),
                // a type member of a class with a metatype: a body taking the metatype, and a
                // slot of `C__Meta` if overridable (`meta.rs`)
                // (a static protocol requirement's witness too: the conformance calls it with the
                // class's metatype, `hier_static_reqs`)
                _ if m.mods.is_static && self.is_meta_member_item(&cname, m) => {
                    self.meta_member(&cname, m, public, true, &mut inherent, &mut meta)
                }
                // (a stored one meeting a protocol requirement: read as `X.n`, `hier_static_reqs`)
                _ if m.mods.is_static => self.member_into(m, &mut inherent, FnKind::Method, false),
                ItemKind::Func(_) | ItemKind::Var(_) => {
                    let witness = self.witness_of(&chain_protos, m).is_some();
                    let static_wit = !is_override && self.static_witness(&cname, m);
                    let mut tmp = ThinVec::new();
                    self.member_into(m, &mut tmp, FnKind::Method, false);
                    for a in tmp {
                        let r::AssocItemKind::Fn(f) = &a.kind else {
                            inherent.push(a);
                            continue;
                        };
                        if static_wit {
                            // the `impl P for X`s call the slot or entry (the alias)
                            let n = f.ident.name.to_string();
                            let target = if dispatch { self.slot_alias_of(&cname, m, &n).unwrap_or_else(|| n.clone()) } else { n.clone() };
                            static_wits.push((f.clone(), target));
                        }
                        if (dispatch || is_override) && not_dyn_compatible(f) {
                            // a generic or `async` method: in an extension trait, dispatched by
                            // the object's class (`ext_entry`)
                            if let Some(msg) = self.ext_member_unsupported(&cname, m, f, witness) {
                                self.err(m.span, msg);
                                continue;
                            }
                            let n = f.ident.name.to_string();
                            let mut body = f.clone();
                            body.ident = self.rb.ident(&format!("__{cname}__{n}"), f.ident.span);
                            let mut b = self.rb.assoc(r::AssocItemKind::Fn(body), false, msp);
                            b.attrs = a.attrs.clone();
                            if dispatch { ext_items.push(b) } else { inherent.push(b) }
                            bodies.insert(n.clone());
                            if !is_override {
                                let mut entry = f.clone();
                                if let Some(alias) = self.slot_alias_of(&cname, m, &n) {
                                    entry.ident = self.rb.ident(&alias, f.ident.span);
                                }
                                if dispatch && plain_async(f) {
                                    // an `async` method: a boxed-future slot, which a generic
                                    // subclass and another module's subclass can override
                                    let slot = self.async_slot(&cname, f);
                                    let sn = slot.ident.name.to_string();
                                    let call = self.rb.block_expr(forward_body(&self.rb, f, &sn, f.sig.span), None);
                                    entry.body = Some(self.rb.block_of_expr(self.rb.await_(call, f.sig.span)));
                                    slot_members.insert(sn, n.clone());
                                    trait_items.push(self.rb.assoc(r::AssocItemKind::Fn(slot.clone()), false, msp));
                                    slots.push(slot);
                                } else if dispatch && let Some(plan) = self.gen_plan_ok(&cname, m) {
                                    // an `open` generic method: a slot taking its type
                                    // parameters erased, which another module's subclass can
                                    // override (#423)
                                    let slot = self.gen_slot(&cname, f, &plan);
                                    entry.body = Some(self.gen_entry(f, &plan));
                                    slot_members.insert(slot.ident.name.to_string(), n.clone());
                                    trait_items.push(self.rb.assoc(r::AssocItemKind::Fn(slot.clone()), false, msp));
                                    slots.push(slot);
                                } else {
                                    entry.body = Some(self.ext_entry(&cname, m, f, f.sig.span));
                                }
                                let mut e = self.rb.assoc(r::AssocItemKind::Fn(entry), false, msp);
                                e.attrs = a.attrs.clone();
                                ext_items.push(e);
                            }
                            continue;
                        }
                        let n = f.ident.name.to_string();
                        if let ItemKind::Func(fd) = &m.kind {
                            rets.insert(n.clone(), fd.ret.clone());
                        }
                        let body_name = format!("__{cname}__{n}");
                        if dispatch || is_override || witness {
                            let mut body = f.clone();
                            body.ident = self.rb.ident(&body_name, f.ident.span);
                            let mut b = self.rb.assoc(r::AssocItemKind::Fn(body), false, msp);
                            b.attrs = a.attrs.clone();
                            if dispatch { trait_items.push(b) } else { inherent.push(b) }
                            bodies.insert(n.clone());
                        }
                        if witness {
                            // the protocol's method is the slot (`impl P for X`, `hier_impls`)
                            witnesses.push(f.clone());
                            continue;
                        }
                        if is_override && dispatch && let Some(typed) = self.typed_slot(&cname, m, &n) {
                            // a covariant override: a slot with its own signature (#350)
                            let mut slot = f.clone();
                            slot.body = Some(forward_body(&self.rb, f, &body_name, f.sig.span));
                            slot.ident = self.rb.ident(&typed, f.ident.span);
                            slot_members.insert(typed, n.clone());
                            trait_items.push(self.rb.assoc(r::AssocItemKind::Fn(slot.clone()), false, msp));
                            slots.push(slot);
                        }
                        if !is_override {
                            if dispatch {
                                let mut slot = f.clone();
                                slot.body = Some(forward_body(&self.rb, f, &body_name, f.sig.span));
                                if let Some(alias) = self.slot_alias_of(&cname, m, &n) {
                                    slot.ident = self.rb.ident(&alias, f.ident.span);
                                    slot_members.insert(alias, n.clone());
                                }
                                trait_items.push(self.rb.assoc(r::AssocItemKind::Fn(slot.clone()), false, msp));
                                slots.push(slot);
                            } else {
                                inherent.push(a);
                            }
                        }
                    }
                }
                _ => self.member_into(m, &mut inherent, FnKind::Method, false),
            }
        }
        // a stored property that witnesses a property requirement of a protocol of the
        // hierarchy: a getter body `__C__p`, which the `impl P`s call
        let hier_protos = self.hierarchy_protocols(&cname);
        for p in &info.props {
            let Some(pty) = p.ty.clone() else { continue };
            if !hier_protos.iter().any(|q| self.ix.protocols.get(q).is_some_and(|pi| pi.properties.contains(&p.name) && pi.is_witness(&p.name))) {
                continue;
            }
            let span = p.span;
            let id = Ident { name: p.name.clone(), span };
            let body = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span }), id.clone()), span };
            let getter = Block { stmts: vec![Stmt { kind: StmtKind::Expr(body.clone()), span }], span };
            // and for a `{ get set }` requirement, a setter body `__C__ts_set_p` writing the field
            let settable = p.kind == crate::index::PropKind::Var && hier_protos.iter().any(|q| self.ix.protocols.get(q).is_some_and(|pi| pi.settable.contains(&p.name)));
            let setter = settable.then(|| {
                let value = Expr { kind: ExprKind::Ident(Ident { name: "newValue".into(), span }, vec![]), span };
                let assign = Expr { kind: ExprKind::Assign(AssignOp::Assign, Box::new(body), Box::new(value)), span };
                Accessor { param: None, span, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(assign), span }], span } }
            });
            let var = VarDecl { is_let: false, pattern: Pattern { kind: PatternKind::Ident(id), span }, ty: Some(pty), init: None, getter: Some(getter), setter, will_set: None, did_set: None, settable: false };
            let item = Item { attrs: vec![], vis: it.vis, mods: Default::default(), kind: ItemKind::Var(var), span };
            let mut tmp = ThinVec::new();
            self.member_into(&item, &mut tmp, FnKind::Method, false);
            let static_wit = self.static_witness(&cname, &item);
            for a in tmp {
                let r::AssocItemKind::Fn(f) = &a.kind else { continue };
                let n = f.ident.name.to_string();
                let mut body = f.clone();
                body.ident = self.rb.ident(&format!("__{cname}__{n}"), f.ident.span);
                let b = self.rb.assoc(r::AssocItemKind::Fn(body), false, nsp);
                if dispatch { trait_items.push(b) } else { inherent.push(b) }
                bodies.insert(n.clone());
                if static_wit {
                    static_wits.push((f.clone(), format!("__{cname}__{n}")));
                } else {
                    witnesses.push(f.clone());
                }
            }
        }
        if info.default_init && sup.is_none() {
            let decl = InitDecl { failable: false, generics: Generics::default(), params: vec![], effects: Effects::default(), body: Some(Block { stmts: vec![], span: name.span }), kw_span: name.span, rust_base: None };
            let m = Item { attrs: vec![], vis: it.vis, mods: Modifiers::default(), kind: ItemKind::Init(decl.clone()), span: name.span };
            for f in self.hier_designated_init(&m, &decl) {
                inherent.push(self.rb.assoc(r::AssocItemKind::Fn(f), true, nsp));
            }
        } else if !has_init {
            match &sup {
                Some(_) => {
                    let missing: Vec<&str> = info.props.iter().filter(|p| p.default.is_none()).map(|p| p.name.as_str()).collect();
                    self.err_with_note(
                        name.span,
                        format!("class '{cname}' has no initializers"),
                        format!("stored property '{}' without initial value prevents synthesized initializers", missing.first().copied().unwrap_or("?")),
                    );
                }
                None => {
                    let missing: Vec<&str> = info.props.iter().filter(|p| p.default.is_none()).map(|p| p.name.as_str()).collect();
                    self.err_with_note(
                        name.span,
                        format!("class '{cname}' has no initializers"),
                        format!("stored property '{}' has no initial value; add an `init` that assigns it", missing.first().copied().unwrap_or("?")),
                    );
                }
            }
        }

        if dispatch {
            let parent = match &sup {
                Some(p) => {
                    let args = self.ancestor_arg_tys(&cname, p, nsp);
                    self.path_with_args(&format!("{p}__Class"), args, nsp)
                }
                None => self.rb.global_path(&["rustyswift_rt", "ClassObject"], nsp),
            };
            let mut bounds = thin_vec![self.rb.trait_bound(parent, false)];
            if sup.is_none() {
                bounds.push(self.rb.trait_bound(self.rb.global_path(&["std", "fmt", "Debug"], nsp), false));
            }
            // the protocols this class adopts are supertraits: `dyn C__Class` conforms, and a
            // subclass inherits the conformance
            let inherited = sup.as_ref().map(|p| self.chain_protocols(p)).unwrap_or_default();
            for q in chain_protos.iter().filter(|q| !inherited.contains(q)) {
                if !self.static_protocol(q) {
                    bounds.push(self.rb.trait_bound(self.rb.path(&[q], nsp), false));
                } else if self.companion_supertrait(q) {
                    // a class protocol with a generic requirement: its `any P` companion, which
                    // is dyn-compatible, so the class's reference converts to `any P`
                    bounds.push(self.rb.trait_bound(self.rb.path(&[&format!("__TsDyn_{q}")], nsp), false));
                }
            }
            let id = self.rb.ident(&format!("{cname}__Class"), nsp);
            out.push(self.rb.trait_(id, g.clone(), bounds, trait_items, public, sp));
            // `x === y` on a `borrowing` parameter (`&dyn C__Class`)
            let src = format!(
                "impl{generics_text} ::rustyswift_rt::ObjectRef for dyn {cname}__Class{params_text} {{ fn ts_object_id(&self) -> ::std::option::Option<::rustyswift_rt::ObjectIdentifier> {{ ::rustyswift_rt::ts_object_addr(self) }} }}"
            );
            out.extend(crate::tokens::parse_items(&self.sess.psess, &src, nsp));
            if !ext_items.is_empty() {
                // `trait C__Ext: C__Class`, for every `C__Class` (a trait object, a reference)
                // (a generic class's: `trait C__Ext<T>: C__Class<T>`)
                let id = self.rb.ident(&format!("{cname}__Ext"), nsp);
                let args = self.own_param_tys(&cname, nsp);
                let b = self.rb.trait_bound(self.path_with_args(&format!("{cname}__Class"), args, nsp), false);
                let mut t = self.rb.trait_(id, g.clone(), thin_vec![b], std::mem::take(&mut ext_items), public, sp);
                // (its `async fn`s are not `Send`: rustyswift's tasks are not)
                t.attrs.push(self.rb.attr_list(self.sess, "allow", &["async_fn_in_trait"], false, nsp));
                out.push(t);
                let more = generics_text.strip_prefix('<').and_then(|g| g.strip_suffix('>')).map(|g| format!(", {g}")).unwrap_or_default();
                let src = format!("impl<__X: ?::std::marker::Sized + {cname}__Class{params_text}{more}> {cname}__Ext{params_text} for __X {{}}");
                out.extend(crate::tokens::parse_items(&self.sess.psess, &src, nsp));
            }
        }
        if self.ix.hierarchy.meta.contains(&cname) {
            out.extend(self.meta_items(&cname, dispatch, public, all_members, &mut meta, nsp));
            out.extend(self.meta_of_items(&cname, public, &meta, nsp));
        }
        if !inherent.is_empty() {
            out.push(self.rb.impl_(g, None, self_ty, inherent, sp));
        }
        let mut assoc_types = vec![];
        for p in self.chain_protocols(&cname) {
            if self.protocol_info(&p).is_some_and(|pi| !pi.assoc_types.is_empty()) {
                let mut a = ThinVec::new();
                self.push_inferred_assoc_types(&cname, &p, all_members, &mut a);
                assoc_types.extend(a.into_iter().map(|i| (p.clone(), i)));
            }
        }
        self.hier.push((cname, HierClass { kind, slots, bodies, witnesses, custom_description, has_deinit, assoc_types, sp, name_span: name.span, generics_text, params_text, generics: g_lowered, extern_sigs: vec![], slot_members, rets, static_wits, meta }));
        out
    }

    /// The `SubscriptGet` / `SubscriptSet` impls of a forwarding subscript (`inherit.rs`,
    /// `subscripts_to_methods`) on `dyn C__Class` (a dispatch class) or `C` (a leaf), which call
    /// the subscript's dispatched methods.
    fn hier_subscript_impls(&mut self, cname: &str, dispatch: bool, sd: &SubscriptDecl, (g, gp): (&str, &str)) -> ThinVec<Box<r::Item>> {
        let sp = self.sp(sd.kw_span);
        let fwd = |b: Option<&Block>| match b.and_then(|b| b.stmts.first()).map(|s| &s.kind) {
            Some(StmtKind::Expr(Expr { kind: ExprKind::Call(c, _), .. })) => match &c.kind {
                ExprKind::Member(_, n) => Some(n.name.clone()),
                _ => None,
            },
            _ => None,
        };
        let Some(get) = fwd(sd.getter.as_ref()) else {
            self.err(sd.kw_span, format!("a generic or static subscript of a class in a hierarchy is not supported in rustyswift yet {IN_PROGRESS}"));
            return ThinVec::new();
        };
        let set = fwd(sd.setter.as_ref().map(|a| &a.body));
        let tys: Vec<String> = sd.params.iter().map(|p| rustc_ast_pretty::pprust::ty_to_string(&self.ty(&p.ty, TyPos::Other))).collect();
        let ret = rustc_ast_pretty::pprust::ty_to_string(&self.ty(&sd.ret, TyPos::Other));
        let names: Vec<String> = (0..tys.len()).map(|i| format!("__i{i}")).collect();
        let (idx, pat) = if tys.len() == 1 { (tys[0].clone(), names[0].clone()) } else { (format!("({})", tys.join(", ")), format!("({})", names.join(", "))) };
        let args = names.join(", ");
        let target = if dispatch { format!("dyn {cname}__Class{gp}") } else { format!("{cname}{gp}") };
        let mut src = format!(
            "impl{g} ::rustyswift_rt::SubscriptGet<{idx}> for {target} {{ type Value = {ret}; fn ts_get(&self, {pat}: {idx}) -> {ret} {{ self.{get}({args}) }} }}"
        );
        if let Some(set) = set {
            for t in [target.clone(), format!("&{target}")] {
                src.push_str(&format!(
                    " impl{g} ::rustyswift_rt::SubscriptSet<{idx}, {ret}> for {t} {{ fn ts_set(&mut self, {pat}: {idx}, __v: {ret}) {{ self.{set}({args}, __v) }} }}"
                ));
            }
        }
        crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect()
    }

    /// What the impls need from a superclass declared in an imported library (an `open class`,
    /// a dispatch class there): its slots and bodies, from its members' signatures. The library
    /// compiled the same members (`hier_class_item`), so the names and signatures agree.
    fn extern_hier_class(&mut self, c: &str) -> Option<HierClass> {
        let items: Vec<Item> = self
            .extern_items
            .iter()
            .filter(|it| match &it.kind {
                ItemKind::Class(s) => s.name.name == c,
                ItemKind::Extension(x) => type_head_name(&x.ty).as_deref() == Some(c),
                _ => false,
            })
            .cloned()
            .collect();
        let decl = items.iter().find(|it| matches!(it.kind, ItemKind::Class(_)))?;
        let sp = self.sp(decl.span);
        let members: Vec<Item> = items
            .iter()
            .flat_map(|it| match &it.kind {
                ItemKind::Class(s) => s.members.iter(),
                ItemKind::Extension(x) => x.members.iter(),
                _ => [].iter(),
            })
            .cloned()
            .collect();
        let empty = |b: &Block| Block { stmts: vec![], span: b.span };
        let diags = self.diags.len();
        self.self_types.push(c.to_string());
        // a generic class's parameters, lowered as the library lowered them (`hier_class_item`)
        let cgen = match &decl.kind {
            ItemKind::Class(s) => s.generics.clone(),
            _ => Generics::default(),
        };
        self.push_generics(&cgen);
        let mut g = self.generics(&cgen, vec![]);
        for p in g.params.iter_mut() {
            let lsp = p.ident.span;
            p.bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, lsp) }));
        }
        merge_where_into_params(&mut g);
        let (generics_text, params_text) = generics_texts(&g);
        // the conformances, as `hier_class_item` reads them in the library
        let mut custom_description = false;
        for t in items.iter().flat_map(|it| match &it.kind {
            ItemKind::Class(s) => s.inherits.iter(),
            ItemKind::Extension(x) => x.inherits.iter(),
            _ => [].iter(),
        }) {
            let n = type_head_name(t).unwrap_or_default();
            if (n == "CustomStringConvertible" && !self.ix.protocols.contains_key(&n))
                || (self.ix.protocols.contains_key(&n) && !self.is_class(&n) && self.ix.owners_for(&n).iter().any(|p| p == "CustomStringConvertible"))
            {
                custom_description = true;
            }
        }
        let chain_protos = self.chain_protocols(c);
        let mut slots = vec![];
        let mut bodies = HashSet::default();
        let mut witnesses: Vec<Box<r::Fn>> = vec![];
        let mut static_wits: Vec<(Box<r::Fn>, String)> = vec![];
        let mut has_deinit = false;
        let mut sigs = vec![];
        let mut slot_members = HashMap::default();
        let mut rets = HashMap::default();
        for m in &members {
            let mut m = m.clone();
            match &mut m.kind {
                ItemKind::Deinit(_) => {
                    has_deinit = true;
                    continue;
                }
                _ if m.mods.is_static => continue,
                ItemKind::Func(f) => {
                    if let Some(b) = &mut f.body {
                        *b = empty(b);
                    }
                }
                ItemKind::Var(v) if v.getter.is_some() => {
                    if let Some(g) = &mut v.getter {
                        *g = empty(g);
                    }
                    if let Some(a) = &mut v.setter {
                        a.body = empty(&a.body);
                    }
                }
                _ => continue,
            }
            let is_override = m.mods.subclassing_mod("override").is_some();
            let witness = self.witness_of(&chain_protos, &m).is_some();
            let static_wit = !is_override && self.static_witness(c, &m);
            let mut tmp = ThinVec::new();
            self.member_into(&m, &mut tmp, FnKind::Method, false);
            for a in tmp {
                let r::AssocItemKind::Fn(f) = &a.kind else { continue };
                let mut f = f.clone();
                f.body = None;
                let n = f.ident.name.to_string();
                if static_wit {
                    let target = self.slot_alias_of(c, &m, &n).unwrap_or_else(|| n.clone());
                    static_wits.push((f.clone(), target));
                }
                if not_dyn_compatible(&f) {
                    // a generic or `async` method: in the library's `C__Ext`, not a slot; an
                    // `async` one has a boxed-future slot (`async_slot`)
                    if !is_override && plain_async(&f) {
                        let mut slot = self.async_slot(c, &f);
                        slot.body = None;
                        slot_members.insert(slot.ident.name.to_string(), n.clone());
                        slots.push(slot);
                    } else if let Some(plan) = self.gen_plan_ok(c, &m) {
                        // (an `open` generic method's slot, #423)
                        let mut slot = self.gen_slot(c, &f, &plan);
                        slot.body = None;
                        slot_members.insert(slot.ident.name.to_string(), n.clone());
                        slots.push(slot);
                    }
                    bodies.insert(n);
                    continue;
                }
                if let ItemKind::Func(fd) = &m.kind {
                    rets.insert(n.clone(), fd.ret.clone());
                }
                let mut body = f.clone();
                body.ident = self.rb.ident(&format!("__{c}__{n}"), f.ident.span);
                sigs.push(body);
                bodies.insert(n.clone());
                if witness {
                    // the protocol's method is the slot
                    witnesses.push(f);
                } else if is_override {
                    if let Some(typed) = self.typed_slot(c, &m, &n) {
                        f.ident = self.rb.ident(&typed, f.ident.span);
                        slot_members.insert(typed, n.clone());
                        sigs.push(f.clone());
                        slots.push(f);
                    }
                } else {
                    if let Some(alias) = self.slot_alias_of(c, &m, &n) {
                        f.ident = self.rb.ident(&alias, f.ident.span);
                        slot_members.insert(alias, n.clone());
                    }
                    sigs.push(f.clone());
                    slots.push(f);
                }
            }
        }
        // stored properties that witness a property requirement: a getter body `__C__p`
        let info = self.ix.classes.get(c).cloned().unwrap_or_default();
        let hier_protos = self.hierarchy_protocols(c);
        for p in &info.props {
            let Some(pty) = p.ty.clone() else { continue };
            if !hier_protos.iter().any(|q| self.ix.protocols.get(q).is_some_and(|pi| pi.properties.contains(&p.name) && pi.is_witness(&p.name))) {
                continue;
            }
            let span = p.span;
            let id = Ident { name: p.name.clone(), span };
            let getter = Block { stmts: vec![], span };
            // and the library's setter body `__C__ts_set_p` for a `{ get set }` requirement, as
            // `hier_class_item` emits it, so a local subclass's witness setter reaches it
            let settable = p.kind == crate::index::PropKind::Var && hier_protos.iter().any(|q| self.ix.protocols.get(q).is_some_and(|pi| pi.settable.contains(&p.name)));
            let setter = settable.then(|| Accessor { param: None, span, body: Block { stmts: vec![], span } });
            let var = VarDecl { is_let: false, pattern: Pattern { kind: PatternKind::Ident(id), span }, ty: Some(pty), init: None, getter: Some(getter), setter, will_set: None, did_set: None, settable: false };
            let item = Item { attrs: vec![], vis: decl.vis, mods: Default::default(), kind: ItemKind::Var(var), span };
            let mut tmp = ThinVec::new();
            self.member_into(&item, &mut tmp, FnKind::Method, false);
            let static_wit = self.static_witness(c, &item);
            for a in tmp {
                let r::AssocItemKind::Fn(f) = &a.kind else { continue };
                let mut f = f.clone();
                f.body = None;
                let n = f.ident.name.to_string();
                let mut body = f.clone();
                body.ident = self.rb.ident(&format!("__{c}__{n}"), f.ident.span);
                sigs.push(body);
                bodies.insert(n.clone());
                if static_wit {
                    static_wits.push((f, format!("__{c}__{n}")));
                } else {
                    witnesses.push(f);
                }
            }
        }
        // (a class with a metatype: its type members' slots and bodies, `meta.rs`)
        let meta = self.extern_meta(c, &members);
        self.generic_names.pop();
        self.self_types.pop();
        self.diags.truncate(diags);
        let name_span = match &decl.kind {
            ItemKind::Class(s) => s.name.span,
            _ => decl.span,
        };
        Some(HierClass { kind: ClassKind::Dispatch, slots, bodies, witnesses, custom_description, has_deinit, assoc_types: vec![], sp, name_span, generics_text, params_text, generics: g, extern_sigs: sigs, slot_members, rets, static_wits, meta })
    }

    /// The trait impls of every concrete class of the crate's hierarchies, and their `Drop`.
    pub fn hier_impls(&mut self, _sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        let mut out = ThinVec::new();
        let names: Vec<String> = self.hier.iter().map(|(n, _)| n.clone()).collect();
        // the superclasses from imported libraries
        let mut externs: Vec<String> = names.iter().flat_map(|x| self.ix.hierarchy.ancestors(x)).filter(|a| self.hier_class(a).is_none()).collect();
        externs.sort();
        externs.dedup();
        for a in externs {
            if let Some(h) = self.extern_hier_class(&a) {
                self.hier_extern.push((a, h));
            }
        }
        for x in &names {
            let (kind, sp) = {
                let h = self.hier_class(x).expect("hier");
                (h.kind, h.sp)
            };
            let mut chain = self.root_first(x);
            if kind == ClassKind::Dispatch {
                chain.push(x.clone());
            }
            // nearest first: `x`, its superclass, …
            let up: Vec<String> = std::iter::once(x.clone()).chain(self.ix.hierarchy.ancestors(x)).collect();
            let (g, p) = self.gp(x);
            for d in &chain {
                let a = self.args_text(x, d, sp);
                let src = format!(
                    "impl{g} {d}__Class{a} for {x}{p} {{ fn __f_{d}(&self) -> &{d}__Fields{a} {{ &self.__f_{d} }} fn __self_{d}(&self) -> ::std::rc::Rc<dyn {d}__Class{a}> {{ self.__rustyswift_self.get() }} {} }}",
                    self.meta_accessor_impl(d, &format!("&{x}__Type"))
                );
                let Some(mut imp) = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop() else { continue };
                let (slots, members) = self.hier_class(d).map(|h| (h.slots.clone(), h.slot_members.clone())).unwrap_or_default();
                let mut extra = ThinVec::new();
                for slot in slots {
                    let s = slot.ident.name.to_string();
                    let s_is_async = members.get(&s).is_some_and(|n| s == async_slot_name(n));
                    let n = members.get(&s).cloned().unwrap_or(s);
                    let over = up.iter().take_while(|y| *y != d).find(|y| self.hier_class(y).is_some_and(|h| h.bodies.contains(&n)));
                    if let Some(y) = over {
                        let mut f = slot.clone();
                        self.subst_fn(x, d, &mut f);
                        let target = format!("__{y}__{n}");
                        let mut body = if s_is_async { boxed_forward_body(&self.rb, &slot, &target, slot.sig.span) } else { forward_body(&self.rb, &slot, &target, slot.sig.span) };
                        // a covariant override's result as the slot returns it (#350)
                        let to = self.hier_class(d).and_then(|h| h.rets.get(&n).cloned()).flatten();
                        let from = self.hier_class(y).and_then(|h| h.rets.get(&n).cloned()).flatten();
                        if let (Some(to), Some(from)) = (to, from) {
                            body = self.covariant_result(body, &to, &from, slot.sig.span);
                        }
                        f.body = Some(body);
                        extra.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, slot.sig.span));
                    }
                }
                if let r::ItemKind::Impl(i) = &mut imp.kind {
                    i.items.extend(extra);
                }
                out.push(imp);
            }
            // `deinit`: the class's own body, then each superclass's (Swift's order)
            let deinits: Vec<String> = up.iter().filter(|y| self.hier_class(y).is_some_and(|h| h.has_deinit)).map(|y| format!("self.__{y}__deinit();")).collect();
            if !deinits.is_empty() {
                let src = format!("impl{g} ::std::ops::Drop for {x}{p} {{ fn drop(&mut self) {{ {} }} }}", deinits.join(" "));
                out.extend(crate::tokens::parse_items(&self.sess.psess, &src, sp));
            }
            out.extend(self.meta_impls(x, &up, sp));
            out.extend(self.meta_of_impls(x, &up, sp));
            out.extend(self.hier_class_impl(x, kind, &up, sp));
            out.extend(self.hier_protocol_impls(x, kind, &up, sp));
            if kind == ClassKind::Dispatch {
                out.extend(self.hier_rc_blanket(x, sp));
            }
        }
        out
    }

    /// `impl ::rustyswift_rt::Class for X`: the printed name, the `description` of the class or a
    /// superclass that conforms to `CustomStringConvertible`, and `ts_cast` to the dispatch
    /// trait object of each class with subclasses among `X` and its superclasses (`as? Animal`).
    fn hier_class_impl(&mut self, x: &str, kind: ClassKind, up: &[String], sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        let qual = format!("{}.{}", self.module_name(), crate::nested::qualified_name(crate::file_private::source_name(x)));
        let custom = up.iter().any(|y| self.hier_class(y).is_some_and(|h| h.custom_description));
        let mut casts = String::new();
        let (g, p) = self.gp(x);
        for d in up.iter().filter(|d| *d != x || kind == ClassKind::Dispatch) {
            if self.is_dispatch_class(d) {
                let a = self.args_text(x, d, sp);
                casts.push_str(&format!(
                    "if __t == ::std::any::TypeId::of::<dyn {d}__Class{a}>() {{ return ::std::option::Option::Some(::std::boxed::Box::new(self as ::std::rc::Rc<dyn {d}__Class{a}>)); }} "
                ));
            }
        }
        // a program protocol refining `CustomStringConvertible` (`protocol Named:
        // CustomStringConvertible`), maybe giving `description` in an extension
        let conf: Vec<String> = up.iter().flat_map(|y| self.ix.conformances.get(y).cloned().unwrap_or_default()).collect();
        let refining = conf.iter().any(|n| n != "CustomStringConvertible" && self.ix.protocols.contains_key(n) && self.ix.owners_for(n).iter().any(|p| p == "CustomStringConvertible"));
        let own = up.iter().any(|y| self.ix.computed_on.contains(&(y.clone(), "description".to_string())));
        let via = if refining && !own {
            let mut found: Vec<String> = vec![];
            for n in &conf {
                for q in self.ix.owners_for(n) {
                    if self.ix.protocols.get(&q).is_some_and(|i| i.ext_only.contains("description")) && !found.contains(&q) {
                        found.push(q);
                    }
                }
            }
            if found.len() == 1 { found.pop() } else { None }
        } else {
            None
        };
        // (a class's own `description` with such a protocol: through the dispatch trait of the
        // class that declares it, since `SwiftDescription` has a `description` too)
        let declaring = up.iter().rev().find(|y| self.ix.computed_on.contains(&((*y).clone(), "description".to_string())));
        let desc_call = match (&via, declaring) {
            (Some(q), _) => format!("{q}::description(self)"),
            (None, Some(y)) if refining && self.is_dispatch_class(y) => format!("{y}__Class::description(self)"),
            _ => "self.description()".to_string(),
        };
        let mut src = format!("impl{g} ::rustyswift_rt::Class for {x}{p} {{ const NAME: &'static str = {qual:?}; ");
        if custom {
            src.push_str(&format!("fn ts_description(&self) -> ::std::string::String {{ {desc_call} }} "));
        } else if let Some(ps) = self.ix.hierarchy.generics.get(x) {
            // `main.Box<Swift.Int>`
            let parts: Vec<String> = ps.iter().map(|t| format!("&::rustyswift_rt::swift_type_name::<{t}>()")).collect();
            src.push_str(&format!(
                "fn ts_description(&self) -> ::std::string::String {{ ::std::string::String::from(Self::NAME) + \"<\" + {} + \">\" }} ",
                parts.join(" + \", \" + ")
            ));
        }
        // (the class and its subclasses: `x as? Self`, `class_self_cast`)
        if kind == ClassKind::Dispatch {
            src.push_str(&format!("#[inline] fn ts_kind() -> ::std::any::TypeId {{ ::std::any::TypeId::of::<dyn {x}__Class{p}>() }} "));
        }
        if !casts.is_empty() {
            src.push_str(&format!(
                "fn ts_cast(self: ::std::rc::Rc<Self>, __t: ::std::any::TypeId) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> {{ {casts}::std::option::Option::None }} "
            ));
        }
        src.push('}');
        if custom {
            // `Rc<X>: Display` (and `Rc<dyn X__Class>`) for `T: CustomStringConvertible`
            let mut targets = vec![format!("{x}{p}")];
            // (a dispatch trait inheriting a protocol that refines `CustomStringConvertible`
            // makes its trait object `Display` already)
            if kind == ClassKind::Dispatch && !refining {
                targets.push(format!("dyn {x}__Class{p}"));
            }
            for t in targets {
                src.push_str(&format!(
                    " impl{g} ::std::fmt::Display for {t} {{ fn fmt(&self, __f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {{ __f.write_str(&{desc_call}) }} }}"
                ));
            }
            // the protocol's trait requires `SwiftDescription` of the object
            if refining {
                let name = crate::file_private::source_name(x);
                src.push_str(&format!(
                    " impl{g} ::rustyswift_rt::SwiftDescription for {x}{p} {{ fn ts_type_name(__n: &mut ::rustyswift_rt::TypeName) {{ __n.name({name:?}); }} fn description(&self) -> ::std::string::String {{ ::std::string::ToString::to_string(self) }} }}"
                ));
            }
        }
        crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect()
    }

    /// `impl P for X` for each crate protocol `X` conforms to (its own or a superclass's): each
    /// requirement calls the nearest body (`self.__Dog__speak()`), so `(x as any P).speak()`
    /// dispatches like `x.speak()`. For a class with subclasses and a protocol that is not
    /// class-constrained, also `impl P for Rc<dyn X__Class>` (`any P` holds the reference).
    fn hier_protocol_impls(&mut self, x: &str, kind: ClassKind, up: &[String], sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        let mut out = ThinVec::new();
        // the witnesses of the chain, nearest first, one per name
        let mut wits: Vec<Box<r::Fn>> = vec![];
        // the class whose signature each witness has: the nearest, or for a covariant override
        // the farthest, whose signature the protocol's requirement has (#350)
        let mut sig_owner: HashMap<String, String> = HashMap::default();
        let ret_text = |this: &Self, y: &str, n: &str| this.hier_class(y).and_then(|h| h.rets.get(n).cloned()).flatten().map(|t| crate::overloads::type_text(&t));
        for y in up {
            for mut f in self.hier_class(y).map(|h| h.witnesses.clone()).unwrap_or_default() {
                let n = f.ident.name.to_string();
                match wits.iter().position(|w| w.ident.name == f.ident.name) {
                    None => {
                        self.subst_fn(x, y, &mut f);
                        wits.push(f);
                        sig_owner.insert(n, y.clone());
                    }
                    Some(i) if ret_text(self, &sig_owner[&n], &n) != ret_text(self, y, &n) => {
                        self.subst_fn(x, y, &mut f);
                        wits[i] = f;
                        sig_owner.insert(n, y.clone());
                    }
                    Some(_) => {}
                }
            }
        }
        let (g, gp) = self.gp(x);
        let slot_names: HashSet<String> = up.iter().filter_map(|y| self.hier_class(y)).flat_map(|h| h.slots.iter().map(|f| f.ident.name.to_string())).collect();
        for p in self.chain_protocols(x) {
            if self.static_protocol(&p) {
                out.extend(self.hier_static_protocol_impls(x, kind, up, &p, sp));
                continue;
            }
            let Some(pi) = self.ix.protocols.get(&p).cloned() else { continue };
            let reqs: Vec<Box<r::Fn>> = wits.iter().filter(|f| pi.is_witness(super::expr::swift_method_name(f.ident.name.as_str()))).cloned().collect();
            let mut items = ThinVec::new();
            // a requirement met by a slot renamed by `slot_alias` (#378): `fn speak(&self) {
            // self.ts_Animal_speak() }`, which dispatches
            let mut renamed: Vec<Box<r::Fn>> = vec![];
            for y in up {
                let Some((slots, members)) = self.hier_class(y).map(|h| (h.slots.clone(), h.slot_members.clone())) else { continue };
                for slot in &slots {
                    let Some(n) = members.get(slot.ident.name.as_str()) else { continue };
                    if !pi.is_witness(n) || reqs.iter().chain(renamed.iter()).any(|f| f.ident.name.as_str() == n) {
                        continue;
                    }
                    let mut f = slot.clone();
                    self.subst_fn(x, y, &mut f);
                    f.ident = self.rb.ident(n, slot.ident.span);
                    f.body = Some(forward_body(&self.rb, slot, slot.ident.name.as_str(), slot.sig.span));
                    renamed.push(f);
                }
            }
            for f in &renamed {
                items.push(self.rb.assoc(r::AssocItemKind::Fn(f.clone()), false, f.sig.span));
            }
            for req in &reqs {
                let n = req.ident.name.to_string();
                if slot_names.contains(&n) {
                    // reported once, at the class that adopts the protocol
                    let adopted_above = self.ix.hierarchy.superclass.get(x).is_some_and(|s| self.chain_protocols(s).contains(&p));
                    let Some(hsp) = self.hier_class(x).map(|h| h.name_span).filter(|_| !adopted_above) else { continue };
                    self.err(
                        hsp,
                        format!("'{x}' conforms to '{p}' through '{n}', which a superclass declares before adopting it; this is not supported in rustyswift yet {IN_PROGRESS}"),
                    );
                    continue;
                }
                let Some(y) = up.iter().find(|y| self.hier_class(y).is_some_and(|h| h.bodies.contains(&n))) else { continue };
                let mut f = req.clone();
                let mut body = forward_body(&self.rb, req, &format!("__{y}__{n}"), req.sig.span);
                let to = sig_owner.get(&n).and_then(|o| self.hier_class(o)).and_then(|h| h.rets.get(&n).cloned()).flatten();
                let from = self.hier_class(y).and_then(|h| h.rets.get(&n).cloned()).flatten();
                // (a requirement returning `Self?` met by `Self?`: the same result, which may be a
                // throwing method's `Result`, `self_reqs.rs`)
                let same_self = |a: &Type, b: &Type| {
                    let t = crate::overloads::type_text(a);
                    t == crate::overloads::type_text(b) && t.contains("Self")
                };
                if let (Some(to), Some(from)) = (to, from)
                    && !same_self(&to, &from)
                {
                    body = self.covariant_result(body, &to, &from, req.sig.span);
                }
                f.body = Some(body);
                items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, req.sig.span));
            }
            // a `{ get set }` requirement: the class's setter takes `&self` (`__ts_set_ref_x`)
            let mut settable: Vec<(String, String)> = pi.settable.iter().filter_map(|s| {
                let ty = reqs.iter().chain(renamed.iter()).find(|f| f.ident.name.as_str() == s.as_str()).and_then(|f| match &f.sig.decl.output {
                    r::FnRetTy::Ty(t) => Some(rustc_ast_pretty::pprust::ty_to_string(t)),
                    r::FnRetTy::Default(_) => None,
                })?;
                Some((s.clone(), ty))
            }).collect();
            settable.sort();
            let mut setter_src = String::new();
            for (s, ty) in &settable {
                // the nearest class of the chain with a setter body (an override's, else the
                // declaring class's computed setter or stored-field writer)
                let body_owner = up.iter().find(|y| self.hier_class(y).is_some_and(|h| h.bodies.contains(&format!("ts_set_{s}"))));
                let call = match body_owner {
                    Some(y) => format!("self.__{y}__ts_set_{s}(newValue)"),
                    None => format!("Self::ts_set_{s}(self, newValue)"),
                };
                setter_src.push_str(&format!(
                    "fn __ts_set_ref_{s}(&self, newValue: {ty}) {{ {call} }} fn ts_set_{s}(&mut self, newValue: {ty}) {{ {p}::__ts_set_ref_{s}(self, newValue) }} "
                ));
            }
            let statics = self.hier_static_reqs(x, &p);
            items.extend(statics.iter().cloned());
            let src = format!("impl{g} {p} for {x}{gp} {{ {setter_src} }}");
            if let Some(mut imp) = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop() {
                if let r::ItemKind::Impl(i) = &mut imp.kind {
                    let extra = std::mem::take(&mut i.items);
                    i.items = items;
                    i.items.extend(extra);
                }
                out.push(imp);
            }
            if self.clone_protos.contains(&p) {
                let meta = if self.existential_protos.contains(&p) { format!("fn __ts_meta_{p}(&self) -> ::std::rc::Rc<dyn __TsMeta_{p}> where Self: 'static {{ ::std::unreachable!() }}") } else { String::new() };
                let src = format!(
                    "impl{g} __TsClone_{p} for {x}{gp} {{ fn __ts_clone_{p}(&self) -> ::std::boxed::Box<dyn {p}> where Self: 'static {{ ::std::unreachable!() }} fn __ts_as_any_{p}(&self) -> &dyn ::std::any::Any where Self: 'static {{ self }} {meta} }}"
                );
                out.extend(crate::tokens::parse_items(&self.sess.psess, &src, sp));
            }
            if kind == ClassKind::Dispatch && !self.ix.class_protocols.contains(&p) {
                let mut items = ThinVec::new();
                for req in reqs.iter().chain(renamed.iter()) {
                    let mut f = req.clone();
                    f.body = Some(deref_forward_body(&self.rb, req, &p, req.sig.span));
                    items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, req.sig.span));
                }
                // (a type member through the reference's static class)
                items.extend(statics);
                let mut setter_src = String::new();
                for (s, ty) in &settable {
                    setter_src.push_str(&format!(
                        "fn __ts_set_ref_{s}(&self, newValue: {ty}) {{ {p}::__ts_set_ref_{s}(&**self, newValue) }} fn ts_set_{s}(&mut self, newValue: {ty}) {{ {p}::__ts_set_ref_{s}(&**self, newValue) }} "
                    ));
                }
                // (`__TsClone_P` comes from the blanket impl for `Clone` types)
                let src = format!("impl{g} {p} for ::std::rc::Rc<dyn {x}__Class{gp}> {{ {setter_src} }}");
                if let Some(mut imp) = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop() {
                    if let r::ItemKind::Impl(i) = &mut imp.kind {
                        let extra = std::mem::take(&mut i.items);
                        i.items = items;
                        i.items.extend(extra);
                    }
                    out.push(imp);
                }
            }
        }
        out
    }

    /// The static requirements of protocol `p` (`proto_static_reqs`) in class `x`'s conformance:
    /// each calls the class's type member with the class's metatype, through its slot
    /// (`C__Meta::kind(&X__Type)`, overridden by a subclass's `class var`) or its body, as
    /// `X.kind` does. A requirement whose type mentions `Self`, or one of a generic class, is
    /// reported.
    fn hier_static_reqs(&mut self, x: &str, p: &str) -> ThinVec<Box<r::AssocItem>> {
        let mut out = ThinVec::new();
        let Some(reqs) = self.proto_static_reqs.get(p).cloned() else { return out };
        let generic = !self.gp(x).1.is_empty();
        for req in reqs {
            let n = req.ident.name.to_string();
            let fsp = req.sig.span;
            let mut sig_text: String = req.sig.decl.inputs.iter().map(|q| rustc_ast_pretty::pprust::ty_to_string(&q.ty)).collect::<Vec<_>>().join(",");
            if let r::FnRetTy::Ty(t) = &req.sig.decl.output {
                sig_text.push_str(&rustc_ast_pretty::pprust::ty_to_string(t));
            }
            let mentions_self = sig_text.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| *w == "Self").count() > 0;
            let callee = if generic || mentions_self { None } else { self.meta_callee(x, &n, fsp) };
            // a stored `static let`/`static var` of the class or a superclass: `D.n`, as written
            if callee.is_none()
                && !generic
                && !mentions_self
                && req.sig.decl.inputs.is_empty()
                && req.sig.header.coroutine_marker.is_none()
                && let Some(d) = self.stored_static_of(x, super::expr::swift_method_name(&n))
                && let Some(hsp) = self.hier_class(x).map(|h| h.name_span)
            {
                let n = super::expr::swift_method_name(&n).to_string();
                let read = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::Ident(Ident { name: d, span: hsp }, vec![]), span: hsp }), Ident { name: n, span: hsp }), span: hsp };
                let v = self.expr(&read);
                let mut f = req.clone();
                f.generics.where_clause = Default::default();
                f.body = Some(self.rb.block_of_expr(v));
                out.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, fsp));
                continue;
            }
            let Some(callee) = callee else {
                // (reported once, at the class that adopts the protocol)
                let adopted_above = self.ix.hierarchy.superclass.get(x).is_some_and(|s| self.chain_protocols(s).iter().any(|q| q == p));
                if !adopted_above && let Some(hsp) = self.hier_class(x).map(|h| h.name_span) {
                    let what = if generic {
                        format!("a static requirement ('{n}') met by a generic class in a hierarchy")
                    } else if mentions_self {
                        format!("a static requirement whose type mentions 'Self' ('{n}') met by a class in a hierarchy")
                    } else {
                        format!("a static requirement ('{n}') met this way by a class in a hierarchy")
                    };
                    self.err(hsp, format!("'{x}' conforms to '{p}': {what} is not supported in rustyswift yet {IN_PROGRESS}"));
                }
                continue;
            };
            let mut f = req.clone();
            let mut args = thin_vec![self.rb.addr_of(false, self.rb.expr_ident(&format!("{x}__Type"), fsp), fsp)];
            for q in &f.sig.decl.inputs {
                if let r::PatKind::Ident(_, id, _) = &q.pat.kind {
                    args.push(self.rb.expr_ident(id.name.as_str(), fsp));
                }
            }
            let call = self.rb.call(callee, args, fsp);
            let call = if f.sig.header.coroutine_marker.is_some() { self.rb.await_(call, fsp) } else { call };
            f.generics.where_clause = Default::default();
            f.body = Some(self.rb.block_of_expr(call));
            out.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, fsp));
        }
        out
    }

    /// The class, `x` or a superclass, that declares a static property `n` that is not a type member.
    fn stored_static_of(&self, x: &str, n: &str) -> Option<String> {
        // (a computed one is a type member, `meta_callee`)
        std::iter::once(x.to_string())
            .chain(self.ix.hierarchy.ancestors(x))
            .find(|c| matches!(self.ix.type_members.get(c).and_then(|m| m.get(n)), Some(crate::index::MemberKind::StaticVar)))
    }

    /// The conformance of class `x` to a `static_protocol` `p`: `impl P for X`, and
    /// `impl P for dyn X__Class` for a class with subclasses; the protocol's blanket impl for
    /// `Rc<__T: P + ClassObject>` makes the references conform. `P` has generic or `async`
    /// requirements, so it is not a supertrait of the dispatch trait; each requirement calls,
    /// on the object, the member that dispatches it: its slot, its entry in `C__Ext` (renamed
    /// by `slot_alias`, so that the call is not ambiguous) or its body.
    fn hier_static_protocol_impls(&mut self, x: &str, kind: ClassKind, up: &[String], p: &str, sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        let Some(pi) = self.ix.protocols.get(p).cloned() else { return ThinVec::new() };
        // the nearest declaration of each requirement
        let mut wits: Vec<(Box<r::Fn>, String)> = vec![];
        for y in up {
            for (mut f, target) in self.hier_class(y).map(|h| h.static_wits.clone()).unwrap_or_default() {
                if wits.iter().any(|(w, _)| w.ident.name == f.ident.name) || !pi.is_witness(super::expr::swift_method_name(f.ident.name.as_str())) {
                    continue;
                }
                self.subst_fn(x, y, &mut f);
                wits.push((f, target));
            }
        }
        let mut items = ThinVec::new();
        // the nearest declaration of each associated type
        for y in up {
            for (q, a) in self.hier_class(y).map(|h| h.assoc_types.clone()).unwrap_or_default() {
                if q == p && !items.iter().any(|i: &Box<r::AssocItem>| i.kind.ident() == a.kind.ident()) {
                    items.push(a);
                }
            }
        }
        // one a library superclass gives (its `HierClass` has none): the superclass's
        if let Some(parent) = up.get(1)
            && let Some(pp) = self.hier_class(parent).map(|h| h.params_text.clone())
        {
            let mut names: Vec<String> = self.ix.owners_for(p).iter().filter_map(|q| self.protocol_info(q)).flat_map(|pi| pi.assoc_types.iter().cloned()).collect();
            names.sort();
            names.dedup();
            for a in names {
                if items.iter().any(|i: &Box<r::AssocItem>| i.kind.ident().is_some_and(|id| id.name.as_str() == a)) {
                    continue;
                }
                let src = format!("impl __X for __Y {{ type {a} = <{parent}{pp} as {p}>::{a}; }}");
                if let Some(imp) = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop()
                    && let r::ItemKind::Impl(i) = imp.kind
                {
                    items.extend(i.items);
                }
            }
        }
        for (req, target) in &wits {
            let mut f = req.clone();
            let this = self.rb.deref(self.rb.expr_ident("self", sp), sp);
            let mut args = ThinVec::new();
            for q in req.sig.decl.inputs.iter().skip(1) {
                if let r::PatKind::Ident(_, id, _) = &q.pat.kind {
                    args.push(self.rb.expr_ident(id.name.as_str(), sp));
                }
            }
            let mut call = self.rb.method(self.rb.paren(this, sp), target, sp, args, sp);
            if req.sig.header.coroutine_marker.is_some() {
                call = self.rb.await_(call, sp);
            }
            f.body = Some(self.rb.block_of_expr(call));
            items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, req.sig.span));
        }
        let (g, gp) = self.gp(x);
        let mut targets = vec![format!("{x}{gp}")];
        if kind == ClassKind::Dispatch {
            targets.push(format!("dyn {x}__Class{gp}"));
        }
        let mut out = ThinVec::new();
        for t in targets {
            let src = format!("impl{g} {p} for {t} {{}}");
            if let Some(mut imp) = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop() {
                if let r::ItemKind::Impl(i) = &mut imp.kind {
                    i.items = items.clone();
                }
                out.push(imp);
            }
        }
        out
    }

    /// `impl<__X: ?Sized + C__Class> C__Class for Rc<__X>`: a reference to a `C` (or to a
    /// subclass) is itself a `C__Class`, so `T: C` (`T: C__Class`) accepts `Rc<Dog>` and
    /// `Rc<dyn C__Class>` alike. Every slot forwards to the object.
    fn hier_rc_blanket(&mut self, c: &str, sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        let preds: Vec<String> = self
            .chain_protocols(c)
            .into_iter()
            .filter_map(|p| {
                if !self.ix.class_protocols.contains(&p) && !self.static_protocol(&p) {
                    Some(format!("::std::rc::Rc<__X>: {p}"))
                } else {
                    // (the companion supertrait of a class protocol with a generic requirement)
                    self.companion_supertrait(&p).then(|| format!("::std::rc::Rc<__X>: __TsDyn_{p}"))
                }
            })
            .collect();
        let wh = if preds.is_empty() { String::new() } else { format!(" where {}", preds.join(", ")) };
        let (g, p) = self.gp(c);
        let more = g.strip_prefix('<').and_then(|t| t.strip_suffix('>')).map(|t| format!(", {t}")).unwrap_or_default();
        let src = format!(
            "impl<__X: ?::std::marker::Sized + {c}__Class{p}{more}> {c}__Class{p} for ::std::rc::Rc<__X>{wh} {{ fn __f_{c}(&self) -> &{c}__Fields{p} {{ {c}__Class::__f_{c}(&**self) }} fn __self_{c}(&self) -> ::std::rc::Rc<dyn {c}__Class{p}> {{ {c}__Class::__self_{c}(&**self) }} {} }}",
            self.meta_accessor_impl(c, &format!("{c}__Class::__meta_{c}(&**self)"))
        );
        let Some(mut imp) = crate::tokens::parse_items(&self.sess.psess, &src, sp).pop() else { return ThinVec::new() };
        let slots = self.hier_class(c).map(|h| h.slots.clone()).unwrap_or_default();
        let mut items = ThinVec::new();
        for slot in slots {
            let mut f = slot.clone();
            f.body = Some(deref_forward_body(&self.rb, &slot, &format!("{c}__Class"), slot.sig.span));
            items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, slot.sig.span));
        }
        if let r::ItemKind::Impl(i) = &mut imp.kind {
            i.items.extend(items);
        }
        thin_vec![imp]
    }

    pub(super) fn hier_class(&self, c: &str) -> Option<&HierClass> {
        self.hier.iter().chain(self.hier_extern.iter()).find(|(n, _)| n == c).map(|(_, h)| h)
    }

    // ───────────────────────────────────────────── initializers

    /// A designated `init` of a class in a hierarchy: for a dispatch class, the part function
    /// `__part_<init>` and the constructor; for a leaf, the constructor.
    fn hier_designated_init(&mut self, m: &Item, init: &InitDecl) -> Vec<Box<r::Fn>> {
        let sp = self.sp(m.span);
        let Some(cname) = self.self_type_name() else { return vec![] };
        let info = self.ix.classes.get(&cname).cloned().unwrap_or_default();
        let dispatch = self.is_dispatch_class(&cname);
        let sup = self.ix.hierarchy.superclass.get(&cname).cloned();
        let name = crate::index::init_mangled(init);
        let Some(body) = init.body.as_ref() else { return vec![] };
        let bsp = self.sp(body.span);
        let throws = init.effects.throws.is_some();

        let super_at = body.stmts.iter().position(|s| super_init_call(s).is_some());
        match (&sup, super_at) {
            (Some(_), None) => {
                self.err_with_note(
                    init.kw_span,
                    "'super.init' isn't called on all paths before returning from initializer",
                    "call `super.init(…)` after this class's stored properties are set (it is implicit only when the superclass has a designated `init()` that cannot fail or throw)",
                );
                return vec![];
            }
            (None, Some(j)) => {
                self.err(body.stmts[j].span, format!("'super' members cannot be referenced in a root class ('{cname}' has no superclass)"));
                return vec![];
            }
            _ => {}
        }
        if let Some(j) = body.stmts.iter().position(|s| super::class::delegating_init(s).is_some()) {
            self.err_with_note(
                body.stmts[j].span,
                "initializer delegation ('self.init') is only allowed in a 'convenience' initializer",
                "mark this initializer `convenience`",
            );
        }

        self.push_generics(&init.generics);
        let generics = self.generics(&init.generics, vec![]);
        let mut params = ThinVec::new();
        let deref_names = self.lower_params(&init.params, &mut params);
        let fields: Vec<String> = info.props.iter().map(|p| p.name.clone()).collect();
        self.fns.push(FnCtx {
            throws,
            deref_names,
            borrow_params: super::item::borrow_param_names(&init.params),
            locals: init.params.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect(),
            vars: self.param_env(&init.params),
            init: Some(InitCtx { fields, failable: init.failable, throws }),
            class_init: Some((init.failable, throws)),
            fn_params: self.fn_param_names(&init.params),
            is_async: init.effects.is_async,
            ..Default::default()
        });
        let mut stmts = ThinVec::new();
        // phase 1: a local per stored property of this class
        for p in &info.props {
            let lsp = bsp.shrink_to_lo();
            let ty = p.ty.as_ref().map(|t| self.ty(t, TyPos::Other));
            let optional = p.ty.as_ref().is_some_and(|t| matches!(self.norm_cow(t).kind, TypeKind::Optional(_)));
            let def = match &p.default {
                Some(e) => Some(self.expr_expect(e, p.ty.as_ref())),
                None if optional && p.kind != PropKind::Let => Some(self.rb.expr_global(&["std", "option", "Option", "None"], lsp)),
                None => None,
            };
            let pat = self.rb.pat_ident(&format!("__self_{}", p.name), true, lsp);
            stmts.push(self.rb.local(pat, ty, def, None, lsp));
        }
        let k = super_at.unwrap_or_else(|| self.alloc_point(&body.stmts, &info));
        self.fcx().defers.push(super::DeferScope::default());
        for st in &body.stmts[..k] {
            self.stmt_into(st, &mut stmts);
            self.note_moved_param(st);
        }
        if self.fcx().defers.pop().is_some_and(|d| !d.blocks.is_empty()) {
            self.err(body.span, "`defer` in an initializer before all stored properties are set is not supported yet");
        }
        let asp = body.stmts.get(k).map_or(bsp.shrink_to_hi(), |s| self.sp(s.span).shrink_to_lo());

        // this level's fields, and the allocation
        let generic = self.ix.hierarchy.generics.contains_key(&cname);
        let own_lit = |this: &mut Self| -> Vec<(rustc_span::Ident, PExpr)> {
            let mut v: Vec<(rustc_span::Ident, PExpr)> = info.props.iter().map(|p| (this.rb.ident(&p.name, asp), this.field_init_value(p, asp))).collect();
            if generic && dispatch {
                v.push((this.rb.ident("__ts_params", asp), this.rb.expr_global(&["std", "marker", "PhantomData"], asp)));
            }
            v
        };
        let ancestors = self.root_first(&cname);
        let fparams = |this: &mut Self, n: usize| -> ThinVec<r::Param> {
            (0..n).map(|i| this.rb.param(this.rb.pat_ident(&format!("__f{i}"), false, asp), this.rb.ty_infer(asp), asp)).collect()
        };
        let fargs = |this: &mut Self, n: usize| -> ThinVec<PExpr> { (0..n).map(|i| this.rb.expr_ident(&format!("__f{i}"), asp)).collect() };
        // what the object's allocation is given: this level's fields after the ancestors'
        let level = if dispatch {
            let lit = own_lit(self);
            let fl = self.rb.struct_lit(self.rb.path(&[&format!("{cname}__Fields")], asp), lit, asp);
            let mut args = fargs(self, ancestors.len());
            args.push(fl);
            self.rb.call(self.rb.expr_ident("alloc_", asp), args, asp)
        } else {
            // a leaf allocates its storage
            let mut fs = vec![(self.rb.ident("__rustyswift_self", asp), self.rb.expr_ident("__this", asp))];
            for (i, a) in ancestors.iter().enumerate() {
                fs.push((self.rb.ident(&format!("__f_{a}"), asp), self.rb.expr_ident(&format!("__f{i}"), asp)));
            }
            fs.extend(own_lit(self));
            if generic {
                fs.push((self.rb.ident("__ts_params", asp), self.rb.expr_global(&["std", "marker", "PhantomData"], asp)));
            }
            let lit = self.rb.struct_lit(self.rb.path(&[&cname], asp), fs, asp);
            let param = self.rb.param(self.rb.pat_ident("__this", false, asp), self.rb.ty_infer(asp), asp);
            let clo = self.rb.closure(thin_vec![param], None, lit, true, asp);
            self.rb.call_global(&["rustyswift_rt", "alloc"], thin_vec![clo], asp)
        };
        let alloc = match (&sup, super_at) {
            (Some(sup), Some(j)) => {
                // `super.init(…)`: the superclass's part function, given a closure that adds this
                // level's fields
                let n = ancestors.len();
                let ps = fparams(self, n);
                let clo = self.rb.closure(ps, None, level, true, asp);
                let (call, try_kind, awaited) = super_init_call(&body.stmts[j]).expect("super.init");
                let csp = self.sp(call.span);
                let failable_target = match &call.kind {
                    ExprKind::Call(_, args) => self.ix.inits.get(sup).is_some_and(|v| v.iter().any(|f| f.failable && f.labels == args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect::<Vec<_>>())),
                    _ => false,
                };
                let mut call = call;
                if let ExprKind::Call(c, _) = &mut call.kind {
                    **c = Expr { kind: ExprKind::Ident(Ident { name: sup.clone(), span: c.span }, vec![]), span: c.span };
                }
                let call = if awaited { Expr { kind: ExprKind::Await(Box::new(call.clone())), span: call.span } } else { call };
                let call = match try_kind {
                    Some(k) => Expr { kind: ExprKind::Try(k, Box::new(call.clone())), span: call.span },
                    None => call.clone(),
                };
                let mut v = self.expr(&call);
                let mut p = PartCall { sup: sup.clone(), clo: Some(clo) };
                p.expr(&mut v);
                if p.clo.is_some() {
                    self.err(body.stmts[j].span, format!("this 'super.init' call is not supported in rustyswift yet {IN_PROGRESS}"));
                }
                if failable_target {
                    let pat = self.rb.pat_some(self.rb.pat_ident("__self_obj", false, csp), csp);
                    let none = self.rb.expr_global(&["std", "option", "Option", "None"], csp);
                    let none = if throws { self.ok(none) } else { none };
                    let ret_ = self.rb.ret(Some(none), csp);
                    let els = self.rb.block(thin_vec![self.rb.semi(ret_)], csp);
                    stmts.push(self.rb.local(pat, None, Some(v), Some(els), csp));
                } else {
                    stmts.push(self.rb.local(self.rb.pat_ident("__self_obj", false, csp), None, Some(v), None, csp));
                }
                k + 1
            }
            _ => {
                stmts.push(self.rb.local(self.rb.pat_ident("__self_obj", false, asp), None, Some(level), None, asp));
                k
            }
        };
        self.fcx().init = None;
        self.fcx().class_self = Some(ClassSelf::Strong("__self_obj".into()));
        if dispatch {
            self.fcx().hier_part = Some(cname.clone());
        }
        self.stmts_into(&body.stmts[alloc..], &mut stmts);
        let end = self.class_init_value(bsp.shrink_to_hi());
        stmts.push(self.rb.tail(end));
        self.fns.pop();
        self.generic_names.pop();
        let block = self.rb.block(stmts, bsp);
        let ksp = self.sp(init.kw_span);
        let wrap = |this: &mut Self, t: Box<r::Ty>| -> Box<r::Ty> {
            let t = if init.failable { this.rb.ty_global_generic(&["std", "option", "Option"], thin_vec![t], sp) } else { t };
            if throws { this.result_ty(t, &init.effects, sp) } else { t }
        };
        if !dispatch {
            let rc = self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![self.rb.ty_name("Self", sp)], sp);
            let ret = wrap(self, rc);
            let id = self.rb.ident(&name, ksp);
            return vec![self.rb.fn_(id, generics, params, Some(ret), Some(block), init.effects.is_async, sp)];
        }

        // the part function: `fn __part_init…<__S: C__Class, __F: FnOnce(A__Fields, …, C__Fields) -> Rc<__S>>(…, alloc_: __F)`
        let mut levels: Vec<String> = vec![];
        for a in &ancestors {
            let args = self.args_text(&cname, a, ksp);
            levels.push(format!("{a}__Fields{args}"));
        }
        let own = self.args_text(&cname, &cname, ksp);
        levels.push(format!("{cname}__Fields{own}"));
        let src = format!(
            "fn __g<__S: {cname}__Class{own}, __F: ::std::ops::FnOnce({}) -> ::std::rc::Rc<__S>>() {{}}",
            levels.join(", ")
        );
        let mut pg = generics.clone();
        if let Some(r::ItemKind::Fn(f)) = crate::tokens::parse_items(&self.sess.psess, &src, ksp).pop().map(|i| i.kind) {
            pg.params.extend(f.generics.params.iter().cloned());
        }
        let mut pparams = params.clone();
        pparams.push(self.rb.param(self.rb.pat_ident("alloc_", false, ksp), self.rb.ty_name("__F", ksp), ksp));
        let s_rc = self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![self.rb.ty_name("__S", sp)], sp);
        let pret = wrap(self, s_rc);
        let part_name = format!("__part_{name}");
        let part = self.rb.fn_(self.rb.ident(&part_name, ksp), pg, pparams, Some(pret), Some(block), init.effects.is_async, sp);

        // the constructor: `Self::__part_init…::<C, _>(…, |__f0, …| alloc(|__this| C { … }))`, upcast
        let n = ancestors.len() + 1;
        let mut fs = vec![(self.rb.ident("__rustyswift_self", ksp), self.rb.expr_ident("__this", ksp))];
        for (i, a) in ancestors.iter().chain(std::iter::once(&cname)).enumerate() {
            fs.push((self.rb.ident(&format!("__f_{a}"), ksp), self.rb.expr_ident(&format!("__f{i}"), ksp)));
        }
        let lit = self.rb.struct_lit(self.rb.path(&[&cname], ksp), fs, ksp);
        let this_p = self.rb.param(self.rb.pat_ident("__this", false, ksp), self.rb.ty_infer(ksp), ksp);
        let inner = self.rb.closure(thin_vec![this_p], None, lit, true, ksp);
        let alloc = self.rb.call_global(&["rustyswift_rt", "alloc"], thin_vec![inner], ksp);
        let ps: ThinVec<r::Param> = (0..n).map(|i| self.rb.param(self.rb.pat_ident(&format!("__f{i}"), false, ksp), self.rb.ty_infer(ksp), ksp)).collect();
        let clo = self.rb.closure(ps, None, alloc, true, ksp);
        let mut args: ThinVec<PExpr> = ThinVec::new();
        for p in &params {
            if let r::PatKind::Ident(_, id, _) = &p.pat.kind {
                args.push(self.rb.expr_ident(id.name.as_str(), ksp));
            }
        }
        args.push(clo);
        let mut path = self.rb.path(&["Self", &part_name], ksp);
        // (a generic initializer's own type parameters first: inferred)
        let mut targs: ThinVec<r::AngleBracketedArg> = generics
            .params
            .iter()
            .filter(|g| matches!(g.kind, r::GenericParamKind::Type { .. }))
            .map(|_| r::AngleBracketedArg::Arg(r::GenericArg::Type(self.rb.ty_infer(ksp))))
            .collect();
        targs.push(r::AngleBracketedArg::Arg(r::GenericArg::Type(self.own_ty(&cname, &cname, ksp))));
        targs.push(r::AngleBracketedArg::Arg(r::GenericArg::Type(self.rb.ty_infer(ksp))));
        path.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: ksp, args: targs })));
        let mut v = self.rb.call(self.rb.expr_path(path), args, ksp);
        if init.effects.is_async {
            v = self.rb.await_(v, ksp);
        }
        // `Rc<C>` → `Rc<dyn C__Class>`, inside `Option` / `Result`
        let dt = self.dispatch_ty(&cname, ksp);
        let up = |this: &mut Self, v: PExpr| -> PExpr {
            let o = this.rb.param(this.rb.pat_ident("__o", false, ksp), this.rb.ty_infer(ksp), ksp);
            let body = this.rb.block_expr(this.rb.block_of_expr(this.rb.expr_ident("__o", ksp)), None);
            let clo = this.rb.closure(thin_vec![o], Some(dt.clone()), body, false, ksp);
            this.rb.method(v, "map", ksp, thin_vec![clo], ksp)
        };
        let v = match (init.failable, throws) {
            (false, false) => v,
            (true, false) | (false, true) => up(self, v),
            (true, true) => {
                let o = self.rb.param(self.rb.pat_ident("__r", false, ksp), self.rb.ty_infer(ksp), ksp);
                let inner = up(self, self.rb.expr_ident("__r", ksp));
                let clo = self.rb.closure(thin_vec![o], None, inner, false, ksp);
                self.rb.method(v, "map", ksp, thin_vec![clo], ksp)
            }
        };
        let ret = wrap(self, self.dispatch_ty(&cname, sp));
        let mut cparams = params;
        for p in cparams.iter_mut() {
            // the constructor only passes its parameters on
            if let r::PatKind::Ident(r::BindingMode(_, m), _, _) = &mut p.pat.kind {
                *m = r::Mutability::Not;
            }
        }
        let ctor = self.rb.fn_(self.rb.ident(&name, ksp), generics, cparams, Some(ret), Some(self.rb.block_of_expr(v)), init.effects.is_async, sp);
        vec![part, ctor]
    }

    /// The value a stored property's field starts with: `Field::new(__self_p)`, ….
    fn field_init_value(&mut self, p: &crate::index::ClassProp, sp: rustc_span::Span) -> PExpr {
        let local = self.rb.expr_ident(&format!("__self_{}", p.name), sp);
        let field = |this: &mut Self, v: PExpr| this.rb.call_global(&["rustyswift_rt", "Field", "new"], thin_vec![v], sp);
        match p.kind {
            PropKind::Let => local,
            PropKind::Var => field(self, local),
            PropKind::Weak => {
                let w = self.rb.call_global(&["rustyswift_rt", "WeakRef", "from_optional"], thin_vec![local], sp);
                field(self, w)
            }
            PropKind::UnownedLet => self.rb.call_global(&["rustyswift_rt", "Unowned", "from"], thin_vec![local], sp),
            PropKind::UnownedVar => {
                let u = self.rb.call_global(&["rustyswift_rt", "Unowned", "from"], thin_vec![local], sp);
                field(self, u)
            }
        }
    }
}

/// `super.init(…)` (or `try super.init(…)`, `await super.init(…)`) as a statement: the call
/// (whose callee the caller replaces with the superclass's name), its `try` and whether it is
/// awaited.
fn super_init_call(s: &Stmt) -> Option<(Expr, Option<TryKind>, bool)> {
    let StmtKind::Expr(e) = &s.kind else { return None };
    let mut inner = e;
    let mut k = None;
    let mut awaited = false;
    loop {
        match &inner.kind {
            ExprKind::Try(t, i) => {
                k = Some(*t);
                inner = i;
            }
            ExprKind::Await(i) => {
                awaited = true;
                inner = i;
            }
            _ => break,
        }
    }
    let ExprKind::Call(c, args) = &inner.kind else { return None };
    let ExprKind::Member(b, n) = &c.kind else { return None };
    if !matches!(b.kind, ExprKind::Super) || n.name != "init" {
        return None;
    }
    Some((Expr { kind: ExprKind::Call(Box::new(Expr { kind: ExprKind::SelfType, span: c.span }), args.clone()), span: inner.span }, k, awaited))
}

/// Replaces the type parameters named in `map` (`T` → `i64`).
pub(super) struct TySubst {
    pub(super) map: HashMap<String, Box<r::Ty>>,
}

impl r::mut_visit::MutVisitor for TySubst {
    fn visit_ty(&mut self, t: &mut r::Ty) {
        if let r::TyKind::Path(None, p) = &t.kind
            && p.segments.len() == 1
            && p.segments[0].args.is_none()
            && let Some(n) = self.map.get(p.segments[0].ident.name.as_str())
        {
            *t = (**n).clone();
            return;
        }
        r::mut_visit::walk_ty(self, t);
    }
}

/// Renames the outermost method call of a lowered `self.m(…)` to the body `__Owner__m`.
struct SuperRename {
    owner: String,
    done: bool,
}

impl SuperRename {
    fn expr(&mut self, e: &mut r::Expr) {
        match &mut e.kind {
            r::ExprKind::MethodCall(mc) => {
                mc.seg.ident = rustc_span::Ident::from_str_and_span(&format!("__{}__{}", self.owner, mc.seg.ident.name), mc.seg.ident.span);
                self.done = true;
            }
            r::ExprKind::Paren(i) | r::ExprKind::Try(i) | r::ExprKind::Await(i, _) => self.expr(i),
            _ => {}
        }
    }
}

/// Renames every call of a property's accessors (`p()`, `ts_set_p(v)`) to the superclass's
/// bodies (`__Owner__p`, `__Owner__ts_set_p`), for `super.p = v`.
struct AccessorRename {
    owner: String,
    names: [String; 2],
    done: bool,
}

impl r::mut_visit::MutVisitor for AccessorRename {
    fn visit_expr(&mut self, e: &mut r::Expr) {
        if let r::ExprKind::MethodCall(mc) = &mut e.kind
            && self.names.iter().any(|n| mc.seg.ident.name.as_str() == n)
        {
            mc.seg.ident = rustc_span::Ident::from_str_and_span(&format!("__{}__{}", self.owner, mc.seg.ident.name), mc.seg.ident.span);
            self.done = true;
        }
        r::mut_visit::walk_expr(self, e);
    }
}

/// Turns the lowered constructor call `Sup::init…(args)` of a `super.init(args)` into the part
/// function call `Sup::__part_init…(args, closure)`.
struct PartCall {
    sup: String,
    clo: Option<PExpr>,
}

impl PartCall {
    fn expr(&mut self, e: &mut r::Expr) {
        if self.clo.is_none() {
            return;
        }
        match &mut e.kind {
            r::ExprKind::Call(f, args) => {
                if let r::ExprKind::Path(None, p) = &mut f.kind
                    && p.segments.len() >= 2
                    && p.segments[p.segments.len() - 2].ident.name.as_str() == self.sup
                    && p.segments.last().is_some_and(|s| s.ident.name.as_str().starts_with("init"))
                {
                    let last = p.segments.last_mut().expect("seg");
                    last.ident = rustc_span::Ident::from_str_and_span(&format!("__part_{}", last.ident.name), last.ident.span);
                    args.push(self.clo.take().expect("closure"));
                    return;
                }
                for a in args.iter_mut() {
                    self.expr(a);
                }
            }
            r::ExprKind::Paren(i) | r::ExprKind::Try(i) | r::ExprKind::Await(i, _) => self.expr(i),
            r::ExprKind::MethodCall(mc) => self.expr(&mut mc.receiver),
            r::ExprKind::Match(s, _, _) => self.expr(s),
            r::ExprKind::Block(b, _) => {
                for st in b.stmts.iter_mut() {
                    match &mut st.kind {
                        r::StmtKind::Expr(x) | r::StmtKind::Semi(x) => self.expr(x),
                        r::StmtKind::Let(l) => {
                            if let r::LocalKind::Init(x) | r::LocalKind::InitElse(x, _) = &mut l.kind {
                                self.expr(x);
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
}

/// Moves each `where` predicate of the form `T: P`, for a parameter `T`, onto the parameter's
/// bounds. False (nothing moved) when another kind of predicate is left.
fn merge_where_into_params(g: &mut r::Generics) -> bool {
    let simple = |w: &r::WherePredicate| -> Option<(String, r::GenericBounds)> {
        let r::WherePredicateKind::BoundPredicate(b) = &w.kind else { return None };
        let r::TyKind::Path(None, p) = &b.bounded_ty.kind else { return None };
        let [seg] = p.segments.as_slice() else { return None };
        (b.bound_generic_params.is_empty() && seg.args.is_none()).then(|| (seg.ident.name.to_string(), b.bounds.clone()))
    };
    let preds: Vec<Option<(String, r::GenericBounds)>> = g.where_clause.predicates.iter().map(simple).collect();
    if preds.iter().any(|p| p.as_ref().is_none_or(|(n, _)| !g.params.iter().any(|q| q.ident.name.as_str() == n))) {
        return false;
    }
    for (n, bounds) in preds.into_iter().flatten() {
        if let Some(q) = g.params.iter_mut().find(|q| q.ident.name.as_str() == n) {
            q.bounds.extend(bounds);
        }
    }
    g.where_clause.predicates.clear();
    g.where_clause.has_where_token = false;
    true
}

/// A class's lowered generics as source text: the impl header (`<T: ::std::clone::Clone +
/// 'static>`) and the arguments (`<T>`); both empty for no parameters.
fn generics_texts(g: &r::Generics) -> (String, String) {
    if g.params.is_empty() {
        return (String::new(), String::new());
    }
    let header: Vec<String> = g
        .params
        .iter()
        .map(|p| if p.bounds.is_empty() { p.ident.to_string() } else { format!("{}: {}", p.ident, rustc_ast_pretty::pprust::bounds_to_string(&p.bounds)) })
        .collect();
    let names: Vec<String> = g.params.iter().map(|p| p.ident.to_string()).collect();
    (format!("<{}>", header.join(", ")), format!("<{}>", names.join(", ")))
}
