//! Classes: Swift reference types on `Rc` (issue #59). See `docs/design/classes.md`.
//!
//! A `class C` lowers to a storage struct `C` (first field `__rustyswift_self`, a weak pointer to
//! the object itself) and the Swift type `C` is `::std::rc::Rc<C>`. A `let` property is a plain
//! field, a `var` property a `::rustyswift_rt::Field` (a cell with Swift's dynamic exclusivity
//! checks). Methods take `&self` (the storage); `self` used as a value is a new strong
//! reference. Initializers run Swift's two phases: phase 1 assigns locals, then the object is
//! allocated, then phase 2 may use `self`.
//!
//! The rest of the lowering reaches this module through small hooks: property reads
//! (`member`), assignments, mutating calls and `inout` arguments on properties (each a
//! `Field::modify` access), `self`, capture lists, identity operators and types.

use crate::fx::HashSet;

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::ast::*;

use super::item::{FnKind, is_operator_name};
use super::ty::TyPos;
use super::{ClassSelf, FnCtx, InitCtx, Lcx};
use crate::index::{ClassProp, PropKind, type_head_name};
use crate::rb::PExpr;

fn mk(kind: ExprKind, span: rustyswift_syntax::Span) -> Expr {
    Expr { kind, span }
}

/// A place rooted at a class's stored property: `obj.p`, `obj.p.x`, `obj.p[i]`.
pub struct ClassRoot {
    /// the receiver of the property (`obj`; `self` for an implicit member)
    pub base: Expr,
    pub name: Ident,
    pub class: String,
    pub prop: ClassProp,
}

/// Rust methods that return a shared borrow into their receiver. On a class's `var` property of a
/// Rust type they run on a copy of the property, since the borrow cannot outlive the access
/// (#444). Methods that borrow mutably (`entry`, `iter_mut`, `drain`) are not here: on a copy
/// they would change the copy.
const RUST_BORROWING_METHODS: &[&str] = &[
    "get", "get_key_value", "first", "last", "front", "back", "peek", "iter", "keys", "values", "range", "as_ref", "as_str",
    "as_slice", "as_path", "as_deref", "as_bytes", "to_str", "borrow", "lock", "read", "chars", "bytes", "lines", "split",
    "first_key_value", "last_key_value", "file_name", "extension", "parent",
];

