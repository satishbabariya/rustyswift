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
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum SelfShape {
    /// not at all
    No,
    /// `Self`
    Plain,
    /// `Self?`
    Opt,
    /// `[Self]`
    Vec,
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
}

const OBJ: &str = "::std::rc::Rc<dyn ::rustyswift_rt::ClassObject>";

/// The shape of `Self` in a requirement's type, `None` when it is somewhere a requirement of a
/// class-constrained protocol cannot have it yet.
pub fn self_shape(t: &Type) -> Option<SelfShape> {
    if !super::mentions_self_value(t) {
        return Some(SelfShape::No);
    }
    match &t.kind {
        TypeKind::SelfType => Some(SelfShape::Plain),
        TypeKind::Optional(w) if matches!(w.kind, TypeKind::SelfType) => Some(SelfShape::Opt),
        TypeKind::Array(w) if matches!(w.kind, TypeKind::SelfType) => Some(SelfShape::Vec),
        _ => None,
    }
}

fn carrier(s: SelfShape, orig: &str) -> String {
    match s {
        SelfShape::No => orig.to_string(),
        SelfShape::Plain => OBJ.to_string(),
        SelfShape::Opt => format!("::std::option::Option<{OBJ}>"),
        SelfShape::Vec => format!("::std::vec::Vec<{OBJ}>"),
    }
}

/// `v` (of shape `s`) converted elementwise by `f` (a function path or closure).
fn map_shape(s: SelfShape, v: &str, f: &str) -> String {
    match s {
        SelfShape::No => v.to_string(),
        SelfShape::Plain => format!("({f})({v})"),
        SelfShape::Opt => format!("{v}.map({f})"),
        SelfShape::Vec => format!("{v}.into_iter().map({f}).collect::<::std::vec::Vec<_>>()"),
    }
}

/// The type inside `Option<T>` / `Vec<T>` (or `t` itself), as source.
fn element_ty(s: SelfShape, t: &r::Ty) -> String {
    if matches!(s, SelfShape::Opt | SelfShape::Vec)
        && let r::TyKind::Path(None, p) = &t.kind
        && let Some(seg) = p.segments.last()
        && let Some(args) = &seg.args
        && let r::GenericArgs::AngleBracketed(a) = &**args
        && let Some(r::AngleBracketedArg::Arg(r::GenericArg::Type(x))) = a.args.first()
    {
        return pprust::ty_to_string(x);
    }
    pprust::ty_to_string(t)
}

