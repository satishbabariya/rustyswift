//! Members that take or return a closure, on a trait that is used as a trait object (#360): a
//! protocol used as `any P`, or the dispatch trait of a class hierarchy (`Animal__Class`).
//!
//! A closure parameter lowers to `impl FnMut(A) -> B` (`+ 'static` when it is `@escaping`) and a
//! closure result to `impl FnMut() -> R`, which make a trait method generic, so the trait is not
//! dyn-compatible (E0038). After the whole crate is lowered, each such method `m` of a trait `T`
//! that is used as `dyn T` is split:
//!
//! - `T` keeps an erased method `__dyn_m`, which takes `&mut dyn FnMut(A) -> B` (a non-escaping
//!   closure), `Box<dyn FnMut(A) -> B + 'static>` (an escaping one) and returns
//!   `Box<dyn FnMut() -> R + '_>`. A default body (a protocol extension's, a hierarchy's body or
//!   slot method) moves to it, its result boxed.
//! - Every `impl T for X` implements `__dyn_m` with its own `m`'s body, its result boxed.
//! - The Swift-facing `m` moves to an extension trait `T__Ext` with the original signature,
//!   implemented for every `S: T + ?Sized` by forwarding to `__dyn_m`. So `x.m { … }` reads the
//!   same on a concrete type, a generic `S: T`, `dyn T`, and `self` in a default body; and
//!   `dyn Sub` reaches `m` of a supertrait.
//! - A path to the method (`T::m(x, f)`, `<X as T>::m`) names `T__Ext`.
//!
//! The erased types implement `FnMut`, so a body that calls `f(x)` or passes `f` on needs no
//! change.
//!
//! An `async` method of a protocol is erased the same way: `__dyn_m` returns
//! `Pin<Box<dyn Future<Output = R> + '_>>` (its body in `Box::pin(async move { … })`), and
//! `T__Ext::m` is `async`, awaiting it. Its future can borrow `self` only, so its other
//! parameters must hold no borrow.

use crate::fx::{HashMap, HashSet};

use rustc_ast as r;
use rustc_ast::mut_visit::{self, MutVisitor};
use rustc_ast::visit::{self, Visitor};
use rustc_ast_pretty::pprust;
use thin_vec::ThinVec;

use rustyswift_syntax::ast::*;

use super::Lcx;

/// The suffix of the extension trait that holds a trait's Swift-facing closure members.
pub const EXT_SUFFIX: &str = "__Ext";

/// How a parameter or result of a method is erased.
#[derive(Clone)]
enum Erase {
    /// not a closure: passed as is
    Keep,
    /// `impl FnMut(A) -> B` → `&mut dyn FnMut(A) -> B`
    Borrowed(String),
    /// `impl FnMut(A) -> B + 'static` → `Box<dyn FnMut(A) -> B + 'static>`
    Boxed(String),
}

/// `impl Fn…(A) -> B [+ 'static]` (also `&impl …`? no: only the plain form): the bounds text
/// without `'static`, and whether `'static` was there.
fn closure_bounds(t: &r::Ty) -> Option<(String, bool)> {
    let r::TyKind::ImplTrait(_, bounds) = &t.kind else { return None };
    let mut fns = vec![];
    let mut is_static = false;
    for b in bounds {
        match b {
            r::GenericBound::Trait(p) => {
                let last = p.trait_ref.path.segments.last()?;
                if !matches!(last.ident.name.as_str(), "Fn" | "FnMut" | "FnOnce") {
                    return None;
                }
                fns.push(pprust::path_to_string(&p.trait_ref.path));
            }
            r::GenericBound::Outlives(l) if l.ident.name.as_str() == "'static" => is_static = true,
            // `+ use<>`: a result that captures nothing, boxed as `'static`
            r::GenericBound::Use(args, _) if args.is_empty() => is_static = true,
            _ => return None,
        }
    }
    (fns.len() == 1).then(|| (fns.remove(0), is_static))
}

/// How a method is erased: its parameters, its boxed closure result (`impl FnMut() -> R` →
/// `Box<dyn FnMut() -> R + '_>`), and for an `async` method the output of its boxed future.
type Erasure = (Vec<Erase>, Option<String>, Option<String>);