impl<'a> Lcx<'a> {
    /// `impl Debug for C`: a struct or enum holding a class reference derives `Debug`, and
    /// `Rc<C>: Debug` needs `C: Debug`. It writes what `print` shows (`main.C` or `description`).
    pub(super) fn class_debug_impl(&mut self, g: &r::Generics, self_ty: &Box<r::Ty>, sp: rustc_span::Span) -> Box<r::Item> {
        let fmt_ty = self.rb.ty_path(self.rb.global_path(&["std", "fmt", "Formatter"], sp));
        let f_param = self.rb.param(self.rb.pat_ident("__f", false, sp), self.rb.ty_ref(true, fmt_ty, sp), sp);
        let desc = self.rb.call_global(&["rustyswift_rt", "Class", "ts_description"], thin_vec![self.rb.expr_ident("self", sp)], sp);
        let r_ = self.rb.addr_of(false, desc, sp);
        let body = self.rb.call_global(&["std", "fmt", "Formatter", "write_str"], thin_vec![self.rb.expr_ident("__f", sp), r_], sp);
        let ret = self.rb.ty_path(self.rb.global_path(&["std", "fmt", "Result"], sp));
        let f = self.rb.fn_(
            self.rb.ident("fmt", sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            thin_vec![self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), sp), f_param],
            Some(ret),
            Some(self.rb.block_of_expr(body)),
            false,
            sp,
        );
        let path = self.rb.global_path(&["std", "fmt", "Debug"], sp);
        self.rb.impl_(g.clone(), Some(path), self_ty.clone(), thin_vec![self.rb.assoc(r::AssocItemKind::Fn(f), false, sp)], sp)
    }

    // ───────────────────────────────────────────── queries

    pub fn is_class(&self, n: &str) -> bool {
        self.ix.classes.contains_key(n)
    }

    /// The reference type of class `n`: `Arc` for a `Sendable` class (`sendable.rs`), else `Rc`.
    pub fn class_ref_path(&self, n: &str) -> &'static [&'static str] {
        if self.is_sendable_class(n) { &["std", "sync", "Arc"] } else { &["std", "rc", "Rc"] }
    }

    /// The class a value of type `t` refers to (`C`, `C<Int>`).
    pub fn class_of_type(&self, t: &Type) -> Option<String> {
        match &self.norm_cow(t).kind {
            TypeKind::Path(segs) if segs.len() == 1 && self.is_class(&segs[0].name.name) && !self.is_generic_name(&segs[0].name.name) => {
                Some(segs[0].name.name.clone())
            }
            _ => None,
        }
    }

    /// The class a value of a generic parameter `T: Animal` refers to (`Animal`, a class with
    /// subclasses): its stored properties are reached through the dispatch trait.
    pub fn generic_class_of(&self, e: &Expr) -> Option<String> {
        let t = self.type_of(e)?;
        let TypeKind::Path(segs) = &self.norm_cow(&t).kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        if !self.is_generic_name(&seg.name.name) {
            return None;
        }
        self.generic_protocols(&seg.name.name).into_iter().find(|c| self.is_dispatch_class(c))
    }

    pub fn class_of_expr(&self, e: &Expr) -> Option<String> {
        self.type_of(e).and_then(|t| self.class_of_type(&t))
    }

    /// Is `t` an optional class reference (`C?`)?
    fn optional_class(&self, t: &Type) -> bool {
        matches!(&self.norm_cow(t).kind, TypeKind::Optional(i) if self.class_of_type(i).is_some() || self.is_class_existential(i))
    }

    /// Is a value of type `t` a class reference: a class, a class existential, an optional of
    /// one, or a tuple with one (a `Dictionary` element)?
    pub fn is_class_ref(&self, t: &Type) -> bool {
        let t = self.norm_cow(t);
        match &t.kind {
            TypeKind::Optional(i) => self.is_class_ref(i),
            TypeKind::Tuple(ts, _) => ts.iter().any(|t| self.is_class_ref(t)),
            _ => self.class_of_type(&t).is_some() || self.is_class_existential(&t),
        }
    }

    /// `any P` / `P` for a class-constrained protocol `P`, or `AnyObject`.
    pub fn is_class_existential(&self, t: &Type) -> bool {
        match &t.kind {
            TypeKind::Any(ps) if ps.len() == 1 => self.is_class_existential(&ps[0]),
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = &segs[0].name.name;
                n == "AnyObject" && !self.ix.types.contains(n) || self.ix.class_protocols.contains(n)
            }
            _ => false,
        }
    }

    /// A class-constrained protocol that refines `Sendable` (`protocol P: AnyObject, Sendable`):
    /// every class that conforms is a `Sendable` class (an `Arc`), so `any P` is `Arc<dyn P>`.
    pub fn is_arc_class_protocol(&self, n: &str) -> bool {
        self.ix.class_protocols.contains(n) && super::sendable::conforms_sendable(self.ix, n)
    }

    /// `any P` (or `P`) for a protocol `P` that `is_arc_class_protocol`.
    pub fn is_arc_existential(&self, t: &Type) -> bool {
        match &self.norm_cow(t).kind {
            TypeKind::Any(ps) if ps.len() == 1 => self.is_arc_existential(&ps[0]),
            TypeKind::Path(segs) if segs.len() == 1 => self.is_arc_class_protocol(&segs[0].name.name),
            _ => false,
        }
    }

    /// `any P` (or `P`) for a crate protocol `P` that is not class-constrained: `P`.
    pub(super) fn plain_existential(&self, t: &Type) -> Option<String> {
        let t = self.norm_cow(t);
        let inner = match &t.kind {
            TypeKind::Any(ps) if ps.len() == 1 => &ps[0],
            _ => &t,
        };
        let TypeKind::Path(segs) = &inner.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let n = &seg.name.name;
        (self.ix.protocols.contains_key(n) && !self.ix.class_protocols.contains(n) && !self.is_class(n) && !self.ix.external.contains(n) && !self.is_generic_name(n)).then(|| n.clone())
    }

    /// The hidden `__ts_object` of each protocol that an `as?` / `as!` / `is` casts from to a
    /// class (#392): `None` by default; the class object itself in the impls for class
    /// references (`impl<__T: P + Class> P for Rc<__T>`, whose `?Sized` goes, since a `Class` is
    /// sized, and `impl P for Rc<dyn C__Class>`).
    pub fn object_cast_impls(&mut self, items: &mut ThinVec<Box<r::Item>>, sp: rustc_span::Span) {
        if self.object_cast_protos.is_empty() {
            return;
        }
        let ret = "::std::option::Option<::std::rc::Rc<dyn ::rustyswift_rt::ClassObject>>";
        let parse_fn = |this: &Self, body: &str| -> Option<Box<r::AssocItem>> {
            let src = format!("trait __T {{ fn __ts_object(&self) -> {ret} {{ {body} }} }}");
            match crate::tokens::parse_items(&this.sess.psess, &src, sp).pop().map(|i| i.kind) {
                Some(r::ItemKind::Trait(t)) => t.items.into_iter().next(),
                _ => None,
            }
        };
        let default = parse_fn(self, "::std::option::Option::None");
        let object = parse_fn(self, "::std::option::Option::Some(::std::rc::Rc::clone(self) as ::std::rc::Rc<dyn ::rustyswift_rt::ClassObject>)");
        // a program with `Sendable` classes (`Arc<C>`, `sendable.rs`): `__ts_send_object` too,
        // the `Arc` boxed, for `ts_downcast_send_object`
        let send = !self.sendable_classes.is_empty();
        let send_fn = |this: &Self, body: &str| -> Option<Box<r::AssocItem>> {
            let src = format!("trait __T {{ fn __ts_send_object(&self) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> {{ {body} }} }}");
            match crate::tokens::parse_items(&this.sess.psess, &src, sp).pop().map(|i| i.kind) {
                Some(r::ItemKind::Trait(t)) => t.items.into_iter().next(),
                _ => None,
            }
        };
        let send_default = if send { send_fn(self, "::std::option::Option::None") } else { None };
        let send_object = if send { send_fn(self, "::std::option::Option::Some(::std::boxed::Box::new(::std::sync::Arc::clone(self)))") } else { None };
        for it in items.iter_mut() {
            match &mut it.kind {
                r::ItemKind::Trait(t) if self.object_cast_protos.contains(t.ident.name.as_str()) => {
                    t.items.extend(default.clone());
                    t.items.extend(send_default.clone());
                }
                r::ItemKind::Impl(im) => {
                    let Some(tr) = &im.of_trait else { continue };
                    let Some(tname) = tr.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
                    if !self.object_cast_protos.contains(&tname) {
                        continue;
                    }
                    let r::TyKind::Path(_, p) = &im.self_ty.kind else { continue };
                    let rc = p.segments.len() >= 2 && p.segments.last().is_some_and(|s| s.ident.name.as_str() == "Rc") && p.segments.iter().any(|s| s.ident.name.as_str() == "rc");
                    let arc = send && p.segments.len() >= 2 && p.segments.last().is_some_and(|s| s.ident.name.as_str() == "Arc") && p.segments.iter().any(|s| s.ident.name.as_str() == "sync");
                    if arc {
                        im.items.extend(send_object.clone());
                        continue;
                    }
                    if !rc {
                        continue;
                    }
                    for gp in im.generics.params.iter_mut() {
                        gp.bounds.retain(|b| !matches!(b, r::GenericBound::Trait(t) if matches!(t.modifiers.polarity, r::BoundPolarity::Maybe(_))));
                    }
                    im.items.extend(object.clone());
                }
                _ => {}
            }
        }
    }

    /// The crate-local traits of operators on classes (`operator_fn`): `__TsOp_add<R>` with
    /// `add(self, R) -> Output`, `__TsOp_add_assign<R>`, `__TsOp_neg`, and `__TsOp_lt<R>` for a
    /// `<` outside `Comparable`. A use of the operator calls the trait's method
    /// (`class_operator_call`), which picks the overload by the operand types.
    pub fn class_op_trait_items(&mut self, sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        use crate::lower::item::OpKind;
        let mut src = String::new();
        for (m, kind) in &self.class_op_traits {
            let body = match kind {
                OpKind::Prefix => format!("{{ type Output; fn {m}(self) -> Self::Output; }}"),
                OpKind::Compound => format!("<__R> {{ fn {m}(&mut self, rhs: __R); }}"),
                OpKind::Lt => format!("<__R> {{ fn {m}(self, rhs: __R) -> bool; }}"),
                _ => format!("<__R> {{ type Output; fn {m}(self, rhs: __R) -> Self::Output; }}"),
            };
            src.push_str(&format!("#[doc(hidden)] #[allow(non_camel_case_types)] pub trait __TsOp_{m}{body}\n"));
        }
        if src.is_empty() {
            return ThinVec::new();
        }
        crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect()
    }

    /// A call of a method returning `Self` (or `Self?`) that a superclass of the receiver's
    /// class `X` introduced: its Rust result is the superclass's object, so it is downcast to
    /// `X`, the type Swift gives it (`let t: Tri = Tri.make()`, `sub.copy().subOnly()`).
    /// The downcast cannot fail: the object is of the receiver's class or a subclass.
    pub fn covariant_self_result(&mut self, e: &Expr, v: PExpr) -> (PExpr, bool) {
        if self.ix.hierarchy.superclass.is_empty() {
            return (v, false);
        }
        let ExprKind::Call(callee, args) = &e.kind else { return (v, false) };
        // (`copy()` in a method: the call on `self`)
        let name = match &callee.kind {
            ExprKind::Member(_, name) | ExprKind::Ident(name, _) => name,
            _ => return (v, false),
        };
        let Some(t) = self.type_of(e).map(|t| self.norm_ty(&t)) else { return (v, false) };
        // (the class, whatever optional the context's `try?` or the method's `Self?` adds)
        let ty = match &t.kind {
            TypeKind::Optional(w) => (**w).clone(),
            _ => t.clone(),
        };
        let Some(x) = self.class_of_type(&ty) else { return (v, false) };
        if self.is_sendable_class(&x) || !self.ix.hierarchy.superclass.contains_key(&x) {
            return (v, false);
        }
        let Some(f) = self.method_on(&x, &name.name, args) else { return (v, false) };
        let optional = match f.ret.as_ref().map(|r| &r.kind) {
            Some(TypeKind::SelfType) => false,
            Some(TypeKind::Optional(w)) if matches!(w.kind, TypeKind::SelfType) => true,
            _ => return (v, false),
        };
        if f.rethrows {
            return (v, false);
        }
        // a throwing one's value is still a `Result` outside a `try` that unwraps each call
        let result = f.throws && !self.in_known_try();
        // the class whose declaration the Rust method's result type comes from: the topmost
        // declarer of the chain (a class's own method returns its own object)
        let intro = std::iter::once(x.clone()).chain(self.ix.hierarchy.ancestors(&x)).filter(|c| self.declares_method(c, &f.base)).last();
        if intro.is_none_or(|c| c == x) {
            return (v, false);
        }
        let sp = v.span;
        let (func, target) = if self.is_dispatch_class(&x) {
            let Some(t) = self.dispatch_cast_ty(&x, &ty, sp) else { return (v, false) };
            ("ts_downcast_dyn", t)
        } else {
            ("ts_downcast", self.class_target_ty(&ty, "cast", ty.span))
        };
        let cast = |this: &mut Self, o: PExpr| -> PExpr {
            let mut path = this.rb.global_path(&["rustyswift_rt", func], sp);
            path.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
                span: sp,
                args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(target.clone())), r::AngleBracketedArg::Arg(r::GenericArg::Type(this.rb.ty_infer(sp)))],
            })));
            let d = this.rb.call(this.rb.expr_path(path), thin_vec![this.rb.addr_of(false, o, sp)], sp);
            this.rb.method(d, "unwrap", sp, ThinVec::new(), sp)
        };
        // `v.map(|__o| downcast(&__o).unwrap())` for an optional, the same for a `Result`
        let map = |this: &mut Self, v: PExpr, x: &str, body: &dyn Fn(&mut Self, PExpr) -> PExpr| -> PExpr {
            let p = this.rb.param(this.rb.pat_ident(x, false, sp), this.rb.ty_infer(sp), sp);
            let b = body(this, this.rb.expr_ident(x, sp));
            let clo = this.rb.closure(thin_vec![p], None, b, false, sp);
            this.rb.method(v, "map", sp, thin_vec![clo], sp)
        };
        let value = |this: &mut Self, v: PExpr| -> PExpr { if optional { map(this, v, "__o", &cast) } else { cast(this, v) } };
        (if result { map(self, v, "__r", &value) } else { value(self, v) }, true)
    }

    /// `ts_downcast_object::<C>(object)` (`Option<Rc<C>>`), or `ts_downcast_dyn_object::<dyn
    /// C__Class<…>>(object)` for a class with subclasses, of an `Option<Rc<dyn ClassObject>>`.
    pub fn object_downcast(&mut self, object: PExpr, target: &str, ty: &Type, sp: rustc_span::Span) -> PExpr {
        let (f, t) = if self.is_dispatch_class(target) {
            let Some(t) = self.dispatch_cast_ty(target, ty, sp) else {
                return self.rb.err_expr(sp);
            };
            ("ts_downcast_dyn_object", t)
        } else if self.is_sendable_class(target) {
            // a `Sendable` object thrown (a `SharedObject` in the `ClassError`)
            ("ts_downcast_shared_object", self.class_target_ty(ty, "shared cast", ty.span))
        } else {
            ("ts_downcast_object", self.class_target_ty(ty, "cast", ty.span))
        };
        let mut path = self.rb.global_path(&["rustyswift_rt", f], sp);
        path.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: sp, args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(t))] })));
        self.rb.call(self.rb.expr_path(path), thin_vec![object], sp)
    }

    /// `any Error` (or `Error`): an untyped error value, a `Box<dyn Error>`.
    pub fn is_error_existential(&self, t: &Type) -> bool {
        // (`Error` normalizes to `any Error`)
        let t = self.norm_cow(t);
        let error = |t: &Type| matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Error");
        !self.ix.types.contains("Error") && matches!(&t.kind, TypeKind::Any(ps) if matches!(ps.as_slice(), [p] if error(p)))
    }

    /// A thrown class object as an untyped error: `ClassError(v as Rc<dyn ClassObject>)`, which
    /// `From` boxes (`Rc<C>` cannot implement `Error` itself).
    pub fn class_error_value(&mut self, e: &Expr, v: PExpr, sp: rustc_span::Span) -> PExpr {
        let Some(c) = self.type_of(e).and_then(|t| self.class_of_type(&t)) else {
            return v;
        };
        // (a `Sendable` object in a `SharedObject`)
        let v = if self.is_sendable_class(&c) { self.rb.call_global(&["rustyswift_rt", "ts_share"], thin_vec![v], sp) } else { v };
        let b = self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "ClassObject"], sp), false);
        let t = self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![self.rb.ty_dyn(thin_vec![b], sp)], sp);
        let c = self.rb.cast(self.rb.paren(v, sp), t, sp);
        self.rb.call_global(&["rustyswift_rt", "ClassError"], thin_vec![c], sp)
    }

    /// The Swift module name classes print with (`module.Class`): the crate name.
    pub fn module_name(&self) -> String {
        let n = self.sess.opts.crate_name.clone().unwrap_or_default();
        let valid = n.chars().next().is_some_and(|c| c.is_alphabetic() || c == '_') && n.chars().all(|c| c.is_alphanumeric() || c == '_');
        if valid { n } else { "main".into() }
    }

    /// How `self` is reached here, when it is a class object.
    pub fn class_self(&self) -> Option<ClassSelf> {
        let f = self.fns.last()?;
        if let Some(c) = &f.class_self {
            return Some(c.clone());
        }
        if f.self_ref && f.init.is_none() && self.self_types.last().is_some_and(|n| self.is_class(n)) {
            return Some(ClassSelf::Strong("self".into()));
        }
        None
    }

    /// Inside phase 1 of a class `init` (before the object exists).
    fn in_class_phase1(&self) -> bool {
        self.fns.last().is_some_and(|f| f.class_init.is_some() && f.init.is_some())
    }

    /// `base.name` / an implicit member, split into (base, name).
    fn as_member(&self, e: &Expr) -> Option<(Expr, Ident)> {
        match &e.kind {
            // a variable an escaping closure shares is a property of its box (`boxes.rs`)
            ExprKind::Ident(id, g) if g.is_empty() && self.boxed_var(&id.name).is_some() => {
                let ExprKind::Member(b, n) = self.box_member(id).kind else { unreachable!() };
                Some((*b, n))
            }
            // a global cell is a property of the globals (#220)
            ExprKind::Ident(id, g) if g.is_empty() && (self.global_cell(&id.name).is_some() || self.qualified_extern_cell(id)) => {
                let ExprKind::Member(b, n) = self.cell_member(id).kind else { unreachable!() };
                Some((*b, n))
            }
            // a `static var` (`Config.count`, `Self.count`) is a global cell (#241)
            ExprKind::Member(b, n)
                if let Some(t) = self.type_ref_of(b)
                    && let Some(field) = self.static_cell(&self.type_ref_name(&t), &n.name) =>
            {
                let ExprKind::Member(b, n) = self.cell_member(&Ident { name: field, span: n.span }).kind else { unreachable!() };
                Some((*b, n))
            }
            // an implicit `count` in a member of the type (or of a subclass: the superclass's)
            ExprKind::Ident(id, g)
                if g.is_empty()
                    && self.implicit_member_of(id) == Some(crate::index::MemberKind::StaticVar)
                    && let Some(field) = self
                        .self_type_name()
                        .and_then(|t| std::iter::once(t.clone()).chain(self.ix.hierarchy.ancestors(&t)).find_map(|a| self.static_cell(&a, &id.name))) =>
            {
                let ExprKind::Member(b, n) = self.cell_member(&Ident { name: field, span: id.span }).kind else { unreachable!() };
                Some((*b, n))
            }
            ExprKind::Member(b, n) if self.type_ref_of(b).is_none() => Some(((**b).clone(), n.clone())),
            ExprKind::Ident(id, g) if g.is_empty() && self.implicit_member_of(id) == Some(crate::index::MemberKind::Field) => {
                Some((mk(ExprKind::SelfValue, id.span.shrink_to_lo()), id.clone()))
            }
            _ => None,
        }
    }

    /// `base.name` is a stored property of a class: (class, property).
    pub fn class_prop_of(&self, base: &Expr, name: &str) -> Option<(String, ClassProp)> {
        if super::globals::is_cell_marker(base) {
            return self.global_cells.get(name).map(|p| (String::new(), p.clone()));
        }
        if super::boxes::is_box_marker(base) {
            let ty = self.boxed_var(name)?.clone();
            let prop = ClassProp { name: name.to_string(), kind: PropKind::Var, ty, default: None, span: base.span };
            return Some((super::boxes::BOX_CLASS.to_string(), prop));
        }
        if matches!(base.kind, ExprKind::SelfValue) && self.fns.last().is_some_and(|f| f.init.is_some()) {
            return None; // phase 1: the `__self_<p>` locals
        }
        let c = self.class_of_expr(base).or_else(|| self.generic_class_of(base))?;
        match self.ix.classes.get(&c)?.prop(name) {
            Some(p) => Some((c, p.clone())),
            // a stored property inherited from a superclass: (declaring class, property)
            None => self.ix.hierarchy.ancestors(&c).into_iter().find_map(|a| Some((a.clone(), self.ix.classes.get(&a)?.prop(name)?.clone()))),
        }
    }

    /// Is `name` a computed property of the class object `base` (its own or inherited)?
    pub(super) fn computed_class_prop(&self, base: &Expr, name: &str) -> bool {
        let Some(c) = self.class_of_expr(base) else { return false };
        std::iter::once(c.clone()).chain(self.ix.hierarchy.ancestors(&c)).any(|k| self.ix.computed_on.contains(&(k, name.to_string())))
    }

    fn subst_for(&self, name: &Ident) -> Option<String> {
        self.class_subst.iter().rev().find(|(s, _)| *s == name.span).map(|(_, n)| n.clone())
    }

    /// The class property a place is rooted at (the one nearest the place).
    pub fn class_place_root(&self, e: &Expr) -> Option<ClassRoot> {
        match &e.kind {
            ExprKind::Paren(i) | ExprKind::ForceUnwrap(i) | ExprKind::OptionalChain(i) => self.class_place_root(i),
            ExprKind::Subscript(b, _) => self.class_place_root(b),
            _ => {
                let (base, name) = self.as_member(e)?;
                if self.subst_for(&name).is_some() {
                    return None;
                }
                match self.class_prop_of(&base, &name.name) {
                    Some((class, prop)) => Some(ClassRoot { base, name, class, prop }),
                    // (a computed property of an object, `vm.box.value = 1`: its setter changes
                    // the object, not the property holding the reference)
                    None if self.class_of_expr(&base).is_some() && self.computed_class_prop(&base, &name.name) => None,
                    None => self.class_place_root(&base),
                }
            }
        }
    }

    // ───────────────────────────────────────────── self

    /// The receiver for member access on `self`: the storage (`self`, an `Rc` local).
    pub fn class_self_recv(&mut self, sp: rustc_span::Span) -> Option<PExpr> {
        Some(match self.class_self()? {
            ClassSelf::Strong(n) => self.rb.expr_ident(&n, sp),
            ClassSelf::Unowned(n) => self.rb.method(self.rb.expr_ident(&n, sp), "get", sp, ThinVec::new(), sp),
            ClassSelf::Weak(_) => return None,
        })
    }

    /// `self` used as a value: a new strong reference (or the optional one in `[weak self]`).
    pub fn class_self_value(&mut self, sp: rustc_span::Span) -> Option<PExpr> {
        Some(match self.class_self()? {
            // in a member of a dispatch class (a default method of its trait): `self.__self_C()`
            ClassSelf::Strong(n) if n == "self" && let Some(c) = self.self_dispatch_class() => {
                self.rb.method(self.rb.expr_ident("self", sp), &format!("__self_{c}"), sp, ThinVec::new(), sp)
            }
            ClassSelf::Strong(n) if n == "self" => {
                let s = self.rb.field(self.rb.expr_ident("self", sp), "__rustyswift_self", sp, sp);
                self.rb.method(s, "get", sp, ThinVec::new(), sp)
            }
            ClassSelf::Strong(n) if n == "__self_obj" && let Some(v) = self.hier_part_self(sp) => v,
            ClassSelf::Strong(n) => {
                let r = self.rb.addr_of(false, self.rb.expr_ident(&n, sp), sp);
                let path = match self.self_types.last() {
                    Some(c) if self.is_sendable_class(c) => &["std", "sync", "Arc", "clone"],
                    _ => &["std", "rc", "Rc", "clone"],
                };
                self.rb.call_global(path, thin_vec![r], sp)
            }
            ClassSelf::Weak(n) | ClassSelf::Unowned(n) => self.rb.method(self.rb.expr_ident(&n, sp), "get", sp, ThinVec::new(), sp),
        })
    }

    /// `self` as an expression (`ExprKind::SelfValue`), when it is a class object.
    pub fn class_self_expr(&mut self, span: rustyswift_syntax::Span, sp: rustc_span::Span) -> Option<PExpr> {
        if self.in_class_phase1() && self.self_types.last().is_some_and(|c| self.ix.hierarchy.superclass.contains_key(c)) {
            self.err_with_note(span, "'self' used before 'super.init' call", "set this class's stored properties, then call `super.init(…)`; `self` can be used after it");
            return Some(self.rb.err_expr(sp));
        }
        if self.in_class_phase1() {
            self.err_with_note(
                span,
                "'self' used before all stored properties are initialized",
                "assign every stored property (`self.p = …`) before using `self`",
            );
            return Some(self.rb.err_expr(sp));
        }
        self.class_self_value(sp)
    }

    /// `self.__rustyswift_self` of the current object (for `weak()` / `unowned()` / identity).
    fn self_ref_field(&mut self, sp: rustc_span::Span) -> Option<PExpr> {
        let recv = match self.class_self()? {
            ClassSelf::Weak(_) => return None,
            _ => self.class_self_recv(sp)?,
        };
        if matches!(self.class_self(), Some(ClassSelf::Strong(n)) if n == "self") && self.self_dispatch_class().is_some() {
            // no `__rustyswift_self` field behind a dispatch trait: a `SelfRef` made from `self`
            let v = self.class_self_value(sp)?;
            let r = self.rb.addr_of(false, v, sp);
            return Some(self.rb.call_global(&["rustyswift_rt", "SelfRef", "of"], thin_vec![r], sp));
        }
        Some(self.rb.field(recv, "__rustyswift_self", sp, sp))
    }

    /// The receiver of a member access or method call on a class object, without copying
    /// the reference when it can be borrowed (`obj.child.name`, `opt!.m()`).
    pub fn class_recv(&mut self, e: &Expr) -> PExpr {
        let sp = self.sp(e.span);
        // (a boxed variable is its own receiver: `class_field`)
        if super::boxes::is_box_marker(e) {
            return self.rb.unit(sp);
        }
        match &e.kind {
            ExprKind::Paren(i) => return self.class_recv(i),
            ExprKind::SelfValue => {
                if let Some(r) = self.class_self_recv(sp) {
                    return r;
                }
            }
            // `d[k]!.x` on a dictionary of objects: the dictionary's trapping `ts_at` already
            // reaches the object (#149)
            ExprKind::ForceUnwrap(i)
                if let ExprKind::Subscript(b, args) = &i.kind
                    && args.len() == 1
                    && self.key_type(b).is_some()
                    && self.type_of(i).is_some_and(|t| self.optional_class(&t)) =>
            {
                let p = self.place(i, false);
                return self.rb.addr_of(false, p, sp);
            }
            // `opt!.x`: borrow the optional instead of moving out of it
            ExprKind::ForceUnwrap(i) if is_place(i) && self.type_of(i).is_some_and(|t| self.optional_class(&t)) => {
                let p = self.place(i, false);
                let r = self.rb.method(p, "as_ref", sp, ThinVec::new(), sp);
                return self.rb.method(r, "unwrap", sp, ThinVec::new(), sp);
            }
            _ => {}
        }
        if let Some((base, name)) = self.as_member(e)
            && self.subst_for(&name).is_none()
            && let Some((class, prop)) = self.class_prop_of(&base, &name.name)
            && matches!(prop.kind, PropKind::Let | PropKind::UnownedLet)
        {
            let b = self.class_recv(&base);
            let nsp = self.sp(name.span);
            let f = self.class_field(b, &class, &name.name, nsp, sp);
            return if prop.kind == PropKind::UnownedLet { self.rb.method(f, "get", nsp, ThinVec::new(), sp) } else { f };
        }
        self.expr(e)
    }

    /// Should a receiver be lowered with [`Lcx::class_recv`]?
    pub fn is_class_recv(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::SelfValue => self.class_self().is_some(),
            ExprKind::Paren(i) => self.is_class_recv(i),
            ExprKind::ForceUnwrap(i) => self.type_of(i).is_some_and(|t| self.optional_class(&t)),
            _ => self.class_of_expr(e).is_some() && self.as_member(e).is_some(),
        }
    }

    // ───────────────────────────────────────────── property access

    /// A global `let` (#220): stored in a cell like a `var`, but not assignable.
    fn is_global_let(&self, root: &ClassRoot) -> bool {
        root.class.is_empty() && self.global_is_let(&root.name)
    }

    fn prop_label(class: &str, prop: &str) -> String {
        if class == super::boxes::BOX_CLASS {
            return prop.to_string();
        }
        if class.is_empty() {
            // a global (#220), or a `static var` (#241)
            return super::globals::cell_label(prop);
        }
        // a file-private name renamed per file is shown as written (#240)
        let (class, prop) = (crate::file_private::source_name(class), crate::file_private::source_name(prop));
        // the storage of an overridden stored property is shown as the property
        let prop = prop.strip_prefix(crate::inherit::STORED_PREFIX).unwrap_or(prop);
        format!("{class}.{prop}")
    }

    /// A read of `base.name` (a class's stored property).
    pub fn class_prop_read(&mut self, base: &Expr, class: &str, prop: &ClassProp, name: &Ident, sp: rustc_span::Span) -> PExpr {
        let nsp = self.sp(name.span);
        let label = self.rb.str_lit(&Self::prop_label(class, &prop.name), nsp);
        // `obj.items.count`: a projection through the runtime runs no user code, so it can
        // read in place instead of copying the property
        let b = self.class_recv(base);
        let f = self.class_field(b, class, &prop.name, nsp, sp);
        match prop.kind {
            PropKind::Let => {
                let r = self.rb.addr_of(false, f, sp);
                self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp)
            }
            PropKind::Var => self.rb.method(f, "get", nsp, thin_vec![label], sp),
            PropKind::Weak => self.rb.method(f, "load", nsp, thin_vec![label], sp),
            PropKind::UnownedLet => self.rb.method(f, "get", nsp, ThinVec::new(), sp),
            PropKind::UnownedVar => {
                let u = self.rb.method(f, "get", nsp, thin_vec![label], sp);
                self.rb.method(u, "get", nsp, ThinVec::new(), sp)
            }
        }
    }

    /// `x.count` / `x.isEmpty` on a `var` property of a builtin collection type:
    /// `obj.p.read("C.p", |__p| __p.ts_count())`.
    pub fn class_read_projection(&mut self, base: &Expr, name: &Ident, sp: rustc_span::Span) -> Option<PExpr> {
        if !matches!(name.name.as_str(), "count" | "isEmpty" | "first" | "last") {
            return None;
        }
        let (pbase, pname) = self.as_member(base)?;
        if self.subst_for(&pname).is_some() {
            return None;
        }
        let (class, prop) = self.class_prop_of(&pbase, &pname.name)?;
        if prop.kind != PropKind::Var {
            return None;
        }
        let bt = self.type_of(base)?;
        let builtin = match &self.norm_cow(&bt).kind {
            TypeKind::Array(_) | TypeKind::Dictionary(..) => true,
            TypeKind::Path(segs) => segs.len() == 1 && matches!(segs[0].name.name.as_str(), "String" | "Set") && !self.ix.types.contains(&segs[0].name.name),
            _ => false,
        };
        if !builtin {
            return None;
        }
        let projected = mk(ExprKind::Member(Box::new(base.clone()), name.clone()), name.span);
        // (inside `o?.xs.count`'s chain, the projection is a step of that chain, not a new one)
        let in_chain = !self.chain_labels.is_empty();
        Some(self.class_access(&pbase, &class, &prop, &pname, "read", sp, |this| {
            if in_chain {
                this.chain_tops.push((projected.span.lo, projected.span.hi));
            }
            let v = this.expr(&projected);
            if in_chain {
                this.chain_tops.pop();
            }
            v
        }))
    }

    /// [`Lcx::as_member`] for other modules.
    pub fn as_member_pub(&self, e: &Expr) -> Option<(Expr, Ident)> {
        self.as_member(e)
    }

    /// `recv.p.<method>("C.p", |__p| inner)`, where `inner` sees the property as `(*__p)`.
    pub(super) fn class_access(
        &mut self,
        base: &Expr,
        class: &str,
        prop: &ClassProp,
        name: &Ident,
        method: &str,
        sp: rustc_span::Span,
        inner: impl FnOnce(&mut Self) -> PExpr,
    ) -> PExpr {
        let nsp = self.sp(name.span);
        let p = self.gensym("p");
        self.class_subst.push((name.span, p.clone()));
        let body = inner(self);
        self.class_subst.pop();
        let recv = self.class_recv(base);
        let f = self.class_field(recv, class, &prop.name, nsp, sp);
        let label = self.rb.str_lit(&Self::prop_label(class, &prop.name), nsp);
        let param = self.rb.param(self.rb.pat_ident(&p, false, sp), self.rb.ty_infer(sp), sp);
        let clo = self.rb.closure(thin_vec![param], None, body, false, sp);
        self.rb.method(f, method, nsp, thin_vec![label, clo], sp)
    }

    /// The property a `modify` closure stands for: `(*__p)`.
    pub fn class_subst_place(&mut self, name: &Ident, sp: rustc_span::Span) -> Option<PExpr> {
        let p = self.subst_for(name)?;
        let d = self.rb.deref(self.rb.expr_ident(&p, sp), sp);
        Some(self.rb.paren(d, sp))
    }

    /// Evaluate a value before an access begins: `let __hN = v;` (typed for later lookups).
    pub(super) fn hoist_value(&mut self, v: PExpr, ty: Option<Type>, st: &mut ThinVec<r::Stmt>, span: rustyswift_syntax::Span) -> Expr {
        let sp = v.span;
        let n = self.gensym("h");
        st.push(self.rb.local(self.rb.pat_ident(&n, false, sp), None, Some(v), None, sp));
        self.fcx().locals.insert(n.clone());
        self.bind_var(&n, ty);
        mk(ExprKind::Ident(Ident { name: n, span }, vec![]), span)
    }

    /// Hoist the subscript indices of a place (`obj.items[i + 1] = v`): Swift evaluates them
    /// before the access to the property begins.
    pub(super) fn hoist_indices(&mut self, e: &Expr, st: &mut ThinVec<r::Stmt>) -> Expr {
        match &e.kind {
            // (an index after an optional link, `a?[f()]`, is evaluated only when the link has a
            // value: left in place)
            ExprKind::Subscript(b, _) if super::expr::chain_spine_has_optional(b) => e.clone(),
            ExprKind::Subscript(b, args) => {
                let b2 = self.hoist_indices(b, st);
                // `x[keyPath: \.a]`: the key path, made once (with `x`'s type as its root)
                if let Some(k) = super::key_path::key_path_arg(args) {
                    let k2 = self.hoist_key_path(&b2, k, st);
                    let a = Arg { value: k2, ..args[0].clone() };
                    return mk(ExprKind::Subscript(Box::new(b2), vec![a]), e.span);
                }
                let args2 = args
                    .iter()
                    .map(|a| {
                        // (a dictionary's `default:` is an autoclosure, evaluated only for a
                        // missing key, and typed by the dictionary's values: `[k, default: .zero]`)
                        // (a key path literal has no effects: made again for the set)
                        if self.simple_operand(&a.value) || a.label.as_ref().is_some_and(|l| l.name == "default") || matches!(&a.value.kind, ExprKind::Closure(c) if c.key_path.is_some()) {
                            return a.clone();
                        }
                        let ty = self.type_of(&a.value);
                        let v = self.expr(&a.value);
                        Arg { label: a.label.clone(), value: self.hoist_value(v, ty, st, a.value.span), span: a.span }
                    })
                    .collect();
                mk(ExprKind::Subscript(Box::new(b2), args2), e.span)
            }
            ExprKind::Member(b, n) if self.subst_for(n).is_none() && self.class_prop_of(b, &n.name).is_none() => {
                mk(ExprKind::Member(Box::new(self.hoist_indices(b, st)), n.clone()), e.span)
            }
            ExprKind::Paren(i) => mk(ExprKind::Paren(Box::new(self.hoist_indices(i, st))), e.span),
            // `plugins[nextKey()]?.enabled`: the key, evaluated once for the get and the set
            ExprKind::OptionalChain(i) => mk(ExprKind::OptionalChain(Box::new(self.hoist_indices(i, st))), e.span),
            _ => e.clone(),
        }
    }

    /// An assignment whose target is (or is inside) a class's stored property.
    pub fn class_assign(&mut self, op: AssignOp, l: &Expr, rhs: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        // a hoisted top-level constant (#68), or a part of it, is a `let` value (#220)
        let mut root = l;
        while let ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::Paren(b) = &root.kind {
            root = b;
        }
        if let ExprKind::Ident(id, g) = &root.kind
            && g.is_empty()
            && self.is_global(&id.name)
        {
            self.err(id.span, format!("cannot assign to value: '{}' is a 'let' constant", id.name));
            return Some(self.rb.err_expr(sp));
        }
        // phase 1: `self.w = x` into a `weak` property's local keeps `x` (a weak store never
        // consumes)
        if self.in_class_phase1()
            && op == AssignOp::Assign
            && let Some((base, name)) = self.as_member(l)
            && matches!(base.kind, ExprKind::SelfValue)
            && let Some(prop) = self.self_types.last().and_then(|c| self.ix.classes.get(c)).and_then(|i| i.prop(&name.name)).cloned()
            && prop.kind == PropKind::Weak
        {
            let v = self.weak_strong_value(rhs, prop.ty.as_ref(), sp);
            let local = self.rb.expr_ident(&format!("__self_{}", name.name), self.sp(name.span));
            return Some(self.rb.assign(local, v, sp));
        }
        if let Some(e) = self.ref_local_assign(op, l, rhs, sp) {
            return Some(e);
        }
        let root = self.class_place_root(l)?;
        let direct = strip_parens(l).span == root_span(&root, l);
        let nsp = self.sp(root.name.span);
        let label = self.rb.str_lit(&Self::prop_label(&root.class, &root.prop.name), nsp);
        match root.prop.kind {
            _ if self.is_global_let(&root) => {
                // a global `let` (#220) is a value, not a property
                self.err(root.name.span, format!("cannot assign to value: '{}' is a 'let' constant", root.name.name));
                return Some(self.rb.err_expr(sp));
            }
            PropKind::Let | PropKind::UnownedLet => {
                let what = "property";
                self.err(root.name.span, format!("cannot assign to {what}: '{}' is a 'let' constant", root.name.name));
                return Some(self.rb.err_expr(sp));
            }
            PropKind::Weak if direct && op == AssignOp::Assign => {
                let v = self.weak_store_value(rhs, root.prop.ty.as_ref(), sp);
                let recv = self.class_recv(&root.base);
                let f = self.class_field(recv, &root.class, &root.prop.name, nsp, sp);
                return Some(self.rb.method(f, "set", nsp, thin_vec![label, v], sp));
            }
            PropKind::UnownedVar if direct && op == AssignOp::Assign => {
                let v = self.place(rhs, false);
                let r = self.rb.addr_of(false, v, sp);
                let u = self.rb.call_global(&["rustyswift_rt", "Unowned", "from"], thin_vec![r], sp);
                let recv = self.class_recv(&root.base);
                let f = self.class_field(recv, &root.class, &root.prop.name, nsp, sp);
                return Some(self.rb.method(f, "set", nsp, thin_vec![label, u], sp));
            }
            PropKind::Weak | PropKind::UnownedVar => {
                self.err(l.span, "only plain assignment (`=`) is supported on a `weak` or `unowned` property");
                return Some(self.rb.err_expr(sp));
            }
            PropKind::Var => {}
        }
        let lt = self.type_of(l);
        if direct && op == AssignOp::Assign {
            let v = self.expr_expect(rhs, Some(&lt.clone().unwrap_or_else(super::tyenv::infer_ty)));
            let recv = self.class_recv(&root.base);
            let f = self.class_field(recv, &root.class, &root.prop.name, nsp, sp);
            return Some(self.rb.method(f, "set", nsp, thin_vec![label, v], sp));
        }
        // `obj.p op= v`, `obj.p.x = v`, `obj.p[i] = v`: evaluate the operands, then one
        // modify access: `{ let __h = v; obj.p.modify("C.p", |__p| (*__p).x = __h) }`
        let mut st = ThinVec::new();
        let ctx = match op {
            AssignOp::Shl | AssignOp::Shr => None,
            AssignOp::Assign => Some(lt.clone().unwrap_or_else(super::tyenv::infer_ty)),
            _ => Some(lt.clone().filter(|t| !matches!(t.kind, TypeKind::Optional(_))).unwrap_or_else(super::tyenv::infer_ty)),
        };
        // the indices first, as Swift does: `items[p.sku] = p` reads `p` before moving it (#150)
        let l2 = self.hoist_indices(l, &mut st);
        let v = self.expr_expect(rhs, ctx.as_ref());
        let vt = if op == AssignOp::Assign { lt.clone().or_else(|| self.type_of(rhs)) } else { self.type_of(rhs).or(ctx.clone()) };
        let h = self.hoist_value(v, vt, &mut st, rhs.span);
        let assign = mk(ExprKind::Assign(op, Box::new(l2), Box::new(h)), l.span);
        let call = self.class_access(&root.base, &root.class, &root.prop, &root.name, "modify", sp, |this| this.expr(&assign));
        st.push(self.rb.tail(call));
        Some(self.rb.block_expr(self.rb.block(st, sp), None))
    }

    /// A call of a mutating method on (part of) a class's `var` property:
    /// `obj.items.append(x)` → `{ let __h = x; obj.items.modify("C.items", |__p| (*__p).ts_append(__h)) }`.
    pub fn class_mutating_call(&mut self, base: &Expr, name: &Ident, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> Option<PExpr> {
        let root = self.class_place_root(base)?;
        let bt = self.type_of(base);
        let mutating = match bt.as_ref().map(|t| self.recv_of(t)) {
            Some(super::tyenv::Recv::Crate(n)) if self.is_class(&n) => false,
            Some(super::tyenv::Recv::Crate(n)) => self.method_on(&n, &name.name, args).is_some_and(|f| f.mutating),
            // a generic `R: P` or `some P` value: its protocol's requirement says
            _ => match bt.as_ref().and_then(|t| self.requirement_method(t, &name.name, args)) {
                Some(f) => f.mutating,
                None => super::expr::MUTATING_BUILTINS.contains(&name.name.as_str()),
            },
        };
        // any method of a Rust type on a `var` property (`queue.push_back(x)`, `rx.try_recv()`):
        // the lowering cannot tell whether it takes `&mut self`, and the property's value may not
        // be copyable, so it runs on the property in place, in one modify access (#444)
        // A method that returns a borrow into the value (`front()`, `get(k)`, `iter()`) cannot
        // run inside the access, so it still runs on a copy.
        let mutating = mutating
            || (!RUST_BORROWING_METHODS.contains(&name.name.as_str()) && self.rust_class_prop(base, &name.name).is_some_and(|(.., p)| p.kind == PropKind::Var));
        if !mutating {
            return None;
        }
        if root.prop.kind != PropKind::Var || self.is_global_let(&root) {
            self.err(name.span, format!("cannot use mutating member on immutable value: '{}' is a 'let' constant", root.name.name));
            return Some(self.rb.err_expr(sp));
        }
        let mut st = ThinVec::new();
        let args2: Vec<Arg> = args
            .iter()
            .map(|a| {
                if self.simple_operand(&a.value) || matches!(a.value.kind, ExprKind::Closure(_) | ExprKind::InOut(_)) {
                    return a.clone();
                }
                let ty = self.type_of(&a.value);
                let v = self.expr(&a.value);
                let v = self.foreign_copy_value(&a.value, v);
                Arg { label: a.label.clone(), value: self.hoist_value(v, ty, &mut st, a.value.span), span: a.span }
            })
            .collect();
        let b2 = self.hoist_indices(base, &mut st);
        let callee = mk(ExprKind::Member(Box::new(b2), name.clone()), name.span);
        let call = mk(ExprKind::Call(Box::new(callee), args2), name.span);
        let v = self.class_modify_call(&root, &call, expected, sp);
        if st.is_empty() {
            return Some(v);
        }
        st.push(self.rb.tail(v));
        Some(self.rb.block_expr(self.rb.block(st, sp), None))
    }

    /// `call` inside one modify access of a class's property. A `try` of a throwing `call` goes
    /// on the access, not inside its closure: `obj.p.modify("C.p", |__p| (*__p).take(n))?`.
    fn class_modify_call(&mut self, root: &ClassRoot, call: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let throws = self.in_known_try() && super::expr::contains_known_throwing_pub(call, self);
        let saved = if throws { std::mem::take(&mut self.fcx().known_try) } else { 0 };
        let expected = expected.cloned();
        let v = self.class_access(&root.base, &root.class, &root.prop, &root.name, "modify", sp, |this| this.expr_expect(call, expected.as_ref()));
        if !throws {
            return v;
        }
        self.fcx().known_try = saved;
        self.apply_try_inner(v, sp)
    }

    /// A call passing (part of) a class's `var` property `inout`:
    /// `f(&obj.p)` → `obj.p.modify("C.p", |__p| f(&mut (*__p)))`.
    pub fn class_inout_call(&mut self, callee: &Expr, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> Option<PExpr> {
        let (i, root) = args.iter().enumerate().find_map(|(i, a)| match &a.value.kind {
            ExprKind::InOut(x) => self.class_place_root(x).map(|r| (i, r)),
            _ => None,
        })?;
        if root.prop.kind != PropKind::Var || self.is_global_let(&root) {
            self.err(args[i].value.span, format!("cannot pass immutable value as inout argument: '{}' is a 'let' constant", root.name.name));
            return Some(self.rb.err_expr(sp));
        }
        let mut st = ThinVec::new();
        let args2: Vec<Arg> = args
            .iter()
            .enumerate()
            .map(|(j, a)| {
                if j == i {
                    let ExprKind::InOut(x) = &a.value.kind else { unreachable!() };
                    let x2 = self.hoist_indices(x, &mut st);
                    return Arg { label: a.label.clone(), value: mk(ExprKind::InOut(Box::new(x2)), a.value.span), span: a.span };
                }
                if self.simple_operand(&a.value) || matches!(a.value.kind, ExprKind::Closure(_) | ExprKind::InOut(_)) {
                    return a.clone();
                }
                let ty = self.type_of(&a.value);
                let v = self.expr(&a.value);
                Arg { label: a.label.clone(), value: self.hoist_value(v, ty, &mut st, a.value.span), span: a.span }
            })
            .collect();
        let call = mk(ExprKind::Call(Box::new(callee.clone()), args2), callee.span);
        let v = self.class_modify_call(&root, &call, expected, sp);
        if st.is_empty() {
            return Some(v);
        }
        st.push(self.rb.tail(v));
        Some(self.rb.block_expr(self.rb.block(st, sp), None))
    }

    /// `Some(strong)` for a weak store, without consuming the source:
    /// `::rustyswift_rt::ts_strong(&x)` (`.map(|__o| -> Rc<dyn P> { __o })` into `any P`).
    fn weak_strong_value(&mut self, rhs: &Expr, prop_ty: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        if matches!(rhs.kind, ExprKind::Nil) {
            return self.rb.expr_global(&["std", "option", "Option", "None"], sp);
        }
        let v = self.place(rhs, false);
        let r = self.rb.addr_of(false, v, sp);
        let s = self.rb.call_global(&["rustyswift_rt", "ts_strong"], thin_vec![r], sp);
        let inner = match prop_ty.map(|t| self.norm_ty(t).kind) {
            Some(TypeKind::Optional(i)) => Some(*i),
            _ => None,
        };
        match inner {
            Some(t) if self.is_class_existential(&t) => {
                let target = self.ty(&t, TyPos::Other);
                let o = self.gensym("o");
                let param = self.rb.param(self.rb.pat_ident(&o, false, sp), self.rb.ty_infer(sp), sp);
                // a `Sendable` object into an `Rc<dyn P>`: in a `SharedObject`
                let shared = !self.is_arc_existential(&t)
                    && self
                        .type_of(rhs)
                        .map(|rt| match self.norm_ty(&rt).kind {
                            TypeKind::Optional(i) => *i,
                            _ => rt,
                        })
                        .and_then(|rt| self.class_of_type(&rt))
                        .is_some_and(|c| self.is_sendable_class(&c));
                let mut ov = self.rb.expr_ident(&o, sp);
                if shared {
                    ov = self.rb.call_global(&["rustyswift_rt", "ts_share"], thin_vec![ov], sp);
                }
                let body = self.rb.block_expr(self.rb.block_of_expr(ov), None);
                let clo = self.rb.closure(thin_vec![param], Some(target), body, false, sp);
                self.rb.method(s, "map", sp, thin_vec![clo], sp)
            }
            _ => s,
        }
    }

    /// `weak var w: C? = obj` / `unowned let o = obj` in a function body: a
    /// `::rustyswift_rt::WeakRef<C>` / `Unowned<C>` local that reads through the reference,
    /// as a `[weak x]` capture does (`ref_captures`).
    pub fn ref_local(&mut self, item: &Item, v: &VarDecl, o: RefOwnership, out: &mut ThinVec<r::Stmt>) {
        let sp = self.sp(item.span);
        let what = if o == RefOwnership::Weak { "weak" } else { "unowned" };
        let (id, annot) = match &v.pattern.kind {
            PatternKind::Ident(id) => (id.clone(), v.ty.clone()),
            PatternKind::Typed(p, t) if let PatternKind::Ident(id) = &p.kind => (id.clone(), Some(t.clone())),
            _ => {
                self.err(v.pattern.span, format!("a `{what}` variable must bind a single name"));
                return;
            }
        };
        if self.global_cell(&id.name).is_some() || self.globals.contains_key(&id.name) {
            self.err(item.span, format!("a top-level `{what}` variable that functions use is not supported; keep it local or make it a class property"));
            return;
        }
        // the object type: the annotation (`C?` for weak), else the initializer's
        let obj = match annot.as_ref().map(|t| self.norm_ty(t)) {
            Some(t) if o == RefOwnership::Weak => match t.kind {
                TypeKind::Optional(i) => Some(*i),
                _ => {
                    self.err(item.span, format!("'weak' variable should have optional type '{}?'", type_head_name(&t).unwrap_or_default()));
                    return;
                }
            },
            Some(t) => Some(t),
            None => v.init.as_ref().and_then(|e| self.type_of(e)).map(|t| match self.norm_ty(&t).kind {
                TypeKind::Optional(i) => *i,
                k => mk_ty(k, t.span),
            }),
        };
        let Some(obj) = obj else {
            self.err(item.span, format!("cannot infer the type of `{what}` variable `{}`; add a type annotation", id.name));
            return;
        };
        let target = self.class_target_ty(&obj, what, item.span);
        let opt = mk_ty(TypeKind::Optional(Box::new(obj.clone())), obj.span);
        let (storage, init) = if o == RefOwnership::Weak {
            let ty = self.ref_wrapper_ty("WeakRef", target, &obj, sp);
            let init = match &v.init {
                Some(e) => self.weak_store_value(e, Some(&opt), sp),
                None => self.rb.call_global(&["rustyswift_rt", "WeakRef", "nil"], ThinVec::new(), sp),
            };
            (ty, init)
        } else {
            let ty = self.ref_wrapper_ty("Unowned", target, &obj, sp);
            let Some(e) = &v.init else {
                self.err(item.span, "an `unowned` local needs an initial value");
                return;
            };
            (ty, self.unowned_store_value(e, &obj, sp))
        };
        let pat = self.rb.pat_ident(&id.name, !v.is_let, self.sp(id.span));
        self.unshadow(&v.pattern);
        self.bind_var(&id.name, Some(if o == RefOwnership::Weak { opt } else { obj }));
        if let Some(f) = self.fns.last_mut() {
            f.ref_captures.insert(id.name.clone(), o);
        }
        out.push(self.rb.local(pat, Some(storage), Some(init), None, sp));
    }

    /// `::rustyswift_rt::Unowned::from(&obj)` (an `any P` target is coerced first).
    fn unowned_store_value(&mut self, rhs: &Expr, obj: &Type, sp: rustc_span::Span) -> PExpr {
        let v = self.expr_expect(rhs, Some(obj));
        let r = self.rb.addr_of(false, v, sp);
        self.rb.call_global(&["rustyswift_rt", "Unowned", "from"], thin_vec![r], sp)
    }

    /// `w = x` to a `weak` / `unowned` local (or capture).
    fn ref_local_assign(&mut self, op: AssignOp, l: &Expr, rhs: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Ident(id, g) = &strip_parens(l).kind else { return None };
        let o = *self.fns.last().filter(|_| g.is_empty())?.ref_captures.get(&id.name)?;
        if op != AssignOp::Assign {
            self.err(l.span, "only plain assignment (`=`) is supported on a `weak` or `unowned` variable");
            return Some(self.rb.err_expr(sp));
        }
        let t = self.var_type(&id.name);
        let v = if o == RefOwnership::Weak {
            let opt = t.map(|t| match t.kind {
                TypeKind::Optional(_) => t,
                k => mk_ty(TypeKind::Optional(Box::new(mk_ty(k, t.span))), t.span),
            });
            self.weak_store_value(rhs, opt.as_ref(), sp)
        } else {
            let obj = t.unwrap_or_else(super::tyenv::infer_ty);
            self.unowned_store_value(rhs, &obj, sp)
        };
        let local = self.rb.expr_ident(&id.name, self.sp(id.span));
        Some(self.rb.assign(local, v, sp))
    }

    /// The value stored into a `weak` property: `::rustyswift_rt::WeakRef::from_optional(…)`.
    fn weak_store_value(&mut self, rhs: &Expr, prop_ty: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        if matches!(rhs.kind, ExprKind::Nil) {
            return self.rb.call_global(&["rustyswift_rt", "WeakRef", "nil"], ThinVec::new(), sp);
        }
        let s = self.weak_strong_value(rhs, prop_ty, sp);
        self.rb.call_global(&["rustyswift_rt", "WeakRef", "from_optional"], thin_vec![s], sp)
    }

    // ───────────────────────────────────────────── identity

    /// `a === b` → `::rustyswift_rt::ts_identical(&a, &b)`; `!==` negates it.
    pub fn class_identity(&mut self, op: BinOp, l: &Expr, r_: &Expr, sp: rustc_span::Span) -> PExpr {
        // `x === nil` / `nil === x`: `x` holds no object.
        let nil_side = match (&strip_parens(l).kind, &strip_parens(r_).kind) {
            (ExprKind::Nil, ExprKind::Nil) => None,
            (_, ExprKind::Nil) => Some(l),
            (ExprKind::Nil, _) => Some(r_),
            _ => None,
        };
        if let Some(x) = nil_side {
            let v = self.identity_operand(x);
            let id = self.rb.call_global(&["rustyswift_rt", "ObjectRef", "ts_object_id"], thin_vec![v], sp);
            let m = if op == BinOp::NotIdentical { "is_some" } else { "is_none" };
            return self.rb.method(id, m, sp, ThinVec::new(), sp);
        }
        let a = self.identity_operand(l);
        let b = self.identity_operand(r_);
        let c = self.rb.call_global(&["rustyswift_rt", "ts_identical"], thin_vec![a, b], sp);
        if op == BinOp::NotIdentical { self.rb.not(c, sp) } else { c }
    }

    fn identity_operand(&mut self, e: &Expr) -> PExpr {
        let sp = self.sp(e.span);
        if matches!(strip_parens(e).kind, ExprKind::SelfValue)
            && let Some(f) = self.self_ref_field(sp)
        {
            return self.rb.addr_of(false, f, sp);
        }
        let v = if matches!(e.kind, ExprKind::Nil) {
            self.rb.expr_global(&["std", "option", "Option", "None::<::std::rc::Rc<dyn ::rustyswift_rt::ClassObject>>"], sp)
        } else {
            self.place(e, false)
        };
        self.rb.addr_of(false, v, sp)
    }

    /// `ObjectIdentifier(x)` → `::rustyswift_rt::ObjectIdentifier::new(&x)`.
    pub fn object_identifier(&mut self, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        let [a] = args else {
            self.err(self.tsp(sp), "`ObjectIdentifier` takes one class reference");
            return self.rb.err_expr(sp);
        };
        let v = self.identity_operand(&a.value);
        self.rb.call_global(&["rustyswift_rt", "ObjectIdentifier", "new"], thin_vec![v], sp)
    }

    // ───────────────────────────────────────────── class-constrained protocols

    /// The supertraits of `protocol P: AnyObject` (or `: class`): `::rustyswift_rt::ClassObject`
    /// in place of `AnyObject`, so `dyn P` can be printed, compared by identity and downcast.
    pub fn class_protocol_bounds(&mut self, inherits: &[Type], sp: rustc_span::Span) -> r::GenericBounds {
        let rest: Vec<Type> = inherits.iter().filter(|t| !matches!(type_head_name(t).as_deref(), Some("AnyObject" | "class"))).cloned().collect();
        let mut b = self.bounds(&rest);
        let path = self.rb.global_path(&["rustyswift_rt", "ClassObject"], sp);
        b.insert(0, self.rb.trait_bound(path, false));
        b
    }

    /// `impl<__T: ?Sized + P> P for Rc<__T>`: a class reference conforms to its object's
    /// class protocols, so `T: P` accepts a `C` (an `Rc<C>`) as well as an `any P`.
    /// Each requirement forwards: `fn m(&self, a: A) -> R { P::m(&**self, a) }`.
    /// `reference` is the reference type: `Rc`, or `Arc` for the `Sendable` classes (`sendable.rs`).
    pub fn class_protocol_forwarder(&mut self, name: &Ident, reqs: Vec<Box<r::Fn>>, sp: rustc_span::Span, only_classes: bool, public: bool, reference: &[&str]) -> Box<r::Item> {
        let nsp = self.sp(name.span);
        let mut items = ThinVec::new();
        // each associated type is the object's: `type A = <__T as P>::A;`
        let mut assocs: Vec<String> = self.ix.protocols.get(&name.name).map(|p| p.assoc_types.iter().cloned().collect()).unwrap_or_default();
        assocs.sort();
        for a in assocs {
            let src = format!("impl X for Y {{ type {a} = <__T as {}>::{a}; }}", name.name);
            if let Some(r::ItemKind::Impl(imp)) = crate::tokens::parse_items(&self.sess.psess, &src, nsp).pop().map(|i| i.kind) {
                items.extend(imp.items.iter().cloned());
            }
        }
        let arc = reference.last() == Some(&"Arc");
        for mut f in reqs {
            let fsp = f.sig.span;
            // a static requirement or an initializer (`self_reqs.rs`): `<__T as P>::m(…)`
            let is_static = f.sig.decl.inputs.first().is_none_or(|p| !p.is_self());
            let mut args = ThinVec::new();
            if !is_static {
                let this = self.rb.expr_ident("self", fsp);
                let d1 = self.rb.deref(this, fsp);
                let d2 = self.rb.deref(d1, fsp);
                args.push(self.rb.addr_of(false, d2, fsp));
            }
            for p in f.sig.decl.inputs.iter().skip(usize::from(!is_static)) {
                if let r::PatKind::Ident(_, id, _) = &p.pat.kind {
                    args.push(self.rb.expr_ident(id.name.as_str(), fsp));
                }
            }
            // a `{ get set }` requirement's setter goes through the object's `&self` setter
            // a requirement returning `Self`: the object's hidden witness returning its reference
            // (the setter of a `Self` property: the reference's own `__ts_set_ref_x`, which
            // converts the value, `class_self.rs`)
            if let Some(prop) = f.ident.name.as_str().strip_prefix("ts_set_")
                && self.class_self_reqs.get(&name.name).is_some_and(|v| v.iter().any(|q| q.name == format!("__ts_set_ref_{prop}")))
                && let Some(b) = crate::tokens::parse_items(&self.sess.psess, &format!("fn __b() {{ {}::__ts_set_ref_{prop}(self, newValue) }}", name.name), fsp).pop()
                && let r::ItemKind::Fn(bf) = b.kind
            {
                f.body = bf.body;
                items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, fsp));
                continue;
            }
            let target = match f.ident.name.as_str().strip_prefix("ts_set_") {
                Some(prop) if self.ix.protocols.get(&name.name).is_some_and(|p| p.settable.contains(prop)) => format!("__ts_set_ref_{prop}"),
                _ => self.self_req_target(&name.name, f.ident.name.as_str(), arc).unwrap_or_else(|| f.ident.name.as_str().to_string()),
            };
            let callee = if is_static {
                self.rb.expr_qpath(self.rb.ty_name("__T", fsp), self.rb.path(&[&name.name], fsp), &target, fsp)
            } else {
                self.rb.expr_path(self.rb.path(&[&name.name, &target], fsp))
            };
            let call = self.rb.call(callee, args, fsp);
            // an `async` requirement forwards with `.await`
            let call = if f.sig.header.coroutine_marker.is_some() { self.rb.await_(call, fsp) } else { call };
            f.body = Some(self.rb.block_of_expr(call));
            // a requirement taking or returning `Self` (`class_self.rs`)
            if let Some(q) = self.class_self_reqs.get(&name.name).and_then(|v| v.iter().find(|q| q.name == f.ident.name.as_str())).cloned() {
                f.body = self.class_self_forward_body(&name.name, &q, reference.last().copied().unwrap_or("Rc"), fsp);
            }
            items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, fsp));
        }
        let tb = {
            let path = self.rb.path(&[&name.name], nsp);
            let sized = self.rb.trait_bound(self.rb.path(&["Sized"], nsp), true);
            // (the hidden witnesses of requirements returning `Self` are `where Self: Sized`)
            // (and the static requirements of a protocol a hierarchy conforms to, `where Self: Sized`)
            let mut b = if self.has_self_reqs(&name.name) || self.proto_static_reqs.contains_key(&name.name) { thin_vec![self.rb.trait_bound(path, false)] } else { thin_vec![sized, self.rb.trait_bound(path, false)] };
            if only_classes {
                // a protocol with generic or `async` requirements is no supertrait of a dispatch
                // trait, so `Rc<dyn C__Class>` conforms through this impl too (`ClassObject`),
                // with `impl P for dyn C__Class` (`hier_static_protocol_impls`), when a class
                // of a hierarchy conforms to it (or may, in a client of a public protocol)
                let bound = if self.static_protocol(&name.name) && (public || self.class_conformed_protocols(true).contains(&name.name)) {
                    "ClassObject"
                } else {
                    "Class"
                };
                b.push(self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", bound], nsp), false));
            }
            b
        };
        let gp = self.rb.generic_param(self.rb.ident("__T", nsp), tb);
        let mut g = self.rb.generics(thin_vec![gp], ThinVec::new(), nsp);
        let t = self.rb.ty_name("__T", nsp);
        let self_ty = self.rb.ty_global_generic(reference, thin_vec![t], nsp);
        // a protocol refining `CustomStringConvertible` requires `Display` and
        // `SwiftDescription`, which a reference has when its object does (a `Sized` one)
        if self.ix.owners_for(&name.name).iter().any(|p| p == "CustomStringConvertible") {
            let bounds = thin_vec![
                self.rb.trait_bound(self.rb.global_path(&["std", "fmt", "Display"], nsp), false),
                self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "SwiftDescription"], nsp), false)
            ];
            g.where_clause.predicates.push(self.rb.where_bound(self_ty.clone(), bounds, nsp));
        }
        let path = self.rb.path(&[&name.name], nsp);
        self.rb.impl_(g, Some(path), self_ty, items, sp)
    }

    /// A class's setter for a `{ get set }` requirement takes `&self` (it writes through the
    /// object's cells): it becomes the hidden `__ts_set_ref_x`, and the requirement's
    /// `ts_set_x(&mut self, v)` calls it.
    fn settable_witnesses(&mut self, pname: &str, a: &mut ThinVec<Box<r::AssocItem>>) {
        let Some(settable) = self.ix.protocols.get(pname).map(|p| p.settable.clone()) else { return };
        let mut extra = vec![];
        for it in a.iter_mut() {
            let r::AssocItemKind::Fn(f) = &mut it.kind else { continue };
            let Some(prop) = f.ident.name.as_str().strip_prefix("ts_set_").filter(|p| settable.contains(*p)).map(str::to_string) else { continue };
            let fsp = f.sig.span;
            let hidden = format!("__ts_set_ref_{prop}");
            let mut w = f.clone();
            f.ident = self.rb.ident(&hidden, f.ident.span);
            let mut args = thin_vec![self.rb.expr_ident("self", fsp)];
            for p in w.sig.decl.inputs.iter().skip(1) {
                if let r::PatKind::Ident(_, id, _) = &p.pat.kind {
                    args.push(self.rb.expr_ident(id.name.as_str(), fsp));
                }
            }
            w.sig.decl.inputs[0] = self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Mut), fsp);
            let callee = self.rb.expr_path(self.rb.path(&[pname, &hidden], fsp));
            w.body = Some(self.rb.block_of_expr(self.rb.call(callee, args, fsp)));
            extra.push(self.rb.assoc(r::AssocItemKind::Fn(w), false, fsp));
        }
        a.extend(extra);
    }

    /// `impl<__T: ?Sized + P + Class> P for Rc<__T>` for a protocol that is not class-constrained
    /// but that a class conforms to (`+ ClassObject` for a `static_protocol`). `None` when a requirement cannot be forwarded through a
    /// shared reference (`mutating`, `consuming`, or `Self` in its signature).
    pub fn class_conformance_forwarder(&mut self, name: &Ident, members: &[Item], reqs: Vec<Box<r::Fn>>, sp: rustc_span::Span, public: bool, reference: &[&str]) -> Option<Box<r::Item>> {
        for m in members {
            if m.mods.is_mutating || m.mods.is_consuming {
                return None;
            }
            // (a result with `Self` goes through the object's hidden witness, `self_reqs.rs`)
            if let ItemKind::Func(f) = &m.kind
                && (f.params.iter().any(|p| type_mentions_self(&p.ty)) || (f.ret.as_ref().is_some_and(type_mentions_self) && !(self.has_self_reqs(&name.name) && f.generics.params.is_empty())))
            {
                return None;
            }
            if let ItemKind::Init(i) = &m.kind
                && (i.params.iter().any(|p| type_mentions_self(&p.ty)) || !i.generics.params.is_empty())
            {
                return None;
            }
            if let ItemKind::Var(v) = &m.kind
                && v.ty.as_ref().is_some_and(type_mentions_self)
            {
                return None;
            }
        }
        Some(self.class_protocol_forwarder(name, reqs, sp, true, public, reference))
    }

    // ───────────────────────────────────────────── casts

    /// A class reference flowing into a class existential (`let s: any Shape = Circle()`,
    /// an element of `[any Shape]`, an argument): `(v) as Rc<dyn P>`, Rust's unsizing coercion.
    pub fn class_upcast(&mut self, e: &Expr, expected: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        if let Some(v) = self.hier_upcast(e, expected, sp) {
            return Some(v);
        }
        if matches!(self.norm_cow(expected).kind, TypeKind::Optional(_)) || !self.is_class_existential(expected) {
            return None;
        }
        // `c ? A() : B()`: each branch is upcast (the ternary's lowering passes `expected` on)
        if matches!(e.kind, ExprKind::Nil | ExprKind::Ternary(..)) || self.class_of_expr(e).is_none() {
            return None;
        }
        // a `Sendable` class is an `Arc`: an `Rc<dyn P>` (or `AnyObject`) holds it in a
        // `SharedObject` (`ts_share`); an `Arc<dyn P>` holds it as it is
        let shared = self.class_of_expr(e).is_some_and(|c| self.is_sendable_class(&c) && !self.is_arc_existential(expected));
        let mut v = self.expr_with_none(e);
        if shared {
            v = self.rb.call_global(&["rustyswift_rt", "ts_share"], thin_vec![v], sp);
        }
        let t = self.ty(expected, TyPos::Other);
        let p = self.rb.paren(v, sp);
        Some(self.rb.cast(p, t, sp))
    }

    /// `x as? Self`, `x is Self`, `x as! Self` in an instance method of a class with subclasses:
    /// the cast to the class, then whether the object is of the receiver's dynamic class or a
    /// subclass of it (`ts_is_kind`). Swift's `Self` is the dynamic class; the cast to the static
    /// one alone would accept a `Base` in a `Sub`'s method.
    fn class_self_cast(&mut self, inner: &Expr, kind: CastKind, ty: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        if self.in_self_cast || kind == CastKind::As || !matches!(ty.kind, TypeKind::SelfType) || !self.fns.last().is_some_and(|f| !f.is_static && !f.top_level) {
            return None;
        }
        let c = self.self_types.last().cloned()?;
        if !self.ix.classes.contains_key(&c) || !self.is_dispatch_class(&c) {
            return None;
        }
        let diags = self.diags.len();
        self.in_self_cast = true;
        let d = self.class_cast(inner, CastKind::AsOptional, ty, sp);
        self.in_self_cast = false;
        let d = d?;
        // (the cast to the static class may always succeed: not to `Self`)
        let mut i = diags;
        while i < self.diags.len() {
            let m = &self.diags[i].message;
            if m.contains("always succeeds") || m.contains("is always true") {
                self.diags.remove(i);
            } else {
                i += 1;
            }
        }
        let me = Expr { kind: ExprKind::SelfValue, span: ty.span };
        let me = self.expr(&me);
        let k = self.rb.call_global(&["rustyswift_rt", "ClassObject", "ts_kind_id"], thin_vec![self.rb.addr_of(false, me, sp)], sp);
        let x = self.gensym("x");
        let param = self.rb.param(self.rb.pat_ident(&x, false, sp), self.rb.ty_infer(sp), sp);
        let test = self.rb.call_global(&["rustyswift_rt", "ts_is_kind"], thin_vec![self.rb.expr_ident(&x, sp), self.rb.expr_ident("__ts_kind", sp)], sp);
        let clo = self.rb.closure(thin_vec![param], None, self.rb.block_expr(self.rb.block_of_expr(test), None), false, sp);
        let f = self.rb.method(d, "filter", sp, thin_vec![clo], sp);
        let f = match kind {
            CastKind::Is => self.rb.method(f, "is_some", sp, ThinVec::new(), sp),
            CastKind::AsForce => {
                let msg = format!("Could not cast value to '{}.{c}'", self.module_name());
                self.rb.method(f, "expect", sp, thin_vec![self.rb.str_lit(&msg, sp)], sp)
            }
            _ => f,
        };
        let stmts = thin_vec![self.rb.local(self.rb.pat_ident("__ts_kind", false, sp), None, Some(k), None, sp), self.rb.tail(f)];
        Some(self.rb.block_expr(self.rb.block(stmts, sp), None))
    }

    fn expr_with_none(&mut self, e: &Expr) -> PExpr {
        self.expr_expect(e, None)
    }

    /// `x as? C` → `::rustyswift_rt::ts_downcast::<C, _>(&x)` (`Option<Rc<C>>`), `x is C` →
    /// `….is_some()`, `x as! C` → `….expect(…)`, for a class `C` and a class existential or
    /// class reference `x`. `None` for any other cast.
    pub fn class_cast(&mut self, inner: &Expr, kind: CastKind, ty: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        if let Some(v) = self.class_self_cast(inner, kind, ty, sp) {
            return Some(v);
        }
        if kind != CastKind::As && self.class_of_type(ty).is_none() {
            return self.error_value_cast(inner, kind, ty, sp);
        }
        let target = self.class_of_type(ty)?;
        let it = self.type_of(inner).map(|t| self.norm_ty(&t));
        if let Some(TypeKind::Optional(wrapped)) = it.as_ref().map(|t| &t.kind) {
            // `find(name) as? Box` on an optional class value: nil stays nil (false for `is`)
            // the wrapped value: a class, or an existential (`[String: Acc]` lookups, `Acc?`)
            // that may hold one
            let w = self.norm_cow(wrapped);
            let holds_class = self.class_of_type(wrapped).is_some() || self.is_class_existential(&w) || self.plain_existential(&w).is_some();
            if kind == CastKind::As || !holds_class {
                return None;
            }
            let wrapped = (**wrapped).clone();
            return Some(self.optional_class_cast(inner, kind, ty, &wrapped, &target, sp));
        }
        // from an `any P` of a protocol that is not class-constrained (#392): the class object it
        // holds, through the protocol's hidden `__ts_object` (`object_cast_impls`)
        if let Some(p) = it.as_ref().and_then(|t| self.plain_existential(t)) {
            if kind == CastKind::As {
                return None;
            }
            self.object_cast_protos.insert(p);
            let v = self.place(inner, false);
            let d = if self.is_sendable_class(&target) {
                // an `Arc<C>` (`sendable.rs`): `ts_downcast_send_object::<C>(x.__ts_send_object())`
                let o = self.rb.method(v, "__ts_send_object", sp, ThinVec::new(), sp);
                let t = self.ty(ty, TyPos::Other);
                let storage = match t.kind {
                    r::TyKind::Path(_, p) => match p.segments.last().and_then(|s| s.args.as_deref()) {
                        Some(r::GenericArgs::AngleBracketed(a)) => match a.args.first() {
                            Some(r::AngleBracketedArg::Arg(r::GenericArg::Type(t))) => t.clone(),
                            _ => self.rb.ty_infer(sp),
                        },
                        _ => self.rb.ty_infer(sp),
                    },
                    _ => self.rb.ty_infer(sp),
                };
                let mut path = self.rb.global_path(&["rustyswift_rt", "ts_downcast_send_object"], sp);
                path.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: sp, args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(storage))] })));
                self.rb.call(self.rb.expr_path(path), thin_vec![o], sp)
            } else {
                let o = self.rb.method(v, "__ts_object", sp, ThinVec::new(), sp);
                self.object_downcast(o, &target, ty, sp)
            };
            return Some(match kind {
                CastKind::Is => self.rb.method(d, "is_some", sp, ThinVec::new(), sp),
                CastKind::AsForce => {
                    let msg = format!("Could not cast value to '{}.{target}'", self.module_name());
                    self.rb.method(d, "expect", sp, thin_vec![self.rb.str_lit(&msg, sp)], sp)
                }
                _ => d,
            });
        }
        // from an `any Error`: the class object a thrown `ClassError` holds
        if it.as_ref().is_some_and(|t| self.is_error_existential(t)) {
            if kind == CastKind::As {
                return None;
            }
            let v = self.place(inner, false);
            let o = self.rb.call_global(&["rustyswift_rt", "ts_error_object"], thin_vec![self.rb.addr_of(false, self.rb.deref(v, sp), sp)], sp);
            let d = self.object_downcast(o, &target, ty, sp);
            return Some(match kind {
                CastKind::Is => self.rb.method(d, "is_some", sp, ThinVec::new(), sp),
                CastKind::AsForce => {
                    let msg = format!("Could not cast value to '{}.{target}'", self.module_name());
                    self.rb.method(d, "expect", sp, thin_vec![self.rb.str_lit(&msg, sp)], sp)
                }
                _ => d,
            });
        }
        // from an `Any`: the class object it holds (`dyn_cast.rs`)
        if it.as_ref().is_some_and(|t| self.is_any_value_type(t)) && !self.is_sendable_class(&target) {
            if kind == CastKind::As {
                return None;
            }
            let v = if super::expr::is_place_like(inner) { self.place(inner, false) } else { self.expr(inner) };
            let o = self.rb.method(v, "__ts_dyn_object", sp, ThinVec::new(), sp);
            let d = self.object_downcast(o, &target, ty, sp);
            return Some(match kind {
                CastKind::Is => self.rb.method(d, "is_some", sp, ThinVec::new(), sp),
                CastKind::AsForce => {
                    let msg = format!("Could not cast value to '{}.{target}'", self.module_name());
                    self.rb.method(d, "expect", sp, thin_vec![self.rb.str_lit(&msg, sp)], sp)
                }
                _ => d,
            });
        }
        if self.is_dispatch_class(&target) {
            return Some(self.dispatch_cast(inner, kind, &target, ty, sp));
        }
        // to a `Sendable` class: from an `Arc<dyn P>` (`is_arc_existential`), or from an
        // `Rc<dyn …>` holding a `SharedObject`
        let sendable = self.is_sendable_class(&target);
        let arc = sendable && it.as_ref().is_some_and(|t| self.is_arc_existential(t));
        let storage = self.class_target_ty(ty, if sendable { "shared cast" } else { "cast" }, ty.span);
        let r_ = self.cast_source(inner, sp);
        let f = if arc {
            "ts_downcast_arc"
        } else if sendable {
            "ts_downcast_shared"
        } else {
            "ts_downcast"
        };
        let mut path = self.rb.global_path(&["rustyswift_rt", f], sp);
        path.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
            span: sp,
            args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(storage)), r::AngleBracketedArg::Arg(r::GenericArg::Type(self.rb.ty_infer(sp)))],
        })));
        let d = self.rb.call(self.rb.expr_path(path), thin_vec![r_], sp);
        Some(match kind {
            CastKind::AsOptional => d,
            CastKind::Is => self.rb.method(d, "is_some", sp, ThinVec::new(), sp),
            CastKind::AsForce => {
                let msg = format!("Could not cast value to '{}.{target}'", self.module_name());
                self.rb.method(d, "expect", sp, thin_vec![self.rb.str_lit(&msg, sp)], sp)
            }
            CastKind::As => return None,
        })
    }

    /// `error as? T`, `error is T`, `error as! T` for an `any Error` and a concrete type `T` that
    /// is not a class (an enum or struct of the program, or a Rust error such as `std.io.Error`,
    /// #427): `(&::rustyswift_rt::ts_error_cast::<T>(&*error)).ts_get()`, a copy of the error
    /// when `T` can be copied and a borrow of it otherwise. `None` for any other cast.
    fn error_value_cast(&mut self, inner: &Expr, kind: CastKind, ty: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        let it = self.type_of(inner).map(|t| self.norm_ty(&t))?;
        // `lastError as? T` with `lastError: Error?`: `nil` stays `nil`
        let optional = match &it.kind {
            TypeKind::Optional(w) if self.is_error_existential(&self.norm_cow(w)) => true,
            _ if self.is_error_existential(&it) => false,
            _ => return None,
        };
        // a concrete type: a path that is not a protocol (`any P`, `P`) or a generic parameter
        let TypeKind::Path(segs) = &ty.kind else { return None };
        let head = &segs[0].name.name;
        if segs.len() == 1 && (self.ix.protocols.contains_key(head) || super::ty::builtin_protocol(head).is_some() || self.is_generic_name(head) || head == "Error") {
            return None;
        }
        let target = self.ty(ty, TyPos::Other);
        let v = self.place(inner, false);
        // (an optional: the error inside `Some(__e)`, matched by reference)
        let (subject, v) = if optional { (Some(self.rb.addr_of(false, v, sp)), self.rb.deref(self.rb.expr_ident("__ts_err", sp), sp)) } else { (None, v) };
        let r_ = self.rb.addr_of(false, self.rb.deref(v, sp), sp);
        let mut path = self.rb.global_path(&["rustyswift_rt", "errors", "ts_error_cast"], sp);
        path.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
            span: sp,
            args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(target))],
        })));
        let c = self.rb.call(self.rb.expr_path(path), thin_vec![r_], sp);
        let c = self.rb.addr_of(false, c, sp);
        let mut d = self.rb.method(self.rb.paren(c, sp), "ts_get", sp, ThinVec::new(), sp);
        if let Some(subject) = subject {
            let some_pat = self.rb.pat_tuple_struct(self.rb.global_path(&["std", "option", "Option", "Some"], sp), thin_vec![*self.rb.pat_ident("__ts_err", false, sp)], sp);
            let none = self.rb.expr_path(self.rb.global_path(&["std", "option", "Option", "None"], sp));
            let arms = thin_vec![self.rb.arm(some_pat, None, d, sp), self.rb.arm(self.rb.pat_wild(sp), None, none, sp)];
            d = self.rb.match_(subject, arms, sp);
        }
        Some(match kind {
            CastKind::Is => self.rb.method(d, "is_some", sp, ThinVec::new(), sp),
            CastKind::AsForce => {
                let name: Vec<&str> = segs.iter().map(|s| s.name.name.as_str()).collect();
                let msg = format!("Could not cast value of type 'any Error' to '{}'", name.join("."));
                self.rb.method(d, "expect", sp, thin_vec![self.rb.str_lit(&msg, sp)], sp)
            }
            _ => d,
        })
    }

    /// `opt as? T` / `opt is T` / `opt as! T` with `opt: C?`:
    /// `match &opt { Some(__c) => { let __c = Clone::clone(__c); <__c as? T> }, None => None }`.
    fn optional_class_cast(&mut self, inner: &Expr, kind: CastKind, ty: &Type, wrapped: &Type, target: &str, sp: rustc_span::Span) -> PExpr {
        // a dictionary lookup's place is the stored value, not the optional the lookup gives
        let mut bare = inner;
        while let ExprKind::Paren(e) = &bare.kind {
            bare = e;
        }
        let v = if matches!(bare.kind, ExprKind::Subscript(..)) { self.expr(inner) } else { self.place(inner, false) };
        let subject = self.rb.addr_of(false, v, sp);
        let tmp = self.gensym("c");
        let scope = self.scope_save();
        self.bind_var(&tmp, Some(wrapped.clone()));
        self.fcx().locals.insert(tmp.clone());
        let id = Expr { kind: ExprKind::Ident(rustyswift_syntax::ast::Ident { name: tmp.clone(), span: inner.span }, vec![]), span: inner.span };
        let cast = Expr { kind: ExprKind::Cast(Box::new(id), kind, ty.clone()), span: inner.span };
        let some_v = self.expr(&cast);
        self.scope_restore(scope);
        let cl = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![self.rb.expr_ident(&tmp, sp)], sp);
        let body = self.rb.block(thin_vec![self.rb.local(self.rb.pat_ident(&tmp, false, sp), None, Some(cl), None, sp), self.rb.tail(some_v)], sp);
        let some_pat = self.rb.pat_tuple_struct(self.rb.global_path(&["std", "option", "Option", "Some"], sp), thin_vec![*self.rb.pat_ident(&tmp, false, sp)], sp);
        let none_v = match kind {
            CastKind::Is => self.rb.bool_lit(false, sp),
            CastKind::AsForce => {
                let msg = format!("Could not cast value to '{}.{target}'", self.module_name());
                let none = self.rb.expr_path(self.rb.global_path(&["std", "option", "Option", "None"], sp));
                self.rb.method(none, "expect", sp, thin_vec![self.rb.str_lit(&msg, sp)], sp)
            }
            _ => self.rb.expr_path(self.rb.global_path(&["std", "option", "Option", "None"], sp)),
        };
        let arms = thin_vec![
            self.rb.arm(some_pat, None, self.rb.block_expr(body, None), sp),
            self.rb.arm(self.rb.pat_wild(sp), None, none_v, sp),
        ];
        self.rb.match_(subject, arms, sp)
    }

    // ───────────────────────────────────────────── types

    /// The Rust type of a class reference (`Rc<C>`), a class existential (`Rc<dyn P>`) or
    /// `AnyObject`; `None` for any other type.
    pub fn class_ty(&mut self, t: &Type) -> Option<Box<r::Ty>> {
        let sp = self.sp(t.span);
        match &t.kind {
            // a class with subclasses: `Rc<dyn C__Class>` (a `C` or any subclass of it)
            TypeKind::Path(segs)
                if segs.len() == 1 && self.is_dispatch_class(&segs[0].name.name) && !self.is_generic_name(&segs[0].name.name) =>
            {
                Some(self.dispatch_ty_of(&segs[0].name.name, t, sp))
            }
            TypeKind::Path(segs) if segs.len() == 1 && self.is_class(&segs[0].name.name) && !self.is_generic_name(&segs[0].name.name) => {
                let p = self.type_path(segs, sp);
                let st = self.rb.ty_path(p);
                Some(self.rb.ty_global_generic(self.class_ref_path(&segs[0].name.name), thin_vec![st], sp))
            }
            _ if self.is_class_existential(t) => {
                let inner = match &t.kind {
                    TypeKind::Any(ps) => &ps[0],
                    _ => t,
                };
                let TypeKind::Path(segs) = &inner.kind else { return None };
                // (a class-constrained protocol with associated types: its companion, `assoc_exist.rs`)
                if let Some(info) = self.pat_exist.get(&segs[0].name.name) {
                    let n = &segs[0].name.name;
                    let args = &segs[0].generic_args;
                    if args.len() != info.primary.len() && !args.is_empty() {
                        self.err(t.span, format!("protocol type '{n}' specialized with {} arguments, but it has {} primary associated types", args.len(), info.primary.len()));
                        return Some(self.rb.ty_infer(sp));
                    }
                    if let Some(why) = info.unsupported.clone() {
                        self.diags.push(
                            rustyswift_syntax::Diagnostic::error(t.span, format!("'{}' is not supported in rustyswift: {why}", super::globals::type_source(t)))
                                .with_note(format!("use a generic parameter or `some {n}` instead")),
                        );
                        return Some(self.rb.ty_infer(sp));
                    }
                    // (`any P<Int>`: the companion with the primary associated types)
                    let path = if args.is_empty() {
                        self.rb.path(&[&format!("__TsDyn_{n}")], sp)
                    } else {
                        let rargs: ThinVec<Box<r::Ty>> = args.clone().iter().map(|a| self.ty(a, super::ty::TyPos::Other)).collect();
                        let mut path = self.rb.path(&[], sp);
                        path.segments.push(self.rb.segment(&format!("__TsDynC_{n}"), sp, Some(rargs)));
                        path
                    };
                    let d = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(path, false)], sp);
                    return Some(self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![d], sp));
                }
                let path = if segs[0].name.name == "AnyObject" && !self.ix.types.contains("AnyObject") {
                    self.rb.global_path(&["rustyswift_rt", "ClassObject"], sp)
                } else {
                    self.type_path(segs, sp)
                };
                let b = self.rb.trait_bound(path, false);
                let d = self.rb.ty_dyn(thin_vec![b], sp);
                let reference: &[&str] = if self.is_arc_existential(t) { &["std", "sync", "Arc"] } else { &["std", "rc", "Rc"] };
                Some(self.rb.ty_global_generic(reference, thin_vec![d], sp))
            }
            _ => None,
        }
    }

    /// The object type a `weak` / `unowned` property points to: the storage `C`, or `dyn P`.
    fn class_target_ty(&mut self, t: &Type, what: &str, span: rustyswift_syntax::Span) -> Box<r::Ty> {
        let sp = self.sp(t.span);
        if what == "cast"
            && let Some(c) = self.class_of_type(t).filter(|c| self.is_sendable_class(c))
        {
            self.err(span, format!("a cast to 'Sendable' class '{c}' from 'any Error' or 'AnyObject' is not supported yet"));
            return self.rb.ty_infer(sp);
        }
        match self.class_ty(t) {
            Some(rc) => match rc.kind {
                r::TyKind::Path(_, p) => match p.segments.last().and_then(|s| s.args.as_deref()) {
                    Some(r::GenericArgs::AngleBracketed(a)) => match a.args.first() {
                        Some(r::AngleBracketedArg::Arg(r::GenericArg::Type(t))) => t.clone(),
                        _ => self.rb.ty_infer(sp),
                    },
                    _ => self.rb.ty_infer(sp),
                },
                _ => self.rb.ty_infer(sp),
            },
            None => {
                self.err(span, format!("'{what}' may only be applied to class and class-bound protocol types"));
                self.rb.ty_infer(sp)
            }
        }
    }

    /// `::rustyswift_rt::WeakRef<C>` / `Unowned<C>` (`wrapper`) for a reference to `obj`, whose
    /// object type is `target` (`class_target_ty`); a `Sendable` class object (or an actor with
    /// `--threads`) is an `Arc`, so its reference is `WeakRef<C, Arc<C>>`.
    fn ref_wrapper_ty(&mut self, wrapper: &str, target: Box<r::Ty>, obj: &Type, sp: rustc_span::Span) -> Box<r::Ty> {
        let mut args = thin_vec![target.clone()];
        if self.class_of_type(obj).is_some_and(|c| self.is_sendable_class(&c)) || self.is_arc_existential(obj) {
            args.push(self.rb.ty_global_generic(&["std", "sync", "Arc"], thin_vec![target], sp));
        }
        self.rb.ty_global_generic(&["rustyswift_rt", wrapper], args, sp)
    }

    /// `+ use<T, …>` for a closure returned from a class method: the opaque type does not
    /// borrow `self`, so the object can go away while the closure lives.
    pub fn precise_capture_bound(&mut self, sp: rustc_span::Span) -> Option<r::GenericBound> {
        if !self.self_types.last().is_some_and(|n| self.is_class(n)) {
            return None;
        }
        let mut names: Vec<String> = self.generic_names.iter().flatten().cloned().collect();
        names.sort();
        names.dedup();
        let args = names.iter().map(|n| r::PreciseCapturingArg::Arg(self.rb.path(&[n], sp), r::DUMMY_NODE_ID)).collect();
        Some(r::GenericBound::Use(args, sp))
    }

    // ───────────────────────────────────────────── closures

    /// Capture-list bindings for a closure (`[weak self]`, `[x]`), and the implicit strong
    /// capture of `self` by an escaping closure. Returns the statements to run before the
    /// closure is created and how the closure body reaches `self`.
    pub fn closure_captures(&mut self, c: &Closure, is_move: bool, sp: rustc_span::Span) -> (ThinVec<r::Stmt>, Option<ClassSelf>, Vec<(String, RefOwnership)>) {
        let mut pre = ThinVec::new();
        let outer = self.class_self();
        let mut inner = outer.clone();
        let mut refs = vec![];
        let mut explicit_self = false;
        for cap in &c.captures {
            let csp = self.sp(cap.name.span);
            if cap.name.name == "self" {
                explicit_self = true;
                if outer.is_none() {
                    self.err(cap.name.span, "`self` can only be captured inside a class's methods and initializers");
                    continue;
                }
                match cap.ownership {
                    Some(RefOwnership::Weak) => {
                        let v = match &outer {
                            Some(ClassSelf::Weak(n)) => {
                                let r = self.rb.addr_of(false, self.rb.expr_ident(n, csp), csp);
                                self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], csp)
                            }
                            _ => {
                                let f = self.self_ref_field(csp).expect("strong self");
                                self.rb.method(f, "weak", csp, ThinVec::new(), csp)
                            }
                        };
                        pre.push(self.rb.local(self.rb.pat_ident("__weak_self", false, csp), None, Some(v), None, csp));
                        inner = Some(ClassSelf::Weak("__weak_self".into()));
                    }
                    Some(_) => {
                        let Some(f) = self.self_ref_field(csp) else {
                            self.err(cap.name.span, "`[unowned self]` needs `self` to be unwrapped first");
                            continue;
                        };
                        let v = self.rb.method(f, "unowned", csp, ThinVec::new(), csp);
                        pre.push(self.rb.local(self.rb.pat_ident("__unowned_self", false, csp), None, Some(v), None, csp));
                        inner = Some(ClassSelf::Unowned("__unowned_self".into()));
                    }
                    None => {
                        let v = self.class_self_value(csp).expect("self");
                        pre.push(self.rb.local(self.rb.pat_ident("__self", false, csp), None, Some(v), None, csp));
                        inner = Some(ClassSelf::Strong("__self".into()));
                    }
                }
                continue;
            }
            let id = mk(ExprKind::Ident(cap.name.clone(), vec![]), cap.name.span);
            let v = self.place(&id, false);
            let r = self.rb.addr_of(false, v, csp);
            let val = match cap.ownership {
                // `[rx]` of a local not used after the closure is created: the closure takes it
                // (a `Receiver` cannot be copied, #443)
                // `[n]` of a boxed variable (`boxes.rs`): its value now
                None if self.boxed_var(&cap.name.name).is_some() => self.expr(&id),
                None if self.last_captures.contains(&cap.name.span) => self.place(&id, false),
                None => self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], csp),
                Some(RefOwnership::Weak) => {
                    let s = self.rb.call_global(&["rustyswift_rt", "ts_strong"], thin_vec![r], csp);
                    refs.push((cap.name.name.clone(), RefOwnership::Weak));
                    self.rb.call_global(&["rustyswift_rt", "WeakRef", "from_optional"], thin_vec![s], csp)
                }
                Some(o) => {
                    refs.push((cap.name.name.clone(), o));
                    self.rb.call_global(&["rustyswift_rt", "Unowned", "from"], thin_vec![r], csp)
                }
            };
            pre.push(self.rb.local(self.rb.pat_ident(&cap.name.name, false, csp), None, Some(val), None, csp));
        }
        // `--implicit-copies`: a `move` closure gets its own copy of a capture that is used
        // after it is created (`copies.rs`)
        if is_move && self.implicit_copies {
            // (a copy the closure changes, `cur = cur?.next`, is its own `var`)
            let changed = super::lifted::changed_in(&c.body, self);
            for (n, id, lifetime) in self.capture_copy_stmts(c) {
                let why = if lifetime {
                    format!("the closure gets its own copy of `{n}`, so that `{n}` keeps its object alive until its scope ends, as in Swift")
                } else {
                    format!("the closure gets its own copy of `{n}`, which is used after the closure is created, or not owned here")
                };
                self.note_implicit_copy(c.body.span, &n, None, why);
                let v = self.place(&id, false);
                let r = self.rb.addr_of(false, v, sp);
                let val = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp);
                pre.push(self.rb.local(self.rb.pat_ident(&n, changed.contains(&n), sp), None, Some(val), None, sp));
            }
        }
        // an escaping closure that uses `self` keeps the object alive (a strong capture, as
        // in Swift): it owns a reference instead of borrowing the method's `&self`
        if !explicit_self
            && (is_move || !c.captures.is_empty())
            && matches!(&outer, Some(ClassSelf::Strong(_)))
            && self.block_uses_self(&c.body)
        {
            let v = self.class_self_value(sp).expect("self");
            pre.push(self.rb.local(self.rb.pat_ident("__self", false, sp), None, Some(v), None, sp));
            inner = Some(ClassSelf::Strong("__self".into()));
        }
        (pre, inner, refs)
    }

    /// `guard let self else { … }` in a `[weak self]` closure.
    pub fn guard_let_self(&mut self, else_block: &Block, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) -> bool {
        let Some(ClassSelf::Weak(n)) = self.class_self() else { return false };
        let v = self.rb.method(self.rb.expr_ident(&n, sp), "get", sp, ThinVec::new(), sp);
        let p = self.rb.pat_some(self.rb.pat_ident("__self", false, sp), sp);
        let els = self.block(else_block);
        out.push(self.rb.local(p, None, Some(v), Some(els), sp));
        self.fcx().class_self = Some(ClassSelf::Strong("__self".into()));
        true
    }

    /// Does a closure body use `self` (explicitly, or through an implicit member)?
    fn block_uses_self(&self, b: &Block) -> bool {
        let mut found = false;
        walk_block(b, &mut |e| {
            match &e.kind {
                ExprKind::SelfValue => found = true,
                ExprKind::Ident(id, _) if self.implicit_member_of(id).is_some_and(|k| !matches!(k, crate::index::MemberKind::StaticMethod | crate::index::MemberKind::StaticVar)) => {
                    found = true
                }
                _ => {}
            }
            !found
        });
        found
    }

    // ───────────────────────────────────────────── declarations

    /// A class inherits from a class and conforms to protocols: a value type in its inheritance
    /// clause (`class C: [String: Int]`, `class C: Int`) is Swift's error.
    fn check_class_inherits(&mut self, s: &StructDecl) {
        const VALUE_TYPES: &[&str] = &[
            "Int", "Int8", "Int16", "Int32", "Int64", "UInt", "UInt8", "UInt16", "UInt32", "UInt64", "Double", "Float", "Bool", "String", "Character",
            "Substring", "Array", "Dictionary", "Set", "Optional", "Range", "ClosedRange", "Result",
        ];
        for t in &s.inherits {
            let value = match &t.kind {
                TypeKind::Array(_) | TypeKind::Dictionary(..) | TypeKind::Optional(_) | TypeKind::Tuple(..) | TypeKind::Function { .. } => true,
                TypeKind::Path(segs) if segs.len() == 1 => {
                    let n = segs[0].name.name.as_str();
                    // (`ix.structs` has the classes too)
                    (self.ix.structs.contains_key(n) && !self.ix.classes.contains_key(n))
                        || self.ix.enums.contains_key(n)
                        || (VALUE_TYPES.contains(&n) && !self.ix.types.contains(n) && !self.ix.protocols.contains_key(n))
                }
                _ => false,
            };
            if value {
                self.err(s.name.span, format!("inheritance from non-protocol, non-class type '{}'", super::globals::type_source(t)));
            }
        }
    }

    /// A `class` declaration and its extensions.
    pub fn class_item(&mut self, it: &Item, s: &StructDecl, exts: Vec<&Item>) -> ThinVec<Box<r::Item>> {
        let sp = self.sp(it.span);
        let name = &s.name;
        let public = it.vis == Visibility::Public;
        let info = self.ix.classes.get(&name.name).cloned().unwrap_or_default();
        self.check_sendable_class(s);
        self.check_class_inherits(s);
        self.self_types.push(name.name.clone());
        self.push_generics(&s.generics);

        let mut all_members: Vec<&Item> = s.members.iter().collect();
        let mut conformances: Vec<&Type> = s.inherits.iter().collect();
        let mut conditional: Vec<(&Item, &ExtensionDecl)> = vec![];
        for x in &exts {
            if let ItemKind::Extension(xd) = &x.kind {
                if !xd.where_clause.is_empty() {
                    // `extension Stack where Element: Comparable`: its own impl, with the predicates
                    // `extension Cache: CustomStringConvertible where Value: …` prints its
                    // `description` when the instantiation meets the predicates
                    // (`ts_conditional_description`)
                    let only_description = xd.inherits.iter().all(|t| type_head_name(t).is_some_and(|n| n == "CustomStringConvertible" && !self.ix.protocols.contains_key(&n)));
                    if !xd.inherits.is_empty() && (!only_description || self.in_hierarchy(&name.name)) {
                        self.err(x.span, "conditional conformances of classes are not supported yet (except `CustomStringConvertible` on a class without subclasses)");
                    }
                    conditional.push((*x, xd));
                    continue;
                }
                all_members.extend(xd.members.iter());
                conformances.extend(xd.inherits.iter());
            }
        }
        for m in &all_members {
            match &m.kind {
                ItemKind::Func(_) if m.mods.is_mutating => self.err(m.span, "'mutating' is not valid on instance methods in classes"),
                ItemKind::Func(_) if m.mods.is_consuming => self.err(m.span, "'consuming' is not valid on instance methods in classes"),
                ItemKind::Func(f) if f.name.name == "hash" && !m.mods.is_static && matches!(f.params.as_slice(), [p] if p.label.as_ref().is_some_and(|l| l.name == "into")) => {
                    self.class_hashers.insert(name.name.clone());
                }
                ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static && (v.will_set.is_some() || v.did_set.is_some()) => {
                    self.err(m.span, "property observers on class properties are not supported yet")
                }
                ItemKind::Var(v) if m.mods.ownership.is_some() && (v.getter.is_some() || m.mods.is_static) => {
                    self.err(m.span, "`weak` and `unowned` apply only to stored instance properties")
                }
                _ => {}
            }
        }

        let eq_members: Vec<&Item> = all_members.iter().copied().filter(|m| matches!(&m.kind, ItemKind::Func(f) if is_operator_name(&f.name.name))).collect();
        // a class with a superclass or subclasses (`hier.rs`)
        if self.in_hierarchy(&name.name) {
            all_members.retain(|m| !matches!(&m.kind, ItemKind::Func(f) if is_operator_name(&f.name.name)));
            let mut out = self.hier_class_item(it, s, &all_members, &conformances, !conditional.is_empty());
            // operator functions: their body functions, on the storage (`Animal::ts_op_eq`)
            let nsp = self.sp(name.span);
            let (g, self_ty) = match self.hier_generics(&name.name).filter(|g| !g.params.is_empty()) {
                // `impl<T: …> Node<T>`
                Some(g) => {
                    let args = g.params.iter().map(|p| self.rb.ty_name(p.ident.name.as_str(), nsp)).collect();
                    let path = self.rb.path_from_segments(thin_vec![self.rb.segment(&name.name, nsp, Some(args))], nsp);
                    (g, self.rb.ty_path(path))
                }
                None => (self.rb.generics(ThinVec::new(), ThinVec::new(), nsp), self.rb.ty_name(&name.name, nsp)),
            };
            let (mut assoc, mut items) = (ThinVec::new(), ThinVec::new());
            for m in &eq_members {
                if let ItemKind::Func(f) = &m.kind {
                    self.operator_fn(m, f, Some((&name.name, &g, &self_ty)), &mut assoc, &mut items);
                }
            }
            if !assoc.is_empty() {
                out.push(self.rb.impl_(g, None, self_ty, assoc, sp));
            }
            out.extend(items);
            self.lowered_classes.push((name.name.clone(), name.span, None));
            self.generic_names.pop();
            self.self_types.pop();
            return out;
        }

        // generics: `C<T: Clone + 'static>` (a class object is `'static`)
        let mut g = self.generics(&s.generics, vec![]);
        for p in g.params.iter_mut() {
            let lsp = p.ident.span;
            p.bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, lsp) }));
        }
        let nsp = self.sp(name.span);
        let args: ThinVec<_> = s.generics.params.iter().map(|p| self.rb.ty_name(&p.name.name, self.sp(p.name.span))).collect();
        let self_ty = self.rb.ty_path(self.rb.path_from_segments(thin_vec![self.rb.segment(&name.name, nsp, Some(args))], nsp));

        // the storage struct
        let mut fields = ThinVec::new();
        let selfref_ty = if self.is_sendable_class(&name.name) { "SendableSelfRef" } else { "SelfRef" };
        let selfref = self.rb.ty_global_generic(&["rustyswift_rt", selfref_ty], thin_vec![self_ty.clone()], nsp);
        fields.push(self.rb.field_def(Some(self.rb.ident("__rustyswift_self", nsp)), selfref, false, nsp));
        for p in &info.props {
            let psp = self.sp(p.span);
            let ty = self.prop_storage_ty(p);
            fields.push(self.rb.field_def(Some(self.rb.ident(&p.name, psp)), ty, public, psp));
        }
        // threaded mode: an actor's serial executor (`actor.rs`)
        let threaded_actor = self.is_threaded_actor(&name.name);
        if threaded_actor {
            let q = self.rb.ty_path(self.rb.global_path(&["rustyswift_rt", "task", "ActorQueue"], nsp));
            fields.push(self.rb.field_def(Some(self.rb.ident("__ts_queue", nsp)), q, false, nsp));
        }
        let mut out = ThinVec::new();
        let st = r::ItemKind::Struct(self.ident(name), g.clone(), r::VariantData::Struct { fields, recovered: r::Recovered::No });
        out.push(self.rb.item(st, r::AttrVec::new(), public, sp));
        if threaded_actor {
            out.push(self.actor_queue_impl(&name.name, &g, self_ty.clone(), nsp));
        }

        // `impl ::rustyswift_rt::Class for C`: the printed name
        let custom = conformances.iter().filter_map(|c| type_head_name(c)).any(|n| {
            n == "CustomStringConvertible" || (self.ix.protocols.contains_key(&n) && self.ix.owners_for(&n).iter().any(|p| p == "CustomStringConvertible"))
        });
        let mut class_items = ThinVec::new();
        let qual = format!("{}.{}", self.module_name(), crate::nested::qualified_name(crate::file_private::source_name(&name.name)));
        let c = r::ConstItem {
            defaultness: r::Defaultness::Implicit,
            ident: self.rb.ident("NAME", nsp),
            generics: self.rb.generics(ThinVec::new(), ThinVec::new(), nsp),
            ty: {
                let s = self.rb.ty_name("str", nsp);
                self.rb.ty_static_ref(s, nsp)
            },
            body: Some(self.rb.str_lit(&qual, nsp)),
            define_opaque: None,
        };
        class_items.push(self.rb.assoc(r::AssocItemKind::Const(Box::new(c)), false, nsp));
        let cond_custom = conditional.iter().any(|(_, xd)| xd.inherits.iter().any(|t| type_head_name(t).as_deref() == Some("CustomStringConvertible")));
        // `description` from a protocol extension (`extension Named { var description … }`)
        let desc_via = if custom { self.description_protocol(&conformances, &all_members) } else { None };
        // a program protocol refining `CustomStringConvertible`: its trait requires
        // `SwiftDescription` of the storage too
        let via_protocol = conformances.iter().filter_map(|c| type_head_name(c)).any(|n| {
            n != "CustomStringConvertible" && self.ix.protocols.contains_key(&n) && self.ix.owners_for(&n).iter().any(|p| p == "CustomStringConvertible")
        });
        let desc_body = if custom {
            Some(match &desc_via {
                Some(p) => self.rb.call(self.rb.expr_path(self.rb.path(&[p.as_str(), "description"], nsp)), thin_vec![self.rb.expr_ident("self", nsp)], nsp),
                None => self.rb.method(self.rb.expr_ident("self", nsp), "description", nsp, ThinVec::new(), nsp),
            })
        } else if !s.generics.params.is_empty() {
            // `module.Box<Swift.Int>`
            let name_expr = self.rb.expr_path(self.rb.path(&["Self", "NAME"], nsp));
            let mut e = self.rb.call_global(&["std", "string", "String", "from"], thin_vec![name_expr], nsp);
            for (i, p) in s.generics.params.iter().enumerate() {
                let sep = if i == 0 { "<" } else { ", " };
                e = self.rb.binary(r::BinOpKind::Add, nsp, e, self.rb.str_lit(sep, nsp), nsp);
                let mut path = self.rb.global_path(&["rustyswift_rt", "swift_type_name"], nsp);
                let t = self.rb.ty_name(&p.name.name, nsp);
                path.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
                    span: nsp,
                    args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(t))],
                })));
                let call = self.rb.call(self.rb.expr_path(path), ThinVec::new(), nsp);
                let r_ = self.rb.addr_of(false, call, nsp);
                e = self.rb.binary(r::BinOpKind::Add, nsp, e, r_, nsp);
            }
            Some(self.rb.binary(r::BinOpKind::Add, nsp, e, self.rb.str_lit(">", nsp), nsp))
        } else {
            None
        };
        // a conditional `CustomStringConvertible`: `description` when the instantiation has it
        // (`impl TsConditionalDescription for C<…> where …`, below), else the default
        let desc_body = if cond_custom && !custom {
            let dflt = desc_body.unwrap_or_else(|| {
                let n = self.rb.expr_path(self.rb.path(&["Self", "NAME"], nsp));
                self.rb.call_global(&["std", "string", "String", "from"], thin_vec![n], nsp)
            });
            let probe = self.rb.call_global(&["rustyswift_rt", "ts_conditional_description"], thin_vec![self.rb.expr_ident("self", nsp)], nsp);
            let clo = self.rb.closure(thin_vec![], None, dflt, false, nsp);
            Some(self.rb.method(probe, "unwrap_or_else", nsp, thin_vec![clo], nsp))
        } else {
            desc_body
        };
        if let Some(body) = desc_body {
            let ret = self.rb.ty_path(self.rb.global_path(&["std", "string", "String"], nsp));
            let f = self.rb.fn_(
                self.rb.ident("ts_description", nsp),
                self.rb.generics(ThinVec::new(), ThinVec::new(), nsp),
                thin_vec![self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), nsp)],
                Some(ret),
                Some(self.rb.block_of_expr(body)),
                false,
                nsp,
            );
            class_items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, nsp));
        }
        let class_path = self.rb.global_path(&["rustyswift_rt", "Class"], nsp);
        out.push(self.rb.impl_(g.clone(), Some(class_path), self_ty.clone(), class_items, sp));
        out.extend(self.actor_sendable_impl(&name.name, public, &g, self_ty.clone(), sp));

        // route members: crate-protocol requirements into `impl P for C`
        // conforming to `P: Q` conforms to `Q` too, as for structs
        let named: Vec<String> = conformances.iter().filter_map(|c| type_head_name(c)).collect();
        let mut parents: Vec<String> = vec![];
        for n in &named {
            if self.ix.protocols.contains_key(n) {
                for p in self.ix.owners_for(n) {
                    if self.ix.protocols.contains_key(&p) && !named.contains(&p) && !parents.contains(&p) {
                        parents.push(p);
                    }
                }
            }
        }
        let parent_tys: Vec<Type> = parents
            .into_iter()
            .map(|p| Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: p, span: it.span }, generic_args: vec![] }]), span: it.span })
            .collect();
        let trait_impls: Vec<(&Type, String)> = conformances
            .iter()
            .copied()
            .chain(parent_tys.iter())
            .filter_map(|c| type_head_name(c).map(|n| (c, n)))
            .filter(|(_, n)| self.ix.protocols.contains_key(n) && !self.is_class(n))
            .collect();
        // a stored property that satisfies a property requirement (`let name: String` for
        // `var name: String { get }`) stays a field; the impl gets a getter `{ self.name }`
        let witnesses: Vec<(usize, Item)> = all_members
            .iter()
            .flat_map(|m| {
                let key = super::item::member_key(m);
                trait_impls
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, pname))| key.as_ref().is_some_and(|k| self.ix.protocols.get(pname).is_some_and(|p| p.properties.contains(k))))
                    .map(|(i, _)| (i, *m))
                    .collect::<Vec<_>>()
            })
            .filter_map(|(i, m)| {
                let ItemKind::Var(v) = &m.kind else { return None };
                if v.getter.is_some() || m.mods.is_static {
                    return None;
                }
                let id = match &v.pattern.kind {
                    PatternKind::Ident(id) => id.clone(),
                    PatternKind::Typed(p, _) if let PatternKind::Ident(id) = &p.kind => id.clone(),
                    _ => return None,
                };
                let ty = info.prop(&id.name).and_then(|p| p.ty.clone())?;
                let sp = m.span;
                let body = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), id.clone()), span: sp };
                let getter = Block { stmts: vec![Stmt { kind: StmtKind::Expr(body), span: sp }], span: sp };
                // a `{ get set }` requirement: `set { self.name = newValue }`
                let setter = (!v.is_let && self.ix.protocols.get(&trait_impls[i].1).is_some_and(|p| p.settable.contains(&id.name))).then(|| {
                    let field = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), id.clone()), span: sp };
                    let value = Expr { kind: ExprKind::Ident(Ident { name: "newValue".into(), span: sp }, vec![]), span: sp };
                    let assign = Expr { kind: ExprKind::Assign(AssignOp::Assign, Box::new(field), Box::new(value)), span: sp };
                    Accessor { param: None, span: sp, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(assign), span: sp }], span: sp } }
                });
                let var = VarDecl { is_let: false, pattern: Pattern { kind: PatternKind::Ident(id), span: sp }, ty: Some(ty), init: None, getter: Some(getter), setter, will_set: None, did_set: None, settable: false };
                Some((i, Item { attrs: vec![], vis: m.vis, mods: Default::default(), kind: ItemKind::Var(var), span: sp }))
            })
            .collect();
        let mut routed: Vec<Vec<&Item>> = vec![vec![]; trait_impls.len()];
        for (i, w) in &witnesses {
            routed[*i].push(w);
        }
        let mut inherent: Vec<&Item> = vec![];
        let mut deinit: Option<&Block> = None;
        for m in &all_members {
            match &m.kind {
                ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => continue, // stored: a field
                ItemKind::Func(f) if is_operator_name(&f.name.name) => continue,
                ItemKind::Deinit(b) => {
                    deinit = Some(b);
                    continue;
                }
                _ => {}
            }
            let key = super::item::member_key(m);
            // (an initializer stays inherent: a requirement's witness is a hidden method calling
            // it, `self_reqs.rs`)
            let target = key.as_ref().filter(|_| !matches!(m.kind, ItemKind::Init(_))).and_then(|k| {
                trait_impls.iter().position(|(_, pname)| self.ix.protocols.get(pname).is_some_and(|p| p.is_witness(k)))
            });
            match target {
                Some(i) => routed[i].push(m),
                None => inherent.push(m),
            }
        }

        // inherent impl: initializers and methods
        let mut assoc = ThinVec::new();
        let has_init = all_members.iter().any(|m| matches!(m.kind, ItemKind::Init(_)));
        if info.default_init {
            let decl = InitDecl { failable: false, generics: Generics::default(), params: vec![], effects: Effects::default(), body: Some(Block { stmts: vec![], span: name.span }), kw_span: name.span, rust_base: None };
            let m = Item { attrs: vec![], vis: it.vis, mods: Modifiers::default(), kind: ItemKind::Init(decl.clone()), span: name.span };
            if let Some(f) = self.class_init(&m, &decl) {
                assoc.push(self.rb.assoc(r::AssocItemKind::Fn(f), true, nsp));
            }
        } else if !has_init {
            let missing: Vec<&str> = info.props.iter().filter(|p| p.default.is_none()).map(|p| p.name.as_str()).collect();
            self.err_with_note(
                name.span,
                format!("class '{}' has no initializers", name.name),
                format!("stored property '{}' has no initial value; add an `init` that assigns it", missing.first().copied().unwrap_or("?")),
            );
        }
        // a method that prints one of the class's type parameters gets a `SwiftDescription`
        // bound for it, as a generic struct's does (#233)
        self.inherent_type_params = self.describe_type_params(&s.generics).map(|own| {
            let names: HashSet<String> = own.keys().cloned().collect();
            // (all members: a printed stored property `value: T` counts)
            let by_method = super::describe::describe_methods(&names, &all_members);
            (own, by_method)
        });
        for m in &inherent {
            let msp = self.sp(m.span);
            match &m.kind {
                ItemKind::Init(init) => {
                    if let Some(f) = self.class_init(m, init) {
                        assoc.push(self.rb.assoc(r::AssocItemKind::Fn(f), true, msp));
                    }
                }
                _ => self.member_into(m, &mut assoc, FnKind::Method, false),
            }
        }
        self.inherent_type_params = None;
        // `static func ==`: its body function (`Point::ts_op_eq`); `class_eq_impls` adds the
        // `PartialEq` impl
        let mut eq_items = ThinVec::new();
        for m in &eq_members {
            if let ItemKind::Func(f) = &m.kind {
                self.operator_fn(m, f, Some((&name.name, &g, &self_ty)), &mut assoc, &mut eq_items);
            }
        }
        out.extend(eq_items);
        self.lowered_classes.push((name.name.clone(), name.span, Some((g.clone(), self_ty.clone()))));
        if !assoc.is_empty() {
            out.push(self.rb.impl_(g.clone(), None, self_ty.clone(), assoc, sp));
        }
        for (x, xd) in &conditional {
            let xsp = self.sp(x.span);
            // `extension Box where T == Int` (`same_type.rs` put `Int` in the members): the
            // members are for that instantiation only, `impl Box<i64>`, as for a struct
            let names: Vec<String> = s.generics.params.iter().map(|p| p.name.name.clone()).collect();
            let (subst, rest) = crate::same_type::ext_substitution(&names, &xd.where_clause);
            let (mut cg, cself_ty) = if subst.is_empty() {
                (self.generics(&s.generics, xd.where_clause.iter().collect()), self_ty.clone())
            } else {
                let kept = Generics { params: s.generics.params.iter().filter(|p| !subst.contains_key(&p.name.name)).cloned().collect(), where_clause: vec![], span: s.generics.span };
                let cg = self.generics(&kept, rest.iter().collect());
                let args: ThinVec<_> = s
                    .generics
                    .params
                    .iter()
                    .map(|p| match subst.get(&p.name.name) {
                        Some(t) => self.ty(t, TyPos::Other),
                        None => self.rb.ty_name(&p.name.name, self.sp(p.name.span)),
                    })
                    .collect();
                (cg, self.rb.ty_path(self.rb.path_from_segments(thin_vec![self.rb.segment(&name.name, nsp, Some(args))], nsp)))
            };
            for p in cg.params.iter_mut() {
                let lsp = p.ident.span;
                p.bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, lsp) }));
            }
            self.push_generics(&Generics { params: s.generics.params.clone(), where_clause: xd.where_clause.clone(), span: s.generics.span });
            let mut a = ThinVec::new();
            for m in &xd.members {
                self.member_into(m, &mut a, FnKind::Method, false);
            }
            if xd.inherits.iter().any(|t| type_head_name(t).as_deref() == Some("CustomStringConvertible")) {
                let src = "impl ::rustyswift_rt::TsConditionalDescription for __TsSelf { fn ts_conditional_description(&self) -> ::std::string::String { Self::description(self) } }";
                out.extend(self.glue_impl(src, &cg, &cself_ty, |_, _| {}, xsp));
            }
            out.push(self.rb.impl_(cg.clone(), None, cself_ty.clone(), a, xsp));
            // `b[i]` reaches the subscript through `SubscriptGet` under the requirements too
            for m in &xd.members {
                if let ItemKind::Subscript(sd) = &m.kind {
                    self.subscript_impls(m, sd, &cg, &cself_ty, &mut out);
                }
            }
            self.generic_names.pop();
        }
        // `g[r, c]` on an object: the accessors take `&self` (the fields are cells); the runtime
        // traits are implemented for the storage and, for assignments through a shared
        // reference, for `&C` (#235)
        for m in &all_members {
            if let ItemKind::Subscript(s) = &m.kind {
                self.subscript_impls(m, s, &g, &self_ty, &mut out);
                // (`SubscriptGet` already has the runtime's blanket impl for `&S`)
                if s.setter.is_some() {
                    let shared = self.rb.ty_ref(false, self_ty.clone(), self.sp(m.span));
                    let mut both = ThinVec::new();
                    self.subscript_impls(m, s, &g, &shared, &mut both);
                    out.extend(both.into_iter().skip(1));
                }
            }
        }
        // protocol impls (on the storage: `impl P for C`)
        for (i, (pty, pname)) in trait_impls.iter().enumerate() {
            let mut a = ThinVec::new();
            for m in &routed[i] {
                self.member_into(m, &mut a, FnKind::Method, false);
            }
            for m in self.shadowing_members(pname, &name.name, &all_members) {
                self.member_into(&m, &mut a, FnKind::Method, false);
            }
            self.settable_witnesses(pname, &mut a);
            self.push_inferred_assoc_types(&name.name, pname, &all_members, &mut a);
            let psp = self.sp(pty.span);
            let TypeKind::Path(segs) = &pty.kind else { continue };
            let path = self.type_path(segs, psp);
            out.push(self.rb.impl_(g.clone(), Some(path), self_ty.clone(), a, sp));
            // `any P` is copyable (#201): the object implements `P`, so it needs the hidden copy
            // method too. An `any P` holds the shared reference (`Rc<C>`, `Clone`), never the
            // object, so this one is never called.
            if self.clone_protos.contains(pname) {
                let meta = if self.existential_protos.contains(pname.as_str()) { format!("fn __ts_meta_{pname}(&self) -> ::std::rc::Rc<dyn __TsMeta_{pname}> where Self: 'static {{ ::std::unreachable!() }}") } else { String::new() };
                let src = format!(
                    "impl __TsClone_{pname} for __TsSelf {{ fn __ts_clone_{pname}(&self) -> ::std::boxed::Box<dyn {pname}> where Self: 'static {{ ::std::unreachable!() }} fn __ts_as_any_{pname}(&self) -> &dyn ::std::any::Any where Self: 'static {{ self }} {meta} }}"
                );
                for mut glue in crate::tokens::parse_items(&self.sess.psess, &src, sp) {
                    if let r::ItemKind::Impl(imp) = &mut glue.kind {
                        imp.generics = g.clone();
                        imp.self_ty = self_ty.clone();
                    }
                    out.push(glue);
                }
            }
        }
        // `S: AsyncSequence` (on the storage; the runtime forwards `Rc<C>` to it)
        let async_impls = self.async_conformance_impls(&conformances, &all_members, &g, &self_ty, sp);
        out.extend(async_impls);
        if custom {
            self.display_via = desc_via.clone();
            out.push(self.display_impl(&g, &self_ty, true, sp));
            if via_protocol {
                let src = format!(
                    "impl ::rustyswift_rt::SwiftDescription for __TsSelf {{ fn ts_type_name(__n: &mut ::rustyswift_rt::TypeName) {{ __n.name({:?}); }} fn description(&self) -> ::std::string::String {{ ::std::string::ToString::to_string(self) }} }}",
                    crate::file_private::source_name(&name.name)
                );
                out.extend(self.glue_impl(&src, &g, &self_ty, |_, _| {}, sp));
            }
        }
        out.push(self.class_debug_impl(&g, &self_ty, sp));
        // deinit → Drop
        if let Some(b) = deinit {
            self.fns.push(FnCtx { self_ref: true, class_self: Some(ClassSelf::Strong("self".into())), ..Default::default() });
            let body = self.fn_body(b, None, false);
            self.fns.pop();
            let f = self.rb.fn_(
                self.rb.ident("drop", nsp),
                self.rb.generics(ThinVec::new(), ThinVec::new(), nsp),
                thin_vec![self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Mut), nsp)],
                None,
                Some(body),
                false,
                nsp,
            );
            let path = self.rb.global_path(&["std", "ops", "Drop"], nsp);
            out.push(self.rb.impl_(g.clone(), Some(path), self_ty.clone(), thin_vec![self.rb.assoc(r::AssocItemKind::Fn(f), false, nsp)], sp));
        }
        self.generic_names.pop();
        self.self_types.pop();
        out
    }

    /// `Node` written bare inside the generic class `Node<K, V>` itself: `Node<K, V>`.
    fn with_own_generic_args(&self, t: Type) -> Type {
        if let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && seg.generic_args.is_empty()
            && self.self_types.last().is_some_and(|c| *c == seg.name.name)
            && let Some(info) = self.ix.classes.get(&seg.name.name)
            && !info.generic_params.is_empty()
        {
            let args = info.generic_params.iter().map(|g| crate::index::named_type(g)).collect();
            return Type { kind: TypeKind::Path(vec![PathSegment { name: seg.name.clone(), generic_args: args }]), span: t.span };
        }
        t
    }

    /// The field type of a stored property.
    pub(super) fn prop_storage_ty(&mut self, p: &ClassProp) -> Box<r::Ty> {
        let psp = self.sp(p.span);
        let Some(t) = p.ty.clone() else {
            self.err_with_note(p.span, format!("cannot infer the type of stored property `{}` from its initializer", p.name), format!("add a type annotation: `var {}: <Type> = …`", p.name));
            return self.rb.ty_infer(psp);
        };
        // the `var`s of an `Arc` class (a threaded actor's, `actor.rs`; an `@unchecked
        // Sendable` class's, `sendable.rs`) are `SyncField`s
        let cell = if self.self_types.last().is_some_and(|c| self.is_sendable_class(c)) { "SyncField" } else { "Field" };
        let field = |this: &mut Self, inner: Box<r::Ty>| this.rb.ty_global_generic(&["rustyswift_rt", cell], thin_vec![inner], psp);
        match p.kind {
            PropKind::Let => self.ty(&t, TyPos::Other),
            PropKind::Var => {
                let i = self.ty(&t, TyPos::Other);
                field(self, i)
            }
            PropKind::Weak => {
                let TypeKind::Optional(inner) = &self.norm_cow(&t).kind else {
                    self.err(p.span, format!("'weak' variable should have optional type '{}?'", type_head_name(&t).unwrap_or_default()));
                    return self.rb.ty_infer(psp);
                };
                let inner = self.with_own_generic_args((**inner).clone());
                let target = self.class_target_ty(&inner, "weak", p.span);
                let w = self.ref_wrapper_ty("WeakRef", target, &inner, psp);
                field(self, w)
            }
            PropKind::UnownedLet | PropKind::UnownedVar => {
                let t = self.with_own_generic_args(t);
                let target = self.class_target_ty(&t, "unowned", p.span);
                let u = self.ref_wrapper_ty("Unowned", target, &t, psp);
                if p.kind == PropKind::UnownedVar { field(self, u) } else { u }
            }
        }
    }

    /// A class `init`: Swift's two phases. Phase 1 assigns `__self_<p>` locals; then
    /// `let __self_obj = ::rustyswift_rt::alloc(|__this| Self { … });` and phase 2 uses `self`.
    /// A `convenience init` delegates: `let __self_obj = Self::init…(…);`.
    pub fn class_init(&mut self, m: &Item, init: &InitDecl) -> Option<Box<r::Fn>> {
        let sp = self.sp(m.span);
        let cname = self.self_type_name()?;
        let info = self.ix.classes.get(&cname).cloned().unwrap_or_default();
        let name = crate::index::init_mangled(init);
        self.push_generics(&init.generics);
        let generics = self.generics(&init.generics, vec![]);
        let mut params = ThinVec::new();
        let deref_names = self.lower_params(&init.params, &mut params);
        let throws = init.effects.throws.is_some();
        let self_ty = self.rb.ty_name("Self", sp);
        // a class with subclasses constructs a `Rc<dyn C__Class>` (`hier.rs`)
        let rc = if self.is_dispatch_class(&cname) { self.dispatch_ty(&cname, sp) } else { self.rb.ty_global_generic(self.class_ref_path(&cname), thin_vec![self_ty], sp) };
        let ret = if init.failable { self.rb.ty_global_generic(&["std", "option", "Option"], thin_vec![rc], sp) } else { rc };
        let ret = if throws { self.result_ty(ret, &init.effects, sp) } else { ret };
        let body = init.body.as_ref()?;
        let bsp = self.sp(body.span);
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
        let delegation = body.stmts.iter().position(|s| delegating_init(s).is_some());
        if m.mods.is_convenience {
            let Some(j) = delegation else {
                self.err(init.kw_span, "a 'convenience' initializer must delegate with 'self.init(…)'");
                self.fns.pop();
                self.generic_names.pop();
                return None;
            };
            // before the delegation there is no `self` at all
            self.fcx().init = None;
            self.stmts_into(&body.stmts[..j], &mut stmts);
            let (call, call_span) = delegating_init(&body.stmts[j]).expect("delegation");
            let csp = self.sp(call_span);
            let failable_target = match &call.kind {
                ExprKind::Call(_, args) => self.method_on(&cname, "init", args).is_some_and(|f| f.failable),
                _ => false,
            };
            let v = self.expr(&call);
            if failable_target {
                let p = self.rb.pat_some(self.rb.pat_ident("__self_obj", false, csp), csp);
                let none = self.rb.expr_global(&["std", "option", "Option", "None"], csp);
                let none = if throws { self.ok(none) } else { none };
                let ret_ = self.rb.ret(Some(none), csp);
                let els = self.rb.block(thin_vec![self.rb.semi(ret_)], csp);
                stmts.push(self.rb.local(p, None, Some(v), Some(els), csp));
            } else {
                stmts.push(self.rb.local(self.rb.pat_ident("__self_obj", false, csp), None, Some(v), None, csp));
            }
            self.fcx().class_self = Some(ClassSelf::Strong("__self_obj".into()));
            self.stmts_into(&body.stmts[j + 1..], &mut stmts);
        } else {
            if let Some(j) = delegation {
                self.err_with_note(
                    body.stmts[j].span,
                    "initializer delegation ('self.init') is only allowed in a 'convenience' initializer",
                    "mark this initializer `convenience`",
                );
            }
            // phase 1: a local per stored property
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
            let k = self.alloc_point(&body.stmts, &info);
            self.fcx().defers.push(super::DeferScope::default());
            for st in &body.stmts[..k] {
                self.stmt_into(st, &mut stmts);
                self.note_moved_param(st);
            }
            if self.fcx().defers.pop().is_some_and(|d| !d.blocks.is_empty()) {
                self.err(body.span, "`defer` in an initializer before all stored properties are set is not supported yet");
            }
            let asp = body.stmts.get(k).map_or(bsp.shrink_to_hi(), |s| self.sp(s.span).shrink_to_lo());
            let alloc = self.class_alloc_expr(asp);
            stmts.push(self.rb.local(self.rb.pat_ident("__self_obj", false, asp), None, Some(alloc), None, asp));
            self.fcx().init = None;
            self.fcx().class_self = Some(ClassSelf::Strong("__self_obj".into()));
            self.stmts_into(&body.stmts[k..], &mut stmts);
        }
        let end = self.class_init_value(bsp.shrink_to_hi());
        stmts.push(self.rb.tail(end));
        self.fns.pop();
        self.generic_names.pop();
        let block = self.rb.block(stmts, bsp);
        let id = self.rb.ident(&name, self.sp(init.kw_span));
        Some(self.rb.fn_(id, generics, params, Some(ret), Some(block), init.effects.is_async, sp))
    }

    /// After `self.p = param` in phase 1 (a non-`Copy` parameter, now moved into the
    /// property's local), reads of `param` read the property instead.
    pub(super) fn note_moved_param(&mut self, s: &Stmt) {
        let StmtKind::Expr(Expr { kind: ExprKind::Assign(AssignOp::Assign, l, rhs), .. }) = &s.kind else { return };
        let ExprKind::Ident(param, g) = &rhs.kind else { return };
        if !g.is_empty() || !self.fns.last().is_some_and(|f| f.vars.contains_key(&param.name) && f.locals.contains(&param.name)) {
            return;
        }
        let prop = match &l.kind {
            ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) => n.name.clone(),
            ExprKind::Ident(id, g) if g.is_empty() && !self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) => id.name.clone(),
            _ => return,
        };
        // (a `weak` store does not move: its local is an `Option`, which a read of the
        // parameter must not see)
        if self.self_types.last().and_then(|c| self.ix.classes.get(c)).and_then(|i| i.prop(&prop)).is_some_and(|p| p.kind == PropKind::Weak) {
            return;
        }
        let Some(t) = self.var_type(&param.name) else { return };
        if self.non_copy(&t) && self.fns.last().is_some_and(|f| f.init.as_ref().is_some_and(|i| i.fields.contains(&prop))) {
            self.fcx().init_moved.insert(param.name.clone(), prop);
        }
    }

    /// `__self_obj`, wrapped in `Some` / `Ok` as the init's signature requires.
    pub(super) fn class_init_value(&mut self, sp: rustc_span::Span) -> PExpr {
        let (failable, throws) = self.fns.last().and_then(|f| f.class_init).unwrap_or_default();
        let mut e = self.rb.expr_ident("__self_obj", sp);
        if failable {
            e = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![e], sp);
        }
        if throws {
            e = self.ok(e);
        }
        e
    }

    /// `return` inside a class `init` after the object exists (`return nil` when failable).
    pub fn class_init_return(&mut self, v: Option<&Expr>, sp: rustc_span::Span) -> Option<(PExpr, bool)> {
        let f = self.fns.last()?;
        let (failable, throws) = f.class_init?;
        if f.init.is_some() {
            // phase 1: `return` without a value ends the init once every property is set
            if v.is_none() && self.self_types.last().is_some_and(|c| self.in_hierarchy(c)) {
                self.err(self.tsp(sp), "'super.init' isn't called on all paths before returning from initializer");
                return Some((self.rb.err_expr(sp), true));
            }
            if v.is_none() {
                let alloc = self.class_alloc_expr(sp);
                let mut e = alloc;
                if failable {
                    e = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![e], sp);
                }
                if throws {
                    e = self.ok(e);
                }
                return Some((e, true));
            }
            return None;
        }
        let val = match v {
            None => self.class_init_value(sp),
            Some(Expr { kind: ExprKind::Nil, .. }) if failable => {
                let none = self.rb.expr_global(&["std", "option", "Option", "None"], sp);
                if throws { self.ok(none) } else { none }
            }
            Some(e) => {
                self.err(e.span, "an initializer can only `return` (or `return nil` when failable)");
                self.rb.err_expr(sp)
            }
        };
        Some((val, true))
    }

    /// `::rustyswift_rt::alloc(|__this| Self { __rustyswift_self: __this, p: Field::new(__self_p), … })`
    pub fn class_alloc_expr(&mut self, sp: rustc_span::Span) -> PExpr {
        let cname = self.self_type_name().unwrap_or_default();
        let info = self.ix.classes.get(&cname).cloned().unwrap_or_default();
        let mut fields = vec![(self.rb.ident("__rustyswift_self", sp), self.rb.expr_ident("__this", sp))];
        let threaded_actor = self.is_threaded_actor(&cname);
        let cell = if self.is_sendable_class(&cname) { "SyncField" } else { "Field" };
        for p in &info.props {
            let local = self.rb.expr_ident(&format!("__self_{}", p.name), sp);
            let field = |this: &mut Self, v: PExpr| this.rb.call_global(&["rustyswift_rt", cell, "new"], thin_vec![v], sp);
            let v = match p.kind {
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
            };
            fields.push((self.rb.ident(&p.name, sp), v));
        }
        if threaded_actor {
            let q = self.rb.call_global(&["rustyswift_rt", "task", "ActorQueue", "new"], ThinVec::new(), sp);
            fields.push((self.rb.ident("__ts_queue", sp), q));
        }
        let lit = self.rb.struct_lit(self.rb.path(&["Self"], sp), fields, sp);
        let param = self.rb.param(self.rb.pat_ident("__this", false, sp), self.rb.ty_infer(sp), sp);
        let clo = self.rb.closure(thin_vec![param], None, lit, true, sp);
        let alloc = if self.is_sendable_class(&cname) { "alloc_sendable" } else { "alloc" };
        self.rb.call_global(&["rustyswift_rt", alloc], thin_vec![clo], sp)
    }

    /// Where phase 1 ends: before the first statement, after every stored property without a
    /// default has been assigned, that is not a plain `self.p = value` (with no `self` in it).
    pub(super) fn alloc_point(&self, stmts: &[Stmt], info: &crate::index::ClassInfo) -> usize {
        let required: HashSet<&str> = info
            .props
            .iter()
            .filter(|p| {
                let optional = p.ty.as_ref().is_some_and(|t| matches!(t.kind, TypeKind::Optional(_)));
                p.default.is_none() && !(optional && p.kind != PropKind::Let)
            })
            .map(|p| p.name.as_str())
            .collect();
        let props: HashSet<&str> = info.props.iter().map(|p| p.name.as_str()).collect();
        let locals: HashSet<String> = self.fns.last().map(|f| f.locals.clone()).unwrap_or_default();
        let target = |e: &Expr| -> Option<String> {
            match &e.kind {
                ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) && props.contains(n.name.as_str()) => Some(n.name.clone()),
                ExprKind::Ident(id, g) if g.is_empty() && props.contains(id.name.as_str()) && !locals.contains(&id.name) => Some(id.name.clone()),
                _ => None,
            }
        };
        let mut assigned: HashSet<String> = HashSet::default();
        for (i, s) in stmts.iter().enumerate() {
            let all = required.iter().all(|r| assigned.contains(*r));
            let simple = match &s.kind {
                StmtKind::Expr(Expr { kind: ExprKind::Assign(AssignOp::Assign, l, rhs), .. }) => target(l).is_some() && !self.expr_uses_self(rhs),
                _ => false,
            };
            if all && !simple {
                return i;
            }
            walk_stmt(s, &mut |e| {
                if let ExprKind::Assign(_, l, _) = &e.kind
                    && let Some(n) = target(l)
                {
                    assigned.insert(n);
                }
                true
            });
        }
        stmts.len()
    }

    /// An operand that can be evaluated inside an access without touching any property:
    /// a literal or a plain local.
    pub(super) fn simple_operand(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Char(_) | ExprKind::Nil | ExprKind::Dollar(..) => true,
            ExprKind::Str(parts) => parts.iter().all(|p| matches!(p, StrPart::Lit(_))),
            ExprKind::Unary(_, i) | ExprKind::Paren(i) => self.simple_operand(i),
            ExprKind::Ident(id, g) => {
                g.is_empty()
                    && !self.qualified_extern_cell(id)
                    && self.implicit_member_of(id).is_none()
                    && self.fns.last().is_some_and(|f| (f.locals.contains(&id.name) || f.deref_names.contains(&id.name)) && !f.init_moved.contains_key(&id.name) && !f.ref_captures.contains_key(&id.name))
            }
            _ => false,
        }
    }

    fn expr_uses_self(&self, e: &Expr) -> bool {
        let b = Block { stmts: vec![Stmt { kind: StmtKind::Expr(e.clone()), span: e.span }], span: e.span };
        self.block_uses_self(&b)
    }

    /// `Equatable` and `Hashable` for classes (docs/design/classes.md, section 16): for every
    /// class with a `==` in its chain (its own, or a superclass's), `PartialEq` on its storage,
    /// and on `dyn C__Class` for a class with subclasses, calling the nearest `==` with both
    /// operands as references of the declaring class. `Hashable` adds `Eq`, and `Hash` calling the
    /// nearest `hash(into:)` (a dispatched method). So `Rc<C>`, and an `Rc` of any class of a
    /// hierarchy, compare and hash as in Swift, in `Set` and as `Dictionary` keys too.
    pub fn class_eq_impls(&mut self) -> ThinVec<Box<r::Item>> {
        let mut out = ThinVec::new();
        let classes = std::mem::take(&mut self.lowered_classes);
        if classes.iter().any(|(x, _, _)| self.ix.hierarchy.ancestors(x).iter().any(|a| self.ix.external.contains(a))) {
            self.extern_class_eqs();
        }
        for (x, nspan, plain) in &classes {
            let sp = self.sp(*nspan);
            let chain: Vec<String> = std::iter::once(x.clone()).chain(self.ix.hierarchy.ancestors(x)).collect();
            let owners = self.ix.owners_for(x);
            let own: Vec<String> = self.ix.conformances.get(x).cloned().unwrap_or_default();
            let conforms = |p: &str| owners.iter().any(|o| o == p);
            let hashable = conforms("Hashable");
            let comparable = conforms("Comparable");
            let equatable = hashable || comparable || conforms("Equatable");
            let eq = chain.iter().find(|c| self.class_eqs.contains_key(*c)).cloned();
            let lt = chain.iter().find(|c| self.class_lts.contains_key(*c)).cloned();
            let hasher = chain.iter().find(|c| self.class_hashers.contains(*c)).cloned();
            let declares = |p: &str| own.iter().any(|o| o == p);
            if comparable && lt.is_none() && declares("Comparable") {
                self.err_with_note(*nspan, format!("type '{x}' does not conform to protocol 'Comparable'"), "a class gets no synthesized `<`: declare `static func < (lhs: Self, rhs: Self) -> Bool`");
            }
            if equatable && eq.is_none() {
                if declares("Equatable") || declares("Hashable") || declares("Comparable") {
                    let p = ["Equatable", "Hashable", "Comparable"].into_iter().find(|p| declares(p)).unwrap_or("Equatable");
                    self.err_with_note(
                        *nspan,
                        format!("type '{x}' does not conform to protocol '{p}'"),
                        "a class gets no synthesized `==`: declare `static func == (lhs: Self, rhs: Self) -> Bool`",
                    );
                }
                continue;
            }
            if hashable && hasher.is_none() && declares("Hashable") {
                self.err_with_note(*nspan, format!("type '{x}' does not conform to protocol 'Hashable'"), "a class gets no synthesized `hash(into:)`: declare `func hash(into hasher: inout Hasher)`");
            }
            let Some(d) = eq else { continue };
            let ceq = self.class_eqs[&d].clone();
            let operand = |v: &str, borrowed: bool| {
                let r = if self.is_dispatch_class(&d) { format!("{d}__Class::__self_{d}({v})") } else { format!("{v}.__rustyswift_self.get()") };
                if borrowed { format!("&{r}") } else { r }
            };
            let mut src = format!(
                "impl ::std::cmp::PartialEq for __TsSelf {{ fn eq(&self, __rhs: &Self) -> bool {{ {}({}, {}) }} }}",
                ceq.call,
                operand("self", ceq.borrowed[0]),
                operand("__rhs", ceq.borrowed[1])
            );
            // `<` alone gives the order, as for a struct's `PartialOrd`: Less if a < b, Greater
            // if b < a, else Equal
            if let Some(l) = &lt {
                let clt = self.class_lts[l].clone();
                let operand = |v: &str, borrowed: bool| {
                    let r = if self.is_dispatch_class(l) { format!("{l}__Class::__self_{l}({v})") } else { format!("{v}.__rustyswift_self.get()") };
                    if borrowed { format!("&{r}") } else { r }
                };
                let call = |a: &str, b: &str| format!("{}({}, {})", clt.call, operand(a, clt.borrowed[0]), operand(b, clt.borrowed[1]));
                src.push_str(&format!(
                    " impl ::std::cmp::PartialOrd for __TsSelf {{ fn partial_cmp(&self, __rhs: &Self) -> ::std::option::Option<::std::cmp::Ordering> {{ \
                     ::std::option::Option::Some(if {} {{ ::std::cmp::Ordering::Less }} else if {} {{ ::std::cmp::Ordering::Greater }} else {{ ::std::cmp::Ordering::Equal }}) }} }}",
                    call("self", "__rhs"),
                    call("__rhs", "self")
                ));
            }
            if hashable {
                src.push_str(" impl ::std::cmp::Eq for __TsSelf {}");
                if hasher.is_some() {
                    src.push_str(
                        " impl ::std::hash::Hash for __TsSelf { fn hash<__H: ::std::hash::Hasher>(&self, state: &mut __H) { \
                         ::rustyswift_rt::Hasher::ts_hash_with(state, |h| self.hash__into(h)) } }",
                    );
                }
            }
            let targets: Vec<(r::Generics, Box<r::Ty>)> = match plain {
                Some((g, t)) => vec![(g.clone(), t.clone())],
                None if self.ix.hierarchy.generic_chain(x) => {
                    // a generic class, or a subclass of one: `impl<T: …> PartialEq for Node<T>`
                    // and for `dyn Node__Class<T>`
                    let g = self.hier_generics(x).unwrap_or_else(|| self.rb.generics(ThinVec::new(), ThinVec::new(), sp));
                    let args: ThinVec<Box<r::Ty>> = g.params.iter().map(|p| self.rb.ty_name(p.ident.name.as_str(), sp)).collect();
                    let with_args = |this: &Self, n: &str| {
                        let a = if args.is_empty() { None } else { Some(args.clone()) };
                        this.rb.path_from_segments(thin_vec![this.rb.segment(n, sp, a)], sp)
                    };
                    let mut v = vec![(g.clone(), self.rb.ty_path(with_args(self, x)))];
                    if self.is_dispatch_class(x) {
                        let b = self.rb.trait_bound(with_args(self, &format!("{x}__Class")), false);
                        v.push((g, self.rb.ty_dyn(thin_vec![b], sp)));
                    }
                    v
                }
                None => {
                    let g = self.rb.generics(ThinVec::new(), ThinVec::new(), sp);
                    let mut v = vec![(g.clone(), self.rb.ty_name(x, sp))];
                    if self.is_dispatch_class(x) {
                        let b = self.rb.trait_bound(self.rb.path(&[&format!("{x}__Class")], sp), false);
                        v.push((g, self.rb.ty_dyn(thin_vec![b], sp)));
                    }
                    v
                }
            };
            for (g, t) in targets {
                out.extend(self.glue_impl(&src, &g, &t, |_, _| {}, sp));
            }
        }
        out
    }

    /// The `==` and `hash(into:)` of imported libraries' classes, from their interfaces: a
    /// client's subclass uses them (`::Lib::Sheep::ts_op_eq`, or `::Lib::ts_op_eq_Sheep` for a
    /// global `func ==`).
    fn extern_class_eqs(&mut self) {
        let items = std::mem::take(&mut self.extern_items);
        let crates = std::mem::take(&mut self.extern_crates);
        let borrowed = |f: &FuncDecl| [0, 1].map(|i| f.params.get(i).is_some_and(|p| p.mode == ParamMode::Borrowing));
        for (i, item) in items.iter().enumerate() {
            let Some(krate) = crates.get(i) else { continue };
            match &item.kind {
                ItemKind::Class(s) => {
                    let c = &s.name.name;
                    for m in &s.members {
                        let ItemKind::Func(f) = &m.kind else { continue };
                        if f.name.name == "==" && m.mods.is_static && f.params.len() == 2 {
                            self.class_eqs.entry(c.clone()).or_insert(super::ClassEq { call: format!("::{krate}::{c}::ts_op_eq"), borrowed: borrowed(f) });
                        } else if f.name.name == "<" && m.mods.is_static && f.params.len() == 2 {
                            self.class_lts.entry(c.clone()).or_insert(super::ClassEq { call: format!("::{krate}::{c}::ts_op_lt"), borrowed: borrowed(f) });
                        } else if f.name.name == "hash" && !m.mods.is_static && matches!(f.params.as_slice(), [p] if p.label.as_ref().is_some_and(|l| l.name == "into")) {
                            self.class_hashers.insert(c.clone());
                        }
                    }
                }
                ItemKind::Func(f) if matches!(f.name.name.as_str(), "==" | "<") && f.params.len() == 2 => {
                    let head = |t: &Type| type_head_name(t).filter(|n| self.is_class(n));
                    if let Some(c) = head(&f.params[0].ty).filter(|c| head(&f.params[1].ty).as_ref() == Some(c)) {
                        if f.name.name == "==" {
                            self.class_eqs.entry(c.clone()).or_insert(super::ClassEq { call: format!("::{krate}::ts_op_eq_{c}"), borrowed: borrowed(f) });
                        } else {
                            self.class_lts.entry(c.clone()).or_insert(super::ClassEq { call: format!("::{krate}::ts_op_lt_{c}"), borrowed: borrowed(f) });
                        }
                    }
                }
                _ => {}
            }
        }
        self.extern_items = items;
        self.extern_crates = crates;
    }

    /// The std calls copy a named argument they are given (see `foreign_copy`).
    pub(super) fn foreign_copy_value(&mut self, e: &Expr, v: PExpr) -> PExpr {
        if matches!(e.kind, ExprKind::Ident(..)) && self.type_of(e).is_some_and(|t| self.class_of_type(&t).is_some()) {
            let sp = v.span;
            let r = self.rb.addr_of(false, v, sp);
            return self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp);
        }
        v
    }
}

