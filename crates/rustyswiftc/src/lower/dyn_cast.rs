//! Dynamic casts that look at a value's type at run time: `x as? Int`, `x as! any P`,
//! `x is any A & B`, from an `Any`, an existential (`any Q`, `any A & B`), a generic `T` or a
//! value of a concrete type.
//!
//! - `Any` is `Box<dyn SwiftAny>` (`rustyswift_rt::any_value`), a copyable box of any `'static`
//!   value. A value where an `Any` is expected is boxed with `ts_any(v)`, or
//!   `ts_any_described(v)` when its type is printable (so `print` shows it); an `any P` puts in
//!   the value it holds (`__ts_to_any_P`), as Swift opens an existential.
//!   A class reference keeps its object (`ts_any_object`), so a cast to a class sees its
//!   dynamic class (`class_cast`).
//! - The value to test is seen as a `&dyn std::any::Any`: the boxed value of an `Any` or an
//!   existential (`__ts_dyn_any`, an inherent method of `dyn SwiftAny`, `dyn P` and
//!   `dyn __TsAny_A_B`), or the value itself; of an optional, the payload's.
//! - To a type (`as? Int`, `as? T`): `downcast_ref::<T>().cloned()`, `is::<T>()`.
//! - To a protocol or a composition (`as? any P`, `is P`): a conformance table the compiler
//!   emits once for each target the program casts to (`dyn_cast_items`): `__ts_is_P(v)` tries
//!   `v.is::<X>()` for each type `X` of the program that conforms (by its declaration or an
//!   extension, of a struct, enum, class, or a standard type such as `Int`), and `__ts_cast_P(v)`
//!   boxes a copy of the value as an `any P` the same way.
//!
//! What the table cannot list fails the cast: a generic type (`Box<T>: P` has a type per
//! argument), and a type of another module. `as? any P` needs `P` usable as a copyable
//! existential (`clone_protos`); `is P` works for any protocol of the program, one with
//! associated types too.

use rustc_ast_pretty::pprust;
use thin_vec::{ThinVec, thin_vec};

use rustyswift_syntax::ast::*;

use super::Lcx;
use super::expr::is_place_like;
use super::ty::{TyPos, builtin_type};
use crate::rb::PExpr;

/// A protocol (or composition) the program casts to: the protocols, and the `any` box type
/// (Rust source) when a value is converted (`as?`, `as!`), not only tested (`is`).
#[derive(Clone, Debug, Default)]
pub struct DynCastTarget {
    pub protos: Vec<String>,
    pub is: bool,
    pub boxed: Option<String>,
}

enum AnyHow {
    AnyValue,
    Existential,
    Composition,
    Value,
}

impl<'a> Lcx<'a> {
    /// Is this `Any` (Swift's, not a type of the program named so)?
    pub fn is_any_value_type(&self, t: &Type) -> bool {
        super::tyenv::is_bare_any(t) && !self.ix.types.contains("Any") && !self.is_generic_name("Any")
    }