/// Can this method be erased: no generics of its own, every `impl` type in its signature a
/// closure, and, when `async` (allowed by `allow_async`), a `&self` method whose future can
/// borrow only `self`? `None` when it needs no erasure.
fn erasure(f: &r::Fn, allow_async: bool) -> Option<Result<Erasure, ()>> {
    let impl_ty = |t: &r::Ty| matches!(t.kind, r::TyKind::ImplTrait(..)) || matches!(&t.kind, r::TyKind::Ref(_, m, _) if matches!(m.kind, r::TyKind::ImplTrait(..)));
    let ret_impl = matches!(&f.sig.decl.output, r::FnRetTy::Ty(t) if impl_ty(t));
    let is_async = f.sig.header.coroutine_marker.is_some();
    // (a type member of an `any P` protocol, `where Self: Sized`, is not in the vtable: `exist_meta.rs`)
    if !f.sig.decl.inputs.first().is_some_and(|p| p.is_self()) && f.generics.where_clause.predicates.iter().any(|w| matches!(&w.kind, r::WherePredicateKind::BoundPredicate(b) if pprust::ty_to_string(&b.bounded_ty) == "Self")) {
        return None;
    }
    if !is_async && !f.sig.decl.inputs.iter().any(|p| impl_ty(&p.ty)) && !ret_impl {
        return None;
    }
    if !f.generics.params.is_empty() || (is_async && !allow_async) {
        return Some(Err(()));
    }
    let future = if is_async {
        // `async fn m(&self, x: Int) -> R` → `fn __dyn_m(&self, x: Int) -> Pin<Box<dyn Future<Output = R> + '_>>`:
        // the future may borrow `self`, and nothing else
        let self_ref = f.sig.decl.inputs.first().is_some_and(|p| p.is_self() && matches!(p.ty.kind, r::TyKind::Ref(..)));
        if ret_impl || !self_ref || f.sig.decl.inputs.iter().skip(1).any(|p| pprust::ty_to_string(&p.ty).contains('&')) {
            return Some(Err(()));
        }
        Some(match &f.sig.decl.output {
            r::FnRetTy::Ty(t) => pprust::ty_to_string(t),
            r::FnRetTy::Default(_) => "()".to_string(),
        })
    } else {
        None
    };
    let mut params = vec![];
    for p in &f.sig.decl.inputs {
        if !impl_ty(&p.ty) {
            params.push(Erase::Keep);
            continue;
        }
        match closure_bounds(&p.ty) {
            // (a borrowed closure cannot be kept by a future)
            Some((b, false)) if !is_async => params.push(Erase::Borrowed(b)),
            Some((b, true)) => params.push(Erase::Boxed(b)),
            _ => return Some(Err(())),
        }
    }
    let ret = match &f.sig.decl.output {
        r::FnRetTy::Ty(t) if impl_ty(t) => match closure_bounds(t) {
            Some((b, st)) => Some(format!("{b} + {}", if st { "'static" } else { "'_" })),
            None => return Some(Err(())),
        },
        _ => None,
    };
    Some(Ok((params, ret, future)))
}

/// Can the method be a member of a trait object once erased (no generics, not `async`, no
/// `impl` type but closures)?
pub fn erasable(f: &r::Fn) -> bool {
    f.generics.params.is_empty() && f.sig.header.coroutine_marker.is_none() && !matches!(erasure(f, false), Some(Err(())))
}

/// The name a parameter binds (`f`, `mut f`, `#[allow(…)] f`).
fn param_name(p: &r::Param) -> Option<String> {
    match &p.pat.kind {
        r::PatKind::Ident(_, id, None) => Some(id.name.to_string()),
        _ => None,
    }
}

/// The text of `f` as an associated item like `a` (no visibility: trait items have none).
fn fn_text(a: &r::AssocItem, mut f: r::Fn, decl: bool) -> String {
    if decl {
        // a declaration has no patterns: `mut f` → `f`
        for p in f.sig.decl.inputs.iter_mut() {
            if let r::PatKind::Ident(r::BindingMode(_, m), _, None) = &mut p.pat.kind {
                *m = r::Mutability::Not;
            }
        }
    }
    let mut b = a.clone();
    b.vis = r::Visibility { kind: r::VisibilityKind::Inherited, span: a.vis.span };
    b.kind = r::AssocItemKind::Fn(Box::new(f));
    // `use<>` (captures nothing) would have to name `Self` and `__S` here: `'static` says it
    pprust::assoc_item_to_string(&b).replace("+ use<>", "+ 'static")
}

