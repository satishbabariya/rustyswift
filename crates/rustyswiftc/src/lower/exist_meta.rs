//! Existential metatypes, `any P.Type`, of a protocol with static or initializer requirements
//! (`existential_protos`).
//!
//! `any P.Type` is `Rc<dyn __TsMeta_P>`. The hidden trait `__TsMeta_P` has one method per static
//! requirement, static extension member and initializer of `P` (`fn init__size(&self, size:
//! i64) -> Box<dyn P>`), implemented for every conformer's metatype
//! (`impl<T: P> __TsMeta_P for Metatype<T>`) by calling the type's own member: a `Self` result
//! becomes an `any P`, as in Swift. So
//!
//! - `S.self` where an `any P.Type` is expected is `Rc::new(ts_metatype::<S>()) as Rc<dyn
//!   __TsMeta_P>` (`existential_meta_coerce`);
//! - `k.init(size: 2)`, `k.unit()`, `k.kind` on `k: any P.Type` call the hidden trait's method
//!   (`existential_meta_member`);
//! - `type(of: x)` for `x: any P` is the metatype of the value's dynamic type, through the
//!   existential's copy support (`__TsClone_P::__ts_meta_P`).
//!
//! - an `async` member returns its future, boxed, and the call awaits it;
//! - a class of a hierarchy that conforms is `ClassType<dyn R__Meta>` of the topmost conforming
//!   class `R`, which implements `__TsMeta_P` through the metatype's initializer slots (an object
//!   of the dynamic class); `type(of: x)` gives it through `P::__ts_meta_dyn_P`.
//!
//! A member whose parameters mention `Self`, whose result has `Self` inside another type, or a
//! generic one is not on the metatype (rustc then reports the call).

use rustc_ast as r;
use rustc_ast_pretty::pprust;
use thin_vec::ThinVec;

use rustyswift_syntax::ast::*;

use super::Lcx;
use crate::rb::PExpr;

/// A member of `__TsMeta_P`: its name, its parameters (`, size: i64`), the arguments it passes
/// (`size`), its result, and the conversion of the type's own result (`existential_meta_items`).
#[derive(Clone)]
pub struct MetaMember {
    pub name: String,
    pub params: String,
    pub args: String,
    pub ret: String,
    pub conv: String,
    pub is_init: bool,
    /// the result is a boxed future (`async_ret`)
    pub is_async: bool,
}

/// The result of an `async` member of `__TsMeta_P`: a boxed future of `ret`.
fn async_ret(ret: &str) -> String {
    format!("::std::pin::Pin<::std::boxed::Box<dyn ::std::future::Future<Output = {ret}> + '_>>")
}

/// Whether Rust type text `t` names `Self` (as a whole word).
fn names_self(t: &str) -> bool {
    t.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == "Self")
}

