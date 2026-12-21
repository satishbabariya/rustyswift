//! `Self` in the instance requirements of a class-constrained protocol
//! (`docs/design/decisions/class-protocol-self.md`): `func same(_ other: Self) -> Bool`,
//! `func me() -> Self`, `var next: Self? { get }`.
//!
//! A class-constrained protocol's trait is implemented by each class's object (`impl P for L`)
//! and by its references (`impl<__T: ?Sized + P> P for Rc<__T>`, which covers `Rc<L>`,
//! `Rc<dyn L__Class>` and `any P`, `Rc<dyn P>`). Swift's `Self` is the reference, which is the
//! trait's `Self` only in the reference's impl. So each such requirement `m` (which is `where Self:
//! Sized`, out of `dyn P`) gets a hidden, dyn-compatible `__ts_self_m` in which every `Self` is an
//! `Rc<dyn ClassObject>` (`ts_self_object`):
//!
//! - the reference's impl implements `m` by converting its `Self` arguments, calling the
//!   object's `__ts_self_m`, and converting the result back to its own reference type
//!   (`TsSelfHandle::ts_like`, which reuses the receiver's `dyn` metadata);
//! - each object's impl implements `__ts_self_m` with the class's witness, which moves to the
//!   class's inherent impl (where calls on the class still find it), its `Self` arguments
//!   converted to the witness's reference type (`TsSelfHandle::ts_from_object`); `m` itself is
//!   never called there (it would need a value of the object's type).

use rustc_ast as r;
use rustc_ast_pretty::pprust;
use thin_vec::ThinVec;

use super::Lcx;
use rustyswift_syntax::ast::{Type, TypeKind};

/// Where a requirement's `Self` is.
#[derive(Clone, PartialEq, Debug)]
pub enum SelfShape {
    /// not at all
    No,
    /// `Self`
    Plain,
    /// `Self?`, `[Self]?`
    Opt(Box<SelfShape>),
    /// `[Self]`
    Vec(Box<SelfShape>),
    /// `(Self, Int)`
    Tuple(Vec<SelfShape>),
    /// `[String: Self]` (`Self` in the values)
    Dict(Box<SelfShape>),
    /// the result of a `throws` requirement
    Result(Box<SelfShape>),
}

impl SelfShape {
    pub fn has_self(&self) -> bool {
        !matches!(self, SelfShape::No)
    }
}

/// An instance requirement of a class-constrained protocol that takes or returns `Self`.
#[derive(Clone)]
pub struct ClassSelfReq {
    /// the lowered name (`same`, `next`)
    pub name: String,
    /// the parameters' names and shapes (without `self`)
    pub params: Vec<(String, SelfShape)>,
    pub ret: SelfShape,
    /// the trait's declaration of the requirement
    pub decl: Box<r::Fn>,
    pub span: rustyswift_syntax::Span,
    /// a protocol extension implements it (the trait's `__ts_default_m`)
    pub has_default: bool,
}

const OBJ: &str = "::std::rc::Rc<dyn ::rustyswift_rt::ClassObject>";

/// The shape of `Self` in a requirement's type, `None` when it is somewhere a requirement of a
/// class-constrained protocol cannot have it yet (a function's type, a dictionary's key).
pub fn self_shape(t: &Type) -> Option<SelfShape> {
    if !super::mentions_self_value(t) {
        return Some(SelfShape::No);
    }
    match &t.kind {
        TypeKind::SelfType => Some(SelfShape::Plain),
        TypeKind::Optional(w) => Some(SelfShape::Opt(Box::new(self_shape(w)?))),
        TypeKind::Array(w) => Some(SelfShape::Vec(Box::new(self_shape(w)?))),
        TypeKind::Tuple(ts, _) => Some(SelfShape::Tuple(ts.iter().map(self_shape).collect::<Option<_>>()?)),
        TypeKind::Dictionary(k, v) if !super::mentions_self_value(k) => Some(SelfShape::Dict(Box::new(self_shape(v)?))),
        _ => None,
    }
}