    /// A value where an `Any` is expected: boxed (`ts_any`), or as it is if it already is one.
    pub fn any_value_coerce(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> Option<PExpr> {
        let t = expected?;
        if !self.is_any_value_type(t) || matches!(e.kind, ExprKind::Ternary(..)) {
            return None;
        }
        let vt = self.norm_ty(&self.type_of(e)?);
        if matches!(vt.kind, TypeKind::Infer) || self.is_any_value_type(&vt) {
            return None;
        }
        // an `any P`: the value it holds
        if let Some(p) = self.boxed_existential(&vt) {
            let v = if is_place_like(e) { self.place(e, false) } else { self.expr(e) };
            return Some(self.rb.method(v, &format!("__ts_to_any_{p}"), sp, ThinVec::new(), sp));
        }
        if matches!(vt.kind, TypeKind::Any(_) | TypeKind::Some(_) | TypeKind::Function { .. }) {
            return None;
        }
        let v = self.expr_with(e, Some(&vt));
        // a class reference: with its object, for a cast to a class (`x as? Animal`)
        if let Some(c) = self.class_of_type(&vt)
            && !self.is_sendable_class(&c)
        {
            let l = self.rb.local(self.rb.pat_ident("__ts_a", false, sp), None, Some(v), None, sp);
            let a = self.rb.expr_ident("__ts_a", sp);
            let copy = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![self.rb.addr_of(false, a.clone(), sp)], sp);
            let b = self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "ClassObject"], sp), false);
            let t = self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![self.rb.ty_dyn(thin_vec![b], sp)], sp);
            let obj = self.rb.cast(a, t, sp);
            let call = self.rb.call_global(&["rustyswift_rt", "ts_any_object"], thin_vec![copy, obj], sp);
            let tail = self.rb.tail(call);
            return Some(self.rb.block_expr(self.rb.block(thin_vec![l, tail], sp), None));
        }
        let f = if self.any_describable(&vt) { "ts_any_described" } else { "ts_any" };
        Some(self.rb.call_global(&["rustyswift_rt", f], thin_vec![v], sp))
    }

    /// Does a value of this type print (has `SwiftDescription`)?
    fn any_describable(&self, t: &Type) -> bool {
        if let Some(n) = crate::index::type_head_name(t)
            && self.ix.types.contains(&n)
            && self.ix.owners_for(&n).iter().any(|o| matches!(o.as_str(), "CustomStringConvertible" | "CustomDebugStringConvertible"))
        {
            return true;
        }
        self.printable_value_type(t)
    }

    /// `P` for an `any P` boxed with its copy support (`__TsClone_P`), or a bare `P`.
    fn boxed_existential(&self, t: &Type) -> Option<String> {
        let p = match &t.kind {
            TypeKind::Any(ps) if ps.len() == 1 => crate::index::type_head_name(&ps[0])?,
            TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && self.ix.protocols.contains_key(&segs[0].name.name) => segs[0].name.name.clone(),
            _ => return None,
        };
        (self.clone_protos.contains(&p) && !self.ix.class_protocols.contains(&p)).then_some(p)
    }

    /// The protocols of a cast target that is a protocol of the program (`P`, `any P`,
    /// `any A & B`, `A & B`).
    fn cast_protocols(&self, t: &Type) -> Option<Vec<String>> {
        let one = |t: &Type| match &t.kind {
            TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && self.ix.protocols.contains_key(&segs[0].name.name) => Some(segs[0].name.name.clone()),
            _ => None,
        };
        match &t.kind {
            TypeKind::Path(_) => one(t).map(|p| vec![p]),
            // (`any Person` with `typealias Person = Named & Aged`: the composition inside)
            TypeKind::Any(ps) | TypeKind::Composition(ps) if !ps.is_empty() => {
                let mut out: Vec<String> = vec![];
                for p in ps {
                    match &p.kind {
                        TypeKind::Composition(qs) | TypeKind::Any(qs) => out.extend(self.cast_protocols(&Type { kind: TypeKind::Composition(qs.clone()), span: p.span })?),
                        _ => out.push(one(p)?),
                    }
                }
                out.dedup();
                Some(out)
            }
            _ => None,
        }
    }

    /// The value of `inner` as a `&dyn std::any::Any`, for a dynamic cast; of an optional
    /// (`dict["age"] as? Int`), an `Option<&dyn Any>` (`true`), as Swift looks into the optional.
    fn dyn_any_ref(&mut self, inner: &Expr, sp: rustc_span::Span) -> Option<(PExpr, bool)> {
        let vt = self.norm_ty(&self.type_of(inner)?);
        let (opt, vt) = match vt.kind {
            TypeKind::Optional(t) => (true, self.norm_ty(&t)),
            _ => (false, vt),
        };
        let how = self.dyn_any_how(&vt)?;
        // (an optional's place may be its payload's, `dict[k]`: the value)
        let v = if is_place_like(inner) && !opt { self.place(inner, false) } else { self.expr(inner) };
        if !opt {
            let r_ = self.rb.addr_of(false, v, sp);
            return Some((self.dyn_any_of_ref(how, r_, sp), false));
        }
        // `v.as_ref().map(|__o| …)`
        let o = self.rb.expr_ident("__ts_o", sp);
        let body = self.dyn_any_of_ref(how, o, sp);
        let param = self.rb.param(self.rb.pat_ident("__ts_o", false, sp), self.rb.ty_infer(sp), sp);
        let clo = self.rb.closure(thin_vec![param], None, body, false, sp);
        let as_ref = self.rb.call_global(&["std", "option", "Option", "as_ref"], thin_vec![self.rb.addr_of(false, v, sp)], sp);
        Some((self.rb.method(as_ref, "map", sp, thin_vec![clo], sp), true))
    }

    /// How a value of this type is seen as a `&dyn Any`.
    fn dyn_any_how(&self, vt: &Type) -> Option<AnyHow> {
        if self.is_any_value_type(vt) {
            return Some(AnyHow::AnyValue);
        }
        if self.boxed_existential(vt).is_some() {
            return Some(AnyHow::Existential);
        }
        match &vt.kind {
            TypeKind::Any(ps) if ps.len() > 1 && ps.iter().all(|p| self.cast_protocols(p).is_some()) => Some(AnyHow::Composition),
            TypeKind::Array(_) | TypeKind::Dictionary(..) => Some(AnyHow::Value),
            TypeKind::Path(segs) => {
                let n = &segs.last()?.name.name;
                let generic = segs.len() == 1 && self.is_generic_name(n);
                let concrete = segs.len() == 1 && (self.ix.types.contains(n) || builtin_type(n).is_some() || matches!(n.as_str(), "Array" | "Dictionary" | "Set"));
                if !(generic || concrete) || self.ix.protocols.contains_key(n) || self.ix.external.contains(n) {
                    return None;
                }
                Some(AnyHow::Value)
            }
            _ => None,
        }
    }

    /// `&dyn Any` from a reference `r_` to the value.
    fn dyn_any_of_ref(&mut self, how: AnyHow, r_: PExpr, sp: rustc_span::Span) -> PExpr {
        match how {
            // (`__ts_dyn_any`, an inherent method of the object, `dyn P`: found through any
            // number of references, and not on the box, which may implement `P` too)
            AnyHow::AnyValue | AnyHow::Existential | AnyHow::Composition => self.rb.method(r_, "__ts_dyn_any", sp, ThinVec::new(), sp),
            AnyHow::Value => {
                let dynt = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(self.rb.global_path(&["std", "any", "Any"], sp), false)], sp);
                let c = self.rb.cast(r_, self.rb.ty_ref(false, dynt, sp), sp);
                self.rb.paren(c, sp)
            }
        }
    }

    /// `f(r)` for a `&dyn Any`, or `o.and_then(f)` / `o.is_some_and(f)` for an optional one.
    fn dyn_apply(&mut self, r_: PExpr, opt: bool, test: bool, f: impl FnOnce(&mut Self, PExpr) -> PExpr, sp: rustc_span::Span) -> PExpr {
        if !opt {
            return f(self, r_);
        }
        let x = self.rb.expr_ident("__ts_r", sp);
        let body = f(self, x);
        let param = self.rb.param(self.rb.pat_ident("__ts_r", false, sp), self.rb.ty_infer(sp), sp);
        let clo = self.rb.closure(thin_vec![param], None, body, false, sp);
        self.rb.method(r_, if test { "is_some_and" } else { "and_then" }, sp, thin_vec![clo], sp)
    }

    /// `x as? T`, `x as! T`, `x is T` that looks at `x`'s type at run time (see the module
    /// documentation). `None`: not a cast this supports (the caller reports it).
    pub fn dyn_cast(&mut self, inner: &Expr, kind: CastKind, ty: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        let target = self.norm_ty(ty);
        let written = super::globals::type_source(ty);
        let force = |this: &mut Self, c: PExpr| {
            if kind == CastKind::AsForce {
                let msg = this.rb.str_lit(&format!("Could not cast value to '{written}'"), sp);
                this.rb.method(c, "expect", sp, thin_vec![msg], sp)
            } else {
                c
            }
        };
        if let Some(ps) = self.cast_protocols(&target) {
            if kind != CastKind::Is && !ps.iter().all(|p| self.clone_protos.contains(p) && !self.ix.class_protocols.contains(p)) {
                return None;
            }
            let (r_, opt) = self.dyn_any_ref(inner, sp)?;
            let key = ps.join("_");
            let entry = self.dyn_cast_targets.entry(key.clone()).or_insert_with(|| DynCastTarget { protos: ps.clone(), ..Default::default() });
            if kind == CastKind::Is {
                entry.is = true;
                return Some(self.dyn_apply(r_, opt, true, |this, r_| this.rb.call(this.rb.expr_ident(&format!("__ts_is_{key}"), sp), thin_vec![r_], sp), sp));
            }
            if entry.boxed.is_none() {
                let any = Type { kind: TypeKind::Any(ps.iter().map(|p| crate::index::named_type(p)).collect()), span: ty.span };
                let boxed = self.ty(&any, TyPos::Other);
                if let Some(e) = self.dyn_cast_targets.get_mut(&key) {
                    e.boxed = Some(pprust::ty_to_string(&boxed));
                }
            }
            let c = self.dyn_apply(r_, opt, false, |this, r_| this.rb.call(this.rb.expr_ident(&format!("__ts_cast_{key}"), sp), thin_vec![r_], sp), sp);
            return Some(force(self, c));
        }
        // to a type
        match &target.kind {
            TypeKind::Path(segs) => {
                let n = &segs.last()?.name.name;
                let generic = segs.len() == 1 && self.is_generic_name(n);
                let concrete = self.ix.types.contains(n) || builtin_type(n).is_some() || matches!(n.as_str(), "Array" | "Dictionary" | "Set");
                if !(generic || concrete) || self.ix.protocols.contains_key(n) || self.is_any_value_type(&target) {
                    return None;
                }
            }
            TypeKind::Array(_) | TypeKind::Dictionary(..) | TypeKind::Tuple(..) => {}
            _ => return None,
        }
        let (r_, opt) = self.dyn_any_ref(inner, sp)?;
        let t = self.ty(&target, TyPos::Other);
        Some(match kind {
            CastKind::Is => self.dyn_apply(r_, opt, true, |this, r_| this.rb.method_seg(r_, this.rb.segment("is", sp, Some(thin_vec![t])), ThinVec::new(), sp), sp),
            _ => {
                let d = self.dyn_apply(r_, opt, false, |this, r_| this.rb.method_seg(r_, this.rb.segment("downcast_ref", sp, Some(thin_vec![t])), ThinVec::new(), sp), sp);
                let c = self.rb.method(d, "cloned", sp, ThinVec::new(), sp);
                force(self, c)
            }
        })
    }

    /// Why a dynamic cast is not supported, Swift-style (the cast's lowering found no way).
    pub fn dyn_cast_error(&mut self, inner: &Expr, ty: &Type, span: rustyswift_syntax::Span) {
        let target = self.norm_ty(ty);
        let written = super::globals::type_source(ty);
        let from = self.type_of(inner).map(|t| super::globals::type_source(&t));
        let from_txt = from.as_deref().map(|f| format!("from '{f}' ")).unwrap_or_default();
        if let Some(ps) = self.cast_protocols(&target)
            && let Some(p) = ps.iter().find(|p| !self.clone_protos.contains(*p) || self.ix.class_protocols.contains(*p))
        {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(span, format!("dynamic cast {from_txt}to '{written}' is not supported in rustyswift"))
                    .with_note(if self.ix.protocols.get(p.as_str()).is_some_and(|i| !i.assoc_types.is_empty()) {
                        format!("protocol '{p}' has associated types, so rustyswift has no 'any {p}' value to cast to; test the value with `is {p}`, or cast it to a concrete type that conforms")
                    } else {
                        format!("rustyswift cannot box a value as 'any {p}' at run time; test the value with `is {p}`, or cast it to a concrete type that conforms")
                    }),
            );
            return;
        }
        let note = match crate::index::type_head_name(&target) {
            Some(n) if super::ty::builtin_protocol(&n).is_some() || matches!(n.as_str(), "Equatable" | "Hashable" | "Comparable" | "CustomStringConvertible" | "Sendable" | "Codable") => {
                format!("casts to standard library protocols ('{n}') are not supported; cast to a protocol of the program or a concrete type")
            }
            _ => "rustyswift tests the type of an `Any`, an `any P`, a generic value or a value of a concrete type, against a concrete type or a protocol of the program".to_string(),
        };
        self.diags.push(rustyswift_syntax::Diagnostic::error(span, format!("dynamic cast {from_txt}to '{written}' is not supported in rustyswift")).with_note(note));
    }

    /// The conformance tables of the protocols the program casts to (`__ts_is_P`,
    /// `__ts_cast_P`): after every body is lowered.
    pub fn dyn_cast_items(&mut self, sp: rustc_span::Span) -> ThinVec<Box<rustc_ast::Item>> {
        let targets = std::mem::take(&mut self.dyn_cast_targets);
        if targets.is_empty() {
            return ThinVec::new();
        }
        let mut names: Vec<String> = self.ix.conformances.keys().cloned().collect();
        names.sort();
        let mut src = String::new();
        for (key, t) in &targets {
            let mut tys: Vec<String> = vec![];
            for n in &names {
                if self.ix.protocols.contains_key(n) || self.ix.external.contains(n) {
                    continue;
                }
                if !(self.ix.types.contains(n) || builtin_type(n).is_some()) {
                    continue;
                }
                let generic = self.ix.structs.get(n).is_some_and(|s| !s.generic_params.is_empty()) || self.ix.enum_generics.get(n).is_some_and(|g| !g.is_empty());
                if generic {
                    continue;
                }
                let owners = self.ix.owners_for(n);
                if !t.protos.iter().all(|p| owners.contains(p)) {
                    continue;
                }
                let rt = self.ty(&crate::index::named_type(n), TyPos::Other);
                tys.push(pprust::ty_to_string(&rt));
            }
            if t.is {
                let checks: String = tys.iter().map(|x| format!(" || __v.is::<{x}>()")).collect();
                src.push_str(&format!(
                    "#[doc(hidden)] #[allow(non_snake_case, dead_code)] fn __ts_is_{key}(__v: &dyn ::std::any::Any) -> bool {{ false{checks} }}\n"
                ));
            }
            if let Some(b) = &t.boxed {
                let tries: String = tys
                    .iter()
                    .map(|x| {
                        format!(
                            "if let ::std::option::Option::Some(__x) = __v.downcast_ref::<{x}>() {{ return ::std::option::Option::Some(::std::boxed::Box::new(::std::clone::Clone::clone(__x)) as {b}); }} "
                        )
                    })
                    .collect();
                src.push_str(&format!(
                    "#[doc(hidden)] #[allow(non_snake_case, dead_code)] fn __ts_cast_{key}(__v: &dyn ::std::any::Any) -> ::std::option::Option<{b}> {{ {tries}::std::option::Option::None }}\n"
                ));
            }
        }
        crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect()
    }
}
