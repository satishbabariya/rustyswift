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
//! The table lists only non-generic types of this module. The value itself answers for the
//! rest: every struct and enum implements `rustyswift_rt::SwiftConforms`
//! (`conformance_items`), listing the protocols it conforms to unconditionally, generic or not.
//! An existential reaches it through its protocol (`__ts_conforms`, overridden in each
//! struct's and enum's impl), an `Any` through the function it was boxed with
//! (`ts_any_conforming`), and a value of a known struct or enum type directly. Only a value of
//! a generic parameter type `T` (and an `Any` made from one) has nothing to ask but the
//! table; a cast of one to a protocol a generic type conforms to is warned about, as is a cast
//! to a protocol some type conforms to only conditionally (`extension Box: P where T: Q`).
//!
//! `as? any P` needs `P` usable as a copyable existential (`clone_protos`); `is P` works for any
//! protocol of the program, one with associated types too. The crate's values carry their
//! conformances only when it is a library or has dynamic casts or `Any`s
//! (`conformance_glue`), so other programs are unchanged.

use rustc_ast as r;
use rustc_ast_pretty::pprust;
use thin_vec::{ThinVec, thin_vec};

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;
use super::expr::is_place_like;
use super::ty::{TyPos, builtin_type};
use crate::fx::HashMap;
use crate::rb::PExpr;

/// The standard library protocols a dynamic cast tests for (`x is Equatable`): no value of
/// rustyswift is an `any Equatable`, so only `is` (and `case is`) supports them.
const STD_CAST_PROTOS: [&str; 4] = ["CustomStringConvertible", "Equatable", "Hashable", "Comparable"];

/// The standard protocols (of `STD_CAST_PROTOS`) a standard scalar type conforms to.
fn builtin_std(n: &str) -> &'static [&'static str] {
    match n {
        "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" | "Double" | "Float" | "Float32" | "Float64" | "String" | "Substring" | "Character"
        | "UnicodeScalar" => &STD_CAST_PROTOS,
        "Bool" => &["CustomStringConvertible", "Equatable", "Hashable"],
        _ => &[],
    }
}

/// A protocol (or composition) the program casts to: the protocols, and the `any` box type
/// (Rust source) when a value is converted (`as?`, `as!`), not only tested (`is`).
#[derive(Clone, Debug, Default)]
pub struct DynCastTarget {
    pub protos: Vec<String>,
    pub is: bool,
    pub boxed: Option<String>,
    /// the casts (for the warning about conditional conformances)
    pub sites: Vec<Span>,
    /// the casts of a value of a generic parameter type (only the table answers them)
    pub generic_sources: Vec<(Span, String)>,
}