/// A lowered type with each `Self` the carrier, `Rc<dyn ClassObject>` (as source; a projection
/// `<Self as P>::A` keeps its `Self`).
fn carrier_ty(t: &r::Ty) -> String {
    let src = pprust::ty_to_string(t);
    let mut out = String::new();
    let mut rest = src.as_str();
    while let Some(i) = rest.find("Self") {
        let before = rest[..i].chars().last();
        let after = &rest[i + 4..];
        let word = !before.is_some_and(|c| c.is_alphanumeric() || c == '_') && !after.chars().next().is_some_and(|c| c.is_alphanumeric() || c == '_');
        out.push_str(&rest[..i]);
        out.push_str(if word && !after.starts_with(" as ") { OBJ } else { "Self" });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `v` (of shape `s`) with each `Self` in it converted by `f` (a function path or closure);
/// `d` keeps the bindings of nested closures apart.
fn map_shape(s: &SelfShape, v: &str, f: &str, d: usize) -> String {
    let x = format!("__x{d}");
    match s {
        SelfShape::No => v.to_string(),
        SelfShape::Plain => format!("({f})({v})"),
        SelfShape::Opt(w) | SelfShape::Result(w) => format!("{v}.map(|{x}| {})", map_shape(w, &x, f, d + 1)),
        SelfShape::Vec(w) => format!("{v}.into_iter().map(|{x}| {}).collect::<::std::vec::Vec<_>>()", map_shape(w, &x, f, d + 1)),
        SelfShape::Dict(w) => format!("{v}.into_iter().map(|(__k{d}, {x})| (__k{d}, {})).collect::<::std::collections::HashMap<_, _>>()", map_shape(w, &x, f, d + 1)),
        SelfShape::Tuple(ws) => {
            let names: Vec<String> = (0..ws.len()).map(|i| format!("__t{d}_{i}")).collect();
            let parts: Vec<String> = ws.iter().zip(&names).map(|(w, n)| map_shape(w, n, f, d + 1)).collect();
            format!("{{ let ({}) = {v}; ({},) }}", names.join(", "), parts.join(", "))
        }
    }
}

/// The method the first method call of a block calls (`(*self).ts_Base_m(x)` → `ts_Base_m`).
fn first_method_call(b: &Box<r::Block>) -> Option<String> {
    struct V(Option<String>);
    impl<'a> rustc_ast::visit::Visitor<'a> for V {
        fn visit_expr(&mut self, e: &'a r::Expr) {
            if self.0.is_none()
                && let r::ExprKind::MethodCall(m) = &e.kind
            {
                self.0 = Some(m.seg.ident.name.to_string());
                return;
            }
            rustc_ast::visit::walk_expr(self, e);
        }
    }
    let mut v = V(None);
    rustc_ast::visit::Visitor::visit_block(&mut v, b);
    v.0
}

/// Is requirement `q` an `async` one? Its hidden member is `async` too, and the calls of it await.
fn is_async(q: &ClassSelfReq) -> bool {
    q.decl.sig.header.coroutine_marker.is_some()
}

/// `.await` after a call of `q`'s members, for an `async` requirement.
fn aw(q: &ClassSelfReq) -> &'static str {
    if is_async(q) { ".await" } else { "" }
}

impl Lcx<'_> {
    /// `fn __ts_self_m(&self, other: Rc<dyn ClassObject>) -> bool { unreachable!() }`, the hidden
    /// item of requirement `q` (its default is never used: every object's impl has its own).
    pub fn class_self_hidden(&self, q: &ClassSelfReq, sp: rustc_span::Span) -> Option<Box<r::Fn>> {
        let tys: Vec<String> = q.decl.sig.decl.inputs.iter().filter(|p| !p.is_self()).map(|p| carrier_ty(&p.ty)).collect();
        let params: Vec<String> = q.params.iter().zip(&tys).map(|((n, _), t)| format!("#[allow(unused_variables)] {n}: {t}")).collect();
        let ret = match &q.decl.sig.decl.output {
            r::FnRetTy::Ty(t) => format!(" -> {}", carrier_ty(t)),
            r::FnRetTy::Default(_) => String::new(),
        };
        let src = format!(
            "trait X {{ {}fn __ts_self_{}(&self{}{}){ret} {{ ::std::unreachable!(\"rustyswift: '{}' of a class's object\") }} }}",
            if is_async(q) { "async " } else { "" },
            q.name,
            if params.is_empty() { "" } else { ", " },
            params.join(", "),
            q.name
        );
        let mut f = match crate::tokens::parse_items(&self.sess.psess, &src, sp).pop().map(|i| i.kind) {
            Some(r::ItemKind::Trait(t)) => t.items.into_iter().find_map(|a| match a.kind {
                r::AssocItemKind::Fn(f) => Some(f),
                _ => None,
            }),
            _ => None,
        }?;
        // a generic requirement's type parameters (not its `where Self: Sized`)
        f.generics = q.decl.generics.clone();
        f.generics.where_clause.predicates.retain(|w| !matches!(&w.kind, r::WherePredicateKind::BoundPredicate(b) if pprust::ty_to_string(&b.bounded_ty) == "Self"));
        f.generics.where_clause.has_where_token = !f.generics.where_clause.predicates.is_empty();
        Some(f)
    }

    /// The body of requirement `q` in the impl for a reference (`Rc<__T>`, `Arc<__T>`) of
    /// protocol `p`: through the object's `__ts_self_m`.
    pub fn class_self_forward_body(&self, p: &str, q: &ClassSelfReq, reference: &str, sp: rustc_span::Span) -> Option<Box<r::Block>> {
        let body = if matches!(reference, "Rc" | "Arc") {
            let args: Vec<String> = q.params.iter().map(|(n, s)| map_shape(s, n, "::rustyswift_rt::ts_self_object", 0)).collect();
            let call = format!("{p}::__ts_self_{}(&**self{}{}){}", q.name, if args.is_empty() { "" } else { ", " }, args.join(", "), aw(q));
            match &q.ret {
                SelfShape::No => call,
                s => format!("{{ let __r = {call}; {} }}", map_shape(s, "__r", "|__o| ::rustyswift_rt::TsSelfHandle::ts_like(self, &__o)", 0)),
            }
        } else {
            format!("::std::unreachable!(\"rustyswift: '{}' of a shared object\")", q.name)
        };
        self.class_self_block(&body, sp)
    }

    /// `s.same(b)` on a class `Sub` whose requirement takes `Self`: the reference's `same` would
    /// take a `Sub`, while Swift calls the class's own method (`same(_ other: Base)`), so the call
    /// goes through the object's `__ts_self_same`, its arguments as `Rc<dyn ClassObject>`.
    pub fn class_self_direct_call(&mut self, callee: &rustyswift_syntax::ast::Expr, args: &[rustyswift_syntax::ast::Arg], sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        use rustyswift_syntax::ast::ExprKind;
        if self.class_self_reqs.is_empty() {
            return None;
        }
        // (`same(me())` in a class: `self.same(self.me())`)
        let implicit;
        let (b, n) = match &callee.kind {
            ExprKind::Member(b, n) => (&**b, n),
            ExprKind::Ident(n, g) if g.is_empty() && matches!(self.implicit_member_of(n), Some(crate::index::MemberKind::Method)) => {
                implicit = rustyswift_syntax::ast::Expr { kind: ExprKind::SelfValue, span: n.span.shrink_to_lo() };
                (&implicit, n)
            }
            _ => return None,
        };
        // (`self` in a class's method: the object's own reference)
        let in_self = matches!(b.kind, ExprKind::SelfValue);
        let c = if in_self {
            self.self_types.last().cloned()?
        } else {
            let bt = self.type_of(b).map(|t| self.norm_ty(&t))?;
            let TypeKind::Path(segs) = &bt.kind else { return None };
            let [seg] = segs.as_slice() else { return None };
            seg.name.name.clone()
        };
        let c = &c;
        if !self.ix.classes.contains_key(c) {
            return None;
        }
        let chain: Vec<String> = std::iter::once(c.clone()).chain(self.ix.hierarchy.ancestors(c)).collect();
        let mut protos: Vec<String> = chain.iter().flat_map(|k| self.ix.conformances.get(k).cloned().unwrap_or_default()).collect();
        let mut i = 0;
        while i < protos.len() {
            let more = self.ix.conformances.get(&protos[i]).cloned().unwrap_or_default();
            for m in more {
                if !protos.contains(&m) {
                    protos.push(m);
                }
            }
            i += 1;
        }
        let (p, q, f) = protos.iter().find_map(|p| {
            let reqs = self.class_self_reqs.get(p)?;
            let f = self.method_on(p, &n.name, args)?;
            let q = reqs.iter().find(|q| q.name == f.mangled)?;
            Some((p.clone(), q.clone(), f))
        })?;
        // (a result alone converts in the reference's impl, except on `self`, an object)
        if (q.params.iter().all(|(_, s)| !s.has_self()) && !(in_self && q.ret.has_self())) || args.len() != q.params.len() || f.param_types.len() != args.len() {
            return None;
        }
        // (a `Self` argument as the class's own method takes it: `Base?`, `[Base]`)
        let own = self.method_on(c, &n.name, args).filter(|w| w.param_types.len() == args.len());
        // (the class's own overload of another signature: not the requirement)
        if own.as_ref().is_some_and(|w| w.mangled != q.name) {
            return None;
        }
        let recv = if !in_self && super::expr::is_place_like(b) { self.place(b, false) } else { self.expr(b) };
        let mut stmts: ThinVec<r::Stmt> = ThinVec::new();
        let bsp = self.sp(b.span);
        stmts.push(self.rb.local(self.rb.pat_ident("__s", false, bsp), None, Some(self.rb.addr_of(false, recv, bsp)), None, bsp));
        let mut call_args: Vec<String> = vec![];
        for (k, ((a, t), (_, shape))) in args.iter().zip(&f.param_types).zip(&q.params).enumerate() {
            // (a `Self` argument: the type the class's own method takes, else the requirement's
            // with `Self` the receiver's class, so that `[]` has one)
            let want = match (&own, shape) {
                (_, SelfShape::No) => None,
                (Some(w), _) => Some(w.param_types[k].clone()),
                (None, _) => Some(t.clone()),
            }
            .map(|w| super::tyenv::subst(&w, &crate::fx::HashMap::default(), Some(&crate::index::named_type(c))));
            let v = self.expr_expect(&a.value, Some(want.as_ref().unwrap_or(t)));
            // (not one with the class's type parameters, which the caller has not)
            let gps: Vec<String> = std::iter::once(c.clone()).chain(self.ix.hierarchy.ancestors(c)).flat_map(|k| self.ix.classes.get(&k).map(|i| i.generic_params.clone()).unwrap_or_default()).collect();
            let annot = want.filter(|w| !super::mentions_self(w) && !super::tyenv::mentions(w, &gps)).map(|w| self.ty(&w, super::ty::TyPos::Other));
            let asp = self.sp(a.value.span);
            let name = format!("__a{k}");
            stmts.push(self.rb.local(self.rb.pat_ident(&name, false, asp), annot, Some(v), None, asp));
            call_args.push(map_shape(shape, &name, "::rustyswift_rt::ts_self_object", 0));
        }
        let call = format!("{p}::__ts_self_{}(&**__s, {}){}", q.name, call_args.join(", "), aw(&q));
        let tail = match &q.ret {
            SelfShape::No => call,
            s => format!("{{ let __r = {call}; {} }}", map_shape(s, "__r", "|__o| ::rustyswift_rt::TsSelfHandle::ts_like(__s, &__o)", 0)),
        };
        let tail = super::assoc_exist::parse_expr_src(self, &tail, sp)?;
        stmts.push(self.rb.tail(tail));
        let v = self.rb.block_expr(self.rb.block(stmts, sp), None);
        // (a throwing requirement inside `try`: its `?`, as any call of a throwing method)
        Some(if f.throws && self.in_known_try() { self.apply_try_inner(v, sp) } else { v })
    }

    /// The requirements with `Self` of the imported libraries' public class-constrained
    /// protocols that a class of this module conforms to: their declarations as the library's
    /// trait has them, for the class's impls and direct calls (before any body is lowered).
    pub fn extern_class_self_reqs(&mut self) {
        use rustyswift_syntax::ast::{Effects, FuncDecl, Generics, ItemKind, Visibility};
        let protos: Vec<rustyswift_syntax::ast::Item> = self
            .extern_items
            .iter()
            .filter(|it| matches!(&it.kind, ItemKind::Protocol(p) if it.vis == Visibility::Public && !self.class_self_reqs.contains_key(&p.name.name) && self.ix.class_protocols.contains(&p.name.name)))
            .cloned()
            .collect();
        for it in &protos {
            let ItemKind::Protocol(p) = &it.kind else { continue };
            if !self.class_conformed_protocols(false).contains(&p.name.name) {
                continue;
            }
            // (the library's protocol extensions' implementations, `__ts_default_m` in its trait)
            let defaults: Vec<String> = self
                .extern_items
                .iter()
                .filter_map(|x| match &x.kind {
                    ItemKind::Extension(x) if crate::index::type_head_name(&x.ty).as_deref() == Some(p.name.name.as_str()) && x.where_clause.is_empty() => Some(x),
                    _ => None,
                })
                .flat_map(|x| x.members.iter())
                .filter_map(|m| match &m.kind {
                    ItemKind::Func(f) => Some(f.name.name.clone()),
                    ItemKind::Var(v) => match &v.pattern.kind {
                        rustyswift_syntax::ast::PatternKind::Ident(id) => Some(id.name.clone()),
                        _ => None,
                    },
                    _ => None,
                })
                .collect();
            let diags = self.diags.len();
            self.self_types.push(p.name.name.clone());
            let mut reqs = vec![];
            let mut bad = false;
            for m in p.members.iter().filter(|m| !m.mods.is_static) {
                let msp = self.sp(m.span);
                let (fd, params, ret, span) = match &m.kind {
                    ItemKind::Func(f) if f.params.iter().map(|q| &q.ty).chain(&f.ret).any(super::mentions_self_value) => {
                        let params: Option<Vec<SelfShape>> = f.params.iter().map(|q| self_shape(&q.ty)).collect();
                        let ret = f.ret.as_ref().map_or(Some(SelfShape::No), self_shape);
                        let (Some(ps), Some(ret)) = (params, ret) else {
                            bad = true;
                            continue;
                        };
                        let ret = if f.effects.throws.is_some() && ret.has_self() { SelfShape::Result(Box::new(ret)) } else { ret };
                        (FuncDecl { body: None, ..f.clone() }, ps, ret, f.name.span)
                    }
                    ItemKind::Var(v) if v.getter.is_none() && v.ty.as_ref().is_some_and(super::mentions_self_value) => {
                        let (rustyswift_syntax::ast::PatternKind::Ident(id), Some(ty)) = (&v.pattern.kind, &v.ty) else { continue };
                        let Some(shape) = self_shape(ty).filter(|_| !v.settable) else {
                            bad = true;
                            continue;
                        };
                        (FuncDecl { name: id.clone(), generics: Generics::default(), params: vec![], effects: Effects::default(), ret: Some(ty.clone()), body: None }, vec![], shape, id.span)
                    }
                    _ => continue,
                };
                let has_default = defaults.contains(&fd.name.name);
                let Some(mut func) = self.func(m, &fd, super::item::FnKind::TraitItem) else { continue };
                let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], msp), false);
                func.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", msp), thin_vec::thin_vec![sized], msp));
                func.generics.where_clause.has_where_token = true;
                let names: Vec<String> = func
                    .sig
                    .decl
                    .inputs
                    .iter()
                    .filter(|q| !q.is_self())
                    .filter_map(|q| match &q.pat.kind {
                        r::PatKind::Ident(_, id, _) => Some(id.name.to_string()),
                        _ => None,
                    })
                    .collect();
                if names.len() != params.len() {
                    bad = true;
                    continue;
                }
                reqs.push(ClassSelfReq { name: func.ident.name.to_string(), params: names.into_iter().zip(params).collect(), ret, decl: func, span, has_default });
            }
            self.self_types.pop();
            self.diags.truncate(diags);
            // (the library reported one it cannot have)
            if !bad && !reqs.is_empty() {
                self.class_self_reqs.insert(p.name.name.clone(), reqs);
            }
        }
    }

    /// Does a protocol extension method's body of class-constrained protocol `p` use one of its
    /// requirements with `Self` (`same(self)`, `me().name`)? Its trait method is then `where Self:
    /// Sized + Clone`, as one returning `Self` is: those requirements are only on the references.
    pub fn uses_class_self_reqs(&self, p: &str, body: &rustyswift_syntax::ast::Block) -> bool {
        use rustyswift_syntax::ast::ExprKind;
        if !self.ix.class_protocols.contains(p) {
            return false;
        }
        let selfy = |n: &str| {
            self.ix.methods_on(p, n).iter().any(|f| !f.is_static && f.param_types.iter().chain(&f.ret).any(super::mentions_self_value))
                || self.ix.property_type(p, n).is_some_and(super::mentions_self_value)
        };
        !super::class::walk_block(body, &mut |e| match &e.kind {
            ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) => !selfy(&n.name),
            ExprKind::Ident(n, _) => !selfy(&n.name),
            _ => true,
        })
    }

    fn class_self_block(&self, body: &str, sp: rustc_span::Span) -> Option<Box<r::Block>> {
        match crate::tokens::parse_items(&self.sess.psess, &format!("fn __b() {{ {body} }}"), sp).pop().map(|i| i.kind) {
            Some(r::ItemKind::Fn(f)) => f.body,
            _ => None,
        }
    }

    /// The object side, on every class's `impl P for C` of a protocol with such requirements:
    /// the witness moves to `impl C`, the requirement gets a body that never runs, and
    /// `__ts_self_m` calls the witness.
    pub fn class_self_impls(&mut self, items: &mut ThinVec<Box<r::Item>>) {
        if self.class_self_reqs.is_empty() {
            return;
        }
        let mut extra: ThinVec<Box<r::Item>> = ThinVec::new();
        let mut missing: Vec<(String, String, rustyswift_syntax::Span)> = vec![];
        let mut missing_dyn: Vec<(String, String, rustyswift_syntax::Span)> = vec![];
        for it in items.iter_mut() {
            let sp = it.span;
            let r::ItemKind::Impl(im) = &mut it.kind else { continue };
            let Some(tr) = &im.of_trait else { continue };
            let Some(p) = tr.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            let Some(reqs) = self.class_self_reqs.get(&p).cloned() else { continue };
            // `impl P for dyn X__Class` of a protocol with a generic requirement, which is not a
            // supertrait of the dispatch trait (`hier.rs`, `static_protocol`): its object's
            // `__ts_self_m`, through the companion `__TsDyn_P`, which is
            if let r::TyKind::TraitObject(..) = &im.self_ty.kind {
                // (`dyn X__Class`: the root class of `X`)
                let root = pprust::ty_to_string(&im.self_ty)
                    .strip_prefix("dyn ")
                    .and_then(|t| t.split("__Class").next())
                    .map(|x| self.ix.hierarchy.ancestors(x).last().cloned().unwrap_or_else(|| x.to_string()));
                for q in &reqs {
                    let args: Vec<String> = q
                        .params
                        .iter()
                        .map(|(n, s)| map_shape(s, n, &format!("|__o: {OBJ}| ::rustyswift_rt::TsSelfHandle::ts_from_object(&__o).expect(\"rustyswift: a 'Self' of another class\")"), 0))
                        .collect();
                    // (the slot the requirement's witness calls, `hier_static_protocol_impls`;
                    // else the protocol extension's implementation, on the object's reference)
                    let wit = im.items.iter().position(|a| matches!(&a.kind, r::AssocItemKind::Fn(f) if f.ident.name.as_str() == q.name)).map(|i| im.items.remove(i));
                    let slot = wit.as_ref().and_then(|w| match &w.kind {
                        r::AssocItemKind::Fn(wf) => wf.body.as_ref().and_then(first_method_call),
                        _ => None,
                    });
                    let call = match (slot, &root) {
                        (Some(slot), _) => format!("(*self).{slot}({}){}", args.join(", "), aw(q)),
                        (None, Some(root)) if q.has_default => {
                            format!("{p}::__ts_default_{}(&self.__self_{root}(){}{}){}", q.name, if args.is_empty() { "" } else { ", " }, args.join(", "), aw(q))
                        }
                        _ => {
                            missing_dyn.push((p.clone(), q.name.clone(), q.span));
                            continue;
                        }
                    };
                    let body = map_shape(&q.ret, "__r", "::rustyswift_rt::ts_self_object", 0);
                    let body = format!("{{ let __r = {call}; {body} }}");
                    if let Some(mut h) = self.class_self_hidden(q, sp)
                        && let Some(b) = self.class_self_block(&body, sp)
                    {
                        h.body = Some(b);
                        im.items.push(self.rb.assoc(r::AssocItemKind::Fn(h), false, sp));
                    }
                }
                continue;
            }
            // (an object: a class's own struct, not a reference or a trait object)
            let r::TyKind::Path(None, path) = &im.self_ty.kind else { continue };
            let Some(cls) = path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            if path.segments.len() != 1 || !self.ix.classes.contains_key(&cls) {
                continue;
            }
            let mut moved: ThinVec<Box<r::AssocItem>> = ThinVec::new();
            for q in &reqs {
                let Some(i) = im.items.iter().position(|a| matches!(&a.kind, r::AssocItemKind::Fn(f) if f.ident.name.as_str() == q.name)) else {
                    if !q.has_default {
                        missing.push((cls.clone(), q.name.clone(), q.span));
                        continue;
                    }
                    // the protocol extension's implementation, on the object's reference (its
                    // root class's, in a hierarchy)
                    let root = self.ix.hierarchy.ancestors(&cls).last().cloned().or_else(|| self.is_dispatch_class(&cls).then(|| cls.clone()));
                    let me = match root {
                        Some(r) => format!("self.__self_{r}()"),
                        None => "self.__rustyswift_self.get()".to_string(),
                    };
                    let args: Vec<String> = q
                        .params
                        .iter()
                        .map(|(n, s)| map_shape(s, n, &format!("|__o: {OBJ}| ::rustyswift_rt::TsSelfHandle::ts_from_object(&__o).expect(\"rustyswift: a 'Self' of another class\")"), 0))
                        .collect();
                    let call = format!("{p}::__ts_default_{}(&__s{}{}){}", q.name, if args.is_empty() { "" } else { ", " }, args.join(", "), aw(q));
                    let body = map_shape(&q.ret, "__r", "::rustyswift_rt::ts_self_object", 0);
                    let body = format!("{{ let __s = {me}; let __r = {call}; {body} }}");
                    if let Some(mut h) = self.class_self_hidden(q, sp)
                        && let Some(b) = self.class_self_block(&body, sp)
                    {
                        h.body = Some(b);
                        im.items.push(self.rb.assoc(r::AssocItemKind::Fn(h), false, sp));
                    }
                    let mut stub = q.decl.clone();
                    stub.body = self.class_self_block(&format!("::std::unreachable!(\"rustyswift: '{}' of a class's object\")", q.name), sp);
                    im.items.push(self.rb.assoc(r::AssocItemKind::Fn(stub), false, sp));
                    continue;
                };
                let wit = im.items.remove(i);
                let r::AssocItemKind::Fn(wf) = &wit.kind else { continue };
                let _ = wf;
                // (a `Self` property's `&mut self` setter: a stub too; a write goes through
                // `__ts_set_ref_x`)
                if let Some(prop) = q.name.strip_prefix("__ts_set_ref_")
                    && let Some(j) = im.items.iter().position(|a| matches!(&a.kind, r::AssocItemKind::Fn(f) if f.ident.name.as_str() == format!("ts_set_{prop}")))
                {
                    let set = im.items.remove(j);
                    if let r::AssocItemKind::Fn(sf) = &set.kind {
                        let mut stub = sf.clone();
                        // (the requirement's `Option<Self>`, as `__ts_set_ref_x` has it)
                        if let (Some(a), Some(b)) = (stub.sig.decl.inputs.get_mut(1), q.decl.sig.decl.inputs.get(1)) {
                            a.ty = b.ty.clone();
                        }
                        stub.body = self.class_self_block(&format!("::std::unreachable!(\"rustyswift: '{}' of a class's object\")", q.name), sp);
                        let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], sp), false);
                        stub.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", sp), ::thin_vec::thin_vec![sized], sp));
                        stub.generics.where_clause.has_where_token = true;
                        im.items.push(self.rb.assoc(r::AssocItemKind::Fn(stub), false, sp));
                    }
                }
                // the arguments, as the witness's references (its parameters' types)
                let args: Vec<String> = q
                    .params
                    .iter()
                    .map(|(n, s)| map_shape(s, n, &format!("|__o: {OBJ}| ::rustyswift_rt::TsSelfHandle::ts_from_object(&__o).expect(\"rustyswift: a 'Self' of another class\")"), 0))
                    .collect();
                let call = format!("{cls}::{}(self{}{}){}", q.name, if args.is_empty() { "" } else { ", " }, args.join(", "), aw(q));
                let body = map_shape(&q.ret, "__r", "::rustyswift_rt::ts_self_object", 0);
                let body = format!("{{ let __r = {call}; {body} }}");
                if let Some(mut h) = self.class_self_hidden(q, sp)
                    && let Some(b) = self.class_self_block(&body, sp)
                {
                    h.body = Some(b);
                    im.items.push(self.rb.assoc(r::AssocItemKind::Fn(h), false, sp));
                }
                let mut stub = q.decl.clone();
                stub.body = self.class_self_block(&format!("::std::unreachable!(\"rustyswift: '{}' of a class's object\")", q.name), sp);
                im.items.push(self.rb.assoc(r::AssocItemKind::Fn(stub), false, sp));
                moved.push(wit);
            }
            if !moved.is_empty() {
                extra.push(self.rb.impl_(im.generics.clone(), None, im.self_ty.clone(), moved, sp));
            }
        }
        items.extend(extra);
        missing_dyn.dedup_by(|a, b| a.0 == b.0);
        for (p, m, span) in missing_dyn {
            self.err(span, format!("requirement '{m}' of class-constrained protocol '{p}' takes or returns 'Self', and '{p}' has a generic or `async` requirement: a class of a hierarchy that conforms to it is not supported in rustyswift here yet"));
        }
        for (c, m, span) in missing {
            self.err(span, format!("class '{c}' has no witness of its own for requirement '{m}', which takes or returns 'Self': a protocol extension's implementation of it is not supported in rustyswift yet"));
        }
    }
}

