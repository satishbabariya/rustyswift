//! Types and bounds: rustyswift `Type` → `rustc_ast::Ty` / `GenericBound`.

use rustc_ast as r;
use thin_vec::ThinVec;
use rustyswift_syntax::ast::*;

use super::Lcx;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum TyPos {
    /// function parameter: function types become `impl Fn`
    Param,
    /// return type: `some P` becomes `impl P`
    Return,
    /// anywhere else
    Other,
}

/// Swift builtin type name → Rust path segments.
pub fn builtin_type(name: &str) -> Option<&'static [&'static str]> {
    Some(match name {
        "Int" => &["i64"],
        "Int8" => &["i8"],
        "Int16" => &["i16"],
        "Int32" => &["i32"],
        "Int64" => &["i64"],
        // word-sized, as in Swift: Rust's `usize` (lengths, indices, counts of Rust std, #440)
        "UInt" => &["usize"],
        "UInt8" => &["u8"],
        "UInt16" => &["u16"],
        "UInt32" => &["u32"],
        "UInt64" => &["u64"],
        "Double" | "Float64" => &["f64"],
        "Float" | "Float32" => &["f32"],
        "Bool" => &["bool"],
        "String" => &["{{root}}", "std", "string", "String"],
        // a `Substring` is a `String` holding a copy of the slice (#356)
        "Substring" => &["{{root}}", "std", "string", "String"],
        "Character" => &["{{root}}", "rustyswift_rt", "Character"],
        // Swift `Unicode.Scalar`
        "UnicodeScalar" => &["char"],
        "Array" | "ContiguousArray" => &["{{root}}", "std", "vec", "Vec"],
        "ArraySlice" => &["{{root}}", "rustyswift_rt", "ArraySlice"],
        "Dictionary" => &["{{root}}", "std", "collections", "HashMap"],
        "Set" => &["{{root}}", "std", "collections", "HashSet"],
        "Optional" => &["{{root}}", "std", "option", "Option"],
        "Result" => &["{{root}}", "std", "result", "Result"],
        // Swift's ranges are Rust's (#145)
        "Range" => &["{{root}}", "std", "ops", "Range"],
        "ClosedRange" => &["{{root}}", "std", "ops", "RangeInclusive"],
        "ObjectIdentifier" => &["{{root}}", "rustyswift_rt", "ObjectIdentifier"],
        "Hasher" => &["{{root}}", "rustyswift_rt", "Hasher"],
        // `makeIterator()` of an Array, a String or a collection of the program (#359)
        "IndexingIterator" => &["{{root}}", "rustyswift_rt", "IndexingIter"],
        "AnyIterator" => &["{{root}}", "rustyswift_rt", "AnyIterator"],
        "AnySequence" => &["{{root}}", "rustyswift_rt", "AnySequence"],
        "SystemRandomNumberGenerator" => &["{{root}}", "rustyswift_rt", "SystemRandomNumberGenerator"],
        // the three classes of key path are one runtime type (`lower/key_path.rs`)
        "KeyPath" | "WritableKeyPath" | "ReferenceWritableKeyPath" => &["{{root}}", "rustyswift_rt", "KeyPath"],
        // the storage of a `lazy var` (`crate::lazy_props`)
        crate::lazy_props::STORAGE => &["{{root}}", "rustyswift_rt", "LazyVar"],
        _ => return None,
    })
}

pub fn is_primitive_numeric(name: &str) -> bool {
    matches!(
        name,
        "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" | "Double"
            | "Float" | "Float32" | "Float64"
    )
}

/// The protocols of an `any A & B` (flattening `A & B`), without the auto ones (`Sendable`),
/// sorted: the name of their hidden composite trait.
pub fn composed_protocols(ps: &[Type]) -> Vec<String> {
    let mut out = vec![];
    for p in ps {
        match &p.kind {
            TypeKind::Composition(inner) => out.extend(composed_protocols(inner)),
            TypeKind::Path(segs) if let [seg] = segs.as_slice() && seg.generic_args.is_empty() && !matches!(seg.name.name.as_str(), "Sendable" | "AnyObject") => out.push(seg.name.name.clone()),
            _ => return vec![],
        }
    }
    out.sort();
    out.dedup();
    out
}

/// Swift standard protocol → Rust trait path(s) when used as a bound.
pub fn builtin_protocol(name: &str) -> Option<&'static [&'static [&'static str]]> {
    Some(match name {
        "Equatable" => &[&["{{root}}", "std", "cmp", "PartialEq"]],
        "Hashable" => &[&["{{root}}", "std", "hash", "Hash"], &["{{root}}", "std", "cmp", "Eq"]],
        "Comparable" => &[&["{{root}}", "std", "cmp", "PartialOrd"]],
        // `SwiftDescription` too: `[T]`, `T?` of such a `T` print as well
        "CustomStringConvertible" => &[&["{{root}}", "std", "fmt", "Display"], &["{{root}}", "rustyswift_rt", "SwiftDescription"]],
        "CustomDebugStringConvertible" => &[&["{{root}}", "std", "fmt", "Debug"]],
        "Error" => &[&["{{root}}", "std", "error", "Error"]],
        "Copyable" => &[&["{{root}}", "std", "marker", "Copy"]],
        // an auto trait: a value type is Sendable when what it stores is, a class only when it
        // is a `Sendable` class or an actor (`rustyswift_rt::sendable`,
        // docs/design/proposals/multithreaded-concurrency.md §3)
        "Sendable" => &[&["{{root}}", "rustyswift_rt", "SwiftSendable"]],
        // a generic constraint `S: Sequence`, with `S.Element` its element type (#120)
        "Sequence" => &[&["{{root}}", "rustyswift_rt", "Sequence"]],
        // `I: IteratorProtocol`, with `I.Element` (#359)
        "IteratorProtocol" => &[&["{{root}}", "rustyswift_rt", "IteratorProtocol"]],
        // the collection protocols, each with its `Index` (#330)
        "Collection" => &[&["{{root}}", "rustyswift_rt", "Collection"]],
        "BidirectionalCollection" => &[&["{{root}}", "rustyswift_rt", "BidirectionalCollection"]],
        "RandomAccessCollection" => &[&["{{root}}", "rustyswift_rt", "RandomAccessCollection"]],
        "MutableCollection" => &[&["{{root}}", "rustyswift_rt", "MutableCollection"]],
        "RangeReplaceableCollection" => &[&["{{root}}", "rustyswift_rt", "RangeReplaceableCollection"]],
        "RandomNumberGenerator" => &[&["{{root}}", "rustyswift_rt", "RandomNumberGenerator"]],
        // the numeric protocols (`rustyswift_rt::numeric_protocols`)
        "AdditiveArithmetic" => &[&["{{root}}", "rustyswift_rt", "AdditiveArithmetic"]],
        "Numeric" => &[&["{{root}}", "rustyswift_rt", "Numeric"]],
        "SignedNumeric" => &[&["{{root}}", "rustyswift_rt", "SignedNumeric"]],
        "BinaryInteger" => &[&["{{root}}", "rustyswift_rt", "BinaryInteger"]],
        "FixedWidthInteger" => &[&["{{root}}", "rustyswift_rt", "FixedWidthInteger"]],
        "SignedInteger" => &[&["{{root}}", "rustyswift_rt", "SignedInteger"]],
        "UnsignedInteger" => &[&["{{root}}", "rustyswift_rt", "UnsignedInteger"]],
        "FloatingPoint" => &[&["{{root}}", "rustyswift_rt", "FloatingPoint"]],
        "BinaryFloatingPoint" => &[&["{{root}}", "rustyswift_rt", "BinaryFloatingPoint"]],
        _ => return None,
    })
}