#[derive(Clone)]
enum AnyHow {
    AnyValue,
    /// an `any P` (`true`: it answers conformance questions, `__ts_dyn_conforms`)
    Existential(bool),
    Composition(bool),
    /// a value of a known type (`true`: a struct or enum, which implements `SwiftConforms`)
    Value(bool),
    /// a value of a generic parameter type
    Generic(String),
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
        let vt = self.norm_ty(&self.type_of(e).or_else(|| self.closure_literal_type(e))?);
        if matches!(vt.kind, TypeKind::Infer) || self.is_any_value_type(&vt) {
            return None;
        }
        // an `any P`: the value it holds (with its conformances and class object,
        // `__ts_dyn_to_any`, when the protocol gives them)
        if let Some(p) = self.boxed_existential(&vt) {
            let v = if is_place_like(e) { self.place(e, false) } else { self.expr(e) };
            let m = if self.proto_has_conforms(&p) { "__ts_dyn_to_any".to_string() } else { format!("__ts_to_any_{p}") };
            return Some(self.rb.method(v, &m, sp, ThinVec::new(), sp));
        }
        // an `any Hashable` (`assoc_exist.rs`): the `Any` it holds
        if let TypeKind::Any(ps) = &vt.kind
            && self.std_eq_existential(ps).is_some()
        {
            let v = if is_place_like(e) { self.place(e, false) } else { self.expr(e) };
            return Some(self.rb.method(v, "ts_any_value", sp, ThinVec::new(), sp));
        }
        // an `any Container` (`assoc_exist.rs`): the value it holds, from the object (the box
        // has the method through two traits)
        if self.pat_of(&vt).is_some() {
            let v = if is_place_like(e) { self.place(e, false) } else { self.expr(e) };
            let o = self.rb.paren(self.rb.deref(v, sp), sp);
            return Some(self.rb.method(o, "__ts_dyn_to_any", sp, ThinVec::new(), sp));
        }
        // a value of a generic parameter type: it does not say which protocols it conforms to
        if let TypeKind::Path(segs) = &vt.kind
            && let [seg] = segs.as_slice()
            && self.is_generic_name(&seg.name.name)
        {
            self.generic_any_boxes.push((e.span, seg.name.name.clone()));
        }
        if matches!(vt.kind, TypeKind::Any(_) | TypeKind::Some(_)) {
            return None;
        }
        let v = self.expr_with(e, Some(&vt));
        // a function: boxed as its type's `Rc<dyn Fn(..)>`, for `f as? (Int) -> Int`
        if matches!(vt.kind, TypeKind::Function { .. }) {
            let t = self.ty(&vt, TyPos::Other);
            let mut path = self.rb.global_path(&["rustyswift_rt"], sp);
            path.segments.push(self.rb.segment("ts_any", sp, Some(thin_vec![t])));
            return Some(self.rb.call(self.rb.expr_path(path), thin_vec![v], sp));
        }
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
        // a value of a standard type: the standard protocols its type conforms to (an array of
        // `Int`s is `Equatable`), for `a is Equatable`
        let conforms = self.value_conforms(&vt);
        if !conforms && self.conformance_glue {
            let std: Vec<&str> = STD_CAST_PROTOS.iter().copied().filter(|p| self.static_std_conforms(&vt, p) == Some(true)).collect();
            if !std.is_empty() {
                let pats = std.iter().map(|p| format!("{p:?}")).collect::<Vec<_>>().join(" | ");
                let src = format!("|_: &_, __p: &str| match __p {{ {pats} => ::std::option::Option::Some(::std::boxed::Box::new(()) as ::std::boxed::Box<dyn ::std::any::Any>), _ => ::std::option::Option::None }}");
                let clo = self.parse_glue_expr(&src, sp)?;
                let f = if self.any_describable(&vt) { "ts_any_described_with_conforms" } else { "ts_any_with_conforms" };
                return Some(self.rb.call_global(&["rustyswift_rt", f], thin_vec![v, clo], sp));
            }
        }
        let f = match (self.any_describable(&vt), conforms) {
            (true, true) => "ts_any_conforming_described",
            (false, true) => "ts_any_conforming",
            (true, false) => "ts_any_described",
            (false, false) => "ts_any",
        };
        Some(self.rb.call_global(&["rustyswift_rt", f], thin_vec![v], sp))
    }

    /// The function type of a closure literal whose type the type environment does not give:
    /// `{ 42 }` (no parameters, no `$0`) is `() -> Int`, and `{ (a: Int, b: Int) in a + b }`
    /// is `(Int, Int) -> Int` (its body typed with its parameters), as Swift infers them.
    fn closure_literal_type(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Closure(c) = &e.kind else { return None };
        let params: Vec<Type> = match &c.params {
            Some(ps) => ps.iter().map(|p| p.ty.clone()).collect::<Option<Vec<_>>>()?,
            None => {
                let mut dollar = false;
                super::class::walk_block(&c.body, &mut |x| {
                    dollar |= matches!(x.kind, ExprKind::Dollar(..));
                    true
                });
                if dollar {
                    return None;
                }
                vec![]
            }
        };
        let bound: HashMap<String, Type> = c.params.iter().flatten().filter_map(|p| Some((p.name.as_ref()?.name.clone(), p.ty.clone()?))).collect();
        self.ty_overlay.borrow_mut().push(bound);
        let ret = c.ret.clone().or_else(|| self.body_result_type(c));
        self.ty_overlay.borrow_mut().pop();
        Some(Type { kind: TypeKind::Function { params, effects: c.effects.clone(), ret: Box::new(ret?) }, span: e.span })
    }

    /// A compiler-written Rust expression (`tokens::parse_items` of a function returning it).
    fn parse_glue_expr(&self, src: &str, sp: rustc_span::Span) -> Option<PExpr> {
        let item = crate::tokens::parse_items(&self.sess.psess, &format!("fn __ts_glue() {{ {src} }}"), sp).pop()?;
        let r::ItemKind::Fn(f) = item.kind else { return None };
        let stmt = f.body?.stmts.pop()?;
        match stmt.kind {
            r::StmtKind::Expr(e) => Some(e),
            _ => None,
        }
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
            TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && (self.ix.protocols.contains_key(&segs[0].name.name) || self.is_std_cast_proto(&segs[0].name.name)) => {
                Some(segs[0].name.name.clone())
            }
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

    /// Can a value be boxed as `any P` at run time: `P` usable as a copyable existential
    /// (`clone_protos`), or one with associated types rustyswift has an `any P` for
    /// (`assoc_exist.rs`)?
    pub fn cast_boxable(&self, p: &str) -> bool {
        (self.clone_protos.contains(p) && !self.ix.class_protocols.contains(p)) || self.pat_exist.get(p).is_some_and(|i| i.unsupported.is_none() && (i.emit || self.ix.external.contains(p)))
    }

    /// Does `any P` answer conformance questions (`__ts_dyn_conforms`)?
    pub fn proto_has_conforms(&self, p: &str) -> bool {
        self.conformance_glue
            && self.cast_boxable(p)
            && (self.ix.types.contains(p) || self.ix.external.contains(p))
    }

    /// `Equatable`, `Hashable`, `Comparable`, `CustomStringConvertible` (not a protocol of
    /// the program named so).
    fn is_std_cast_proto(&self, n: &str) -> bool {
        STD_CAST_PROTOS.contains(&n) && !self.ix.protocols.contains_key(n) && !self.ix.types.contains(n)
    }

    /// `n` and every protocol it conforms to, the standard ones (`STD_CAST_PROTOS`) too.
    fn owners_with_std(&self, n: &str) -> Vec<String> {
        let mut out = self.ix.owners_for(n);
        for p in builtin_std(n) {
            out.push(p.to_string());
        }
        // (an enum without payloads is `Hashable` without saying so)
        if self.ix.enums.get(n).is_some_and(|cs| !cs.is_empty() && cs.iter().all(|(_, c)| c.payload.is_none())) {
            out.push("Hashable".to_string());
        }
        if out.iter().any(|o| o == "Hashable" || o == "Comparable") {
            out.push("Equatable".to_string());
        }
        out
    }

    /// The standard protocols a value of type `n` (of the program or another module)
    /// conforms to for every type argument.
    fn unconditional_std(&self, n: &str) -> Vec<&'static str> {
        let owners = self.owners_with_std(n);
        let cond = self.swift_conditional.get(n);
        STD_CAST_PROTOS.iter().copied().filter(|p| owners.iter().any(|o| o == p) && !cond.is_some_and(|c| c.iter().any(|q| q == p))).collect()
    }

    /// Does a value of type `t` conform to the standard protocol `p`, as far as its type says
    /// (`None`: it depends on what the value is)?
    fn static_std_conforms(&self, t: &Type, p: &str) -> Option<bool> {
        let elem = |e: &Type| -> Option<bool> {
            match p {
                "Equatable" | "Hashable" => self.static_std_conforms(e, p),
                "CustomStringConvertible" => Some(true),
                _ => Some(false),
            }
        };
        match &t.kind {
            TypeKind::Array(e) => elem(e),
            TypeKind::Dictionary(_, v) => elem(v),
            TypeKind::Optional(v) => match p {
                "Equatable" | "Hashable" => self.static_std_conforms(v, p),
                _ => Some(false),
            },
            TypeKind::Tuple(..) | TypeKind::Function { .. } => Some(false),
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = segs[0].name.name.as_str();
                let args = &segs[0].generic_args;
                match n {
                    "Array" | "Set" if args.len() == 1 => {
                        if n == "Set" && p != "Comparable" {
                            return Some(true);
                        }
                        elem(&args[0])
                    }
                    "Dictionary" if args.len() == 2 => elem(&args[1]),
                    _ if !builtin_std(n).is_empty() => Some(builtin_std(n).contains(&p)),
                    _ if self.is_generic_name(n) || self.ix.protocols.contains_key(n) => None,
                    _ if self.ix.types.contains(n) || self.ix.external.contains(n) => {
                        if self.unconditional_std(n).contains(&p) {
                            Some(true)
                        } else if self.swift_conditional.get(n).is_some_and(|c| c.iter().any(|q| q == p)) {
                            None
                        } else {
                            Some(false)
                        }
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// The crate's values carry their conformances (`conformance_glue`): a library (its values
    /// may be cast by an importer), or a program with dynamic casts or `Any`s. And the
    /// conformances declared by an extension with a `where` clause (`swift_conditional`).
    pub fn compute_conformance_glue(&mut self, file: &File) {
        self.conformance_glue = self.wants_conformance_glue(file);
        for it in &file.items {
            if let ItemKind::Extension(x) = &it.kind
                && !x.where_clause.is_empty()
                && let Some(n) = crate::index::type_head_name(&x.ty)
            {
                self.swift_conditional.entry(n).or_default().extend(x.inherits.iter().filter_map(crate::index::type_head_name));
            }
        }
    }

    /// Does a value of this type implement `SwiftConforms` (a struct or enum of this module or
    /// of an imported one)?
    fn value_conforms(&self, t: &Type) -> bool {
        let Some(n) = crate::index::type_head_name(t) else { return false };
        let local = self.ix.types.contains(&n) && self.conformance_glue;
        (local || self.ix.external.contains(&n)) && (self.ix.structs.contains_key(&n) || self.ix.enums.contains_key(&n)) && !self.is_class(&n) && !self.ix.protocols.contains_key(&n)
    }

    /// The value of `inner`, for a dynamic cast: how it is seen, whether it is optional (a cast
    /// looks into the payload, as Swift's does), and the value (lowered).
    fn dyn_subject(&mut self, inner: &Expr) -> Option<(AnyHow, bool, PExpr)> {
        let vt = self.norm_ty(&self.type_of(inner)?);
        let (opt, vt) = match vt.kind {
            TypeKind::Optional(t) => (true, self.norm_ty(&t)),
            _ => (false, vt),
        };
        let how = self.dyn_any_how(&vt)?;
        // (an optional's place may be its payload's, `dict[k]`: the value)
        let v = if is_place_like(inner) && !opt { self.place(inner, false) } else { self.expr(inner) };
        Some((how, opt, v))
    }

    /// [`dyn_subject`], or a class existential or `AnyObject` (an `Rc<dyn …>`): seen as a value,
    /// for `ts_any_cast`, which finds its class object (`ts_object_of`).
    fn dyn_subject_or_object(&mut self, inner: &Expr) -> Option<(AnyHow, bool, PExpr)> {
        if let Some(s) = self.dyn_subject(inner) {
            return Some(s);
        }
        let vt = self.norm_ty(&self.type_of(inner)?);
        let (opt, vt) = match vt.kind {
            TypeKind::Optional(t) => (true, self.norm_ty(&t)),
            _ => (false, vt),
        };
        if !self.is_class_existential(&vt) || self.is_arc_existential(&vt) {
            return None;
        }
        let v = if is_place_like(inner) && !opt { self.place(inner, false) } else { self.expr(inner) };
        Some((AnyHow::Value(false), opt, v))
    }

    /// How a value of this type is seen as a `&dyn Any`.
    fn dyn_any_how(&self, vt: &Type) -> Option<AnyHow> {
        if self.is_any_value_type(vt) {
            return Some(AnyHow::AnyValue);
        }
        if let Some(p) = self.boxed_existential(vt) {
            return Some(AnyHow::Existential(self.proto_has_conforms(&p)));
        }
        // (an `any Hashable`: its `Any`, `assoc_exist.rs`)
        if let TypeKind::Any(ps) = &vt.kind
            && self.std_eq_existential(ps).is_some()
        {
            return Some(AnyHow::AnyValue);
        }
        // (an `any Container`, `any Container<Int>`: `assoc_exist.rs`)
        if let Some((p, _)) = self.pat_of(vt)
            && self.cast_boxable(&p)
        {
            return Some(AnyHow::Existential(self.proto_has_conforms(&p)));
        }
        match &vt.kind {
            TypeKind::Any(ps) if ps.len() > 1 && ps.iter().all(|p| self.cast_protocols(p).is_some()) => {
                Some(AnyHow::Composition(super::ty::composed_protocols(ps).iter().any(|p| self.proto_has_conforms(p))))
            }
            TypeKind::Array(_) | TypeKind::Dictionary(..) | TypeKind::Function { .. } => Some(AnyHow::Value(false)),
            TypeKind::Path(segs) => {
                let n = &segs.last()?.name.name;
                if segs.len() == 1 && self.is_generic_name(n) {
                    return Some(AnyHow::Generic(n.clone()));
                }
                let concrete = segs.len() == 1 && (self.ix.types.contains(n) || builtin_type(n).is_some() || matches!(n.as_str(), "Array" | "Dictionary" | "Set"));
                if !concrete || self.ix.protocols.contains_key(n) || self.ix.external.contains(n) {
                    // (a struct or enum of an imported module: through `SwiftConforms` only)
                    return (segs.len() == 1 && self.value_conforms(vt)).then_some(AnyHow::Value(true));
                }
                Some(AnyHow::Value(self.value_conforms(vt)))
            }
            _ => None,
        }
    }

    /// `&dyn Any` from `s`, a reference to the value.
    fn dyn_any_of_ref(&mut self, how: &AnyHow, s: PExpr, sp: rustc_span::Span) -> PExpr {
        match how {
            // (`__ts_dyn_any`, an inherent method of the object, `dyn P`: found through any
            // number of references, and not on the box, which may implement `P` too)
            AnyHow::AnyValue | AnyHow::Existential(_) | AnyHow::Composition(_) => self.rb.method(s, "__ts_dyn_any", sp, ThinVec::new(), sp),
            AnyHow::Value(_) | AnyHow::Generic(_) => {
                let dynt = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(self.rb.global_path(&["std", "any", "Any"], sp), false)], sp);
                let c = self.rb.cast(s, self.rb.ty_ref(false, dynt, sp), sp);
                self.rb.paren(c, sp)
            }
        }
    }

    /// `ts_any_cast::<T>(value, object)` of the subject `s` (`.is_some()` for a test): the
    /// value, or the class object it holds, as a `T` (`Self`, or a generic parameter).
    fn dyn_generic_cast(&mut self, how: &AnyHow, s: PExpr, t: Box<r::Ty>, test: bool, exist: Option<&str>, sp: rustc_span::Span) -> PExpr {
        let any = self.dyn_any_of_ref(how, s.clone(), sp);
        let object = match how {
            AnyHow::AnyValue => self.rb.method(s, "__ts_dyn_object", sp, ThinVec::new(), sp),
            AnyHow::Value(_) | AnyHow::Generic(_) => self.rb.call_global(&["rustyswift_rt", "ts_object_of"], thin_vec![s], sp),
            // (an `any P` holding a class object: the protocol's hidden `__ts_object`)
            AnyHow::Existential(_) if let Some(p) = exist => {
                self.object_cast_protos.insert(p.to_string());
                self.rb.method(s, "__ts_object", sp, ThinVec::new(), sp)
            }
            AnyHow::Existential(_) | AnyHow::Composition(_) => self.rb.expr_path(self.rb.global_path(&["std", "option", "Option", "None"], sp)),
        };
        let mut path = self.rb.global_path(&["rustyswift_rt"], sp);
        path.segments.push(self.rb.segment("ts_any_cast", sp, Some(thin_vec![t])));
        let c = self.rb.call(self.rb.expr_path(path), thin_vec![any, object], sp);
        if test { self.rb.method(c, "is_some", sp, ThinVec::new(), sp) } else { c }
    }

    /// The protocol of a cast's subject that is an `any P` (or `any P?`) whose class objects
    /// a cast can reach (`plain_existential`, `__ts_object`), when some class conforms to it.
    fn cast_object_proto(&self, inner: &Expr) -> Option<String> {
        let t = self.norm_ty(&self.type_of(inner)?);
        let t = match t.kind {
            TypeKind::Optional(w) => self.norm_ty(&w),
            _ => t,
        };
        let p = self.plain_existential(&t)?;
        self.ix.classes.keys().any(|c| self.ix.owners_for(c).contains(&p)).then_some(p)
    }

    /// The value's own answer to "does it conform to `proto`" (`Option<Box<dyn Any>>`), when
    /// it has one.
    fn dyn_conforms_of_ref(&mut self, how: &AnyHow, s: PExpr, proto: &str, sp: rustc_span::Span) -> Option<PExpr> {
        let name = self.rb.str_lit(proto, sp);
        match how {
            AnyHow::AnyValue | AnyHow::Existential(true) | AnyHow::Composition(true) => Some(self.rb.method(s, "__ts_dyn_conforms", sp, thin_vec![name], sp)),
            AnyHow::Value(true) => Some(self.rb.call_global(&["rustyswift_rt", "SwiftConforms", "ts_conforms"], thin_vec![s, name], sp)),
            _ => None,
        }
    }

    /// `body(&v)` once: `match &v { __ts_s => body }`, or for an optional `v`,
    /// `v.as_ref().and_then(|__ts_s| body)` (`is_some_and` for a test).
    fn dyn_with_subject(&mut self, v: PExpr, opt: bool, test: bool, body: impl FnOnce(&mut Self, PExpr) -> PExpr, sp: rustc_span::Span) -> PExpr {
        let s = self.rb.expr_ident("__ts_s", sp);
        let b = body(self, s);
        if !opt {
            let r_ = self.rb.addr_of(false, v, sp);
            let arm = self.rb.arm(self.rb.pat_ident("__ts_s", false, sp), None, b, sp);
            return self.rb.match_(r_, thin_vec![arm], sp);
        }
        let param = self.rb.param(self.rb.pat_ident("__ts_s", false, sp), self.rb.ty_infer(sp), sp);
        let clo = self.rb.closure(thin_vec![param], None, b, false, sp);
        let as_ref = self.rb.call_global(&["std", "option", "Option", "as_ref"], thin_vec![self.rb.addr_of(false, v, sp)], sp);
        self.rb.method(as_ref, if test { "is_some_and" } else { "and_then" }, sp, thin_vec![clo], sp)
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
        let test = kind == CastKind::Is;
        // `x as? Self` in a protocol extension: the conforming type's own (`ts_any_cast`)
        if matches!(ty.kind, TypeKind::SelfType) && self.self_types.last().is_some_and(|p| self.ix.protocols.contains_key(p)) {
            let ep = self.cast_object_proto(inner);
            let (how, opt, v) = self.dyn_subject_or_object(inner)?;
            let t = self.rb.ty_name("Self", sp);
            // (a class-constrained protocol's, in an instance member: by `self`'s class, as its
            // `Self` may be `any P` itself, `TsSelfCast`)
            let on_self = self.self_types.last().is_some_and(|p| self.ix.class_protocols.contains(p)) && self.fns.last().is_some_and(|f| f.self_ref && !f.is_static);
            let c = self.dyn_with_subject(
                v,
                opt,
                test,
                |this, s| {
                    if !on_self {
                        return this.dyn_generic_cast(&how, s, t, test, ep.as_deref(), sp);
                    }
                    let any = this.dyn_any_of_ref(&how, s.clone(), sp);
                    let object = match &how {
                        AnyHow::AnyValue => this.rb.method(s, "__ts_dyn_object", sp, ThinVec::new(), sp),
                        _ => this.rb.call_global(&["rustyswift_rt", "ts_object_of"], thin_vec![s], sp),
                    };
                    let c = this.rb.call_global(&["rustyswift_rt", "TsSelfCast", "ts_self_cast"], thin_vec![this.rb.expr_ident("self", sp), any, object], sp);
                    if test { this.rb.method(c, "is_some", sp, ThinVec::new(), sp) } else { c }
                },
                sp,
            );
            return Some(force(self, c));
        }
        // `as? any Container<Int>`: the value as an `any Container`, then its copy typed by its
        // associated types (`__ts_dyn_typed`), if they are the ones asked for
        if let Some((p, args)) = self.pat_of(&target)
            && !args.is_empty()
            && self.cast_boxable(&p)
        {
            let erased = Type { kind: TypeKind::Any(vec![crate::index::named_type(&p)]), span: ty.span };
            let c = self.dyn_cast(inner, CastKind::AsOptional, &erased, sp)?;
            let typed = self.ty(&target, TyPos::Other);
            let b = self.rb.expr_ident("__ts_b", sp);
            let any = self.rb.method(b, "__ts_dyn_typed", sp, ThinVec::new(), sp);
            // (`typed` is `Box<dyn __TsDynC_P<…>>`, the value inside the `Box<dyn Any>`)
            let down = self.rb.method_seg(any, self.rb.segment("downcast", sp, Some(thin_vec![typed])), ThinVec::new(), sp);
            let ok = self.rb.method(down, "ok", sp, ThinVec::new(), sp);
            let unbox = {
                let param = self.rb.param(self.rb.pat_ident("__ts_b", false, sp), self.rb.ty_infer(sp), sp);
                let body = self.rb.deref(self.rb.expr_ident("__ts_b", sp), sp);
                self.rb.closure(thin_vec![param], None, body, false, sp)
            };
            let body = self.rb.method(ok, "map", sp, thin_vec![unbox], sp);
            let param = self.rb.param(self.rb.pat_ident("__ts_b", false, sp), self.rb.ty_infer(sp), sp);
            let clo = self.rb.closure(thin_vec![param], None, body, false, sp);
            let c = self.rb.method(c, "and_then", sp, thin_vec![clo], sp);
            return Some(if test { self.rb.method(c, "is_some", sp, ThinVec::new(), sp) } else { force(self, c) });
        }
        if let Some(ps) = self.cast_protocols(&target) {
            if !test && !ps.iter().all(|p| self.cast_boxable(p)) {
                return None;
            }
            // a value of a standard or concrete type tested for a standard protocol: its type
            // answers (`[1, 2] is Equatable`)
            if test
                && ps.iter().any(|p| self.is_std_cast_proto(p))
                && let Some(vt) = self.type_of(inner).map(|t| self.norm_ty(&t))
            {
                let (opt, vt) = match vt.kind {
                    TypeKind::Optional(t) => (true, self.norm_ty(&t)),
                    _ => (false, vt),
                };
                if matches!(self.dyn_any_how(&vt), Some(AnyHow::Value(_))) {
                    let n = crate::index::type_head_name(&vt);
                    let answer: Option<Vec<bool>> = ps
                        .iter()
                        .map(|p| if self.is_std_cast_proto(p) { self.static_std_conforms(&vt, p) } else { n.as_ref().filter(|n| !self.is_generic_type(n)).map(|n| self.owners_with_std(n).contains(p)) })
                        .collect();
                    if let Some(a) = answer {
                        let all = a.iter().all(|b| *b);
                        let v = self.expr(inner);
                        return Some(self.dyn_with_subject(v, opt, true, |this, _| this.rb.bool_lit(all, sp), sp));
                    }
                }
            }
            let (how, opt, v) = self.dyn_subject(inner)?;
            let key = ps.join("_");
            let entry = self.dyn_cast_targets.entry(key.clone()).or_insert_with(|| DynCastTarget { protos: ps.clone(), ..Default::default() });
            entry.sites.push(inner.span);
            if let AnyHow::Generic(g) = &how {
                entry.generic_sources.push((inner.span, g.clone()));
            }
            if test {
                entry.is = true;
                let c = self.dyn_with_subject(
                    v,
                    opt,
                    true,
                    |this, s| {
                        let any = this.dyn_any_of_ref(&how, s.clone(), sp);
                        let table = this.rb.call(this.rb.expr_ident(&format!("__ts_is_{key}"), sp), thin_vec![any], sp);
                        // (a composition: the value conforms to each protocol)
                        let mut own: Option<PExpr> = None;
                        for p in &ps {
                            let Some(c) = this.dyn_conforms_of_ref(&how, s.clone(), p, sp) else { return table };
                            let some = this.rb.method(c, "is_some", sp, ThinVec::new(), sp);
                            own = Some(match own {
                                None => some,
                                Some(prev) => this.rb.binary(rustc_ast::BinOpKind::And, sp, prev, some, sp),
                            });
                        }
                        match own {
                            Some(o) => this.rb.binary(rustc_ast::BinOpKind::Or, sp, this.rb.paren(o, sp), table, sp),
                            None => table,
                        }
                    },
                    sp,
                );
                return Some(c);
            }
            let any_t = Type { kind: TypeKind::Any(ps.iter().map(|p| crate::index::named_type(p)).collect()), span: ty.span };
            let boxed = self.ty(&any_t, TyPos::Other);
            if let Some(e) = self.dyn_cast_targets.get_mut(&key)
                && e.boxed.is_none()
            {
                e.boxed = Some(pprust::ty_to_string(&boxed));
            }
            let c = self.dyn_with_subject(
                v,
                opt,
                false,
                |this, s| {
                    let any = this.dyn_any_of_ref(&how, s.clone(), sp);
                    let table = this.rb.call(this.rb.expr_ident(&format!("__ts_cast_{key}"), sp), thin_vec![any], sp);
                    // (a composition's box comes from the table only)
                    let own = if ps.len() == 1 { this.dyn_conforms_of_ref(&how, s, &ps[0], sp) } else { None };
                    match own {
                        Some(c) => {
                            // `ts_conformance::<Box<dyn P>>(c).or_else(|| table)`
                            let mut path = this.rb.global_path(&["rustyswift_rt"], sp);
                            path.segments.push(this.rb.segment("ts_conformance", sp, Some(thin_vec![boxed])));
                            let own = this.rb.call(this.rb.expr_path(path), thin_vec![c], sp);
                            let clo = this.rb.closure(ThinVec::new(), None, table, false, sp);
                            this.rb.method(own, "or_else", sp, thin_vec![clo], sp)
                        }
                        None => table,
                    }
                },
                sp,
            );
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
            TypeKind::Array(_) | TypeKind::Dictionary(..) | TypeKind::Tuple(..) | TypeKind::Function { .. } => {}
            _ => return None,
        }
        // (to a generic parameter's type, which may be a class's: `ts_any_cast`)
        if let TypeKind::Path(segs) = &target.kind
            && segs.len() == 1
            && self.is_generic_name(&segs[0].name.name)
        {
            let (how, opt, v) = self.dyn_subject_or_object(inner)?;
            let t = self.ty(&target, TyPos::Other);
            let ep = self.cast_object_proto(inner);
            // (a value of type `T` at hand, `a: T`: its class decides, as `T` may be an `any P`
            // opened for it, `TsSelfCast`)
            let g = &segs[0].name.name;
            let witness = self.fns.last().and_then(|f| {
                let mut ws: Vec<&String> = f
                    .vars
                    .iter()
                    .filter(|(n, vt)| matches!(&vt.kind, TypeKind::Path(ss) if ss.len() == 1 && ss[0].generic_args.is_empty() && &ss[0].name.name == g) && !f.borrow_params.contains(*n) && !f.boxed_vars.contains_key(*n))
                    .map(|(n, _)| n)
                    .collect();
                ws.sort();
                ws.first().map(|n| n.to_string())
            });
            let c = self.dyn_with_subject(
                v,
                opt,
                test,
                |this, s| {
                    let Some(w) = &witness else { return this.dyn_generic_cast(&how, s, t, test, ep.as_deref(), sp) };
                    let any = this.dyn_any_of_ref(&how, s.clone(), sp);
                    let object = match &how {
                        AnyHow::AnyValue => this.rb.method(s, "__ts_dyn_object", sp, ThinVec::new(), sp),
                        _ => this.rb.call_global(&["rustyswift_rt", "ts_object_of"], thin_vec![s], sp),
                    };
                    let me = this.rb.addr_of(false, this.rb.expr_ident(w, sp), sp);
                    let callee = this.rb.expr_qpath(t, this.rb.global_path(&["rustyswift_rt", "TsSelfCast"], sp), "ts_self_cast", sp);
                    let c = this.rb.call(callee, thin_vec![me, any, object], sp);
                    if test { this.rb.method(c, "is_some", sp, ThinVec::new(), sp) } else { c }
                },
                sp,
            );
            return Some(force(self, c));
        }
        let (how, opt, v) = self.dyn_subject(inner)?;
        let t = self.ty(&target, TyPos::Other);
        let c = self.dyn_with_subject(
            v,
            opt,
            test,
            |this, s| {
                let any = this.dyn_any_of_ref(&how, s, sp);
                if test {
                    return this.rb.method_seg(any, this.rb.segment("is", sp, Some(thin_vec![t])), ThinVec::new(), sp);
                }
                let d = this.rb.method_seg(any, this.rb.segment("downcast_ref", sp, Some(thin_vec![t])), ThinVec::new(), sp);
                this.rb.method(d, "cloned", sp, ThinVec::new(), sp)
            },
            sp,
        );
        Some(force(self, c))
    }

    /// A value of a generic parameter type `C: P` where `any P` of a class-constrained protocol
    /// (an `Rc<dyn P>`) is expected: the reference itself, found by its class in the conformance
    /// table (`__ts_cast_P`), so that `===` and downcasts see the object; a class the table does
    /// not list (a generic one) is put in a new `Rc` (the protocol's `Rc<T>` forwarder).
    pub fn generic_to_class_existential(&mut self, e: &Expr, t: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        let TypeKind::Any(ps) = &t.kind else { return None };
        let [p] = ps.as_slice() else { return None };
        let p = crate::index::type_head_name(p)?;
        if !self.ix.class_protocols.contains(&p) {
            return None;
        }
        let vt = self.norm_ty(&self.type_of(e)?);
        let TypeKind::Path(segs) = &vt.kind else { return None };
        if !(segs.len() == 1 && segs[0].generic_args.is_empty() && self.is_generic_name(&segs[0].name.name)) {
            return None;
        }
        let boxed = self.ty(t, TyPos::Other);
        let boxed_s = pprust::ty_to_string(&boxed);
        if !boxed_s.starts_with("::std::rc::Rc<") {
            return None;
        }
        let entry = self.dyn_cast_targets.entry(p.clone()).or_insert_with(|| DynCastTarget { protos: vec![p.clone()], ..Default::default() });
        if entry.boxed.is_none() {
            entry.boxed = Some(boxed_s);
        }
        let v = self.expr_with(e, None);
        // `{ let __ts_g = v; __ts_cast_P(&__ts_g as &dyn Any).unwrap_or_else(|| Rc::new(__ts_g.clone()) as Rc<dyn P>) }`
        let bind = self.rb.local(self.rb.pat_ident("__ts_g", false, sp), None, Some(v), None, sp);
        let g = self.rb.expr_ident("__ts_g", sp);
        let any = self.dyn_any_of_ref(&AnyHow::Generic(String::new()), self.rb.addr_of(false, g, sp), sp);
        let table = self.rb.call(self.rb.expr_ident(&format!("__ts_cast_{p}"), sp), thin_vec![any], sp);
        let g = self.rb.expr_ident("__ts_g", sp);
        let copy = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![self.rb.addr_of(false, g, sp)], sp);
        let wrapped = self.rb.call_global(&["std", "rc", "Rc", "new"], thin_vec![copy], sp);
        let wrapped = self.rb.paren(self.rb.cast(wrapped, boxed, sp), sp);
        let clo = self.rb.closure(ThinVec::new(), None, wrapped, false, sp);
        let c = self.rb.method(table, "unwrap_or_else", sp, thin_vec![clo], sp);
        Some(self.rb.block_expr(self.rb.block(thin_vec![bind, self.rb.tail(c)], sp), None))
    }

    /// Why a dynamic cast is not supported, Swift-style (the cast's lowering found no way).
    pub fn dyn_cast_error(&mut self, inner: &Expr, ty: &Type, span: rustyswift_syntax::Span) {
        let target = self.norm_ty(ty);
        let written = super::globals::type_source(ty);
        let from = self.type_of(inner).map(|t| super::globals::type_source(&t));
        let from_txt = from.as_deref().map(|f| format!("from '{f}' ")).unwrap_or_default();
        if let Some(ps) = self.cast_protocols(&target)
            && let Some(p) = ps.iter().find(|p| !self.cast_boxable(p))
        {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(span, format!("dynamic cast {from_txt}to '{written}' is not supported in rustyswift"))
                    .with_note(if self.is_std_cast_proto(p) {
                        format!("rustyswift has no 'any {p}' value to cast to; test the value with `is {p}`, or cast it to a concrete type")
                    } else if let Some(why) = self.pat_exist.get(p.as_str()).and_then(|i| i.unsupported.clone()) {
                        format!("rustyswift has no 'any {p}' value to cast to: {why}; test the value with `is {p}`, or cast it to a concrete type that conforms")
                    } else if self.ix.protocols.get(p.as_str()).is_some_and(|i| !i.assoc_types.is_empty()) {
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
    pub fn dyn_cast_items(&mut self, conditional: &HashMap<String, Vec<String>>, sp: rustc_span::Span) -> ThinVec<Box<rustc_ast::Item>> {
        let targets = std::mem::take(&mut self.dyn_cast_targets);
        let boxes = std::mem::take(&mut self.generic_any_boxes);
        self.dyn_cast_warnings(&targets, &boxes, conditional);
        if targets.is_empty() {
            return ThinVec::new();
        }
        let mut names: Vec<String> = self.ix.conformances.keys().cloned().collect();
        // (the standard types, for a standard protocol)
        if targets.values().any(|t| t.protos.iter().any(|p| self.is_std_cast_proto(p))) {
            for n in ["Int", "Int8", "Int16", "Int32", "UInt", "UInt8", "UInt16", "UInt32", "UInt64", "Double", "Float", "Bool", "String", "Character", "UnicodeScalar"] {
                if !names.iter().any(|x| x == n) {
                    names.push(n.to_string());
                }
            }
        }
        names.sort();
        let mut src = String::new();
        for (key, t) in &targets {
            let mut tys: Vec<String> = vec![];
            for n in &names {
                if self.ix.protocols.contains_key(n) {
                    continue;
                }
                // (a type of another module too: it does not know of this module's protocols)
                if !(self.ix.types.contains(n) || self.ix.external.contains(n) || builtin_type(n).is_some()) {
                    continue;
                }
                let generic = self.ix.structs.get(n).is_some_and(|s| !s.generic_params.is_empty()) || self.ix.enum_generics.get(n).is_some_and(|g| !g.is_empty());
                if generic {
                    continue;
                }
                let owners = self.owners_with_std(n);
                if !t.protos.iter().all(|p| owners.contains(p)) {
                    continue;
                }
                let rt = pprust::ty_to_string(&self.ty(&crate::index::named_type(n), TyPos::Other));
                // (`Int` and `Int64` are one Rust type)
                if !tys.contains(&rt) {
                    tys.push(rt);
                }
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
                            "if let ::std::option::Option::Some(__x) = __v.downcast_ref::<{x}>() {{ return ::std::option::Option::Some({}(::std::clone::Clone::clone(__x)) as {b}); }} ",
                            // (a class-constrained protocol's `Rc<dyn …>` holds the reference itself)
                            if b.starts_with("::std::rc::Rc<") { "" } else { "::std::boxed::Box::new" }
                        )
                    })
                    .collect();
                // (a class-constrained protocol's: a value that is already an `Rc<dyn P>`, a
                // generic `C` bound to the existential, is itself)
                let tries = if b.starts_with("::std::rc::Rc<") {
                    format!("if let ::std::option::Option::Some(__x) = __v.downcast_ref::<{b}>() {{ return ::std::option::Option::Some(::std::clone::Clone::clone(__x)); }} {tries}")
                } else {
                    tries
                };
                src.push_str(&format!(
                    "#[doc(hidden)] #[allow(non_snake_case, dead_code)] fn __ts_cast_{key}(__v: &dyn ::std::any::Any) -> ::std::option::Option<{b}> {{ {tries}::std::option::Option::None }}\n"
                ));
            }
        }
        crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect()
    }

    /// Does the crate give its values their conformances (`conformance_glue`): a library (its
    /// values may be cast by an importer), or a program with dynamic casts or `Any`s.
    pub fn wants_conformance_glue(&self, file: &File) -> bool {
        if !self.with_core {
            return false;
        }
        if super::globals::makes_library(self.sess) {
            return true;
        }
        let dump = format!("{:?}", file.items);
        [", AsOptional, Type {", ", AsForce, Type {", ", Is, Type {", "Cast(Pattern {", "Is(Type {", "name: \"Any\""].iter().any(|m| dump.contains(m))
    }

    /// The types that conform to all of `protos` (by `owners_for`), of this module or another.
    fn conformers_of(&self, protos: &[String]) -> Vec<String> {
        let mut names: Vec<String> = self.ix.conformances.keys().filter(|n| !self.ix.protocols.contains_key(*n)).cloned().collect();
        names.sort();
        names.retain(|n| {
            let owners = self.owners_with_std(n);
            protos.iter().all(|p| owners.contains(p))
        });
        names
    }

    fn is_generic_type(&self, n: &str) -> bool {
        self.ix.structs.get(n).is_some_and(|s| !s.generic_params.is_empty()) || self.ix.enum_generics.get(n).is_some_and(|g| !g.is_empty())
    }

    /// The casts a value cannot answer and the table does not cover: warned about, rather
    /// than answered with a silent `false`/`nil`.
    fn dyn_cast_warnings(&mut self, targets: &std::collections::BTreeMap<String, DynCastTarget>, boxes: &[(Span, String)], conditional: &HashMap<String, Vec<String>>) {
        let keys: Vec<&String> = targets.keys().collect();
        let mut generic_conformers_any: Vec<String> = vec![];
        for key in keys {
            let t = &targets[key];
            let what = t.protos.iter().map(|p| format!("'{p}'")).collect::<Vec<_>>().join(" & ");
            let conformers = self.conformers_of(&t.protos);
            let mut cond: Vec<String> = conditional.iter().filter(|(_, ps)| t.protos.iter().any(|p| ps.contains(p))).map(|(n, _)| n.clone()).collect();
            cond.sort();
            let generic_values: Vec<&String> = conformers.iter().filter(|n| self.is_generic_type(n) && !self.is_class(n) && !cond.contains(n)).collect();
            // (a generic type of another module answers only for the protocols it knows of)
            let foreign: Vec<&String> = conformers.iter().filter(|n| self.ix.external.contains(*n) && self.is_generic_type(n) && t.protos.iter().any(|p| !self.ix.external.contains(p))).collect();
            let generic_classes: Vec<&String> = conformers.iter().filter(|n| self.is_generic_type(n) && self.is_class(n)).collect();
            for n in &generic_values {
                if !generic_conformers_any.contains(n) {
                    generic_conformers_any.push((*n).clone());
                }
            }
            let Some(&site) = t.sites.first() else { continue };
            let list = |v: &[&String]| v.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", ");
            if !generic_values.is_empty() {
                for (at, g) in &t.generic_sources {
                    self.diags.push(
                        rustyswift_syntax::Diagnostic::warning(*at, format!("a cast of a value of generic type '{g}' to {what} does not see the conformance of generic types ({})", list(&generic_values)))
                            .with_note(format!("rustyswift tests a value of type '{g}' against the non-generic types that conform; constrain '{g}' to the protocol, or cast an 'Any' or an 'any' value instead")),
                    );
                }
                if t.protos.len() > 1 && t.boxed.is_some() {
                    self.diags.push(
                        rustyswift_syntax::Diagnostic::warning(site, format!("a cast to 'any {}' does not see the conformance of generic types ({})", t.protos.join(" & "), list(&generic_values)))
                            .with_note("rustyswift boxes a composition only from the non-generic types that conform"),
                    );
                }
            }
            if !foreign.is_empty() {
                self.diags.push(
                    rustyswift_syntax::Diagnostic::warning(site, format!("a cast to {what} does not see the conformance this module gives generic types of other modules ({})", list(&foreign)))
                        .with_note("a value of another module's generic type answers only for the protocols its own module knows of"),
                );
            }
            if !generic_classes.is_empty() {
                self.diags.push(
                    rustyswift_syntax::Diagnostic::warning(site, format!("a cast to {what} does not see the conformance of generic classes ({})", list(&generic_classes)))
                        .with_note("rustyswift tests a value against the non-generic classes that conform"),
                );
            }
            if !cond.is_empty() {
                let c: Vec<&String> = cond.iter().collect();
                self.diags.push(
                    rustyswift_syntax::Diagnostic::warning(site, format!("a cast to {what} does not see conditional conformances ({})", list(&c)))
                        .with_note("rustyswift tests only the conformances a type has for every type argument"),
                );
            }
        }
        if !generic_conformers_any.is_empty() {
            let l = generic_conformers_any.iter().map(|n| format!("'{n}'")).collect::<Vec<_>>().join(", ");
            for (at, g) in boxes {
                self.diags.push(
                    rustyswift_syntax::Diagnostic::warning(*at, format!("an 'Any' made from a value of generic type '{g}' does not carry the conformance of generic types ({l}) to casts"))
                        .with_note("rustyswift tests such an 'Any' against the non-generic types that conform"),
                );
            }
        }
    }

    /// Each struct and enum of this module answers conformance questions:
    /// `impl SwiftConforms for X<..>`, listing the protocols of the program it conforms to for
    /// every type argument (a copy boxed as `any P`, or `()` when there is no `any P` value),
    /// and each `impl P for X` overrides `__ts_conforms` with it. Returns the conditional
    /// conformances (type, protocols), which only the warnings see.
    pub fn conformance_items(&mut self, items: &mut ThinVec<Box<r::Item>>, sp: rustc_span::Span) -> HashMap<String, Vec<String>> {
        let mut conditional: HashMap<String, Vec<String>> = HashMap::default();
        if !self.conformance_glue {
            return conditional;
        }
        // the types: name -> (generics, copyable)
        let mut types: HashMap<String, (r::Generics, bool)> = HashMap::default();
        for it in items.iter() {
            let (ident, g) = match &it.kind {
                r::ItemKind::Struct(i, g, _) | r::ItemKind::Enum(i, g, _) => (i, g),
                _ => continue,
            };
            let n = ident.name.to_string();
            if !self.ix.types.contains(&n) || self.is_class(&n) || self.ix.protocols.contains_key(&n) || !(self.ix.structs.contains_key(&n) || self.ix.enums.contains_key(&n)) {
                continue;
            }
            let clone = it.attrs.iter().any(|a| pprust::attribute_to_string(a).contains("Clone"));
            types.insert(n, (g.clone(), clone));
        }
        let gp_key = |g: &r::Generics| -> Vec<String> { g.params.iter().map(|p| format!("{}: {}", p.ident, pprust::bounds_to_string(&p.bounds))).collect() };
        // the protocols each conforms to, unconditionally or not
        let mut protos: HashMap<String, Vec<String>> = HashMap::default();
        for it in items.iter() {
            let r::ItemKind::Impl(im) = &it.kind else { continue };
            let Some(tr) = &im.of_trait else { continue };
            let Some(pn) = tr.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            if !self.ix.protocols.contains_key(&pn) {
                continue;
            }
            let r::TyKind::Path(None, p) = &im.self_ty.kind else { continue };
            if p.segments.len() != 1 {
                continue;
            }
            let n = p.segments[0].ident.name.to_string();
            if pn == n {
                continue;
            }
            if n == "Clone" {
                continue;
            }
            let Some((g, _)) = types.get(&n) else { continue };
            if im.generics.where_clause.predicates.is_empty() && gp_key(&im.generics) == gp_key(g) {
                protos.entry(n).or_default().push(pn);
            } else {
                conditional.entry(n).or_default().push(pn);
            }
        }
        // (a type with an explicit `impl Clone`)
        for it in items.iter() {
            if let r::ItemKind::Impl(im) = &it.kind
                && let Some(tr) = &im.of_trait
                && tr.trait_ref.path.segments.last().is_some_and(|s| s.ident.name.as_str() == "Clone")
                && let r::TyKind::Path(None, p) = &im.self_ty.kind
                && let [seg] = p.segments.as_slice()
                && let Some(t) = types.get_mut(seg.ident.name.as_str())
            {
                t.1 = true;
            }
        }
        let mut names: Vec<String> = types.keys().cloned().collect();
        names.sort();
        let mut out: ThinVec<Box<r::Item>> = ThinVec::new();
        for n in &names {
            let (g, clone) = types[n].clone();
            let mut ps = protos.get(n).cloned().unwrap_or_default();
            // (and the standard protocols it conforms to for every type argument)
            ps.extend(self.unconditional_std(n).into_iter().map(String::from));
            ps.sort();
            ps.dedup();
            let mut arms = String::new();
            for p in &ps {
                let value = if clone && self.cast_boxable(p) {
                    let any_t = Type { kind: TypeKind::Any(vec![crate::index::named_type(p)]), span: Span::default() };
                    let b = pprust::ty_to_string(&self.ty(&any_t, TyPos::Other));
                    format!("::std::boxed::Box::new(::std::clone::Clone::clone(self)) as {b}")
                } else {
                    "()".to_string()
                };
                arms.push_str(&format!("{p:?} => ::std::option::Option::Some(::std::boxed::Box::new({value}) as ::std::boxed::Box<dyn ::std::any::Any>), "));
            }
            let args: Vec<String> = g
                .params
                .iter()
                .map(|p| match p.kind {
                    r::GenericParamKind::Lifetime => format!("'{}", p.ident.name.as_str().trim_start_matches('\'')),
                    _ => p.ident.to_string(),
                })
                .collect();
            let tys: Vec<String> = g.params.iter().filter(|p| matches!(p.kind, r::GenericParamKind::Type { .. })).map(|p| format!("{}: 'static", p.ident)).collect();
            let self_ty = if args.is_empty() { n.clone() } else { format!("{n}<{}>", args.join(", ")) };
            let wc = if tys.is_empty() { String::new() } else { format!("where {}", tys.join(", ")) };
            let src = format!(
                "impl ::rustyswift_rt::SwiftConforms for {self_ty} {wc} {{ #[allow(unreachable_patterns)] fn ts_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> {{ match __p {{ {arms}_ => ::std::option::Option::None }} }} }}"
            );
            for mut it in crate::tokens::parse_items(&self.sess.psess, &src, sp) {
                if let r::ItemKind::Impl(im) = &mut it.kind {
                    let mut gg = g.clone();
                    gg.where_clause.predicates.extend(std::mem::take(&mut im.generics.where_clause.predicates));
                    im.generics = gg;
                }
                out.push(it);
            }
        }
        // each `impl P for X`: `__ts_conforms` through `SwiftConforms`
        let src = "trait __T { fn __ts_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> where Self: 'static { <Self as ::rustyswift_rt::SwiftConforms>::ts_conforms(self, __p) } }";
        let over = match crate::tokens::parse_items(&self.sess.psess, src, sp).pop().map(|i| i.kind) {
            Some(r::ItemKind::Trait(t)) => t.items.into_iter().next(),
            _ => None,
        };
        for it in items.iter_mut() {
            let r::ItemKind::Impl(im) = &mut it.kind else { continue };
            let Some(tr) = &im.of_trait else { continue };
            let Some(pn) = tr.trait_ref.path.segments.last().map(|s| s.ident.name.to_string()) else { continue };
            if !self.proto_has_conforms(&pn) {
                continue;
            }
            let r::TyKind::Path(None, p) = &im.self_ty.kind else { continue };
            if p.segments.len() == 1 && types.contains_key(p.segments[0].ident.name.as_str()) {
                im.items.extend(over.clone());
            }
        }
        items.extend(out);
        for (n, ps) in &self.swift_conditional {
            for p in ps.iter().filter(|p| self.is_std_cast_proto(p)) {
                conditional.entry(n.clone()).or_default().push(p.clone());
            }
        }
        conditional
    }

    /// `if case (is Int, 2) = x`, `if case .some(let s as String) = x`, `guard case …`: the
    /// casts inside the pattern as conditions after it (the value they test is bound to a
    /// fresh name there). `None` when no pattern has a cast inside.
    pub fn expand_cast_conditions(&mut self, conds: &[Condition]) -> Option<Vec<Condition>> {
        let top_cast = |p: &Pattern| matches!(p.kind, PatternKind::Cast(..));
        if !conds.iter().any(|c| matches!(c, Condition::Case { pattern, .. } if has_nested_cast(pattern, true) || top_cast(pattern))) {
            return None;
        }
        fn rewrite(cx: &mut Lcx<'_>, p: &Pattern, top: bool, out: &mut Vec<Condition>) -> Pattern {
            let mk = |kind| Pattern { kind, span: p.span };
            let ident = |n: &str| Expr { kind: ExprKind::Ident(Ident { name: n.to_string(), span: p.span }, vec![]), span: p.span };
            let fresh = |cx: &mut Lcx<'_>| {
                let n = cx.gensym("cast");
                (n.clone(), mk(PatternKind::Binding { is_let: true, inner: Box::new(mk(PatternKind::Ident(Ident { name: n, span: p.span }))) }))
            };
            match &p.kind {
                PatternKind::Is(t) if !top => {
                    let (n, bind) = fresh(cx);
                    out.push(Condition::Expr(Expr { kind: ExprKind::Cast(Box::new(ident(&n)), CastKind::Is, t.clone()), span: p.span }));
                    bind
                }
                PatternKind::Cast(inner, t) if !top => {
                    let (n, bind) = fresh(cx);
                    let (name, is_let) = match &inner.kind {
                        PatternKind::Binding { is_let, inner } => ((**inner).clone(), *is_let),
                        _ => ((**inner).clone(), true),
                    };
                    if matches!(name.kind, PatternKind::Wildcard) {
                        out.push(Condition::Expr(Expr { kind: ExprKind::Cast(Box::new(ident(&n)), CastKind::Is, t.clone()), span: p.span }));
                    } else {
                        let init = Expr { kind: ExprKind::Cast(Box::new(ident(&n)), CastKind::AsOptional, t.clone()), span: p.span };
                        out.push(Condition::OptionalBinding { is_let, pattern: name, ty: None, init: Some(init), span: p.span });
                    }
                    bind
                }
                PatternKind::Binding { is_let, inner } => mk(PatternKind::Binding { is_let: *is_let, inner: Box::new(rewrite(cx, inner, top, out)) }),
                PatternKind::OptionalSome(inner) => mk(PatternKind::OptionalSome(Box::new(rewrite(cx, inner, false, out)))),
                PatternKind::Typed(inner, t) => mk(PatternKind::Typed(Box::new(rewrite(cx, inner, top, out)), t.clone())),
                PatternKind::Tuple(ps) => mk(PatternKind::Tuple(ps.iter().map(|q| rewrite(cx, q, false, out)).collect())),
                PatternKind::EnumCase { ty, case, payload: Some(ps) } => mk(PatternKind::EnumCase {
                    ty: ty.clone(),
                    case: case.clone(),
                    payload: Some(ps.iter().map(|a| PatternArg { label: a.label.clone(), pattern: rewrite(cx, &a.pattern, false, out) }).collect()),
                }),
                _ => p.clone(),
            }
        }
        let mut out = vec![];
        for c in conds {
            match c {
                // `if case let s as String = x`: `if let s = x as? String`
                Condition::Case { pattern: Pattern { kind: PatternKind::Cast(inner, t), span: psp }, init, span } if !has_nested_cast(inner, false) => {
                    let (name, is_let) = match &inner.kind {
                        PatternKind::Binding { is_let, inner } => ((**inner).clone(), *is_let),
                        _ => ((**inner).clone(), true),
                    };
                    let kind = if matches!(name.kind, PatternKind::Wildcard) { CastKind::Is } else { CastKind::AsOptional };
                    let cast = Expr { kind: ExprKind::Cast(Box::new(init.clone()), kind, t.clone()), span: *psp };
                    out.push(match kind {
                        CastKind::Is => Condition::Expr(cast),
                        _ => Condition::OptionalBinding { is_let, pattern: name, ty: None, init: Some(cast), span: *span },
                    });
                }
                Condition::Case { pattern, init, span } if has_nested_cast(pattern, true) => {
                    let mut after = vec![];
                    let pattern = rewrite(self, pattern, true, &mut after);
                    // (the casts' values are bound by value: of a copy of a named value)
                    let init = if is_place_like(init) { Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(init.clone())), span: init.span } } else { init.clone() };
                    out.push(Condition::Case { pattern, init, span: *span });
                    out.extend(after);
                }
                _ => out.push(c.clone()),
            }
        }
        Some(out)
    }
}

/// Does the pattern have an `is` or `as` pattern inside (not as the whole pattern, `top`)?
pub fn has_nested_cast(p: &Pattern, top: bool) -> bool {
    match &p.kind {
        PatternKind::Cast(i, _) => !top || has_nested_cast(i, false),
        PatternKind::Is(_) => !top,
        PatternKind::Binding { inner, .. } | PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) => has_nested_cast(inner, top),
        PatternKind::Tuple(ps) => ps.iter().any(|p| has_nested_cast(p, false)),
        PatternKind::EnumCase { payload: Some(ps), .. } => ps.iter().any(|a| has_nested_cast(&a.pattern, false)),
        _ => false,
    }
}