impl Lcx<'_> {
    /// `self` (or another value of type `Self`) where `any P` is expected, in an extension of
    /// the class-constrained protocol `P` (`v.delegate = self`): the object's own reference as an
    /// `any P`, through the hidden `P::__ts_dyn_self` that every class's impl implements
    /// (`dyn_self_impls`). Swift's `Self` may be the trait's `Self` there (a reference) or the
    /// object (`self.m()` in a class's method), so neither a copy nor a new `Rc` would do.
    pub fn self_to_class_existential(&mut self, e: &rustyswift_syntax::ast::Expr, expected: &Type, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        use rustyswift_syntax::ast::ExprKind;
        // (`(any P)?`: `Some` of it, or of each value of a `Self?`)
        let (t, want_opt) = match &expected.kind {
            TypeKind::Optional(w) => (&**w, true),
            _ => (expected, false),
        };
        let TypeKind::Any(ps) = &t.kind else { return None };
        let [q] = ps.as_slice() else { return None };
        let q = crate::index::type_head_name(q)?;
        let p = self.self_types.last()?.clone();
        if p != q || !self.ix.class_protocols.contains(&p) || !self.ix.protocols.contains_key(&p) || self.ix.external.contains(&p) {
            return None;
        }
        // the value's type: `Self` (`false`) or `Self?` (`true`)
        let shape = |this: &Self, raw: &Type| -> Option<bool> {
            let (raw, opt) = match &raw.kind {
                TypeKind::Optional(w) => (&**w, true),
                _ => (raw, false),
            };
            let n = this.norm_ty(raw);
            (matches!(raw.kind, TypeKind::SelfType) || (!matches!(n.kind, TypeKind::Any(_)) && crate::index::type_head_name(&n).is_some_and(|n| n == p || n == "Self"))).then_some(opt)
        };
        let opt_value = match self.type_of(e) {
            Some(raw) => shape(self, &raw)?,
            // (a call of a requirement returning `Self`, `copy()`, which `type_of` leaves untyped)
            None => {
                let ExprKind::Call(c, args) = &e.kind else { return None };
                let n = match &c.kind {
                    ExprKind::Ident(n, _) => n,
                    ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) => n,
                    _ => return None,
                };
                let r = self.method_on(&p, &n.name, args)?.ret?;
                shape(self, &r)?
            }
        };
        if opt_value && !want_opt {
            return None;
        }
        let ty = pprust::ty_to_string(&self.ty(t, super::ty::TyPos::Other));
        self.dyn_self_protos.insert(p.clone(), ty);
        let callee = self.rb.expr_path(self.rb.path(&[&p, "__ts_dyn_self"], sp));
        if opt_value {
            // `v.map(|__ts_s| P::__ts_dyn_self(&__ts_s))`
            let v = self.expr_with(e, None);
            let s_ = self.rb.expr_ident("__ts_s", sp);
            let body = self.rb.call(callee, thin_vec::thin_vec![self.rb.addr_of(false, s_, sp)], sp);
            let param = self.rb.param(self.rb.pat_ident("__ts_s", false, sp), self.rb.ty_infer(sp), sp);
            let clo = self.rb.closure(thin_vec::thin_vec![param], None, body, false, sp);
            return Some(self.rb.method(v, "map", sp, thin_vec::thin_vec![clo], sp));
        }
        let arg = if matches!(e.kind, ExprKind::SelfValue) {
            self.rb.expr_ident("self", sp)
        } else {
            let v = self.expr_with(e, None);
            self.rb.addr_of(false, v, sp)
        };
        let v = self.rb.call(callee, thin_vec::thin_vec![arg], sp);
        Some(if want_opt { self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec::thin_vec![v], sp) } else { v })
    }

    /// The hidden `__ts_dyn_self` of each protocol of `self_to_class_existential`: in the trait
    /// (never called: every implementor below has its own), in each class's impl (its
    /// reference, `Rc<dyn P>`), and in the impls for references (`Rc<__T>`, the object's).
    pub fn dyn_self_impls(&mut self, items: &mut ThinVec<Box<r::Item>>) {
        if self.dyn_self_protos.is_empty() {
            return;
        }
        let protos = self.dyn_self_protos.clone();
        let parse = |this: &Self, ret: &str, body: &str, sp: rustc_span::Span| -> Option<Box<r::AssocItem>> {
            let src = format!("trait __T {{ fn __ts_dyn_self(&self) -> {ret} {{ {body} }} }}");
            match crate::tokens::parse_items(&this.sess.psess, &src, sp).pop().map(|i| i.kind) {
                Some(r::ItemKind::Trait(t)) => t.items.into_iter().next(),
                _ => None,
            }
        };
        for it in items.iter_mut() {
            let sp = it.span;
            match &mut it.kind {
                r::ItemKind::Trait(t) if let Some(ret) = protos.get(t.ident.name.as_str()) => {
                    t.items.extend(parse(self, ret, "::std::unreachable!(\"rustyswift: 'self' of a class's object\")", sp));
                }
                r::ItemKind::Impl(im) => {
                    let Some(p) = im.of_trait.as_ref().and_then(|tr| tr.trait_ref.path.segments.last()).map(|s| s.ident.name.to_string()) else { continue };
                    let Some(ret) = protos.get(&p) else { continue };
                    let body = match &im.self_ty.kind {
                        // (`dyn X__Class`: its root class's reference)
                        r::TyKind::TraitObject(..) => {
                            let Some(root) = pprust::ty_to_string(&im.self_ty)
                                .strip_prefix("dyn ")
                                .and_then(|t| t.split("__Class").next())
                                .map(|x| self.ix.hierarchy.ancestors(x).last().cloned().unwrap_or_else(|| x.to_string()))
                            else {
                                continue;
                            };
                            format!("self.__self_{root}() as {ret}")
                        }
                        r::TyKind::Path(None, path) => {
                            let last = path.segments.last().map(|s| s.ident.name.to_string()).unwrap_or_default();
                            if path.segments.len() > 1 && matches!(last.as_str(), "Rc" | "Arc" | "SharedObject") {
                                // (a reference: its object's)
                                format!("{p}::__ts_dyn_self(&**self)")
                            } else if path.segments.len() == 1 && self.ix.classes.contains_key(&last) {
                                let root = self.ix.hierarchy.ancestors(&last).last().cloned().or_else(|| self.is_dispatch_class(&last).then(|| last.clone()));
                                match root {
                                    Some(r) => format!("self.__self_{r}() as {ret}"),
                                    None if self.sendable_classes.contains(&last) => format!("::rustyswift_rt::ts_share(self.__rustyswift_self.get()) as {ret}"),
                                    None => format!("self.__rustyswift_self.get() as {ret}"),
                                }
                            } else {
                                continue;
                            }
                        }
                        _ => continue,
                    };
                    im.items.extend(parse(self, ret, &body, sp));
                }
                _ => {}
            }
        }
    }
}