/// `self.init(…)` (or `try self.init(…)`) as a statement: the call with `Self` as the callee.
pub(super) fn delegating_init(s: &Stmt) -> Option<(Expr, rustyswift_syntax::Span)> {
    let StmtKind::Expr(e) = &s.kind else { return None };
    let rewrite = |e: &Expr| -> Option<Expr> {
        match &e.kind {
            ExprKind::Call(c, args) => match &c.kind {
                ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) && n.name == "init" => {
                    Some(mk(ExprKind::Call(Box::new(mk(ExprKind::SelfType, c.span)), args.clone()), e.span))
                }
                _ => None,
            },
            _ => None,
        }
    };
    match &e.kind {
        ExprKind::Try(k, inner) => rewrite(inner).map(|c| (mk(ExprKind::Try(*k, Box::new(c)), e.span), e.span)),
        _ => rewrite(e).map(|c| (c, e.span)),
    }
}

pub(super) fn strip_parens(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Paren(i) => strip_parens(i),
        _ => e,
    }
}

fn root_span(root: &ClassRoot, l: &Expr) -> rustyswift_syntax::Span {
    // the root is `l` itself when its name is `l`'s last component
    match &strip_parens(l).kind {
        ExprKind::Member(_, n) | ExprKind::Ident(n, _) if n.span == root.name.span => strip_parens(l).span,
        _ => rustyswift_syntax::Span::DUMMY,
    }
}