impl<'a> Lcx<'a> {
    /// The target of a member `typealias` of the type being declared, named without
    /// qualification (`Node` for `typealias Node = ListNode<Key, Value>`).
    pub fn own_member_alias(&self, name: &str) -> Option<Type> {
        if self.is_generic_name(name) || self.ix.structs.contains_key(name) || self.ix.enums.contains_key(name) || self.ix.protocols.contains_key(name) {
            return None;
        }
        self.self_types.iter().rev().filter(|t| self.ix.structs.contains_key(*t) || self.ix.enums.contains_key(*t)).find_map(|t| {
            self.ix.member_aliases.get(t)?.get(name).filter(|a| !matches!(&a.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == name)).cloned()
        })
    }

    pub fn ty(&mut self, t: &Type, pos: TyPos) -> Box<r::Ty> {
        // inside a parameter's type, `some P` may be nested (`_ xs: [some Animal]` is
        // `Vec<impl Animal>`, an argument-position `impl Trait`, as in Swift)
        if pos == TyPos::Param && !self.in_param_ty {
            self.in_param_ty = true;
            let out = self.ty(t, pos);
            self.in_param_ty = false;
            return out;
        }
        let sp = self.sp(t.span);
        // a lifted function's parameter for a boxed variable (`boxes.rs`)
        if let Some(inner) = super::boxes::box_param_inner(t) {
            let inner = self.ty(inner, TyPos::Other);
            let field = self.rb.ty_global_generic(&["rustyswift_rt", "Field"], thin_vec::thin_vec![inner], sp);
            return self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec::thin_vec![field], sp);
        }
        // the type-erased key paths read a value as `Any`, which rustyswift does not have
        if let TypeKind::Path(segs) = &t.kind
            && let [s] = segs.as_slice()
            && matches!(s.name.name.as_str(), "PartialKeyPath" | "AnyKeyPath")
            && !self.ix.types.contains(&s.name.name)
            && !self.is_generic_name(&s.name.name)
        {
            self.err(s.name.span, format!("`{}` is not supported in rustyswift: it reads a value as `Any`; use `KeyPath<Root, Value>`", s.name.name));
            return self.rb.ty_infer(sp);
        }
        // `any Sequence<Int>`: an `AnySequence<Int>`; `any Collection<Int>`: an Array `[Int]` (`tyenv.rs`)
        if let Some(x) = self.erased_std_sequence(t) {
            return self.ty(&x, pos);
        }
        // `S.Element` of a `SequenceOf` parameter is its fixed element type
        if let TypeKind::Path(segs) = &t.kind
            && let [s, e] = segs.as_slice()
            && e.name.name == "Element"
            && s.generic_args.is_empty()
            && e.generic_args.is_empty()
            && let Some((_, x)) = self.seq_elem_subst.iter().find(|(n, _)| *n == s.name.name)
        {
            let x = x.clone();
            return self.ty(&x, pos);
        }
        // `Index` and `SubSequence` in an `extension Collection`: the receiver's index type and
        // the runtime's `Slice` of it (the extension trait then refines `Collection`, `item.rs`)
        if let TypeKind::Path(segs) = &t.kind
            && let Some(seg) = match segs.as_slice() {
                [seg] => Some(seg),
                [s, seg] if s.name.name == "Self" && s.generic_args.is_empty() => Some(seg),
                _ => None,
            }
            && seg.generic_args.is_empty()
            && self.collection_self
            && matches!(seg.name.name.as_str(), "Index" | "SubSequence")
            && !self.is_generic_name(&seg.name.name)
            && !self.ix.types.contains(&seg.name.name)
        {
            self.collection_assoc_used = true;
            let me = self.rb.ty_name("Self", sp);
            return if seg.name.name == "Index" {
                self.rb.ty_qpath(me, self.rb.global_path(&["rustyswift_rt", "Collection"], sp), "Index", sp)
            } else {
                self.rb.ty_global_generic(&["rustyswift_rt", "Slice"], thin_vec::thin_vec![me], sp)
            };
        }
        // `C.SubSequence` of a generic `C: Collection`: the runtime's `Slice<C>` (`c[i...]`)
        if let TypeKind::Path(segs) = &t.kind
            && let [c, seg] = segs.as_slice()
            && c.generic_args.is_empty()
            && seg.generic_args.is_empty()
            && seg.name.name == "SubSequence"
            && c.name.name != "Self"
            && self.is_generic_name(&c.name.name)
            && self.generic_protocols(&c.name.name).iter().any(|p| super::is_collection_protocol(p) && !self.ix.protocols.contains_key(p))
        {
            let me = self.rb.ty_name(&c.name.name, sp);
            return self.rb.ty_global_generic(&["rustyswift_rt", "Slice"], thin_vec::thin_vec![me], sp);
        }
        // `Slice<Base>`: the runtime's slice of a collection (`ring[a..<b]`)
        if let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && let [base] = seg.generic_args.as_slice()
            && super::is_runtime_slice(self.ix, &seg.name.name)
            && !self.is_generic_name(&seg.name.name)
        {
            let base = self.ty(base, TyPos::Other);
            return self.rb.ty_global_generic(&["rustyswift_rt", "Slice"], thin_vec::thin_vec![base], sp);
        }
        // inside a generic class, its bare name is the class with its own parameters
        // (`var next: Node?` in `Node<Key, Value>`)
        if let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && seg.generic_args.is_empty()
            && self.self_type_name().as_deref() == Some(seg.name.name.as_str())
            && !self.is_generic_name(&seg.name.name)
            && let Some(params) = self
                .ix
                .classes
                .get(&seg.name.name)
                .map(|c| c.generic_params.clone())
                .or_else(|| self.ix.structs.get(&seg.name.name).map(|s| s.generic_params.clone()))
                // `extension Array { static var empty: Array { [] } }`: `Array<Element>`
                .or_else(|| {
                    (!self.ix.types.contains(&seg.name.name))
                        .then(|| match seg.name.name.as_str() {
                            "Array" | "Set" => Some(vec!["Element".to_string()]),
                            "Dictionary" => Some(vec!["Key".to_string(), "Value".to_string()]),
                            "Optional" => Some(vec!["Wrapped".to_string()]),
                            _ => None,
                        })
                        .flatten()
                })
                .filter(|p| !p.is_empty())
        {
            let generic_args = params.iter().map(|p| crate::index::named_type(p)).collect();
            let t = Type { kind: TypeKind::Path(vec![PathSegment { name: seg.name.clone(), generic_args }]), span: t.span };
            return self.ty(&t, pos);
        }
        // class references, class-constrained existentials, `AnyObject` (`class.rs`)
        if let Some(c) = self.class_ty(t) {
            return c;
        }
        // a function-type alias as a parameter or return type is `impl FnMut`, like the type it names
        if matches!(pos, TyPos::Param | TyPos::Return) && matches!(t.kind, TypeKind::Path(_)) {
            let n = self.norm_ty(t);
            if matches!(n.kind, TypeKind::Function { .. }) {
                return self.ty(&Type { span: t.span, ..n }, pos);
            }
        }
        // `T.Type`, `Int.Type`: a metatype, `::rustyswift_rt::Metatype<T>` (a unit value)
        if let TypeKind::Path(segs) = &t.kind
            && segs.len() >= 2
            && segs.last().is_some_and(|s| s.name.name == "Type" && s.generic_args.is_empty())
            && !self.ix.types.contains("Type")
        {
            // of a class with a metatype: `ClassType<dyn C__Meta>` (`meta.rs`)
            if let Some(c) = self.metatype_class(t) {
                return self.meta_value_ty(&c, sp);
            }
            let inner = Type { kind: TypeKind::Path(segs[..segs.len() - 1].to_vec()), span: t.span };
            let inner = self.ty(&inner, TyPos::Other);
            return self.rb.ty_global_generic(&["rustyswift_rt", "Metatype"], thin_vec::thin_vec![inner], sp);
        }
        match &t.kind {
            TypeKind::Path(segs) => self.ty_path_segs(segs, sp),
            // in a class hierarchy's members, `Self` is the class (its dispatch trait's `Self`,
            // the concrete type, can't be returned through a trait object, E0038): `-> Self`
            // returns the declaring class, as `func learn() -> Self { …; return self }` needs
            // and in any class's, `Self` is the class's reference (`Rc<C>`), the value its
            // methods return (`self`, `Self(v)`), generic classes included
            TypeKind::SelfType if self.self_types.last().is_some_and(|c| self.in_hierarchy(c) || self.ix.classes.contains_key(c)) => {
                let c = self.self_types.last().cloned().expect("checked");
                if !self.in_hierarchy(&c)
                    && let Some(ps) = self.ix.structs.get(&c).map(|s| s.generic_params.clone()).filter(|ps| !ps.is_empty())
                {
                    let args = ps.iter().map(|p| crate::index::named_type(p)).collect();
                    let t = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: c.clone(), span: t.span }, generic_args: args }]), span: t.span };
                    return self.ty(&t, pos);
                }
                self.ty(&crate::index::named_type(&c), pos)
            }
            TypeKind::SelfType => self.rb.ty_name("Self", sp),
            TypeKind::Array(e) => {
                let e = self.ty(e, TyPos::Other);
                self.rb.ty_global_generic(&["std", "vec", "Vec"], thin_vec::thin_vec![e], sp)
            }
            TypeKind::Dictionary(k, v) => {
                self.check_hashable(k);
                let k = self.ty(k, TyPos::Other);
                let v = self.ty(v, TyPos::Other);
                self.rb.ty_global_generic(&["std", "collections", "HashMap"], thin_vec::thin_vec![k, v], sp)
            }
            TypeKind::Optional(inner) => {
                let i = self.ty(inner, pos);
                self.rb.ty_global_generic(&["std", "option", "Option"], thin_vec::thin_vec![i], sp)
            }
            TypeKind::Tuple(ts, _) => {
                let ts: ThinVec<_> = ts.iter().map(|t| self.ty(t, TyPos::Other)).collect();
                self.rb.ty_tuple(ts, sp)
            }
            TypeKind::Function { params, effects, ret } => {
                let inputs: ThinVec<_> = params.iter().map(|t| self.ty(t, TyPos::Other)).collect();
                let ret_ty = self.ty(ret, TyPos::Other);
                let ret_ty = if effects.throws.is_some() { self.result_ty(ret_ty, effects, sp) } else { ret_ty };
                // returned closures may mutate what they captured (`makeCounter`): FnMut, opaque
                // and so may non-escaping closure parameters (`runTwice { hits += 1 }`); the
                // parameter binding is `mut` (`lower_params`)
                let tr = if matches!(pos, TyPos::Return | TyPos::Param) { "FnMut" } else { "Fn" };
                // a `@Sendable` one is `Fn + SwiftSendable`: it may run concurrently with
                // itself, so it cannot mutate what it captured (Swift's rule), and what it
                // captured is Sendable; stored, it is an `Arc`
                // (docs/design/proposals/multithreaded-concurrency.md §3, stage 2). An async
                // one stays as any async closure until the runtime's futures and actors are
                // `Send` (stages 3 and 4; `Lcx::is_send_fn`).
                let sendable = super::sendable::is_send_fn(effects);
                let tr = if sendable { "Fn" } else { tr };
                // an async function parameter is `impl AsyncFnMut(A) -> R` (#async); a stored or
                // returned one is a shared closure returning a boxed future,
                // `Rc<dyn Fn(A) -> AsyncFnFuture<R>>` (`ts_shared_async_fn<N>`)
                let tr = match (effects.is_async, pos) {
                    (false, _) => tr,
                    (true, TyPos::Param) => "AsyncFnMut",
                    (true, _) => {
                        let fut = self.rb.ty_global_generic(&["rustyswift_rt", "AsyncFnFuture"], thin_vec::thin_vec![ret_ty], sp);
                        let path = self.rb.fn_trait_path("Fn", inputs, Some(fut), sp);
                        let dynt = self.rb.ty_dyn(thin_vec::thin_vec![self.rb.trait_bound(path, false)], sp);
                        return self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec::thin_vec![dynt], sp);
                    }
                };
                let path = self.rb.fn_trait_path(tr, inputs, Some(ret_ty), sp);
                let bound = self.rb.trait_bound(path, false);
                if pos == TyPos::Param || pos == TyPos::Return {
                    let mut bounds = thin_vec::thin_vec![bound];
                    if sendable {
                        bounds.extend(self.swift_sendable_bounds(sp));
                    }
                    if pos == TyPos::Return
                        && let Some(u) = self.precise_capture_bound(sp)
                    {
                        bounds.push(u);
                    }
                    // a returned closure owns what it captured (captures are copied), so it
                    // outlives the call: `+ 'static` lets the caller keep it after the borrows
                    // the call took end (`let a = accepts` in a protocol extension, #395)
                    if pos == TyPos::Return && !effects.is_async {
                        bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, sp) }));
                    }
                    self.rb.ty_impl(bounds, sp)
                } else if sendable {
                    // a stored `@Sendable` closure: `Arc<dyn Fn(A) -> R + SwiftSendable>`
                    let mut bounds = thin_vec::thin_vec![bound];
                    bounds.extend(self.swift_sendable_bounds(sp));
                    let dynt = self.rb.ty_dyn(bounds, sp);
                    self.rb.ty_global_generic(&["std", "sync", "Arc"], thin_vec::thin_vec![dynt], sp)
                } else {
                    // Swift closures are reference types: a stored one is shared, not copied
                    let dynt = self.rb.ty_dyn(thin_vec::thin_vec![bound], sp);
                    self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec::thin_vec![dynt], sp)
                }
            }
            TypeKind::Some(ps) => {
                let mut bounds = self.bounds(ps);
                // a `some Collection<T>` result is a sequence of its elements too (`for x in c`,
                // `Array(c)`, passed on as a `some Sequence<T>`): `+ ::rustyswift_rt::Sequence<Element = T>`
                if pos == TyPos::Return
                    && let [p] = ps.as_slice()
                    && let TypeKind::Path(segs) = &p.kind
                    && let [seg] = segs.as_slice()
                    && let [el] = seg.generic_args.as_slice()
                    && super::is_collection_protocol(&seg.name.name)
                    && !self.ix.protocols.contains_key(&seg.name.name)
                    // (not of `Character`s, which may be a `String`: a collection, not a Rust
                    // sequence)
                    && !matches!(&el.kind, TypeKind::Path(e) if e.len() == 1 && e[0].name.name == "Character")
                {
                    let el = self.ty(el, TyPos::Other);
                    let mut path = self.rb.global_path(&["rustyswift_rt"], sp);
                    path.segments.push(self.rb.segment_with_constraints("Sequence", sp, ThinVec::new(), vec![("Element".into(), el)]));
                    bounds.push(self.rb.trait_bound(path, false));
                }
                // like a generic parameter, an opaque type is implicitly `Copyable` (#122)
                if !ps.iter().any(|p| matches!(p.kind, TypeKind::Suppressed(_))) {
                    let clone = self.rb.global_path(&["std", "clone", "Clone"], sp);
                    bounds.push(self.rb.trait_bound(clone, false));
                }
                // and `'static`, as a generic parameter is (#293), but for a `some Sequence`
                // parameter, which takes a borrowed sequence too (`borrow xs`, §5.2 of
                // docs/design/proposals/stdlib-in-rustyswift.md)
                let seq_param = pos == TyPos::Param
                    && !self.ix.protocols.contains_key("Sequence")
                    && ps.iter().filter_map(crate::index::type_head_name).any(|n| n == "Sequence");
                if !seq_param {
                    bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, sp) }));
                }
                if pos == TyPos::Other && !self.in_param_ty {
                    self.err(t.span, "`some` types are only supported in parameter and return position");
                }
                self.rb.ty_impl(bounds, sp)
            }
            // `any Error` as a value: a shared, copyable reference to the error
            TypeKind::Any(ps)
                if matches!(ps.as_slice(), [p] if matches!(&p.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Error" && s[0].generic_args.is_empty()))
                    && !self.ix.types.contains("Error") =>
            {
                self.rb.ty_path(self.rb.global_path(&["rustyswift_rt", "SwiftError"], sp))
            }
            // `any P.Type` of a protocol with static requirements: `Rc<dyn __TsMeta_P>`
            // (`exist_meta.rs`)
            TypeKind::Any(_) if let Some(p) = self.existential_meta_of(t) => {
                let dynt = self.rb.ty_dyn(thin_vec::thin_vec![self.rb.trait_bound(self.rb.path(&[&format!("__TsMeta_{p}")], sp), false)], sp);
                self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec::thin_vec![dynt], sp)
            }
            // `any Container`, `any Container<Int>`: a companion trait's box (`assoc_exist.rs`)
            // `any Hashable`, `any Equatable`, `any Comparable` (`assoc_exist.rs`)
            TypeKind::Any(ps) if self.std_eq_existential(ps).is_some() => self.rb.ty_path(self.rb.global_path(&["rustyswift_rt", "SwiftAnyEq"], sp)),
            TypeKind::Any(ps) if let Some(b) = self.pat_any_ty(t, ps, sp) => b,
            TypeKind::Any(ps) => {
                for p in ps {
                    if let TypeKind::Path(segs) = &p.kind
                        && let [seg] = segs.as_slice()
                        && matches!(seg.name.name.as_str(), "AsyncSequence" | "AsyncIteratorProtocol")
                        && !self.ix.protocols.contains_key(&seg.name.name)
                    {
                        self.diags.push(
                            rustyswift_syntax::Diagnostic::error(p.span, format!("a protocol with 'async' requirements cannot be used as 'any {}' yet", seg.name.name))
                                .with_note("use a generic parameter or `some` instead: `func f(_ x: some P)`"),
                        );
                    }
                    if let TypeKind::Path(segs) = &p.kind
                        && let [seg] = segs.as_slice()
                        && let Some(m) = self.generic_protocols.get(&seg.name.name).cloned()
                    {
                        self.diags.push(
                            rustyswift_syntax::Diagnostic::error(p.span, format!("a protocol with a generic requirement ('{m}') cannot be used as 'any {}' yet", seg.name.name))
                                .with_note("use a generic parameter or `some` instead: `func f(_ x: some P)`"),
                        );
                    }
                }
                let bounds = self.bounds(ps);
                // `any Shape & Scalable`: a trait object has one non-auto trait, so a hidden
                // trait refines them all (`any_composition_items`)
                let protos = composed_protocols(ps);
                if protos.len() > 1 {
                    let name = format!("__TsAny_{}", protos.join("_"));
                    self.any_compositions.insert(name.clone(), ps.clone());
                    let auto: ThinVec<r::GenericBound> = bounds.into_iter().filter(|b| matches!(b, r::GenericBound::Trait(t) if t.trait_ref.path.segments.last().is_some_and(|s| matches!(s.ident.name.as_str(), "Send" | "Sync" | "SwiftSendable")))).collect();
                    let mut bs = thin_vec::thin_vec![self.rb.trait_bound(self.rb.path(&[&name], sp), false)];
                    bs.extend(auto);
                    let dynt = self.rb.ty_dyn(bs, sp);
                    return self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec::thin_vec![dynt], sp);
                }
                let dynt = self.rb.ty_dyn(bounds, sp);
                self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec::thin_vec![dynt], sp)
            }
            TypeKind::Composition(ps) => {
                self.err(t.span, "protocol composition is only allowed as a constraint, or after `some`/`any`");
                let bounds = self.bounds(ps);
                self.rb.ty_impl(bounds, sp)
            }
            TypeKind::Suppressed(_) => {
                self.err(t.span, "`~` constraints are only allowed in inheritance and generic constraints");
                self.rb.ty_infer(sp)
            }
            TypeKind::Infer => self.rb.ty_infer(sp),
        }
    }

    /// `Result<T, E>` for a throwing signature.
    pub fn result_ty(&mut self, ok: Box<r::Ty>, effects: &Effects, sp: rustc_span::Span) -> Box<r::Ty> {
        let err = match &effects.throws {
            Some(Some(e)) => self.ty(e, TyPos::Other),
            _ => self.any_error_ty(sp),
        };
        self.rb.ty_global_generic(&["std", "result", "Result"], thin_vec::thin_vec![ok, err], sp)
    }

    /// `Box<dyn std::error::Error>`
    pub fn any_error_ty(&mut self, sp: rustc_span::Span) -> Box<r::Ty> {
        let p = self.rb.global_path(&["std", "error", "Error"], sp);
        let b = self.rb.trait_bound(p, false);
        let dynt = self.rb.ty_dyn(thin_vec::thin_vec![b], sp);
        self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec::thin_vec![dynt], sp)
    }

    /// Is this path an associated type of a generic parameter, of `Self`, or (bare, in a
    /// protocol or its extension) of the protocol?
    pub(super) fn is_assoc_projection(&self, segs: &[PathSegment]) -> bool {
        if segs.iter().any(|s| !s.generic_args.is_empty()) {
            return false;
        }
        match segs {
            [one] => {
                !self.is_generic_name(&one.name.name)
                    && !self.ix.types.contains(&one.name.name)
                    && self.self_type_name().is_some_and(|owner| {
                        self.ix.protocols.contains_key(&owner)
                            && self.ix.owners_for(&owner).iter().any(|p| self.ix.protocols.get(p).is_some_and(|i| i.assoc_types.contains(&one.name.name)))
                    })
            }
            [first, ..] => self.is_generic_name(&first.name.name) || first.name.name == "Self",
            [] => false,
        }
    }

    /// `<base as P>::Item` when `ix.assoc_qualifier` says `base::Item` would be ambiguous.
    fn qualified_assoc(&mut self, base: &str, protos: &[String], seg: &PathSegment, sp: rustc_span::Span) -> Option<Box<r::Ty>> {
        let decl = self.ix.assoc_qualifier(protos, &seg.name.name)?;
        let pseg = PathSegment { name: Ident { name: decl, span: seg.name.span }, generic_args: vec![] };
        let tpath = self.type_path(&[pseg], sp);
        Some(self.rb.ty_qpath(self.rb.ty_name(base, sp), tpath, &seg.name.name, sp))
    }

    fn nested_assoc_ty(&mut self, segs: &[PathSegment], sp: rustc_span::Span) -> Option<Box<r::Ty>> {
        let (last, prefix) = segs.split_last()?;
        if prefix.is_empty() || !last.generic_args.is_empty() || !self.is_assoc_projection(prefix) || (prefix.len() == 1 && self.is_generic_name(&prefix[0].name.name)) || (prefix.len() == 1 && prefix[0].name.name == "Self") {
            return None;
        }
        let mut owners = self.ix.protocols.iter().filter(|(_, i)| i.assoc_types.contains(&last.name.name)).map(|(n, _)| n.clone());
        let proto = owners.next()?;
        if owners.next().is_some() {
            return None;
        }
        let base = self.ty_path_segs(prefix, sp);
        let pseg = PathSegment { name: Ident { name: proto, span: last.name.span }, generic_args: vec![] };
        let tpath = self.type_path(&[pseg], sp);
        Some(self.rb.ty_qpath(base, tpath, &last.name.name, sp))
    }

    fn ty_path_segs(&mut self, segs: &[PathSegment], sp: rustc_span::Span) -> Box<r::Ty> {
        // `Any`: a copyable box of any value, `Box<dyn SwiftAny>` (`dyn_cast.rs`)
        if let [seg] = segs
            && seg.name.name == "Any"
            && seg.generic_args.is_empty()
            && !self.ix.types.contains("Any")
            && !self.is_generic_name("Any")
        {
            let dynt = self.rb.ty_dyn(thin_vec::thin_vec![self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "SwiftAny"], sp), false)], sp);
            return self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec::thin_vec![dynt], sp);
        }
        // `inout T`, a parameter of a function type: `&mut T`
        if let [seg] = segs
            && seg.name.name == rustyswift_syntax::ast::INOUT_TYPE
            && let [t] = seg.generic_args.as_slice()
        {
            let t = self.ty(t, TyPos::Other);
            return self.rb.ty_ref(true, t, sp);
        }
        // `borrowing T`, a parameter of a function type: `&T` (the standard library's comparators,
        // which the call lowering passes `(&T, &T)`)
        if let [seg] = segs
            && seg.name.name == rustyswift_syntax::ast::BORROWING_TYPE
            && let [t] = seg.generic_args.as_slice()
        {
            if self.with_core {
                self.err(seg.name.span, "`borrowing` in function types is not supported in rustyswift");
            }
            let t = self.ty(t, TyPos::Other);
            return self.rb.ty_ref(false, t, sp);
        }
        // `AsyncStream<T>`, `AsyncStream<T>.Continuation`, `CheckedContinuation<T, E>` (`stream.rs`)
        if segs.first().is_some_and(|s| matches!(s.name.name.as_str(), "AsyncStream" | "AsyncThrowingStream" | "CheckedContinuation" | "UnsafeContinuation"))
            && let Some(t) = self.stream_rust_ty(&Type { kind: TypeKind::Path(segs.to_vec()), span: rustyswift_syntax::Span::DUMMY }, sp)
        {
            return t;
        }
        // inside a generic struct or enum (or its extension), its bare name is `Self`:
        // `static func + (a: Vec2, b: Vec2) -> Vec2` in `Vec2<T>` means `Vec2<T>`, as in Swift
        if let [seg] = segs
            && seg.generic_args.is_empty()
            && self.self_type_name().as_deref() == Some(seg.name.name.as_str())
            && !self.is_generic_name(&seg.name.name)
            && (self.ix.structs.get(&seg.name.name).is_some_and(|s| !s.generic_params.is_empty())
                || self.ix.enum_generics.get(&seg.name.name).is_some_and(|g| !g.is_empty()))
            && !self.is_class(&seg.name.name)
        {
            return self.rb.ty_path(self.rb.path(&["Self"], sp));
        }
        // inside a protocol or its extension, a bare associated type is `Self::Element` (#54)
        if segs.len() == 1
            && segs[0].generic_args.is_empty()
            && !self.is_generic_name(&segs[0].name.name)
            && let Some(owner) = self.self_type_name()
            && self.ix.protocols.contains_key(&owner)
            && self.ix.owners_for(&owner).iter().any(|p| self.ix.protocols.get(p).is_some_and(|i| i.assoc_types.contains(&segs[0].name.name)))
        {
            if let Some(t) = self.qualified_assoc("Self", &[owner], &segs[0], sp) {
                return t;
            }
            return self.rb.ty_path(self.rb.path(&["Self", &segs[0].name.name], sp));
        }
        // `T.Item` / `Self.Item` whose plain projection would be ambiguous: `<T as P>::Item`
        if let [base, seg] = segs
            && base.generic_args.is_empty()
            && seg.generic_args.is_empty()
        {
            let protos = if base.name.name == "Self" {
                self.self_type_name().filter(|o| self.ix.protocols.contains_key(o)).into_iter().collect()
            } else if self.is_generic_name(&base.name.name) {
                self.generic_protocols(&base.name.name)
            } else {
                vec![]
            };
            if !protos.is_empty()
                && let Some(t) = self.qualified_assoc(&base.name.name, &protos, seg, sp)
            {
                return t;
            }
        }
        // so is one of the core's numeric protocols in an extension of one (`extension Strideable
        // { func hop(_ n: Stride) -> Self }`)
        if let [seg] = segs
            && seg.generic_args.is_empty()
            && !self.is_generic_name(&seg.name.name)
            && self.self_types.last().is_some_and(|t| t == "Self")
            && super::core_numeric_assoc_types(&self.foreign_ext_head).contains(&seg.name.name.as_str())
        {
            return self.rb.ty_path(self.rb.path(&["Self", &seg.name.name], sp));
        }
        // a member `typealias` of the type being declared (`typealias Element = Int` in a
        // sequence, used as `AnyIterator<Element>`) is its target
        if let [seg] = segs
            && seg.generic_args.is_empty()
            && let Some(target) = self.own_member_alias(&seg.name.name)
        {
            return self.ty(&target, TyPos::Other);
        }
        // `Task<T, Never>` / `Task<T, Error>`: the runtime's task handle (`task.rs`)
        if let [seg] = segs
            && seg.name.name == "Task"
            && seg.generic_args.len() == 2
            && !self.ix.types.contains("Task")
        {
            let ok = self.ty(&seg.generic_args[0], TyPos::Other);
            let never = matches!(&seg.generic_args[1].kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Never");
            let out = if never { ok } else { self.result_ty(ok, &Effects { is_async: false, throws: Some(None), rethrows: false, global_actor: None, sendable: false }, sp) };
            return self.rb.ty_global_generic(&["rustyswift_rt", "task", "Task"], thin_vec::thin_vec![out], sp);
        }
        // `Error` as a type (`Result<Int, Error>`) is the existential `any Error`, as in Swift 5 (#130)
        if let [seg] = segs
            && seg.name.name == "Error"
            && seg.generic_args.is_empty()
            && !self.ix.types.contains("Error")
        {
            let t = Type { kind: TypeKind::Path(segs.to_vec()), span: seg.name.span };
            return self.ty(&Type { kind: TypeKind::Any(vec![t]), span: seg.name.span }, TyPos::Other);
        }
        // nested standard types: `String.Index` is a character offset (`Int`), `Unicode.Scalar`
        // is `UnicodeScalar` (`char`)
        if let [a, b] = segs
            && a.generic_args.is_empty()
            && b.generic_args.is_empty()
            && !self.ix.types.contains(&a.name.name)
        {
            // `String.UnicodeScalarView` is an Array of scalars (see `type_ref_of`)
            if matches!(a.name.name.as_str(), "String" | "Substring") && b.name.name == "UnicodeScalarView" {
                let scalar = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "UnicodeScalar".into(), span: b.name.span }, generic_args: vec![] }]), span: b.name.span };
                return self.ty(&Type { kind: TypeKind::Array(Box::new(scalar)), span: b.name.span }, TyPos::Other);
            }
            let alias = match (a.name.name.as_str(), b.name.name.as_str()) {
                ("String" | "Substring", "Index") => Some("Int"),
                ("Unicode", "Scalar") => Some("UnicodeScalar"),
                _ => None,
            };
            if let Some(n) = alias {
                let seg = PathSegment { name: Ident { name: n.into(), span: b.name.span }, generic_args: vec![] };
                return self.ty_path_segs(&[seg], sp);
            }
        }
        if let [seg] = segs
            && seg.name.name == "Set"
            && let [e] = seg.generic_args.as_slice()
        {
            self.check_hashable(e);
        }
        // an associated type of an associated type (`C.Element.ID`, `Item.ID` in a protocol
        // whose `Item: Identifiable`): `<C::Element as Identifiable>::ID`, since Rust's
        // `C::Element::ID` is ambiguous. The protocol is the one declaring that name.
        if let Some(t) = self.nested_assoc_ty(segs, sp) {
            return t;
        }
        let path = self.type_path(segs, sp);
        if segs.len() == 1 && segs[0].name.name == "Void" && segs[0].generic_args.is_empty() {
            return self.rb.ty_tuple(ThinVec::new(), sp);
        }
        if segs.len() == 1 && segs[0].name.name == "Never" {
            return self.rb.ty_never(sp);
        }
        // a bare `Set` annotation (`let s: Set = [1, 2]`): `HashSet<_>`
        if segs.len() == 1 && segs[0].name.name == "Set" && segs[0].generic_args.is_empty() {
            let mut segs = segs.to_vec();
            segs[0].generic_args = vec![Type { kind: TypeKind::Infer, span: segs[0].name.span }];
            let path = self.type_path(&segs, sp);
            return self.rb.ty_path(path);
        }
        self.rb.ty_path(path)
    }

    /// Swift's error for a `Set` element or a `Dictionary` key that is a class of the crate
    /// without `Hashable` (#402). rustc's would name `Eq`, and only where a value is built. A
    /// class is never `Hashable` without declaring it (an ancestor's declaration counts).
    fn check_hashable(&mut self, t: &Type) {
        let TypeKind::Path(segs) = &t.kind else { return };
        let [seg] = segs.as_slice() else { return };
        let n = seg.name.name.as_str();
        if !seg.generic_args.is_empty() || self.is_generic_name(n) || !self.ix.classes.contains_key(n) || self.ix.external.contains(n) {
            return;
        }
        let chain: Vec<String> = std::iter::once(n.to_string()).chain(self.ix.hierarchy.ancestors(n)).collect();
        if chain.iter().any(|c| self.ix.external.contains(c.as_str()) || self.ix.owners_for(c).iter().any(|o| o == "Hashable")) {
            return;
        }
        let msg = format!("type '{n}' does not conform to protocol 'Hashable'");
        if !self.diags.iter().any(|d| d.span == t.span && d.message == msg) {
            self.err(t.span, msg);
        }
    }

    /// A type path; the first segment may be a Swift builtin.
    pub fn type_path(&mut self, segs: &[PathSegment], sp: rustc_span::Span) -> r::Path {
        let mut out: ThinVec<r::PathSegment> = ThinVec::new();
        for (i, seg) in segs.iter().enumerate() {
            let ssp = self.sp(seg.name.span);
            let args: ThinVec<_> = seg.generic_args.iter().map(|t| self.ty(t, TyPos::Other)).collect();
            // (a program's own `SystemRandomNumberGenerator`, or a generic parameter so named,
            // is not the runtime's)
            let shadowed = seg.name.name == "SystemRandomNumberGenerator" && (self.ix.types.contains(&seg.name.name) || self.is_generic_name(&seg.name.name));
            let builtin = if i == 0 && !shadowed { builtin_type(&seg.name.name) } else { None };
            // `fs.File` after `import std.fs`: the module by its full path (#427)
            if i == 0
                && builtin.is_none()
                && segs.len() > 1
                && seg.generic_args.is_empty()
                && !self.ix.types.contains(&seg.name.name)
                && !self.is_generic_name(&seg.name.name)
                && let Some(full) = self.ix.imported_modules.get(&seg.name.name)
            {
                out.push(r::PathSegment::path_root(ssp));
                out.extend(full.iter().map(|s| self.rb.segment(s, ssp, None)));
                continue;
            }
            match builtin {
                Some(b) => {
                    for (j, s) in b.iter().enumerate() {
                        if *s == "{{root}}" {
                            out.push(r::PathSegment::path_root(ssp));
                        } else if j == b.len() - 1 {
                            out.push(self.rb.segment(s, ssp, Some(args.clone())));
                        } else {
                            out.push(self.rb.segment(s, ssp, None));
                        }
                    }
                }
                None => {
                    // `W<Bag>` with `struct W<S: Sequence>` and a class `Bag`: the field holds the
                    // object wrapped (`W<ClassSeq<Bag>>`, #359)
                    let mut args = args;
                    if i == 0
                        && let Some(info) = self.ix.structs.get(&seg.name.name)
                        && !info.generic_bounds.is_empty()
                    {
                        for (j, a) in seg.generic_args.iter().enumerate() {
                            let Some((_, b)) = info.generic_bounds.get(j) else { continue };
                            let want = if b.iter().any(|p| p == "Sequence") {
                                "ClassSeq"
                            } else if b.iter().any(|p| p == "IteratorProtocol") {
                                "ClassIter"
                            } else {
                                continue;
                            };
                            // `W<String>` with `S: Sequence`: `W<StrSeq>` (#384)
                            if want == "ClassSeq" && self.is_text_type(a) {
                                args[j] = self.rb.ty_path(self.rb.global_path(&["rustyswift_rt", "StrSeq"], ssp));
                                continue;
                            }
                            if self.class_sequence_kind_of(a) == Some(want)
                                && let r::TyKind::Path(None, p) = &args[j].kind
                                && let Some(last) = p.segments.last()
                                && last.ident.name.as_str() == "Rc"
                                && let Some(ga) = &last.args
                                && let r::GenericArgs::AngleBracketed(ab) = &**ga
                                && let Some(r::AngleBracketedArg::Arg(r::GenericArg::Type(storage))) = ab.args.first()
                            {
                                args[j] = self.rb.ty_global_generic(&["rustyswift_rt", want], thin_vec::thin_vec![storage.clone()], ssp);
                            }
                        }
                    }
                    out.push(self.rb.segment(&seg.name.name, ssp, Some(args)))
                }
            }
        }
        self.rb.path_from_segments(out, sp)
    }

    /// Bounds from a list of protocol types (`P & Q`, `~Copyable` dropped).
    pub fn bounds(&mut self, ps: &[Type]) -> r::GenericBounds {
        let mut out = ThinVec::new();
        for p in ps {
            self.bound_into(p, &mut out);
        }
        out
    }

    fn bound_into(&mut self, p: &Type, out: &mut r::GenericBounds) {
        let sp = self.sp(p.span);
        match &p.kind {
            TypeKind::Composition(ps) => ps.iter().for_each(|p| self.bound_into(p, out)),
            TypeKind::Suppressed(inner) => {
                // `~Copyable`: Rust types are not Copy by default; nothing to emit.
                let _ = inner;
            }
            TypeKind::Path(segs) if segs.len() == 1 => {
                let name = &segs[0].name.name;
                // (a program's own protocol of a Swift protocol's name is the program's)
                // `some Sequence<Int>`, `C: Collection<String>`: the primary associated type
                // `Element` (`::rustyswift_rt::Sequence<Element = i64>`)
                if let [elem] = segs[0].generic_args.as_slice()
                    && (name == "Sequence" || name == "IteratorProtocol" || super::is_collection_protocol(name))
                    && !self.ix.protocols.contains_key(name)
                    && !self.ix.types.contains(name)
                {
                    let e = self.ty(elem, TyPos::Other);
                    let base = if super::is_collection_protocol(name) { "Collection" } else { name.as_str() };
                    let mut path = self.rb.global_path(&["rustyswift_rt"], sp);
                    path.segments.push(self.rb.segment_with_constraints(base, sp, ThinVec::new(), vec![("Element".into(), e)]));
                    out.push(self.rb.trait_bound(path, false));
                    if base != name {
                        out.push(self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", name], sp), false));
                    }
                } else if matches!(name.as_str(), "Codable" | "Encodable" | "Decodable") && !self.ix.protocols.contains_key(name) {
                    // serde's traits (`docs/design/decisions/codable.md`)
                    if !self.is_extern_crate("serde") {
                        self.err_with_note(p.span, format!("`{name}` as a generic constraint needs serde"), "add serde to the package's dependencies: `Codable` is synthesized with serde's derives");
                    } else {
                        if name != "Decodable" {
                            out.push(self.rb.trait_bound(self.rb.global_path(&["serde", "Serialize"], sp), false));
                        }
                        if name != "Encodable" {
                            out.push(self.rb.trait_bound(self.rb.global_path(&["serde", "de", "DeserializeOwned"], sp), false));
                        }
                    }
                } else if self.with_core && super::is_core_numeric_protocol(name) && !self.ix.protocols.contains_key(name) {
                    // the core's protocol (#481)
                    out.push(self.rb.trait_bound(self.numeric_trait_path(name, sp), false));
                } else if let Some(paths) = builtin_protocol(name).filter(|_| !self.ix.protocols.contains_key(name)) {
                    for segs in paths.iter() {
                        let s: Vec<&str> = segs[1..].to_vec();
                        let path = self.rb.global_path(&s, sp);
                        out.push(self.rb.trait_bound(path, false));
                    }
                    // threaded mode: a Sendable value is `Send + Sync` (stage 4)
                    if name == "Sendable" {
                        out.extend(self.thread_safe_bounds(sp));
                    }
                } else if matches!(name.as_str(), "AsyncSequence" | "AsyncIteratorProtocol") && !self.ix.types.contains(name) && !self.ix.protocols.contains_key(name) {
                    // the runtime traits (docs/DESIGN.md, "Concurrency" §1.6); conformances get
                    // forwarding impls (`stream.rs`)
                    self.async_sequence_bound = true;
                    let path = self.rb.global_path(&["rustyswift_rt", name], sp);
                    out.push(self.rb.trait_bound(path, false));
                } else if name == "AnyObject" && !self.ix.types.contains(name) {
                    // `T: AnyObject`: a class reference
                    let path = self.rb.global_path(&["rustyswift_rt", "AnyObject"], sp);
                    out.push(self.rb.trait_bound(path, false));
                } else if self.is_dispatch_class(name) && !self.is_generic_name(name) {
                    // `T: Animal`, a class with subclasses: its dispatch trait, which a reference
                    // to an `Animal` or a subclass implements (`hier.rs`, `hier_rc_blanket`);
                    // `T: Box<Int>`: `Box__Class<i64>`
                    if segs[0].generic_args.is_empty() && self.ix.hierarchy.generics.contains_key(name) {
                        self.err(p.span, format!("reference to generic type '{name}' requires arguments in <...>"));
                    } else {
                        let args: ThinVec<Box<r::Ty>> = segs[0].generic_args.iter().map(|a| self.ty(a, TyPos::Other)).collect();
                        let args = if args.is_empty() { None } else { Some(args) };
                        let path = self.rb.path_from_segments(thin_vec::thin_vec![self.rb.segment(&format!("{name}__Class"), sp, args)], sp);
                        out.push(self.rb.trait_bound(path, false));
                        // (and its metatype: `V.wheels`, `t.init()` with `t: V.Type`, `meta.rs`)
                        if self.has_meta_of(name) {
                            out.push(self.rb.trait_bound(self.rb.path(&[&format!("{name}__MetaOf")], sp), false));
                        }
                    }
                } else if self.is_class(name) && !self.is_generic_name(name) && !self.ix.protocols.contains_key(name) {
                    self.err(p.span, format!("a generic constraint to '{name}', a class without subclasses, is not supported in rustyswift; use the type '{name}' itself"));
                } else if name == "AnyObject" || name == "Any" {
                    self.err(p.span, format!("`{name}` has no rustyswift equivalent"));
                } else if !segs[0].generic_args.is_empty()
                    && let Some(primary) = self.ix.protocols.get(name).map(|i| i.primary.clone())
                {
                    // `P<Int>` with `protocol P<Element>` → `P<Element = i64>`
                    if primary.len() != segs[0].generic_args.len() {
                        self.err(p.span, format!("protocol `{name}` has {} primary associated types, but {} were given", primary.len(), segs[0].generic_args.len()));
                    }
                    let eqs: Vec<(String, Box<r::Ty>)> = primary.iter().zip(&segs[0].generic_args).map(|(n, t)| (n.clone(), self.ty(t, TyPos::Other))).collect();
                    let seg = self.rb.segment_with_constraints(name, self.sp(segs[0].name.span), ThinVec::new(), eqs);
                    let path = self.rb.path_from_segments(thin_vec::thin_vec![seg], sp);
                    out.push(self.rb.trait_bound(path, false));
                } else {
                    let path = self.type_path(segs, sp);
                    out.push(self.rb.trait_bound(path, false));
                }
            }
            TypeKind::Path(segs) => {
                let path = self.type_path(segs, sp);
                out.push(self.rb.trait_bound(path, false));
            }
            TypeKind::Function { params, effects, ret } => {
                let inputs: ThinVec<_> = params.iter().map(|t| self.ty(t, TyPos::Other)).collect();
                let ret_ty = self.ty(ret, TyPos::Other);
                let ret_ty = if effects.throws.is_some() { self.result_ty(ret_ty, effects, sp) } else { ret_ty };
                let path = self.rb.fn_trait_path("Fn", inputs, Some(ret_ty), sp);
                out.push(self.rb.trait_bound(path, false));
            }
            _ => self.err(p.span, "expected a protocol name in this constraint"),
        }
    }

    /// Does the constraint name a trait of a Rust crate (`std.fmt.Debug`, `io.BufRead` after
    /// `import std.io`, `BufRead` after `import std.io.BufRead`), rather than a Swift protocol?
    fn is_rust_trait_bound(&self, t: &Type) -> bool {
        match &t.kind {
            TypeKind::Composition(ps) => ps.iter().any(|p| self.is_rust_trait_bound(p)),
            _ => self.is_rust_path_type(t),
        }
    }

    /// Does `t` name an item of a Rust crate by its path (`std.process.Output`, `fs.File` after
    /// `import std.fs`, `Output` after `import std.process.Output`)?
    pub(super) fn is_rust_path_type(&self, t: &Type) -> bool {
        let TypeKind::Path(segs) = &t.kind else { return false };
        let head = &segs[0].name.name;
        if self.ix.protocols.contains_key(head) || self.ix.types.contains(head) || self.is_generic_name(head) {
            return false;
        }
        if segs.len() == 1 {
            self.ix.imported_items.contains(head) && !self.ix.external.contains(head)
        } else {
            matches!(head.as_str(), "std" | "core" | "alloc") || self.ix.imported_modules.contains_key(head)
        }
    }

    pub fn generics(&mut self, g: &Generics, extra_preds: Vec<&Requirement>) -> r::Generics {
        let sp = self.sp(g.span);
        let params: ThinVec<_> = g
            .params
            .iter()
            .map(|p| {
                let mut b = self.bounds(&p.bounds);
                // Swift generic parameters are implicitly `Copyable`; rustyswift's copy is `Clone`.
                // They are also `'static`: a Swift value never borrows, and a class object
                // (`Rc<C<T>>`) or a shared closure requires it, so a generic struct can hold a
                // `Node<T>?` (#293). `T: ~Copyable` drops the `Clone`, and `T: ~Escapable` the
                // `'static`, as Swift's suppressed conformances do: the standard library's
                // `swap<T: ~Copyable & ~Escapable>` takes any Rust type, references too
                // (docs/design/proposals/stdlib-in-rustyswift.md §5.6)
                let suppressed = |name: &str| {
                    p.bounds.iter().any(|t| matches!(&t.kind, TypeKind::Suppressed(inner) if crate::index::type_head_name(inner).as_deref() == Some(name)))
                };
                let psp = self.sp(p.name.span);
                // a parameter constrained by a Rust trait (`R: io.BufRead`, `W: std.fmt.Write`)
                // stands for Rust types, which are rarely `Clone` (a reader, a lock, a file): it
                // is not implicitly copyable; `& std.clone.Clone` asks for it
                if !suppressed("Copyable") && !p.bounds.iter().any(|t| self.is_rust_trait_bound(t)) {
                    let clone = self.rb.global_path(&["std", "clone", "Clone"], psp);
                    b.push(self.rb.trait_bound(clone, false));
                }
                if !suppressed("Escapable") {
                    b.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, psp) }));
                }
                let id = self.ident(&p.name);
                self.rb.generic_param(id, b)
            })
            .collect();
        let mut preds = ThinVec::new();
        for req in g.where_clause.iter().chain(extra_preds) {
            self.requirement(req, &mut preds);
        }
        self.rb.generics(params, preds, sp)
    }

    /// `T.X == U` where `X` is an associated type of a protocol `T` is constrained to.
    fn assoc_same_type(&mut self, a: &Type, b: &Type) -> Option<r::WherePredicate> {
        let TypeKind::Path(segs) = &a.kind else { return None };
        // `extension Container where Item == Int`: a bare associated type is `Self.Item` (#304)
        let self_seg;
        let (t, x) = match segs.as_slice() {
            [t, x] => (t, x),
            [x] if let Some(owner) = self.self_type_name()
                && self.ix.protocols.contains_key(&owner)
                && self.ix.owners_for(&owner).iter().any(|p| self.ix.protocols.get(p).is_some_and(|i| i.assoc_types.contains(&x.name.name))) =>
            {
                self_seg = PathSegment { name: Ident { name: "Self".into(), span: x.name.span }, generic_args: vec![] };
                (&self_seg, x)
            }
            _ => return None,
        };
        if !t.generic_args.is_empty() || !x.generic_args.is_empty() {
            return None;
        }
        let protos = if t.name.name == "Self"
            && let Some(owner) = self.self_type_name()
            && self.ix.protocols.contains_key(&owner)
        {
            self.ix.owners_for(&owner)
        } else {
            self.generic_protocols(&t.name.name)
        };
        let sp = self.sp(a.span);
        let x = x.name.name.as_str();
        let trait_path = protos.iter().find_map(|p| {
            if let Some(info) = self.ix.protocols.get(p) {
                return info.assoc_types.contains(x).then(|| self.rb.path(&[p.as_str()], sp));
            }
            // a numeric protocol the core declares (`where T.Stride == Int` with `T: Strideable`,
            // or `T: BinaryInteger`, which refines it): the core's trait that declares `x`
            if super::is_core_numeric_protocol(p)
                && let Some(c) = self.ix.core.as_deref()
                && let Some(o) = c.owners_for(p).into_iter().find(|o| super::is_core_numeric_protocol(o) && c.protocols.get(o).is_some_and(|i| i.assoc_types.contains(x)))
            {
                return Some(self.numeric_trait_path(&o, sp));
            }
            match (p.as_str(), x) {
                ("AsyncSequence" | "AsyncIteratorProtocol", "Element") if !self.ix.types.contains(p) => Some(self.rb.global_path(&["rustyswift_rt", p], sp)),
                ("Sequence", "Element") => Some(self.rb.global_path(&["rustyswift_rt", "Sequence"], sp)),
                (p, "Element" | "Index") if super::is_collection_protocol(p) => Some(self.rb.global_path(&["rustyswift_rt", "Collection"], sp)),
                _ => None,
            }
        })?;
        let mut trait_path = trait_path;
        let rhs = self.ty(b, TyPos::Other);
        let n = trait_path.segments.len();
        let last = trait_path.segments[n - 1].ident.name.to_ident_string();
        trait_path.segments[n - 1] = self.rb.segment_with_constraints(&last, sp, ThinVec::new(), vec![(x.to_string(), rhs)]);
        let ty = self.rb.ty_name(&t.name.name, self.sp(t.name.span));
        Some(self.rb.where_bound(ty, thin_vec::thin_vec![self.rb.trait_bound(trait_path, false)], sp))
    }

    pub fn requirement(&mut self, req: &Requirement, preds: &mut ThinVec<r::WherePredicate>) {
        match req {
            Requirement::Conforms(t, ps) => {
                let sp = self.sp(t.span);
                let ty = self.ty(t, TyPos::Other);
                let b = self.bounds(ps);
                preds.push(self.rb.where_bound(ty, b, sp));
            }
            Requirement::SameType(a, b) => {
                // `S.Element == Int` with `S: AsyncSequence` (or a crate protocol with that
                // associated type): `S: ::rustyswift_rt::AsyncSequence<Element = i64>`
                // `T == S.Element` is the same requirement written the other way round (#296);
                // `A.Element == B.Element` binds A's to B's: `A: Sequence<Element = B::Element>`
                if let Some(pred) = self.assoc_same_type(a, b).or_else(|| self.assoc_same_type(b, a)) {
                    preds.push(pred);
                    return;
                }
                // a function's own parameters were replaced before lowering (`same_type.rs`)
                self.err(
                    a.span,
                    "this same-type requirement is not supported yet: write it on a generic parameter (`where T == U`, `extension Array where Element == Int`) or on an associated type (`where S.Element == T`)",
                );
            }
        }
    }
}
