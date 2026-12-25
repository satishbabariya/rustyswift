//! Protocol requirements returning `Self` that a class conforms to
//! (`docs/design/decisions/self-results.md`): `func copy() -> Self`, `static func make() ->
//! Self`, `init(v:)`.
//!
//! A class conforms through its reference (`impl<__T: P + Class> P for Rc<__T>`), so for a
//! class `Self` is `Rc<C>`, while the object's own impl (`impl P for C`) has `Self` = `C`, a
//! value no method can return. Each such requirement gets hidden companions in the protocol's
//! trait, with bodies that never run (a struct conformer never calls them):
//!
//! - `fn __ts_rc_copy(&self) -> Rc<Self> where Self: Sized` (`__ts_arc_copy` for the `Arc` of a
//!   `Sendable` class): the object's witness, which the reference's impl calls for its `copy`;
//! - `fn __ts_obj_copy(&self) -> Option<Rc<dyn ClassObject>>`, for a protocol a class with
//!   subclasses conforms to: dispatchable (no `Self`), so `impl P for Rc<dyn C__Class>` calls
//!   the dynamic class's witness and downcasts the object it returns to `dyn C__Class`.
//!
//! The object's impl keeps a stub for the requirement itself (it is never called), and the
//! class's own method moves to its inherent impl, where `C.make()` and `obj.copy()` still find
//! it (`self_req_impls`, a pass over the crate's items once every impl exists).

use crate::fx::HashMap;
use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};

use super::Lcx;
use crate::rb::PExpr;

/// A requirement of a protocol whose result mentions `Self` (`Lcx::self_reqs`).
#[derive(Clone)]
pub struct SelfReq {
    /// the lowered name: `copy`, `make`, `init__v`
    pub name: String,
    /// a `static` requirement or an initializer: no `self`
    pub is_static: bool,
    pub is_init: bool,
    /// the result is `Self` itself (not `Self?`, `[Self]`)
    pub plain_self: bool,
    /// the result is `Self?` (an `init?`)
    pub optional: bool,
    /// callable on an `any P` (`existential_self_call`): an instance method returning `Self` or
    /// `Self?`, neither `throws` nor `async`
    pub any_ok: bool,
    /// the trait's declaration
    pub decl: Box<r::Fn>,
    /// the requirement's name, for diagnostics
    pub span: rustyswift_syntax::Span,
}