impl Lcx<'_> {
    /// `fn __ts_self_m(&self, other: Rc<dyn ClassObject>) -> bool { unreachable!() }`, the hidden
    /// item of requirement `q` (its default is never used: every object's impl has its own).
    pub fn class_self_hidden(&self, q: &ClassSelfReq, sp: rustc_span::Span) -> Option<Box<r::Fn>> {
        let tys: Vec<String> = q.decl.sig.decl.inputs.iter().filter(|p| !p.is_self()).map(|p| pprust::ty_to_string(&p.ty)).collect();
        let params: Vec<String> = q.params.iter().zip(&tys).map(|((n, s), t)| format!("#[allow(unused_variables)] {n}: {}", carrier(*s, t))).collect();
        let ret = match &q.decl.sig.decl.output {
            r::FnRetTy::Ty(t) => format!(" -> {}", carrier(q.ret, &pprust::ty_to_string(t))),
            r::FnRetTy::Default(_) => String::new(),
        };
        let src = format!(
            "trait X {{ fn __ts_self_{}(&self{}{}){ret} {{ ::std::unreachable!(\"rustyswift: '{}' of a class's object\") }} }}",
            q.name,
            if params.is_empty() { "" } else { ", " },
            params.join(", "),
            q.name
        );
        match crate::tokens::parse_items(&self.sess.psess, &src, sp).pop().map(|i| i.kind) {
            Some(r::ItemKind::Trait(t)) => t.items.into_iter().find_map(|a| match a.kind {
                r::AssocItemKind::Fn(f) => Some(f),
                _ => None,
            }),
            _ => None,
        }
    }

    /// The body of requirement `q` in the impl for a reference (`Rc<__T>`, `Arc<__T>`) of
    /// protocol `p`: through the object's `__ts_self_m`.
    pub fn class_self_forward_body(&self, p: &str, q: &ClassSelfReq, reference: &str, sp: rustc_span::Span) -> Option<Box<r::Block>> {
        let body = if matches!(reference, "Rc" | "Arc") {
            let args: Vec<String> = q.params.iter().map(|(n, s)| map_shape(*s, n, "::rustyswift_rt::ts_self_object")).collect();
            let call = format!("{p}::__ts_self_{}(&**self{}{})", q.name, if args.is_empty() { "" } else { ", " }, args.join(", "));
            match q.ret {
                SelfShape::No => call,
                s => format!("{{ let __r = {call}; {} }}", map_shape(s, "__r", "|__o| ::rustyswift_rt::TsSelfHandle::ts_like(self, &__o)")),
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
        if (q.params.iter().all(|(_, s)| *s == SelfShape::No) && !(in_self && q.ret != SelfShape::No)) || args.len() != q.params.len() || f.param_types.len() != args.len() {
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
            let v = match (&own, *shape) {
                (_, SelfShape::No) => self.expr_expect(&a.value, Some(t)),
                (Some(w), _) => self.expr_expect(&a.value, Some(&w.param_types[k])),
                (None, _) => self.expr(&a.value),
            };
            let asp = self.sp(a.value.span);
            let name = format!("__a{k}");
            stmts.push(self.rb.local(self.rb.pat_ident(&name, false, asp), None, Some(v), None, asp));
            call_args.push(map_shape(*shape, &name, "::rustyswift_rt::ts_self_object"));
        }
        let call = format!("{p}::__ts_self_{}(&**__s, {})", q.name, call_args.join(", "));
        let tail = match q.ret {
            SelfShape::No => call,
            s => format!("{{ let __r = {call}; {} }}", map_shape(s, "__r", "|__o| ::rustyswift_rt::TsSelfHandle::ts_like(__s, &__o)")),
        };
        let tail = super::assoc_exist::parse_expr_src(self, &tail, sp)?;
        stmts.push(self.rb.tail(tail));
        Some(self.rb.block_expr(self.rb.block(stmts, sp), None))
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
                        if !f.generics.params.is_empty() || f.effects.throws.is_some() || f.effects.is_async {
                            bad = true;
                            continue;
                        }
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
                reqs.push(ClassSelfReq { name: func.ident.name.to_string(), params: names.into_iter().zip(params).collect(), ret, decl: func, span });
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
        for it in items.iter_mut() {
            let sp = it.span;
            let r::ItemKind::Impl(im) = &mut it.kind else { continue };
            let Some(tr) = &im.of_trait else { continue };
            let Some(p) = tr.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            let Some(reqs) = self.class_self_reqs.get(&p).cloned() else { continue };
            // (an object: a class's own struct, not a reference or a trait object)
            let r::TyKind::Path(None, path) = &im.self_ty.kind else { continue };
            let Some(cls) = path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            if path.segments.len() != 1 || !self.ix.classes.contains_key(&cls) {
                continue;
            }
            let mut moved: ThinVec<Box<r::AssocItem>> = ThinVec::new();
            for q in &reqs {
                let Some(i) = im.items.iter().position(|a| matches!(&a.kind, r::AssocItemKind::Fn(f) if f.ident.name.as_str() == q.name)) else {
                    missing.push((cls.clone(), q.name.clone(), q.span));
                    continue;
                };
                let wit = im.items.remove(i);
                let r::AssocItemKind::Fn(wf) = &wit.kind else { continue };
                let wtys: Vec<&r::Ty> = wf.sig.decl.inputs.iter().filter(|p| !p.is_self()).map(|p| &*p.ty).collect();
                // the arguments, as the witness's references
                let args: Vec<String> = q
                    .params
                    .iter()
                    .zip(&wtys)
                    .map(|((n, s), t)| {
                        let el = element_ty(*s, t);
                        map_shape(*s, n, &format!("|__o: {OBJ}| <{el} as ::rustyswift_rt::TsSelfHandle>::ts_from_object(&__o).expect(\"rustyswift: a 'Self' of another class\")"))
                    })
                    .collect();
                let call = format!("{cls}::{}(self{}{})", q.name, if args.is_empty() { "" } else { ", " }, args.join(", "));
                let body = map_shape(q.ret, "__r", "::rustyswift_rt::ts_self_object");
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
        for (c, m, span) in missing {
            self.err(span, format!("class '{c}' has no witness of its own for requirement '{m}', which takes or returns 'Self': a protocol extension's implementation of it is not supported in rustyswift yet"));
        }
    }
}