/// Collects the traits used as `dyn T`.
struct DynUses(HashSet<String>);

impl<'a> Visitor<'a> for DynUses {
    fn visit_ty(&mut self, t: &'a r::Ty) {
        if let r::TyKind::TraitObject(bounds, _) = &t.kind {
            for b in bounds {
                if let r::GenericBound::Trait(p) = b
                    && let Some(s) = p.trait_ref.path.segments.last()
                {
                    self.0.insert(s.ident.name.to_string());
                }
            }
        }
        visit::walk_ty(self, t)
    }
}

/// Renames paths `T::m` / `<X as T>::m` of erased methods to `T__Ext::m`.
struct ExtPaths<'m>(&'m HashMap<String, HashSet<String>>);

impl MutVisitor for ExtPaths<'_> {
    fn visit_path(&mut self, p: &mut r::Path) {
        let n = p.segments.len();
        if n >= 2 {
            let (t, m) = (p.segments[n - 2].ident.name.to_string(), p.segments[n - 1].ident.name.to_string());
            if self.0.get(&t).is_some_and(|ms| ms.contains(&m)) {
                let sp = p.segments[n - 2].ident.span;
                p.segments[n - 2].ident = rustc_span::Ident::from_str_and_span(&format!("{t}{EXT_SUFFIX}"), sp);
            }
        }
        mut_visit::walk_path(self, p)
    }
}