fn is_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(..) | ExprKind::SelfValue | ExprKind::Subscript(..) => true,
        ExprKind::Member(b, _) => is_place(b),
        ExprKind::Paren(i) => is_place(i),
        _ => false,
    }
}


// ───────────────────────────────────────────── a read-only AST walk

/// Visit every expression in a block (closures and nested blocks included); `f` returns
/// `false` to stop.
pub fn walk_block(b: &Block, f: &mut dyn FnMut(&Expr) -> bool) -> bool {
    b.stmts.iter().all(|s| walk_stmt(s, f))
}

pub fn walk_stmt(s: &Stmt, f: &mut dyn FnMut(&Expr) -> bool) -> bool {
    match &s.kind {
        StmtKind::Item(it) => match &it.kind {
            ItemKind::Var(v) => v.init.as_ref().is_none_or(|e| walk_expr(e, f)),
            ItemKind::Stmt(s) => walk_stmt(s, f),
            _ => true,
        },
        StmtKind::Expr(e) | StmtKind::Throw(e) => walk_expr(e, f),
        StmtKind::Return(e) => e.as_ref().is_none_or(|e| walk_expr(e, f)),
        StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => true,
        StmtKind::Guard { conds, else_block } => walk_conds(conds, f) && walk_block(else_block, f),
        StmtKind::While { conds, body, .. } => walk_conds(conds, f) && walk_block(body, f),
        StmtKind::Repeat { body, cond, .. } => walk_block(body, f) && walk_expr(cond, f),
        StmtKind::For { seq, where_clause, body, .. } => walk_expr(seq, f) && where_clause.as_ref().is_none_or(|w| walk_expr(w, f)) && walk_block(body, f),
        StmtKind::Do { body, catches } => walk_block(body, f) && catches.iter().all(|c| c.where_clause.as_ref().is_none_or(|w| walk_expr(w, f)) && walk_block(&c.body, f)),
        StmtKind::Defer(b) => walk_block(b, f),
        StmtKind::Labeled(_, s) => walk_stmt(s, f),
    }
}