impl Lcx<'_> {
    /// `__TsMeta_P` and its implementation for every conformer's metatype, from the protocol's
    /// lowered trait items.
    ///
    /// Also the members of the hidden supertrait `__TsStat_P` (`item.rs`) for an extension's
    /// instance member, whose `Self` is unsized: `fn __ts_s_kind(&self) -> String` calls the
    /// value's type's own member (`Self.kind` there, `existential_self_static`).
    pub fn existential_meta_items(&mut self, p: &str, items: &ThinVec<Box<r::AssocItem>>, public: bool, sp: rustc_span::Span) -> (ThinVec<Box<r::Item>>, String, String) {
        let pub_ = if public { "pub " } else { "" };
        let boxed = format!("::std::boxed::Box<dyn {p}>");
        let up = format!("|__v| ::std::boxed::Box::new(__v) as {boxed}");
        let (mut decls, mut impls) = (String::new(), String::new());
        let (mut glue_decls, mut glue_impls) = (String::new(), String::new());
        let inits: Vec<String> = self.ix.inits.get(p).map(|v| v.iter().map(|f| f.mangled.clone()).collect()).unwrap_or_default();
        let mut members = vec![];
        for a in items {
            let r::AssocItemKind::Fn(f) = &a.kind else { continue };
            let name = f.ident.name.to_string();
            if f.sig.decl.has_self() || name.starts_with("__ts_") || !f.generics.params.is_empty() {
                continue;
            }
            let mut params = vec![];
            let mut ok = true;
            for q in &f.sig.decl.inputs {
                let r::PatKind::Ident(_, id, _) = &q.pat.kind else {
                    ok = false;
                    break;
                };
                let t = pprust::ty_to_string(&q.ty);
                if names_self(&t) {
                    ok = false;
                    break;
                }
                params.push((id.name.to_string(), t));
            }
            if !ok {
                continue;
            }
            let ret = match &f.sig.decl.output {
                r::FnRetTy::Ty(t) => pprust::ty_to_string(t),
                r::FnRetTy::Default(_) => "()".to_string(),
            };
            let compact: String = ret.chars().filter(|c| !c.is_whitespace()).collect();
            // the result, with `Self` as an `any P`, and the conversion of the type's own result
            let (ret, conv) = if !names_self(&compact) {
                (ret.clone(), String::new())
            } else if compact == "Self" {
                (boxed.clone(), "__MAP".to_string())
            } else if compact == "::std::option::Option<Self>" {
                (format!("::std::option::Option<{boxed}>"), format!(".map({up})"))
            } else if let Some(err) = compact.strip_prefix("::std::result::Result<Self,").and_then(|e| e.strip_suffix('>')) {
                (format!("::std::result::Result<{boxed}, {err}>"), format!(".map({up})"))
            } else if let Some(err) = compact.strip_prefix("::std::result::Result<::std::option::Option<Self>,").and_then(|e| e.strip_suffix('>')) {
                (format!("::std::result::Result<::std::option::Option<{boxed}>, {err}>"), format!(".map(|__o| __o.map({up}))"))
            } else {
                continue;
            };
            let ps: Vec<String> = params.iter().map(|(n, t)| format!(", {n}: {t}")).collect();
            let args: Vec<&str> = params.iter().map(|(n, _)| n.as_str()).collect();
            let is_async = f.sig.header.coroutine_marker.is_some();
            let call = format!("<__T as {p}>::{name}({})", args.join(", "));
            let call = if is_async { format!("{call}.await") } else { call };
            let body = if conv == "__MAP" { format!("::std::boxed::Box::new({call}) as {boxed}") } else { format!("{call}{conv}") };
            // an `async` member: its future, boxed (`existential_meta_member` awaits it)
            let (ret, body) = if is_async { (async_ret(&ret), format!("::std::boxed::Box::pin(async move {{ {body} }})")) } else { (ret, body) };
            if conv.is_empty() && !is_async {
                glue_decls.push_str(&format!("fn __ts_s_{name}(&self{}) -> {ret};\n", ps.concat()));
                glue_impls.push_str(&format!("#[allow(unused_variables)] fn __ts_s_{name}(&self{}) -> {ret} {{ {body} }}\n", ps.concat()));
            }
            members.push(MetaMember { name: name.clone(), params: ps.concat(), args: args.join(", "), ret: ret.clone(), conv: conv.clone(), is_init: inits.contains(&name), is_async });
            decls.push_str(&format!("fn {name}(&self{}) -> {ret};\n", ps.concat()));
            impls.push_str(&format!("#[allow(unused_variables)] fn {name}(&self{}) -> {ret} {{ {body} }}\n", ps.concat()));
        }
        let src = format!(
            "#[doc(hidden)] #[allow(non_camel_case_types, non_snake_case)] {pub_}trait __TsMeta_{p} {{ {decls} fn __ts_meta_name(&self) -> ::std::string::String; }}\n\
             #[allow(non_snake_case)] impl<__T: {p} + 'static> __TsMeta_{p} for ::rustyswift_rt::Metatype<__T> {{ {impls} fn __ts_meta_name(&self) -> ::std::string::String {{ ::std::format!(\"{{:?}}\", self) }} }}\n\
             impl ::std::fmt::Debug for dyn __TsMeta_{p} {{ fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {{ f.write_str(&self.__ts_meta_name()) }} }}\n\
"
        );
        self.exist_meta_members.insert(p.to_string(), members);
        let out: ThinVec<Box<r::Item>> = crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect();
        if out.len() != 3 {
            self.err(rustyswift_syntax::Span::DUMMY, "internal error: could not build the metatype support for `any P.Type`");
        }
        (out, glue_decls, glue_impls)
    }

    /// The class of a hierarchy whose metatype stands for class `c`'s in an `any P.Type`: the
    /// topmost class (`c` or a superclass) that conforms to `P`.
    pub fn existential_meta_root(&self, c: &str, p: &str) -> Option<String> {
        if !self.in_hierarchy(c) || !self.ix.owners_for(c).iter().any(|o| o == p) {
            return None;
        }
        let mut r = c.to_string();
        while let Some(s) = self.ix.hierarchy.superclass.get(&r) {
            if !self.ix.owners_for(s).iter().any(|o| o == p) {
                break;
            }
            r = s.clone();
        }
        self.is_meta_class(&r).then_some(r)
    }

    /// Does some class of a hierarchy conform to `P` (so `__TsMeta_P` is implemented for its
    /// metatype, `existential_meta_class_items`)?
    pub fn existential_meta_has_classes(&self, p: &str) -> bool {
        self.ix.classes.keys().any(|c| self.existential_meta_root(c, p).is_some())
    }

    /// `impl __TsMeta_P for ClassType<dyn R__Meta>` for the root `R` of a hierarchy that
    /// conforms to `P`: an initializer through the metatype's slot (so it makes an object of the
    /// dynamic class), any other member through the class's reference, `Rc<dyn R__Class>`.
    /// And the override of `P::__ts_meta_dyn_P` in `impl P for Rc<dyn C__Class>`, the dynamic
    /// class's metatype for `type(of: x)`.
    pub fn existential_meta_class_items(&mut self, p: &str, r: &str, sp: rustc_span::Span) -> ThinVec<Box<r::Item>> {
        let Some(members) = self.exist_meta_members.get(p).cloned() else { return ThinVec::new() };
        let boxed = format!("::std::boxed::Box<dyn {p}>");
        let rc = format!("::std::rc::Rc<dyn {r}__Class>");
        let mut impls = String::new();
        for m in &members {
            let call = if m.is_init {
                // the slot of the class (`r` or a superclass) that declares the initializer
                let mut c = r.to_string();
                loop {
                    if self.ix.inits.get(&c).is_some_and(|v| v.iter().any(|f| f.mangled == m.name)) {
                        break;
                    }
                    match self.ix.hierarchy.superclass.get(&c) {
                        Some(s) => c = s.clone(),
                        None => return ThinVec::new(),
                    }
                }
                let sep = if m.args.is_empty() { "" } else { ", " };
                format!("{r}__Meta::__init_{c}_{}(self.0{sep}{})", m.name, m.args)
            } else if let Some((slot, body)) = self.meta_target(r, &m.name) {
                // a type member: through the metatype's slot (an override's) or its body
                let sep = if m.args.is_empty() { "" } else { ", " };
                match slot {
                    Some(s) => format!("{s}__Meta::{}(self.0{sep}{})", m.name, m.args),
                    None => format!("{body}::__{body}__{}(self.0{sep}{})", m.name, m.args),
                }
            } else {
                format!("<{rc} as {p}>::{}({})", m.name, m.args)
            };
            let call = if m.is_async { format!("{call}.await") } else { call };
            // an object made by an initializer: an `any P` of its own class's reference, so its
            // `Self` is the dynamic class's (`__ts_any_P`)
            let up = format!("|__v| ::std::boxed::Box::new(__v) as {boxed}");
            let any = format!(
                "|__v: {rc}| <dyn {r}__Class as {p}>::__ts_any_{p}(::std::rc::Rc::clone(&__v)).unwrap_or_else(|| ::std::boxed::Box::new(__v) as {boxed})"
            );
            let body = match (m.is_init, m.conv.as_str()) {
                (true, "__MAP") => format!("({any})({call})"),
                (true, conv) => format!("{call}{}", conv.replace(&up, &any)),
                (false, "__MAP") => format!("::std::boxed::Box::new({call}) as {boxed}"),
                (false, conv) => format!("{call}{conv}"),
            };
            let body = if m.is_async { format!("::std::boxed::Box::pin(async move {{ {body} }})") } else { body };
            impls.push_str(&format!("#[allow(unused_variables)] fn {}(&self{}) -> {} {{ {body} }}\n", m.name, m.params, m.ret));
        }
        let src = format!(
            "#[allow(non_snake_case)] impl __TsMeta_{p} for ::rustyswift_rt::ClassType<dyn {r}__Meta> {{ {impls} fn __ts_meta_name(&self) -> ::std::string::String {{ ::rustyswift_rt::SwiftDescription::description(self) }} }}\n"
        );
        let out: ThinVec<Box<r::Item>> = crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect();
        if out.len() != 1 {
            self.err(rustyswift_syntax::Span::DUMMY, "internal error: could not build the metatype support for `any P.Type` of a class");
        }
        out
    }

    /// `Self.kind` / `Self.named(x)` in an instance member of an extension of `P` (`any P`
    /// exists, so its `Self` is unsized): `__TsStat_P::__ts_s_kind(self)`, the value's type's own
    /// member.
    pub fn existential_self_static(&mut self, e: &Expr) -> Option<PExpr> {
        let (b, n, args) = match &e.kind {
            ExprKind::Call(c, args) => match &c.kind {
                ExprKind::Member(b, n) => (b, n, Some(args.as_slice())),
                _ => return None,
            },
            ExprKind::Member(b, n) => (b, n, None),
            _ => return None,
        };
        if !matches!(b.kind, ExprKind::SelfType) || n.name == "init" || self.fns.last().is_none_or(|f| f.is_static) {
            return None;
        }
        let p = self.self_types.last()?.clone();
        if !self.existential_protos.contains(&p) || !self.clone_protos.contains(&p) || !self.ix.protocols.contains_key(&p) {
            return None;
        }
        let owners = self.ix.owners_for(&p);
        let (mangled, params, ret, throws) = match args {
            Some(args) => {
                let f = owners.iter().find_map(|o| self.method_on(o, &n.name, args).filter(|f| f.is_static))?;
                (f.mangled, f.params, f.ret, f.throws)
            }
            None => {
                // a static property: its getter
                let is_var = owners.iter().any(|o| matches!(self.ix.type_members.get(o).and_then(|m| m.get(&n.name)), Some(crate::index::MemberKind::StaticVar)));
                if !is_var {
                    return None;
                }
                (n.name.clone(), vec![], Some(self.ix.property_type(&p, &n.name)?.clone()), false)
            }
        };
        if ret.as_ref().is_some_and(super::mentions_self_value) {
            return None;
        }
        let sp = self.sp(e.span);
        let mut out = thin_vec::thin_vec![self.rb.expr_ident("self", sp)];
        if let Some(args) = args {
            let mapping = super::expr::match_args(&params, args)?;
            for (q, m) in params.iter().zip(mapping) {
                match m {
                    super::expr::ArgMap::Arg(i) => out.push(self.arg_for_param(&args[i], q)),
                    _ => return None,
                }
            }
        }
        let glue = format!("__TsStat_{p}");
        let call = self.rb.call(self.rb.expr_path(self.rb.path(&[&glue, &format!("__ts_s_{mangled}")], sp)), out, sp);
        Some(if throws && self.in_known_try() { self.apply_try_inner(call, sp) } else { call })
    }

    /// The protocol `P` of an existential metatype `any P.Type` that has metatype support.
    pub fn existential_meta_of(&self, t: &Type) -> Option<String> {
        if self.existential_protos.is_empty() {
            return None;
        }
        let t = self.norm_ty(t);
        let TypeKind::Any(ps) = &t.kind else { return None };
        let [m] = ps.as_slice() else { return None };
        let TypeKind::Path(segs) = &m.kind else { return None };
        let [p, ty] = segs.as_slice() else { return None };
        (ty.name.name == "Type" && p.generic_args.is_empty() && self.existential_protos.contains(&p.name.name) && !self.ix.class_protocols.contains(&p.name.name)).then(|| p.name.name.clone())
    }

    /// `any P.Type`, the type of `type(of: x)` for `x: any P`.
    pub fn existential_meta_type(p: &str) -> Type {
        let meta = super::meta::metatype_of(p);
        Type { kind: TypeKind::Any(vec![meta]), span: rustyswift_syntax::Span::DUMMY }
    }

    /// `S.self` (or a value of type `S.Type`) where `any P.Type` is expected: the conformer's
    /// metatype, as the existential.
    pub fn existential_meta_coerce(&mut self, e: &Expr, expected: Option<&Type>) -> Option<PExpr> {
        let p = self.existential_meta_of(expected?)?;
        // the value's type: `S.Type`, `T.Type` (not already an `any P.Type`)
        let x = match &e.kind {
            ExprKind::Member(b, n) if n.name == "self" => match &b.kind {
                ExprKind::Ident(id, g) if g.is_empty() && (self.is_generic_name(&id.name) || self.ix.types.contains(&id.name)) => id.name.clone(),
                _ => return None,
            },
            _ => match self.type_of(e).map(|t| self.norm_ty(&t))?.kind {
                TypeKind::Path(segs) if segs.len() == 2 && segs[1].name.name == "Type" && segs[0].generic_args.is_empty() => segs[0].name.name.clone(),
                _ => return None,
            },
        };
        let sp = self.sp(e.span);
        let dynt = self.rb.ty_dyn(thin_vec::thin_vec![self.rb.trait_bound(self.rb.path(&[&format!("__TsMeta_{p}")], sp), false)], sp);
        let target = self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec::thin_vec![dynt], sp);
        // a class of a hierarchy: its metatype as the root conformer's, `ClassType<dyn R__Meta>`
        // (one without a metatype, whose type members are not overridden: its object's
        // `Metatype`, below, `impl P for X` meeting the static requirements)
        if self.in_hierarchy(&x) && let Some(root) = self.existential_meta_root(&x, &p) {
            let v = self.expr_with(e, Some(&super::meta::metatype_of(&root)));
            let rc = self.rb.call_global(&["std", "rc", "Rc", "new"], thin_vec::thin_vec![v], sp);
            return Some(self.rb.cast(rc, target, sp));
        }
        if self.ix.protocols.contains_key(&x) || !self.ix.structs.get(&x).is_none_or(|s| s.generic_params.is_empty()) {
            return None;
        }
        if self.in_hierarchy(&x) && self.ix.classes.get(&x).is_some_and(|c| !c.generic_params.is_empty()) {
            return None;
        }
        let m = if self.in_hierarchy(&x) {
            let f = self.turbofish(&["rustyswift_rt", "ts_metatype"], self.rb.ty_name(&x, sp), sp);
            self.rb.call(f, ThinVec::new(), sp)
        } else if matches!(&e.kind, ExprKind::Member(_, n) if n.name == "self") {
            let ty = self.ty(&crate::index::named_type(&x), super::ty::TyPos::Other);
            let f = self.turbofish(&["rustyswift_rt", "ts_metatype"], ty, sp);
            self.rb.call(f, ThinVec::new(), sp)
        } else {
            self.expr_with(e, None)
        };
        let rc = self.rb.call_global(&["std", "rc", "Rc", "new"], thin_vec::thin_vec![m], sp);
        Some(self.rb.cast(rc, target, sp))
    }

    /// The requirement (or static extension member) `k.name(args)` calls on `k: any P.Type`:
    /// its Rust name and parameters, and its type info.
    fn existential_meta_target(&self, b: &Expr, n: &Ident, args: Option<&[Arg]>) -> Option<(String, crate::index::FuncInfo)> {
        let p = self.existential_meta_of(&self.type_of(b)?)?;
        let owners = self.ix.owners_for(&p);
        match args {
            Some(args) if n.name == "init" => {
                let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                let f = owners.iter().find_map(|o| self.ix.inits.get(o).and_then(|v| v.iter().find(|f| f.labels == labels).cloned()))?;
                Some((p, f))
            }
            Some(args) => {
                let f = owners.iter().find_map(|o| self.method_on(o, &n.name, args).filter(|f| f.is_static))?;
                Some((p, f))
            }
            None => {
                // a static property requirement: its getter, `kind()`
                let f = owners.iter().find_map(|o| self.ix.methods_on(o, &n.name).into_iter().find(|f| f.is_static && f.params.is_empty()).cloned())?;
                Some((p, f))
            }
        }
    }

    /// The type of `k.name(args)` / `k.name` on `k: any P.Type`: the member's, with `Self` as
    /// `any P`.
    pub fn existential_meta_member_type(&self, e: &Expr) -> Option<Type> {
        if self.existential_protos.is_empty() {
            return None;
        }
        let (b, n, args) = match &e.kind {
            ExprKind::Call(c, args) => match &c.kind {
                ExprKind::Member(b, n) => (b, n, Some(args.as_slice())),
                _ => return None,
            },
            ExprKind::Member(b, n) => (b, n, None),
            _ => return None,
        };
        let (p, f) = self.existential_meta_target(b, n, args)?;
        let any = Type { kind: TypeKind::Any(vec![crate::index::named_type(&p)]), span: rustyswift_syntax::Span::DUMMY };
        if n.name == "init" {
            return Some(if f.failable { Type { kind: TypeKind::Optional(Box::new(any.clone())), span: any.span } } else { any });
        }
        if args.is_none() {
            return self.ix.property_type(&f.owner, &n.name).cloned().or(f.ret.clone());
        }
        let r = f.ret.clone()?;
        Some(super::tyenv::subst(&r, &Default::default(), Some(&any)))
    }

    /// `k.name(args)` / `k.name` on `k: any P.Type`: `__TsMeta_P::name(&*k, args)`.
    pub fn existential_meta_member(&mut self, e: &Expr, expected: Option<&Type>) -> Option<PExpr> {
        if self.existential_protos.is_empty() {
            return None;
        }
        let _ = expected;
        let (b, n, args) = match &e.kind {
            ExprKind::Call(c, args) => match &c.kind {
                ExprKind::Member(b, n) => (b, n, Some(args.as_slice())),
                _ => return None,
            },
            ExprKind::Member(b, n) => (b, n, None),
            _ => return None,
        };
        let (p, f) = self.existential_meta_target(b, n, args)?;
        let sp = self.sp(e.span);
        let recv = self.place(b, false);
        let recv = self.rb.addr_of(false, self.rb.deref(recv, sp), sp);
        let mut out = thin_vec::thin_vec![recv];
        if let Some(args) = args {
            let mapping = super::expr::match_args(&f.params, args)?;
            for (q, m) in f.params.iter().zip(mapping) {
                match m {
                    super::expr::ArgMap::Arg(i) => out.push(self.arg_for_param(&args[i], q)),
                    _ => return None,
                }
            }
        }
        let trait_ = format!("__TsMeta_{p}");
        let call = self.rb.call(self.rb.expr_path(self.rb.path(&[&trait_, &f.mangled], sp)), out, sp);
        let call = if f.is_async { self.awaited(call, true, sp) } else { call };
        // a throwing member's call is a `Result`, unwrapped by its `try`
        Some(if f.throws && self.in_known_try() { self.apply_try_inner(call, sp) } else { call })
    }
}