impl Lcx<'_> {
    fn parse_ty_text(&self, src: &str, sp: rustc_span::Span) -> Option<Box<r::Ty>> {
        let items = crate::tokens::parse_items(&self.sess.psess, &format!("type __T = {src};"), sp);
        match items.into_iter().next().map(|i| i.kind) {
            Some(r::ItemKind::TyAlias(a)) => a.ty,
            _ => None,
        }
    }

    /// The erased signature of `f` (renamed `__dyn_<name>`), with `body` (if any) wrapped so its
    /// result is boxed.
    fn erased_fn(&self, f: &r::Fn, params: &[Erase], ret: &Option<String>, future: &Option<String>) -> Box<r::Fn> {
        let mut g = Box::new(f.clone());
        let sp = f.ident.span;
        g.ident = rustc_span::Ident::from_str_and_span(&format!("__dyn_{}", f.ident.name), sp);
        for (p, e) in g.sig.decl.inputs.iter_mut().zip(params) {
            let text = match e {
                Erase::Keep => continue,
                Erase::Borrowed(b) => format!("&mut dyn {b}"),
                Erase::Boxed(b) => format!("::std::boxed::Box<dyn {b} + 'static>"),
            };
            if let Some(t) = self.parse_ty_text(&text, p.ty.span) {
                p.ty = t;
            }
        }
        if let Some(b) = ret {
            if let r::FnRetTy::Ty(t) = &mut g.sig.decl.output
                && let Some(nt) = self.parse_ty_text(&format!("::std::boxed::Box<dyn {b}>"), t.span)
            {
                *t = nt;
            }
            // `{ Box::new((|| { body })()) }`: a `return` in the body leaves the closure
            if let Some(body) = &g.body {
                let bsp = body.span;
                let inner = self.rb.block_expr(body.clone(), None);
                let clo = self.rb.closure(ThinVec::new(), None, inner, false, bsp);
                let call = self.rb.call(self.rb.paren(clo, bsp), ThinVec::new(), bsp);
                let boxed = self.rb.call_global(&["std", "boxed", "Box", "new"], thin_vec::thin_vec![call], bsp);
                g.body = Some(self.rb.block_of_expr(boxed));
            }
        }
        // `async`: `{ Box::pin(async move { body }) }`, a boxed future
        if let Some(out) = future {
            g.sig.header.coroutine_marker = None;
            let sp = f.sig.span;
            if let Some(t) = self.parse_ty_text(&format!("::std::pin::Pin<::std::boxed::Box<dyn ::std::future::Future<Output = {out}> + '_>>"), sp) {
                g.sig.decl.output = r::FnRetTy::Ty(t);
            }
            if let Some(body) = &g.body {
                let bsp = body.span;
                let fut = self.rb.async_block(body.clone(), true, bsp);
                let boxed = self.rb.call_global(&["std", "boxed", "Box", "pin"], thin_vec::thin_vec![fut], bsp);
                g.body = Some(self.rb.block_of_expr(boxed));
            }
        }
        g
    }

    /// The forwarder `fn m(&self, f: impl FnMut(A) -> B) -> R { self.__dyn_m(&mut f) }`.
    fn ext_forwarder(&self, a: &r::AssocItem, f: &r::Fn, params: &[Erase]) -> Option<String> {
        let mut sig = f.clone();
        sig.body = None;
        let mut args = vec![];
        let mut first = true;
        for (p, e) in f.sig.decl.inputs.iter().zip(params) {
            if first && p.is_self() {
                first = false;
                continue;
            }
            first = false;
            let n = param_name(p)?;
            args.push(match e {
                Erase::Keep => n,
                Erase::Borrowed(_) => format!("&mut {n}"),
                Erase::Boxed(_) => format!("::std::boxed::Box::new({n})"),
            });
        }
        // every closure parameter is `mut` (it is called through `&mut`)
        for p in sig.sig.decl.inputs.iter_mut() {
            if let r::PatKind::Ident(r::BindingMode(_, m), _, None) = &mut p.pat.kind {
                *m = r::Mutability::Mut;
            }
        }
        let head = fn_text(a, sig, false);
        let head = head.trim_end().trim_end_matches(';');
        // `self` passed by value cannot be: only `&self` members are erased
        if !f.sig.decl.inputs.first().is_some_and(|p| p.is_self()) {
            return None;
        }
        let wait = if f.sig.header.coroutine_marker.is_some() { ".await" } else { "" };
        Some(format!("{head} {{ self.__dyn_{}({}){wait} }}", f.ident.name, args.join(", ")))
    }

    /// The requirements of the imported libraries' protocols, as trait method signatures:
    /// (protocol, method). Only methods are erased, so the other requirements are left out.
    fn extern_protocol_sigs(&mut self) -> Vec<(String, Box<r::Fn>)> {
        let protos: Vec<Item> = self.extern_items.iter().filter(|it| matches!(it.kind, ItemKind::Protocol(_)) && it.vis == Visibility::Public).cloned().collect();
        let mut out = vec![];
        let diags = self.diags.len();
        for it in &protos {
            let ItemKind::Protocol(p) = &it.kind else { continue };
            self.self_types.push(p.name.name.clone());
            for m in &p.members {
                if m.mods.is_static {
                    continue;
                }
                let f = match &m.kind {
                    ItemKind::Func(f) => FuncDecl { body: None, ..f.clone() },
                    ItemKind::Var(v) if v.getter.is_none() => {
                        let (PatternKind::Ident(id), Some(ty)) = (&v.pattern.kind, &v.ty) else { continue };
                        FuncDecl { name: id.clone(), generics: Generics::default(), params: vec![], effects: Effects::default(), ret: Some(ty.clone()), body: None }
                    }
                    _ => continue,
                };
                if let Some(func) = self.func(m, &f, super::item::FnKind::TraitItem) {
                    out.push((p.name.name.clone(), func));
                }
            }
            self.self_types.pop();
        }
        self.diags.truncate(diags);
        out
    }

    /// The pass (see the module documentation).
    pub fn erase_closure_members(&mut self, items: &mut ThinVec<Box<r::Item>>) {
        let mut uses = DynUses(HashSet::default());
        for it in items.iter() {
            uses.visit_item(it);
        }
        // the crate's traits, and their supertraits
        let mut supers: HashMap<String, Vec<String>> = HashMap::default();
        for it in items.iter() {
            if let r::ItemKind::Trait(t) = &it.kind {
                let s = t
                    .bounds
                    .iter()
                    .filter_map(|b| match b {
                        r::GenericBound::Trait(p) => p.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()),
                        _ => None,
                    })
                    .collect();
                supers.insert(t.ident.name.to_string(), s);
            }
        }
        // the traits that must be dyn-compatible: those used as `dyn T`, and their supertraits
        let used: HashSet<String> = uses.0.into_iter().filter(|n| supers.contains_key(n)).collect();
        let mut need = used.clone();
        // a library's public protocols, used as `any P` or not: a client cannot tell from the
        // interface whether the library erased them, so a library always does (#380)
        if self.library {
            for it in items.iter() {
                if let r::ItemKind::Trait(t) = &it.kind
                    && matches!(it.vis.kind, r::VisibilityKind::Public)
                    && self.ix.protocols.contains_key(t.ident.name.as_str())
                    && !self.is_class(t.ident.name.as_str())
                {
                    need.insert(t.ident.name.to_string());
                }
            }
        }
        loop {
            let more: Vec<String> = need.iter().flat_map(|n| supers.get(n).cloned().unwrap_or_default()).filter(|s| supers.contains_key(s) && !need.contains(s)).collect();
            if more.is_empty() {
                break;
            }
            need.extend(more);
        }
        // erase the traits' methods; trait → erased method name → its erasure
        let mut erased: HashMap<String, HashMap<String, Erasure>> = HashMap::default();
        // a library's dispatch traits, which the library erased (its classes are `dyn` there):
        // the impls of a subclass in this crate follow
        let mut extern_sigs: Vec<(String, Box<r::Fn>)> = vec![];
        for (c, h) in &self.hier_extern {
            extern_sigs.extend(h.extern_sigs.iter().map(|f| (format!("{c}__Class"), f.clone())));
        }
        // and its public protocols, which a library always erases (#380)
        extern_sigs.extend(self.extern_protocol_sigs());
        for (t, f) in &extern_sigs {
            if let Some(Ok(e)) = erasure(f, !t.ends_with("__Class"))
                && f.sig.decl.inputs.first().is_some_and(|p| p.is_self())
            {
                erased.entry(t.clone()).or_default().insert(f.ident.name.to_string(), e);
            }
        }
        if need.is_empty() && erased.is_empty() {
            return;
        }
        // the methods each trait's impls define (a generic default no impl overrides can move to
        // the extension trait whole)
        let mut implemented: HashMap<String, HashSet<String>> = HashMap::default();
        for it in items.iter() {
            if let r::ItemKind::Impl(im) = &it.kind
                && let Some(tr) = &im.of_trait
                && let Some(tn) = tr.trait_ref.path.segments.last()
            {
                let e = implemented.entry(tn.ident.name.to_string()).or_default();
                e.extend(im.items.iter().filter_map(|a| match &a.kind {
                    r::AssocItemKind::Fn(f) => Some(f.ident.name.to_string()),
                    _ => None,
                }));
            }
        }
        // trait → its generic defaults moved to the extension trait
        let mut moved: HashMap<String, HashSet<String>> = HashMap::default();
        let mut new_items: Vec<Box<r::Item>> = vec![];
        for it in items.iter_mut() {
            let r::ItemKind::Trait(t) = &mut it.kind else { continue };
            let tname = t.ident.name.to_string();
            if !need.contains(&tname) || !t.generics.params.is_empty() {
                continue;
            }
            let public = matches!(it.vis.kind, r::VisibilityKind::Public);
            let mut fwd = vec![];
            let mut sigs = vec![];
            let mut kept: ThinVec<Box<r::AssocItem>> = ThinVec::new();
            for a in std::mem::take(&mut t.items) {
                let r::AssocItemKind::Fn(f) = &a.kind else {
                    kept.push(a);
                    continue;
                };
                // a protocol extension's generic member (`func encode<T: Serializable>(value: T)`),
                // which no conformer implements: the extension trait's, whole, so `dyn T` has it
                // too (a generic method is not in a vtable)
                if !tname.ends_with("__Class")
                    && used.contains(&tname)
                    && f.body.is_some()
                    && f.sig.header.coroutine_marker.is_none()
                    && f.generics.params.iter().any(|g| matches!(g.kind, r::GenericParamKind::Type { .. }))
                    && f.sig.decl.inputs.first().is_some_and(|p| p.is_self())
                    && !f.generics.where_clause.predicates.iter().any(|w| matches!(&w.kind, r::WherePredicateKind::BoundPredicate(b) if pprust::ty_to_string(&b.bounded_ty) == "Self"))
                    && !implemented.get(&tname).is_some_and(|ms| ms.contains(f.ident.name.as_str()))
                {
                    let mut sig = (**f).clone();
                    sig.body = None;
                    sigs.push(fn_text(&a, sig, true));
                    fwd.push(fn_text(&a, (**f).clone(), false));
                    moved.entry(tname.clone()).or_default().insert(f.ident.name.to_string());
                    continue;
                }
                // (a class hierarchy's `async` methods have their own boxed-future slots, `hier.rs`)
                match erasure(f, !tname.ends_with("__Class")) {
                    Some(Ok((params, ret, future))) => {
                        let Some(src) = self.ext_forwarder(&a, f, &params) else {
                            kept.push(a);
                            continue;
                        };
                        let mut sig = (**f).clone();
                        sig.body = None;
                        sigs.push(fn_text(&a, sig, true));
                        fwd.push(src);
                        let g = self.erased_fn(f, &params, &ret, &future);
                        let mut b = a.clone();
                        b.kind = r::AssocItemKind::Fn(g);
                        kept.push(b);
                        erased.entry(tname.clone()).or_default().insert(f.ident.name.to_string(), (params, ret, future));
                    }
                    Some(Err(())) if !tname.ends_with("__Class") && used.contains(&tname) => {
                        // (a class hierarchy's members are checked where they are lowered)
                        let m = f.ident.name.to_string();
                        let what = if f.sig.header.coroutine_marker.is_some() && f.generics.params.is_empty() {
                            "is `async` with a `borrowing` or `inout` parameter (or a non-escaping closure one)"
                        } else {
                            "is generic, `async` or returns `some` type"
                        };
                        self.sess.dcx().span_err(
                            a.span,
                            format!("protocol '{tname}' is used as a type (`any {tname}`), and its member '{m}' {what}, which rustyswift does not support there yet"),
                        );
                        kept.push(a)
                    }
                    _ => kept.push(a),
                }
            }
            t.items = kept;
            if fwd.is_empty() {
                continue;
            }
            let vis = if public { "pub " } else { "" };
            let sp = it.span;
            let src = format!(
                "#[allow(non_camel_case_types)] {vis}trait {tname}{EXT_SUFFIX} {{ {} }} impl<__S: {tname} + ?Sized> {tname}{EXT_SUFFIX} for __S {{ {} }}",
                sigs.iter().map(|s| format!("{};", s.trim_end().trim_end_matches(';'))).collect::<Vec<_>>().join(" "),
                fwd.join(" ")
            );
            let parsed = crate::tokens::parse_items(&self.sess.psess, &src, sp);
            if parsed.is_empty() {
                self.sess.dcx().span_err(sp, "internal error: the closure members of this type could not be erased (#360)");
            }
            new_items.extend(parsed);
        }
        if erased.is_empty() && moved.is_empty() {
            items.extend(new_items);
            return;
        }
        // the impls
        for it in items.iter_mut() {
            let r::ItemKind::Impl(im) = &mut it.kind else { continue };
            let Some(tr) = &im.of_trait else { continue };
            let Some(tname) = tr.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            let Some(ms) = erased.get(&tname) else { continue };
            for a in im.items.iter_mut() {
                let r::AssocItemKind::Fn(f) = &a.kind else { continue };
                let Some((params, ret, future)) = ms.get(f.ident.name.as_str()) else { continue };
                let g = self.erased_fn(f, params, ret, future);
                a.kind = r::AssocItemKind::Fn(g);
            }
        }
        let mut names: HashMap<String, HashSet<String>> = erased.iter().map(|(t, ms)| (t.clone(), ms.keys().cloned().collect())).collect();
        for (t, ms) in moved {
            names.entry(t).or_default().extend(ms);
        }
        let mut paths = ExtPaths(&names);
        for it in items.iter_mut() {
            paths.visit_item(it);
        }
        items.extend(new_items);
    }
}