impl Lcx<'_> {
    /// The hidden companions of the protocol `p`'s requirements returning `Self`, added to its
    /// trait's items, when a class of the program conforms to it (or a client's may: a public
    /// protocol). Records them for the forwarding impls and `self_req_impls`.
    pub fn self_req_trait_items(&mut self, p: &str, reqs: Vec<SelfReq>, public: bool, items: &mut ThinVec<Box<r::AssocItem>>) {
        if reqs.is_empty() || !(public || self.class_conformed_protocols(false).contains(p)) {
            return;
        }
        let (rc, arc) = self.class_forwarder_references(p);
        let hier = public || self.class_conformed_protocols(true).contains(p);
        let mut reqs = reqs;
        if hier {
            // a class with subclasses conforms through its dispatch trait, which `P` is a
            // supertrait of: an initializer requirement is `where Self: Sized`, to keep `dyn P`
            for q in reqs.iter_mut().filter(|q| q.is_init) {
                let sp = q.decl.sig.span;
                let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], sp), false);
                q.decl.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", sp), thin_vec![sized], sp));
                q.decl.generics.where_clause.has_where_token = true;
                for a in items.iter_mut() {
                    if let r::AssocItemKind::Fn(f) = &mut a.kind
                        && f.ident.name.as_str() == q.name
                    {
                        f.generics = q.decl.generics.clone();
                    }
                }
            }
        }
        for q in &reqs {
            let sp = q.decl.sig.span;
            for (want, kind) in [(rc, "rc"), (arc, "arc")] {
                if !want {
                    continue;
                }
                let mut f = self.self_req_ref_decl(q, kind);
                f.body = Some(self.parse_block("::std::unreachable!()", sp));
                items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, sp));
            }
            // (for an `async` one only an initializer that does not throw, see `self_req_impls`)
            let is_async = q.decl.sig.header.coroutine_marker.is_some();
            if hier && (!q.is_static || q.is_init) && (q.plain_self || q.optional) && (!is_async || q.is_init) {
                let mut f = self.self_req_obj_decl(q);
                let none = if Self::result_err(&q.decl.sig.decl.output).is_some() { "::std::result::Result::Ok(::std::option::Option::None)" } else { "::std::option::Option::None" };
                f.body = Some(self.parse_block(none, sp));
                items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, sp));
            }
        }
        // a public protocol's existentials: a client may call any such requirement on an `any P`
        // (`existential_self_call`), so the copy support has them all
        if public && self.clone_protos.contains(p) {
            for q in reqs.iter().filter(|q| q.any_ok) {
                self.any_self_calls.insert((p.to_string(), q.name.clone(), q.optional));
            }
        }
        self.self_reqs.insert(p.to_string(), reqs);
    }

    /// The requirements returning `Self` of the imported libraries' public protocols that a class
    /// of this module conforms to: their declarations as the library's trait has them, for the
    /// class's impls (`self_req_impls`).
    fn extern_self_reqs(&mut self) {
        use rustyswift_syntax::ast::{FuncDecl, ItemKind, TypeKind, Visibility};
        let protos: Vec<rustyswift_syntax::ast::Item> = self
            .extern_items
            .iter()
            .filter(|it| matches!(&it.kind, ItemKind::Protocol(p) if it.vis == Visibility::Public && !self.self_reqs.contains_key(&p.name.name) && !self.ix.class_protocols.contains(&p.name.name)))
            .cloned()
            .collect();
        for it in &protos {
            let ItemKind::Protocol(p) = &it.kind else { continue };
            if !self.class_conformed_protocols(false).contains(&p.name.name) {
                continue;
            }
            let diags = self.diags.len();
            self.self_types.push(p.name.name.clone());
            let mut reqs = vec![];
            for m in &p.members {
                let msp = self.sp(m.span);
                let sized = |this: &Self, f: &mut r::Fn| {
                    let b = this.rb.trait_bound(this.rb.global_path(&["std", "marker", "Sized"], msp), false);
                    f.generics.where_clause.predicates.push(this.rb.where_bound(this.rb.ty_name("Self", msp), thin_vec![b], msp));
                    f.generics.where_clause.has_where_token = true;
                };
                match &m.kind {
                    ItemKind::Func(f) if f.generics.params.is_empty() && f.ret.as_ref().is_some_and(super::mentions_self_value) && !f.params.iter().any(|q| super::mentions_self(&q.ty)) => {
                        let fd = FuncDecl { body: None, ..f.clone() };
                        let Some(mut func) = self.func(m, &fd, super::item::FnKind::TraitItem) else { continue };
                        if !m.mods.is_static {
                            sized(self, &mut func);
                        }
                        reqs.push(SelfReq {
                            name: func.ident.name.to_string(),
                            is_static: m.mods.is_static,
                            is_init: false,
                            plain_self: f.ret.as_ref().is_some_and(|t| matches!(t.kind, TypeKind::SelfType)),
                            optional: f.ret.as_ref().is_some_and(|t| matches!(&t.kind, TypeKind::Optional(w) if matches!(w.kind, TypeKind::SelfType))),
                            any_ok: false,
                            decl: func,
                            span: f.name.span,
                        });
                    }
                    ItemKind::Init(i) if i.generics.params.is_empty() && !i.params.iter().any(|q| super::mentions_self(&q.ty)) => {
                        let mut params = ThinVec::new();
                        self.lower_params(&i.params, &mut params);
                        super::item::strip_param_mut(&mut params);
                        let self_ty = self.rb.ty_name("Self", msp);
                        let ret = if i.failable { self.rb.ty_global_generic(&["std", "option", "Option"], thin_vec![self_ty], msp) } else { self_ty };
                        let id = self.rb.ident(&crate::index::init_mangled(i), self.sp(i.kw_span));
                        let g = self.rb.generics(ThinVec::new(), ThinVec::new(), msp);
                        let mut f = self.rb.fn_(id, g, params, Some(ret), None, false, msp);
                        // (a public protocol's initializer requirement is `where Self: Sized`)
                        sized(self, &mut f);
                        reqs.push(SelfReq { name: f.ident.name.to_string(), is_static: true, is_init: true, plain_self: !i.failable, optional: i.failable, any_ok: false, decl: f, span: i.kw_span });
                    }
                    _ => {}
                }
            }
            self.self_types.pop();
            self.diags.truncate(diags);
            if !reqs.is_empty() {
                self.self_reqs.insert(p.name.name.clone(), reqs);
            }
        }
    }

    /// The name of the hidden method a reference (`Rc`, `Arc`) of a class calls for requirement
    /// `name` of protocol `p`, if it returns `Self`.
    pub fn self_req_target(&self, p: &str, name: &str, arc: bool) -> Option<String> {
        let q = self.self_reqs.get(p)?.iter().find(|q| q.name == name)?;
        Some(format!("__ts_{}_{}", if arc { "arc" } else { "rc" }, q.name))
    }

    /// Does protocol `p` have requirements returning `Self` that classes conform to?
    pub fn has_self_reqs(&self, p: &str) -> bool {
        self.self_reqs.get(p).is_some_and(|v| !v.is_empty())
    }

    /// `fn __ts_rc_copy(&self) -> Rc<Self> where Self: Sized` (no body).
    fn self_req_ref_decl(&self, q: &SelfReq, kind: &str) -> Box<r::Fn> {
        let sp = q.decl.sig.span;
        let mut f = q.decl.clone();
        f.ident = self.rb.ident(&format!("__ts_{kind}_{}", q.name), f.ident.span);
        let reference: &[&str] = if kind == "arc" { &["std", "sync", "Arc"] } else { &["std", "rc", "Rc"] };
        let map: HashMap<String, Box<r::Ty>> = [("Self".to_string(), self.rb.ty_global_generic(reference, thin_vec![self.rb.ty_name("Self", sp)], sp))].into_iter().collect();
        if let r::FnRetTy::Ty(t) = &mut f.sig.decl.output {
            r::mut_visit::MutVisitor::visit_ty(&mut super::hier::TySubst { map }, t);
        }
        let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], sp), false);
        let has_sized = f.generics.where_clause.predicates.iter().any(|p| matches!(&p.kind, r::WherePredicateKind::BoundPredicate(b) if matches!(&b.bounded_ty.kind, r::TyKind::Path(None, p) if p.segments.len() == 1 && p.segments[0].ident.name.as_str() == "Self")));
        if !has_sized {
            f.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", sp), thin_vec![sized], sp));
            f.generics.where_clause.has_where_token = true;
        }
        f
    }

    /// `fn __ts_obj_copy(&self) -> Option<Rc<dyn ClassObject>>` (no body, no `Self: Sized`).
    fn self_req_obj_decl(&self, q: &SelfReq) -> Box<r::Fn> {
        let sp = q.decl.sig.span;
        let mut f = q.decl.clone();
        f.ident = self.rb.ident(&format!("__ts_obj_{}", q.name), f.ident.span);
        f.generics.where_clause.predicates.clear();
        f.generics.where_clause.has_where_token = false;
        // (an initializer's: `where Self: Sized`, as no `dyn P` has it)
        if q.is_static {
            let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], sp), false);
            f.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", sp), thin_vec![sized], sp));
            f.generics.where_clause.has_where_token = true;
        }
        let obj = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "ClassObject"], sp), false)], sp);
        let rc = self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![obj], sp);
        let mut ret = self.rb.ty_global_generic(&["std", "option", "Option"], thin_vec![rc], sp);
        // (a throwing requirement's: `Result<Option<…>, E>`)
        if let Some(e) = Self::result_err(&q.decl.sig.decl.output) {
            ret = self.rb.ty_global_generic(&["std", "result", "Result"], thin_vec![ret, e], sp);
        }
        f.sig.decl.output = r::FnRetTy::Ty(ret);
        f
    }

    fn parse_block(&self, body: &str, sp: rustc_span::Span) -> Box<r::Block> {
        let src = format!("fn __b() {{ {body} }}");
        match crate::tokens::parse_items(&self.sess.psess, &src, sp).pop().map(|i| i.kind) {
            Some(r::ItemKind::Fn(f)) if f.body.is_some() => f.body.expect("checked"),
            _ => self.rb.block(ThinVec::new(), sp),
        }
    }

    /// The arguments forwarding `f`'s parameters (all but `self`).
    fn fwd_args(&self, f: &r::Fn, sp: rustc_span::Span) -> ThinVec<PExpr> {
        let mut args = ThinVec::new();
        for p in f.sig.decl.inputs.iter() {
            if p.is_self() {
                continue;
            }
            if let r::PatKind::Ident(_, id, _) = &p.pat.kind {
                args.push(self.rb.expr_ident(id.name.as_str(), sp));
            }
        }
        args
    }

    /// `path::<ty>`
    pub(super) fn turbofish(&self, segs: &[&str], ty: Box<r::Ty>, sp: rustc_span::Span) -> PExpr {
        let mut path = self.rb.global_path(segs, sp);
        path.segments.last_mut().expect("seg").args =
            Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: sp, args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty))] })));
        self.rb.expr_path(path)
    }

    /// The class whose object `t` is (`C`, `C<T>`), if it is one: not a reference.
    fn object_class_of(&self, t: &r::Ty) -> Option<String> {
        let r::TyKind::Path(None, p) = &t.kind else { return None };
        let [seg] = p.segments.as_slice() else { return None };
        let n = seg.ident.name.to_string();
        self.ix.classes.contains_key(&n).then_some(n)
    }

    /// In each `impl P for Rc<dyn C__Class>` of a copyable `any P`: `__ts_dyn_type_name_P`, the
    /// dynamic class's name (`type(of: x)`).
    fn dyn_class_type_names(&mut self, items: &mut ThinVec<Box<r::Item>>) {
        for it in items.iter_mut() {
            let sp = it.span;
            let r::ItemKind::Impl(im) = &mut it.kind else { continue };
            let Some(tr) = &im.of_trait else { continue };
            let Some(p) = tr.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            if !self.clone_protos.contains(&p) || Self::dyn_class_ref(&im.self_ty).is_none() {
                continue;
            }
            let src = format!(
                "impl X {{ fn __ts_dyn_type_name_{p}(&self) -> ::std::option::Option<&'static str> where Self: 'static {{ ::std::option::Option::Some(::rustyswift_rt::ClassObject::ts_class_name(self)) }} }}"
            );
            for parsed in crate::tokens::parse_items(&self.sess.psess, &src, sp) {
                if let r::ItemKind::Impl(pi) = parsed.kind {
                    im.items.extend(pi.items);
                }
            }
        }
    }

    /// The dispatch trait object of `Rc<dyn C__Class<…>>`, if `t` is one.
    /// `any P.Type` of a hierarchy's class (`exist_meta.rs`): in each `impl P for Rc<dyn
    /// C__Class>`, `__ts_meta_dyn_P`, the dynamic class's metatype (for `type(of: x)`); and once
    /// per root class, `impl __TsMeta_P for ClassType<dyn R__Meta>`.
    fn existential_class_meta_impls(&mut self, items: &mut ThinVec<Box<r::Item>>) {
        if self.exist_meta_members.is_empty() {
            return;
        }
        let mut extra = ThinVec::new();
        let mut class_metas: crate::fx::HashSet<(String, String)> = Default::default();
        for it in items.iter_mut() {
            let sp = it.span;
            let r::ItemKind::Impl(im) = &mut it.kind else { continue };
            let Some(tr) = &im.of_trait else { continue };
            let Some(p) = tr.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            // an object of a hierarchy: its `any P` as its own class's reference, for an object
            // made through a metatype (`ClassType<dyn R__Meta>`'s initializers)
            if let Some(x) = self.object_class_of(&im.self_ty)
                && self.existential_protos.contains(&p)
                && self.exist_meta_members.contains_key(&p)
                && self.existential_meta_root(&x, &p).is_some()
                && !self.is_sendable_class(&x)
            {
                let rf = if self.is_dispatch_class(&x) { format!("dyn {x}__Class") } else { x.clone() };
                let src = format!(
                    "impl X {{ fn __ts_any_{p}(self: ::std::rc::Rc<Self>) -> ::std::option::Option<::std::boxed::Box<dyn {p}>> where Self: 'static {{ ::std::option::Option::Some(::std::boxed::Box::new(self as ::std::rc::Rc<{rf}>) as ::std::boxed::Box<dyn {p}>) }} }}"
                );
                for parsed in crate::tokens::parse_items(&self.sess.psess, &src, sp) {
                    if let r::ItemKind::Impl(pi) = parsed.kind {
                        im.items.extend(pi.items);
                    }
                }
                continue;
            }
            let Some(dynty) = Self::dyn_class_ref(&im.self_ty) else { continue };
            let Some(c) = Self::dyn_class_name(&dynty) else { continue };
            if !self.existential_protos.contains(&p) || !self.exist_meta_members.contains_key(&p) {
                continue;
            }
            let Some(root) = self.existential_meta_root(&c, &p) else { continue };
            let src = format!(
                "impl X {{ fn __ts_meta_dyn_{p}(&self) -> ::std::option::Option<::std::rc::Rc<dyn __TsMeta_{p}>> where Self: 'static {{ ::std::option::Option::Some(::std::rc::Rc::new(::rustyswift_rt::ClassType(self.__meta_{root}())) as ::std::rc::Rc<dyn __TsMeta_{p}>) }} }}"
            );
            for parsed in crate::tokens::parse_items(&self.sess.psess, &src, sp) {
                if let r::ItemKind::Impl(pi) = parsed.kind {
                    im.items.extend(pi.items);
                }
            }
            if class_metas.insert((p.clone(), root.clone())) {
                extra.extend(self.existential_meta_class_items(&p, &root, sp));
            }
        }
        items.extend(extra);
    }

    /// `C` of `dyn C__Class`.
    fn dyn_class_name(t: &r::Ty) -> Option<String> {
        let r::TyKind::TraitObject(bounds, _) = &t.kind else { return None };
        bounds.iter().find_map(|b| match b {
            r::GenericBound::Trait(t) => t.trait_ref.path.segments.last().and_then(|s| s.ident.name.as_str().strip_suffix("__Class").map(str::to_string)),
            _ => None,
        })
    }

    fn dyn_class_ref(t: &r::Ty) -> Option<Box<r::Ty>> {
        let r::TyKind::Path(None, p) = &t.kind else { return None };
        let last = p.segments.last()?;
        if last.ident.name.as_str() != "Rc" {
            return None;
        }
        let Some(r::GenericArgs::AngleBracketed(a)) = last.args.as_deref() else { return None };
        let Some(r::AngleBracketedArg::Arg(r::GenericArg::Type(inner))) = a.args.first() else { return None };
        let r::TyKind::TraitObject(bounds, _) = &inner.kind else { return None };
        let is_dispatch = bounds.iter().any(|b| matches!(b, r::GenericBound::Trait(t) if t.trait_ref.path.segments.last().is_some_and(|s| s.ident.name.as_str().ends_with("__Class"))));
        is_dispatch.then(|| inner.clone())
    }

    /// `v.map(|x| body)`
    fn opt_map(&self, v: PExpr, x: &str, body: PExpr, sp: rustc_span::Span) -> PExpr {
        let p = self.rb.param(self.rb.pat_ident(x, false, sp), self.rb.ty_infer(sp), sp);
        let clo = self.rb.closure(thin_vec![p], None, body, false, sp);
        self.rb.method(v, "map", sp, thin_vec![clo], sp)
    }

    /// `E` of a throwing function's result `Result<T, E>`.
    fn result_err(out: &r::FnRetTy) -> Option<Box<r::Ty>> {
        let r::FnRetTy::Ty(t) = out else { return None };
        let r::TyKind::Path(None, path) = &t.kind else { return None };
        let seg = path.segments.last()?;
        if seg.ident.name.as_str() != "Result" {
            return None;
        }
        let r::GenericArgs::AngleBracketed(a) = seg.args.as_deref()? else { return None };
        match a.args.as_slice() {
            [_, r::AngleBracketedArg::Arg(r::GenericArg::Type(e))] => Some(e.clone()),
            _ => None,
        }
    }

    /// The class object of a hidden `__ts_obj_m` result, downcast (`f::<ty>(v).unwrap()`): for
    /// an optional result, `v.map(|o| f::<ty>(Some(o)).unwrap())`.
    fn object_cast(&self, v: PExpr, f: &str, ty: Box<r::Ty>, optional: bool, sp: rustc_span::Span) -> PExpr {
        let cast = |arg: PExpr| self.rb.method(self.rb.call(self.turbofish(&["rustyswift_rt", f], ty.clone(), sp), thin_vec![arg], sp), "unwrap", sp, ThinVec::new(), sp);
        if optional {
            let some = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![self.rb.expr_ident("__o", sp)], sp);
            self.opt_map(v, "__o", cast(some), sp)
        } else {
            cast(v)
        }
    }

    /// The object type of the class whose dispatch trait object `dyn C__Class<…>` is: `C<…>`.
    fn dyn_object_ty(dynty: &r::Ty) -> Option<Box<r::Ty>> {
        let r::TyKind::TraitObject(bounds, _) = &dynty.kind else { return None };
        bounds.iter().find_map(|b| match b {
            r::GenericBound::Trait(t) => {
                let seg = t.trait_ref.path.segments.last()?;
                let c = seg.ident.name.as_str().strip_suffix("__Class")?;
                let mut s = seg.clone();
                s.ident = rustc_span::Ident::from_str_and_span(c, seg.ident.span);
                let path = r::Path { span: t.trait_ref.path.span, segments: thin_vec![s] };
                Some(Box::new(r::Ty { id: r::DUMMY_NODE_ID, kind: r::TyKind::Path(None, path), span: dynty.span }))
            }
            _ => None,
        })
    }

    /// The class side of the requirements returning `Self` (see the module's documentation),
    /// once every impl of the crate exists.
    pub fn self_req_impls(&mut self, items: &mut ThinVec<Box<r::Item>>) {
        self.self_req_any_glue(items);
        self.existential_class_meta_impls(items);
        self.dyn_class_type_names(items);
        self.extern_self_reqs();
        if self.self_reqs.is_empty() {
            return;
        }
        let mut extra = ThinVec::new();
        let mut reported: crate::fx::HashSet<(String, String)> = Default::default();
        for it in items.iter_mut() {
            let r::ItemKind::Impl(im) = &mut it.kind else { continue };
            let Some(tr) = &im.of_trait else { continue };
            let Some(p) = tr.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            let Some(reqs) = self.self_reqs.get(&p).cloned() else { continue };
            let sp = it.span;
            if let Some(c) = self.object_class_of(&im.self_ty) {
                let mut inherent = ThinVec::new();
                let hier = self.in_hierarchy(&c);
                let arc = self.is_sendable_class(&c);
                for q in &reqs {
                    let fsp = q.decl.sig.span;
                    let pos = im.items.iter().position(|a| matches!(&a.kind, r::AssocItemKind::Fn(f) if f.ident.name.as_str() == q.name));
                    let witness = pos.map(|i| im.items.remove(i));
                    let witness = witness.and_then(|a| match a.kind {
                        r::AssocItemKind::Fn(f) => Some(f),
                        _ => None,
                    });
                    if witness.is_none() && !q.is_init {
                        if q.decl.body.is_some() && reported.insert((c.clone(), q.name.clone())) {
                            self.err(
                                q.span,
                                format!("class '{c}' uses the protocol extension's implementation of a requirement returning 'Self' ('{}'), which rustyswift does not support yet; implement it in the class", q.name),
                            );
                        }
                        continue;
                    }
                    // (a static requirement of a hierarchy is reported with its conformance, `hier_static_reqs`)
                    if hier && q.is_static && !q.is_init {
                        continue;
                    }
                    // (an `async` initializer is awaited where it is called, below; not a throwing one)
                    let is_async = q.decl.sig.header.coroutine_marker.is_some();
                    if hier && is_async && !q.is_init {
                        // (once for the requirement, the first class of the hierarchy)
                        if reported.insert((String::new(), q.name.clone())) {
                            self.err(q.span, format!("a class with a superclass or subclasses ('{c}') conforming to an 'async' requirement returning 'Self' ('{}') is not supported in rustyswift yet", q.name));
                        }
                        continue;
                    }
                    if hier && !(q.plain_self || q.optional) {
                        if reported.insert((c.clone(), q.name.clone())) {
                            self.err(q.span, format!("a class with a superclass or subclasses ('{c}') conforming to a requirement with 'Self' inside its result type ('{}') is not supported in rustyswift yet", q.name));
                        }
                        continue;
                    }
                    // the requirement itself: never called on the object
                    let mut stub = q.decl.clone();
                    stub.body = Some(self.parse_block("::std::unreachable!()", fsp));
                    im.items.push(self.rb.assoc(r::AssocItemKind::Fn(stub), false, fsp));
                    let kind = if arc { "arc" } else { "rc" };
                    let mut rf = self.self_req_ref_decl(q, kind);
                    let args = self.fwd_args(&rf, fsp);
                    if hier {
                        // the witness's body returns the declaring class's reference: an object
                        // (an initializer's, the class's inherent one: `Self::init__v(v)`)
                        // (a throwing one's: `Result<Option<Rc<dyn ClassObject>>, E>`, the
                        // witness's body run in a closure so its `?` and `return` stay its own)
                        let err = Self::result_err(&q.decl.sig.decl.output);
                        let mut of = self.self_req_obj_decl(q);
                        let body = match witness {
                            Some(w) => {
                                let b = self.rb.expr(r::ExprKind::Block(w.body.clone().expect("a witness has a body"), None), fsp);
                                match &err {
                                    Some(e) => {
                                        let rt = self.rb.ty_global_generic(&["std", "result", "Result"], thin_vec![self.rb.ty_infer(fsp), e.clone()], fsp);
                                        let mut clo = self.rb.closure(ThinVec::new(), Some(rt), b, false, fsp);
                                        // (an `async` one's: an `async` closure, awaited)
                                        if is_async && let r::ExprKind::Closure(cl) = &mut clo.kind {
                                            cl.coroutine_marker = Some(r::CoroutineMarker::new(r::CoroutineKind::Async, fsp));
                                        }
                                        let c = self.rb.call(self.rb.paren(clo, fsp), ThinVec::new(), fsp);
                                        if is_async { self.rb.await_(c, fsp) } else { c }
                                    }
                                    None => b,
                                }
                            }
                            None => {
                                let iargs = self.fwd_args(&of, fsp);
                                let c = self.rb.call(self.rb.expr_path(self.rb.path(&["Self", &q.name], fsp)), iargs, fsp);
                                if is_async { self.rb.await_(c, fsp) } else { c }
                            }
                        };
                        let obj = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "ClassObject"], fsp), false)], fsp);
                        let rc = self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![obj], fsp);
                        let wrap = |v: PExpr| {
                            if q.optional {
                                let up = self.rb.cast(self.rb.expr_ident("__v", fsp), rc.clone(), fsp);
                                self.opt_map(self.rb.paren(v, fsp), "__v", up, fsp)
                            } else {
                                let up = self.rb.cast(self.rb.paren(v, fsp), rc.clone(), fsp);
                                self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![up], fsp)
                            }
                        };
                        let some = if err.is_some() {
                            self.opt_map(self.rb.paren(body, fsp), "__w", wrap(self.rb.expr_ident("__w", fsp)), fsp)
                        } else {
                            wrap(body)
                        };
                        of.body = Some(self.rb.block_of_expr(some));
                        im.items.push(self.rb.assoc(r::AssocItemKind::Fn(of), false, fsp));
                        // `Rc<C>` (a class without subclasses): the object, downcast
                        let mut oargs = ThinVec::new();
                        if !q.is_static {
                            oargs.push(self.rb.expr_ident("self", fsp));
                        }
                        oargs.extend(args);
                        let callee = self.rb.expr_qpath(self.rb.ty_name("Self", fsp), self.rb.path(&[&p], fsp), &format!("__ts_obj_{}", q.name), fsp);
                        let call = self.rb.call(callee, oargs, fsp);
                        let call = if is_async { self.rb.await_(call, fsp) } else { call };
                        let d = if err.is_some() {
                            let cast = self.object_cast(self.rb.expr_ident("__r", fsp), "ts_downcast_object", im.self_ty.clone(), q.optional, fsp);
                            self.opt_map(call, "__r", cast, fsp)
                        } else {
                            self.object_cast(call, "ts_downcast_object", im.self_ty.clone(), q.optional, fsp)
                        };
                        rf.body = Some(self.rb.block_of_expr(d));
                        im.items.push(self.rb.assoc(r::AssocItemKind::Fn(rf), false, fsp));
                        continue;
                    }
                    // `Self::copy(self, …)`: the class's own method, now inherent
                    let mut cargs = ThinVec::new();
                    if !q.is_static {
                        cargs.push(self.rb.expr_ident("self", fsp));
                    }
                    cargs.extend(args);
                    let call = self.rb.call(self.rb.expr_path(self.rb.path(&["Self", &q.name], fsp)), cargs, fsp);
                    let call = if rf.sig.header.coroutine_marker.is_some() { self.rb.await_(call, fsp) } else { call };
                    rf.body = Some(self.rb.block_of_expr(call));
                    im.items.push(self.rb.assoc(r::AssocItemKind::Fn(rf), false, fsp));
                    if let Some(w) = witness {
                        inherent.push(self.rb.assoc(r::AssocItemKind::Fn(w), true, fsp));
                    }
                }
                if !inherent.is_empty() {
                    let mut g = im.generics.clone();
                    // (the inherent impl has no trait-specific predicates to keep)
                    g.where_clause = im.generics.where_clause.clone();
                    extra.push(self.rb.impl_(g, None, im.self_ty.clone(), inherent, sp));
                }
            } else if let Some(dynty) = Self::dyn_class_ref(&im.self_ty) {
                for q in reqs.iter().filter(|q| (!q.is_static || q.is_init) && (q.plain_self || q.optional) && (q.decl.sig.header.coroutine_marker.is_none() || q.is_init)) {
                    let fsp = q.decl.sig.span;
                    if !im.items.iter().any(|a| matches!(&a.kind, r::AssocItemKind::Fn(f) if f.ident.name.as_str() == q.name)) {
                        if !q.is_init {
                            continue;
                        }
                        im.items.push(self.rb.assoc(r::AssocItemKind::Fn(q.decl.clone()), false, fsp));
                    }
                    let object = if q.is_init { Self::dyn_object_ty(&dynty) } else { None };
                    let Some(r::AssocItemKind::Fn(f)) = im.items.iter_mut().map(|a| &mut a.kind).find(|k| matches!(k, r::AssocItemKind::Fn(f) if f.ident.name.as_str() == q.name)) else { continue };
                    let callee = match object {
                        Some(o) => self.rb.expr_qpath(o, self.rb.path(&[&p], fsp), &format!("__ts_obj_{}", q.name), fsp),
                        None if q.is_init => continue,
                        None => self.rb.expr_path(self.rb.path(&[&p, &format!("__ts_obj_{}", q.name)], fsp)),
                    };
                    let mut oargs = ThinVec::new();
                    if !q.is_init {
                        let this = self.rb.deref(self.rb.deref(self.rb.expr_ident("self", fsp), fsp), fsp);
                        oargs.push(self.rb.addr_of(false, this, fsp));
                    }
                    oargs.extend(self.fwd_args(f, fsp));
                    let call = self.rb.call(callee, oargs, fsp);
                    let call = if q.decl.sig.header.coroutine_marker.is_some() { self.rb.await_(call, fsp) } else { call };
                    let d = if Self::result_err(&q.decl.sig.decl.output).is_some() {
                        let cast = self.object_cast(self.rb.expr_ident("__r", fsp), "ts_downcast_dyn_object", dynty.clone(), q.optional, fsp);
                        self.opt_map(call, "__r", cast, fsp)
                    } else {
                        self.object_cast(call, "ts_downcast_dyn_object", dynty.clone(), q.optional, fsp)
                    };
                    f.body = Some(self.rb.block_of_expr(d));
                    // (a subclass's impl copies its superclass's signature: its own reference)
                    f.sig.decl.output = q.decl.sig.decl.output.clone();
                }
            }
        }
        items.extend(extra);
    }

    /// `C.self` passed for a generic metatype `T.Type` (`build(Box.self)`), `C` a class without
    /// a superclass or subclasses: `ts_metatype::<Rc<C>>()`, so `T` is the class's reference, the
    /// type that conforms (`T.init(v:)`, `T.make()`).
    pub fn class_metatype_arg(&mut self, e: &rustyswift_syntax::ast::Expr, expected: Option<&rustyswift_syntax::ast::Type>) -> Option<PExpr> {
        use rustyswift_syntax::ast::{ExprKind, TypeKind};
        let ExprKind::Member(base, name) = &e.kind else { return None };
        if name.name != "self" {
            return None;
        }
        let TypeKind::Path(segs) = &expected?.kind else { return None };
        let [t, ty] = segs.as_slice() else { return None };
        let generic = |n: &str| !self.ix.types.contains(n) && !self.ix.protocols.contains_key(n) && !self.ix.external.contains(n) && n.chars().next().is_some_and(char::is_uppercase);
        if ty.name.name != "Type" || !t.generic_args.is_empty() || !generic(&t.name.name) || self.ix.typealiases.contains(&t.name.name) {
            return None;
        }
        let ExprKind::Ident(c, gargs) = &base.kind else { return None };
        if !self.ix.classes.contains_key(&c.name) || !self.ix.structs.get(&c.name).is_none_or(|s| s.generic_params.is_empty()) || !gargs.is_empty() {
            return None;
        }
        let sp = self.sp(e.span);
        // (the class's reference: `Rc<C>`, `Arc<C>`, `Rc<dyn C__Class>`)
        let rc = self.ty(&crate::index::named_type(&c.name), super::ty::TyPos::Other);
        let f = self.turbofish(&["rustyswift_rt", "ts_metatype"], rc, sp);
        Some(self.rb.call(f, ThinVec::new(), sp))
    }

    /// `e.copy()` on an `any P` (`P` copyable, `copy` a requirement returning `Self` or
    /// `Self?`): an `any P` holding the copy, Swift's erasure of `Self` to the existential.
    /// `(*e).__ts_any_copy()`, a dispatchable method of the protocol's copy support
    /// (`__TsClone_P`) that `self_req_any_glue` adds.
    pub fn existential_self_call(&mut self, callee: &rustyswift_syntax::ast::Expr, args: &[rustyswift_syntax::ast::Arg], sp: rustc_span::Span) -> Option<PExpr> {
        use rustyswift_syntax::ast::{ExprKind, TypeKind};
        let ExprKind::Member(b, n) = &callee.kind else { return None };
        // (`self` is never an existential: in a protocol extension it is the conformer)
        if matches!(b.kind, ExprKind::SelfValue) {
            return None;
        }
        let bt = self.type_of(b).map(|t| self.norm_ty(&t))?;
        // (`any P`, of this module's protocol or an imported one)
        let p = match &bt.kind {
            TypeKind::Any(ps) if ps.len() == 1 => crate::index::type_head_name(&ps[0])?,
            _ => self.plain_existential(&bt)?,
        };
        if !self.clone_protos.contains(&p) || self.ix.class_protocols.contains(&p) {
            return None;
        }
        let f = self.method_on(&p, &n.name, args)?;
        let optional = match f.ret.as_ref().map(|r| &r.kind) {
            Some(TypeKind::SelfType) => false,
            Some(TypeKind::Optional(w)) if matches!(w.kind, TypeKind::SelfType) => true,
            _ => return None,
        };
        if f.is_static || f.throws || f.is_async || !f.generics.is_empty() || f.param_types.iter().any(super::mentions_self) || !self.ix.protocols.get(&p).is_some_and(|pi| pi.is_witness(&f.mangled)) {
            return None;
        }
        if args.len() != f.param_types.len() {
            return None;
        }
        self.any_self_calls.insert((p.clone(), f.mangled.clone(), optional));
        let recv = if super::expr::is_place_like(b) { self.place(b, false) } else { self.expr(b) };
        let recv = self.rb.paren(self.rb.deref(recv, sp), sp);
        let mut lowered = ThinVec::new();
        for (a, t) in args.iter().zip(&f.param_types) {
            lowered.push(self.expr_expect(&a.value, Some(t)));
        }
        Some(self.rb.method(recv, &format!("__ts_any_{}", f.mangled), self.sp(n.span), lowered, sp))
    }

    /// The methods `existential_self_call` calls: in `__TsClone_P` (a default that never runs, for
    /// the class objects' own impls) and its blanket impl for the copyable conformers
    /// (`Box::new(P::copy(self))`).
    pub fn self_req_any_glue(&mut self, items: &mut ThinVec<Box<r::Item>>) {
        let calls: Vec<(String, String, bool)> = {
            let mut v: Vec<_> = self.any_self_calls.iter().cloned().collect();
            v.sort();
            v
        };
        for (p, name, optional) in calls {
            let glue = format!("__TsClone_{p}");
            let decl = items.iter().find_map(|it| match &it.kind {
                r::ItemKind::Trait(t) if t.ident.name.as_str() == p => t.items.iter().find_map(|a| match &a.kind {
                    r::AssocItemKind::Fn(f) if f.ident.name.as_str() == name => Some(f.clone()),
                    _ => None,
                }),
                _ => None,
            });
            let Some(decl) = decl else { continue };
            let sp = decl.sig.span;
            let mut f = decl.clone();
            f.ident = self.rb.ident(&format!("__ts_any_{name}"), sp);
            let dynp = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(self.rb.path(&[&p], sp), false)], sp);
            let boxed = self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec![dynp], sp);
            let ret = if optional { self.rb.ty_global_generic(&["std", "option", "Option"], thin_vec![boxed.clone()], sp) } else { boxed.clone() };
            f.sig.decl.output = r::FnRetTy::Ty(ret);
            f.generics.where_clause.predicates.clear();
            let st = r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, sp) });
            f.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", sp), thin_vec![st], sp));
            f.generics.where_clause.has_where_token = true;
            let mut default = f.clone();
            default.body = Some(self.parse_block("::std::unreachable!()", sp));
            let mut args = thin_vec![self.rb.expr_ident("self", sp)];
            args.extend(self.fwd_args(&decl, sp));
            let call = self.rb.call(self.rb.expr_path(self.rb.path(&[&p, &name], sp)), args, sp);
            let wrap = |this: &Self, v: PExpr| -> PExpr {
                let b = this.rb.call_global(&["std", "boxed", "Box", "new"], thin_vec![v], sp);
                this.rb.cast(b, boxed.clone(), sp)
            };
            let body = if optional {
                let param = self.rb.param(self.rb.pat_ident("__v", false, sp), self.rb.ty_infer(sp), sp);
                let clo = self.rb.closure(thin_vec![param], None, wrap(self, self.rb.expr_ident("__v", sp)), false, sp);
                self.rb.method(call, "map", sp, thin_vec![clo], sp)
            } else {
                wrap(self, call)
            };
            let mut blanket = f;
            blanket.body = Some(self.rb.block_of_expr(body));
            for it in items.iter_mut() {
                match &mut it.kind {
                    r::ItemKind::Trait(t) if t.ident.name.as_str() == glue => t.items.push(self.rb.assoc(r::AssocItemKind::Fn(default.clone()), false, sp)),
                    r::ItemKind::Impl(im)
                        if im.of_trait.as_ref().is_some_and(|t| t.trait_ref.path.segments.last().is_some_and(|s| s.ident.name.as_str() == glue))
                            && matches!(&im.self_ty.kind, r::TyKind::Path(None, p) if p.segments.len() == 1 && p.segments[0].ident.name.as_str() == "__T") =>
                    {
                        im.items.push(self.rb.assoc(r::AssocItemKind::Fn(blanket.clone()), false, sp))
                    }
                    _ => {}
                }
            }
        }
    }
}