fn walk_conds(cs: &[Condition], f: &mut dyn FnMut(&Expr) -> bool) -> bool {
    cs.iter().all(|c| match c {
        Condition::Expr(e) => walk_expr(e, f),
        Condition::OptionalBinding { init, pattern, .. } => match init {
            Some(e) => walk_expr(e, f),
            // `if let x` reads `x` (maybe an implicit member)
            None => match &pattern.kind {
                PatternKind::Ident(id) => walk_expr(&mk(ExprKind::Ident(id.clone(), vec![]), id.span), f),
                _ => true,
            },
        },
        Condition::Case { init, .. } => walk_expr(init, f),
    })
}

pub fn walk_expr(e: &Expr, f: &mut dyn FnMut(&Expr) -> bool) -> bool {
    if !f(e) {
        return false;
    }
    match &e.kind {
        ExprKind::Member(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Unary(_, b) | ExprKind::Cast(b, _, _)
        | ExprKind::InOut(b) | ExprKind::Try(_, b) | ExprKind::Await(b) | ExprKind::Ownership(_, b) | ExprKind::Paren(b) => walk_expr(b, f),
        ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => walk_expr(c, f) && args.iter().all(|a| walk_expr(&a.value, f)),
        ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => walk_expr(a, f) && walk_expr(b, f),
        ExprKind::Ternary(a, b, c) => walk_expr(a, f) && walk_expr(b, f) && walk_expr(c, f),
        ExprKind::Tuple(args) => args.iter().all(|a| walk_expr(&a.value, f)),
        ExprKind::Array(es) => es.iter().all(|x| walk_expr(x, f)),
        ExprKind::Dictionary(ps) => ps.iter().all(|(k, v)| walk_expr(k, f) && walk_expr(v, f)),
        ExprKind::Str(parts) => parts.iter().all(|p| match p {
            StrPart::Interp(x) => walk_expr(x, f),
            StrPart::Lit(_) => true,
        }),
        ExprKind::Range(a, b, _) => a.as_deref().is_none_or(|x| walk_expr(x, f)) && b.as_deref().is_none_or(|x| walk_expr(x, f)),
        ExprKind::Closure(c) => walk_block(&c.body, f),
        ExprKind::If(i) => {
            walk_conds(&i.conds, f)
                && walk_block(&i.then_block, f)
                && match &i.else_branch {
                    Some(ElseBranch::If(e)) => walk_expr(e, f),
                    Some(ElseBranch::Block(b)) => walk_block(b, f),
                    None => true,
                }
        }
        ExprKind::Switch(s) => {
            walk_expr(&s.subject, f) && s.cases.iter().all(|c| c.items.iter().all(|i| i.where_clause.as_ref().is_none_or(|w| walk_expr(w, f))) && c.body.iter().all(|s| walk_stmt(s, f)))
        }
        _ => true,
    }
}

/// Does `t` mention `Self`?
fn type_mentions_self(t: &Type) -> bool {
    match &t.kind {
        TypeKind::SelfType => true,
        // (`Self.A`, an associated type, is the object's: the forwarder declares `type A`)
        TypeKind::Path(segs) => {
            let projection = segs.len() == 2 && segs[0].name.name == "Self" && segs[0].generic_args.is_empty();
            segs.iter().enumerate().any(|(i, s)| (s.name.name == "Self" && !(projection && i == 0)) || s.generic_args.iter().any(type_mentions_self))
        }
        TypeKind::Array(a) | TypeKind::Optional(a) | TypeKind::Suppressed(a) => type_mentions_self(a),
        TypeKind::Dictionary(k, v) => type_mentions_self(k) || type_mentions_self(v),
        TypeKind::Tuple(ts, _) | TypeKind::Some(ts) | TypeKind::Any(ts) | TypeKind::Composition(ts) => ts.iter().any(type_mentions_self),
        TypeKind::Function { params, ret, .. } => params.iter().any(type_mentions_self) || type_mentions_self(ret),
        TypeKind::Infer => false,
    }
}

fn mk_ty(kind: TypeKind, span: rustyswift_syntax::Span) -> Type {
    Type { kind, span }
}
