//! Local type environment: a best-effort, *partial* view of the Swift types of expressions.
//!
//! This is not type inference. It knows what the source states (annotations, parameter,
//! field and return types from the index, literal kinds) and propagates it through simple
//! expressions. When it does not know, it says `None`, and lowering falls back to the
//! name-based rules (or leaves the choice to rustc). It drives two things:
//! - integer literal typing (`5` is `Int` unless the context is a different numeric type);
//! - member resolution (field vs method, which method, whether it throws, `.none`).

use crate::fx::HashMap;

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;
use super::expr::{TypeRef, match_args};
use super::ty::builtin_type;
use crate::index::{FuncInfo, Index, MemberKind, named_type};

/// What a member access or method call is resolved against.
#[derive(Clone, Debug, PartialEq)]
pub enum Recv {
    /// a struct or enum declared in this crate
    Crate(String),
    /// a Swift builtin type (`Array`, `String`, `Int`, `Dictionary`, `Optional`, …)
    Builtin(String),
    /// not known, a generic parameter, or a protocol/existential
    Unknown,
}

/// The expected-type marker meaning "rustc knows the type here, we don't": an integer literal
/// lowered against it stays unsuffixed so rustc infers it from its sibling.
/// Rust methods that return an iterator (`s.split_whitespace()`, `map.keys()`): Swift's `map`,
/// `filter` on their result are the runtime's eager ones, which return an Array (#427).
const RUST_ITERATOR_METHODS: &[&str] = &[
    "iter", "into_iter", "iter_mut", "chars", "bytes", "char_indices", "lines", "split_whitespace", "split_ascii_whitespace",
    "split", "split_terminator", "rsplit", "splitn", "rsplitn", "matches", "keys", "values", "values_mut", "drain", "args", "vars",
    "read_dir", "windows", "chunks", "rev", "skip", "take", "step_by", "enumerate", "zip", "chain", "peekable", "copied",
    "cloned", "incoming", "components", "ancestors",
];

pub fn infer_ty() -> Type {
    Type { kind: TypeKind::Infer, span: Span::DUMMY }
}

/// The lowering recurses once per level of an expression tree (`expr_with`, `type_of`). The
/// parser bounds nesting (`MAX_DEPTH`) and chain length (`MAX_CHAIN`) separately, but a chain
/// nested in a chain nested in … can still be deeper than the compiler thread's stack allows:
/// past `MAX_EXPR_DEPTH` levels the lowering reports "expression is too complex" instead of
/// overflowing (issue #84).
pub const MAX_EXPR_DEPTH: u32 = 6000;

#[derive(Default)]
pub struct DepthGuard {
    pub expr: u32,
    pub ty: std::cell::Cell<u32>,
    pub reported: bool,
}

/// Memoized `type_of` results of one function context, see `Lcx::type_of`.
pub type TyCache = std::cell::RefCell<HashMap<TyKey, Option<Type>>>;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct TyKey {
    addr: usize,
    span: Span,
    kind: std::mem::Discriminant<ExprKind>,
    env: [usize; 5],
}

pub fn is_infer(t: Option<&Type>) -> bool {
    matches!(t, Some(Type { kind: TypeKind::Infer, .. }))
}

fn mk(kind: TypeKind) -> Type {
    Type { kind, span: Span::DUMMY }
}

/// Swift numeric type name → Rust primitive.
pub fn numeric_rust(name: &str) -> Option<&'static str> {
    Some(match name {
        "Int" | "Int64" => "i64",
        "Int8" => "i8",
        "Int16" => "i16",
        "Int32" => "i32",
        "UInt" => "usize",
        "UInt64" => "u64",
        "UInt8" => "u8",
        "UInt16" => "u16",
        "UInt32" => "u32",
        "Double" | "Float64" => "f64",
        "Float" | "Float32" => "f32",
        _ => return None,
    })
}

/// An integer/float literal, or arithmetic made only of them (`1 << 31`, `-(2 * 3)`).
///
/// Iterative (an explicit work list) so a long `1 + 1 + …` chain neither overflows the stack
/// nor costs more than one walk; right operands are looked at first, so `x + 1 + 1 + …` and
/// `"a" + "a" + …` stop at the first non-literal leaf they meet (issues #84, #85).
pub fn is_literalish(e: &Expr) -> bool {
    let mut work = vec![e];
    while let Some(e) = work.pop() {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) => {}
            ExprKind::Paren(i) | ExprKind::Unary(UnOp::Neg | UnOp::Plus | UnOp::BitNot, i) => work.push(i),
            ExprKind::Binary(op, l, r) if is_arith(*op) => {
                work.push(l);
                work.push(r);
            }
            _ => return false,
        }
    }
    true
}

/// Does a literal-only expression contain a float literal (so the whole group is `Double`)?
pub fn has_float_literal(e: &Expr) -> bool {
    let mut work = vec![e];
    while let Some(e) = work.pop() {
        match &e.kind {
            ExprKind::Float(_) => return true,
            ExprKind::Paren(i) | ExprKind::Unary(_, i) => work.push(i),
            ExprKind::Binary(op, l, r) if is_arith(*op) => {
                work.push(l);
                work.push(r);
            }
            _ => {}
        }
    }
    false
}

pub fn is_arith(op: BinOp) -> bool {
    matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::BitAnd | BinOp::BitOr | BinOp::BitXor)
}

pub fn is_shift(op: BinOp) -> bool {
    matches!(op, BinOp::Shl | BinOp::Shr)
}

pub fn is_comparison(op: BinOp) -> bool {
    matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge)
}

/// Replace type parameters by name (`T` → `Int`), and `Self` by `self_ty`.
/// The type of `xs.lazy`, as the lowering's types see it (`LazySequence<E>`).
pub(crate) fn lazy_sequence(e: Type) -> Type {
    Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "LazySequence".into(), span: Span::DUMMY }, generic_args: vec![e] }]), span: Span::DUMMY }
}

/// The element of a `LazySequence<E>` (`lazy_sequence`).
pub(crate) fn lazy_elem(t: &Type) -> Option<Type> {
    match &t.kind {
        TypeKind::Path(segs) if let [seg] = segs.as_slice() && seg.name.name == "LazySequence" && let [e] = seg.generic_args.as_slice() => Some(e.clone()),
        _ => None,
    }
}

pub(crate) fn subst(t: &Type, map: &HashMap<String, Type>, self_ty: Option<&Type>) -> Type {
    let go = |t: &Type| Box::new(subst(t, map, self_ty));
    match &t.kind {
        TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && map.contains_key(&segs[0].name.name) => {
            map[&segs[0].name.name].clone()
        }
        // `Base.Element` with `Base` replaced: the associated type of the replacement is not
        // known here, so it is inferred
        TypeKind::Path(segs)
            if segs.len() > 1
                && segs[0].generic_args.is_empty()
                && map.get(&segs[0].name.name).is_some_and(|r| !matches!(&r.kind, TypeKind::Path(rs) if rs.len() == 1 && rs[0].name.name == segs[0].name.name)) =>
        {
            mk(TypeKind::Infer)
        }
        TypeKind::Path(segs) => mk(TypeKind::Path(
            segs.iter()
                .map(|s| PathSegment { name: s.name.clone(), generic_args: s.generic_args.iter().map(|a| subst(a, map, self_ty)).collect() })
                .collect(),
        )),
        TypeKind::SelfType => self_ty.cloned().unwrap_or_else(|| t.clone()),
        TypeKind::Array(e) => mk(TypeKind::Array(go(e))),
        TypeKind::Optional(e) => mk(TypeKind::Optional(go(e))),
        TypeKind::Dictionary(k, v) => mk(TypeKind::Dictionary(go(k), go(v))),
        TypeKind::Tuple(ts, ls) => mk(TypeKind::Tuple(ts.iter().map(|t| subst(t, map, self_ty)).collect(), ls.clone())),
        TypeKind::Function { params, effects, ret } => mk(TypeKind::Function {
            params: params.iter().map(|t| subst(t, map, self_ty)).collect(),
            effects: effects.clone(),
            ret: go(ret),
        }),
        _ => t.clone(),
    }
}

/// Does `t` mention any of `names` (a callee's own generic parameters)?
pub(super) fn mentions(t: &Type, names: &[String]) -> bool {
    match &t.kind {
        TypeKind::Path(segs) => segs.iter().any(|s| names.contains(&s.name.name) || s.generic_args.iter().any(|a| mentions(a, names))),
        TypeKind::Array(e) | TypeKind::Optional(e) => mentions(e, names),
        TypeKind::Dictionary(k, v) => mentions(k, names) || mentions(v, names),
        TypeKind::Tuple(ts, _) => ts.iter().any(|t| mentions(t, names)),
        TypeKind::Function { params, ret, .. } => params.iter().any(|t| mentions(t, names)) || mentions(ret, names),
        TypeKind::Some(_) | TypeKind::Any(_) | TypeKind::Composition(_) | TypeKind::Infer => true,
        _ => false,
    }
}

/// Does `t` name any of `names`, looking into existentials (`any P<T>`) rather than assuming
/// they might: an opaque `some P` or an unknown type still might.
pub(super) fn names_any(t: &Type, names: &[String]) -> bool {
    match &t.kind {
        TypeKind::Path(segs) => segs.iter().any(|s| names.contains(&s.name.name) || s.generic_args.iter().any(|a| names_any(a, names))),
        TypeKind::Array(e) | TypeKind::Optional(e) => names_any(e, names),
        TypeKind::Dictionary(k, v) => names_any(k, names) || names_any(v, names),
        TypeKind::Tuple(ts, _) => ts.iter().any(|t| names_any(t, names)),
        TypeKind::Function { params, ret, .. } => params.iter().any(|t| names_any(t, names)) || names_any(ret, names),
        TypeKind::Any(ps) | TypeKind::Composition(ps) => ps.iter().any(|t| names_any(t, names)),
        TypeKind::Some(_) | TypeKind::Infer => true,
        _ => false,
    }
}

fn single_name(t: &Type) -> Option<(&str, &[Type])> {
    match &t.kind {
        TypeKind::Path(segs) if segs.len() == 1 => Some((segs[0].name.name.as_str(), &segs[0].generic_args)),
        _ => None,
    }
}

impl<'a> Lcx<'a> {
    // ───────────────────────────────────────────── types

    /// Canonical spelling: aliases resolved, `Array<T>` → `[T]`, `Optional<T>` → `T?`,
    /// `Dictionary<K, V>` → `[K: V]`, `Self` → the enclosing type.
    pub fn norm_ty(&self, t: &Type) -> Type {
        self.norm_depth(t, 0)
    }

    /// (borrowed when `t` is already canonical, as most types are: normalizing is on the hot
    /// path of type inference, and copying every type it looked at was a tenth of lowering)
    pub fn norm_cow<'t>(&self, t: &'t Type) -> std::borrow::Cow<'t, Type> {
        if self.is_normal(t, 0) { std::borrow::Cow::Borrowed(t) } else { std::borrow::Cow::Owned(self.norm_depth(t, 0)) }
    }

    /// `any Sequence<T>` is an `AnySequence<T>`; `any Collection<T>` (or a refinement of it) holds
    /// a copy of the elements, an Array `[T]`; `any IteratorProtocol<T>` is an `AnyIterator<T>`.
    /// Without `<T>`, the elements are `Any`.
    pub fn erased_std_sequence(&self, t: &Type) -> Option<Type> {
        let TypeKind::Any(ps) = &t.kind else { return None };
        let [p] = ps.as_slice() else { return None };
        let TypeKind::Path(segs) = &p.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let n = seg.name.name.as_str();
        if self.ix.protocols.contains_key(n) || self.ix.types.contains(n) {
            return None;
        }
        // (`any Sequence` without its element: of `Any`, as Swift erases it)
        let any_el;
        let el = match seg.generic_args.as_slice() {
            [el] => el,
            [] if n == "Sequence" || n == "IteratorProtocol" || super::is_collection_protocol(n) => {
                any_el = named_type("Any");
                &any_el
            }
            _ => return None,
        };
        if n == "IteratorProtocol" {
            let span = t.span;
            return Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "AnyIterator".into(), span }, generic_args: vec![el.clone()] }]), span });
        }
        if n == "Sequence" {
            let span = t.span;
            return Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "AnySequence".into(), span }, generic_args: vec![el.clone()] }]), span });
        }
        (super::is_collection_protocol(n) && n != "MutableCollection" && n != "RangeReplaceableCollection").then(|| Type { kind: TypeKind::Array(Box::new(el.clone())), span: t.span })
    }

    /// Whether `norm_depth(t, depth)` would return `t` unchanged (`false` when unsure).
    fn is_normal(&self, t: &Type, depth: u32) -> bool {
        match &t.kind {
            TypeKind::Any(_) if self.erased_std_sequence(t).is_some() => false,
            TypeKind::Path(segs) if segs.len() == 1 && depth < 16 => {
                let (n, ga) = (&segs[0].name.name, &segs[0].generic_args);
                if self.ix.alias_targets.contains_key(n) || self.ix.generic_aliases.contains_key(n) {
                    return false;
                }
                if self.ix.types.contains(n) || self.is_generic_name(n) {
                    return true;
                }
                !matches!(
                    (n.as_str(), ga.len()),
                    ("Array" | "ArraySlice" | "ContiguousArray" | "Optional", 1) | ("Dictionary", 2) | ("Array" | "Dictionary" | "Optional" | "Error", 0)
                )
            }
            TypeKind::SelfType => false,
            TypeKind::Array(e) | TypeKind::Optional(e) => self.is_normal(e, depth + 1),
            TypeKind::Dictionary(k, v) => self.is_normal(k, depth + 1) && self.is_normal(v, depth + 1),
            TypeKind::Tuple(ts, _) if depth < 16 => ts.iter().all(|x| self.is_normal(x, depth + 1)),
            TypeKind::Path(segs) if scalar_view(segs) => false,
            TypeKind::Path(_) if depth < 16 => self.same_type_of(t).is_none(),
            _ => true,
        }
    }

    fn norm_depth(&self, t: &Type, depth: u32) -> Type {
        let go = |t: &Type| Box::new(self.norm_depth(t, depth + 1));
        if depth < 16
            && let Some(x) = self.erased_std_sequence(t)
        {
            return self.norm_depth(&x, depth + 1);
        }
        match &t.kind {
            // `String.UnicodeScalarView`: an Array of scalars (as `ty` lowers it)
            TypeKind::Path(segs) if scalar_view(segs) => {
                Type { kind: TypeKind::Array(Box::new(named_type("UnicodeScalar"))), span: t.span }
            }
            TypeKind::Path(segs) if segs.len() == 1 && depth < 16 => {
                let (n, ga) = (&segs[0].name.name, &segs[0].generic_args);
                if let Some(target) = self.ix.alias_targets.get(n) {
                    return self.norm_depth(target, depth + 1);
                }
                // `Comparator<Int>` with `typealias Comparator<T> = (T, T) -> Bool`
                if let Some((ps, target)) = self.ix.generic_aliases.get(n)
                    && ps.len() == ga.len()
                {
                    let map: HashMap<String, Type> = ps.iter().cloned().zip(ga.iter().cloned()).collect();
                    return self.norm_depth(&subst(target, &map, None), depth + 1);
                }
                if self.ix.types.contains(n) || self.is_generic_name(n) {
                    return t.clone();
                }
                match (n.as_str(), ga.len()) {
                    // a slice has the Array API (the runtime's `ArraySlice` derefs to `Vec`)
                    ("Array" | "ArraySlice" | "ContiguousArray", 1) => mk(TypeKind::Array(go(&ga[0]))),
                    ("Optional", 1) => mk(TypeKind::Optional(go(&ga[0]))),
                    ("Dictionary", 2) => mk(TypeKind::Dictionary(go(&ga[0]), go(&ga[1]))),
                    // the bare name inside its own extension (`extension Array { … -> Array }`)
                    ("Array", 0) if self.self_type_name().as_deref() == Some("Array") => mk(TypeKind::Array(Box::new(named_type("Element")))),
                    ("Dictionary", 0) if self.self_type_name().as_deref() == Some("Dictionary") => {
                        mk(TypeKind::Dictionary(Box::new(named_type("Key")), Box::new(named_type("Value"))))
                    }
                    ("Optional", 0) if self.self_type_name().as_deref() == Some("Optional") => mk(TypeKind::Optional(Box::new(named_type("Wrapped")))),
                    // `Error` as a type is the existential `any Error`, so a concrete error is
                    // boxed where one is expected (`let e: Error? = E.a`, `[Error]`) (#271)
                    ("Error", 0) => Type { kind: TypeKind::Any(vec![t.clone()]), span: t.span },
                    _ => t.clone(),
                }
            }
            TypeKind::SelfType => match self.self_type_name() {
                Some(n) => named_type(&n),
                None => t.clone(),
            },
            TypeKind::Array(e) => mk(TypeKind::Array(go(e))),
            TypeKind::Optional(e) => mk(TypeKind::Optional(go(e))),
            TypeKind::Dictionary(k, v) => mk(TypeKind::Dictionary(go(k), go(v))),
            // `[(String, Rule)]` with `typealias Rule = (Int) -> Int` holds closures (#207)
            TypeKind::Tuple(ts, ls) if depth < 16 => mk(TypeKind::Tuple(ts.iter().map(|x| *go(x)).collect(), ls.clone())),
            // `R.Model` under `where R.Model == User`
            TypeKind::Path(_) if depth < 16 && let Some(to) = self.same_type_of(t) => self.norm_depth(&to, depth + 1),
            _ => t.clone(),
        }
    }

    /// The type a generic parameter's associated type is the same as, by a `where` clause in
    /// scope (`R.Model` under `where R.Model == User`).
    fn same_type_of(&self, t: &Type) -> Option<Type> {
        let TypeKind::Path(segs) = &t.kind else { return None };
        if segs.len() != 2 || segs.iter().any(|s| !s.generic_args.is_empty()) || !self.is_generic_name(&segs[0].name.name) {
            return None;
        }
        fn names(x: &Type) -> Option<Vec<&str>> {
            match &x.kind {
                TypeKind::Path(ss) if ss.iter().all(|s| s.generic_args.is_empty()) => Some(ss.iter().map(|s| s.name.name.as_str()).collect()),
                _ => None,
            }
        }
        let want: Vec<&str> = segs.iter().map(|s| s.name.name.as_str()).collect();
        let mut depths: Vec<&usize> = self.generic_decls.keys().collect();
        depths.sort_unstable_by(|a, b| b.cmp(a));
        depths.into_iter().flat_map(|d| self.generic_decls[d].where_clause.iter()).find_map(|r| match r {
            Requirement::SameType(a, b) if names(a).as_deref() == Some(want.as_slice()) && names(b).as_deref() != Some(want.as_slice()) => Some(b.clone()),
            Requirement::SameType(a, b) if names(b).as_deref() == Some(want.as_slice()) && names(a).as_deref() != Some(want.as_slice()) => Some(a.clone()),
            _ => None,
        })
    }

    /// The Rust primitive for a (normalized) Swift numeric type.
    pub fn numeric_of(&self, t: &Type) -> Option<&'static str> {
        let t = self.norm_cow(t);
        let (n, ga) = single_name(&t)?;
        if !ga.is_empty() || self.ix.types.contains(n) || self.is_generic_name(n) {
            return None;
        }
        numeric_rust(n)
    }

    pub fn is_type_named(&self, t: &Type, name: &str) -> bool {
        let t = self.norm_ty(t);
        single_name(&t).is_some_and(|(n, ga)| n == name && ga.is_empty() && !self.ix.types.contains(n))
    }

    /// What a value of type `t` resolves its members against.
    pub fn recv_of(&self, t: &Type) -> Recv {
        let t = self.norm_ty(t);
        match &t.kind {
            TypeKind::Array(_) => Recv::Builtin("Array".into()),
            TypeKind::Dictionary(..) => Recv::Builtin("Dictionary".into()),
            TypeKind::Optional(_) => Recv::Builtin("Optional".into()),
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = &segs[0].name.name;
                if self.is_generic_name(n) {
                    Recv::Unknown
                } else if self.ix.structs.contains_key(n) || self.ix.enums.contains_key(n) || super::is_runtime_slice(self.ix, n) {
                    Recv::Crate(n.clone())
                } else if !self.ix.types.contains(n) && builtin_type(n).is_some() {
                    Recv::Builtin(n.clone())
                } else {
                    Recv::Unknown
                }
            }
            _ => Recv::Unknown,
        }
    }

    // ───────────────────────────────────────────── environment

    /// Known type of a local, parameter, or implicit-`self` member.
    pub fn var_type(&self, name: &str) -> Option<Type> {
        if let Some(t) = self.ty_overlay.borrow().iter().rev().find_map(|m| m.get(name).cloned()) {
            return Some(t);
        }
        let f = self.fns.last()?;
        if let Some(t) = f.vars.get(name) {
            return Some(t.clone());
        }
        if self.is_global(name) && self.implicit_member(name).is_none() {
            return self.globals.get(name).cloned();
        }
        if self.implicit_member(name).is_none()
            && let Some(p) = self.global_cell(name)
        {
            return p.ty.clone();
        }
        match self.implicit_member(name)? {
            MemberKind::Field | MemberKind::Computed | MemberKind::StaticVar => {
                let owner = named_type(&self.self_type_name()?);
                self.member_type(&owner, name)
            }
            _ => None,
        }
    }

    /// Record (or forget) the type of a newly bound name.
    pub fn bind_var(&mut self, name: &str, ty: Option<Type>) {
        self.ty_cache_clear();
        if let Some(f) = self.fns.last_mut() {
            f.gen_counter += 1;
            f.binding_gen.insert(name.to_string(), f.gen_counter);
            f.boxed_vars.remove(name);
            f.box_fns.remove(name);
            f.ref_binds.remove(name);
            match ty {
                Some(t) if !matches!(t.kind, TypeKind::Infer) => {
                    f.vars.insert(name.to_string(), t);
                }
                _ => {
                    f.vars.remove(name);
                }
            }
        }
    }

    /// Record types for the names an irrefutable pattern binds, given the value's type.
    pub fn bind_pattern(&mut self, p: &Pattern, ty: Option<&Type>) {
        let ty = ty.map(|t| self.norm_ty(t));
        match &p.kind {
            PatternKind::Ident(id) => self.bind_var(&id.name, ty),
            PatternKind::Binding { inner, .. } => self.bind_pattern(inner, ty.as_ref()),
            PatternKind::Typed(inner, t) => self.bind_pattern(inner, Some(t)),
            PatternKind::Tuple(ps) => {
                let tys: Vec<Option<&Type>> = match ty.as_ref().map(|t| &t.kind) {
                    Some(TypeKind::Tuple(ts, _)) if ts.len() == ps.len() => ts.iter().map(Some).collect(),
                    _ => vec![None; ps.len()],
                };
                for (p, t) in ps.iter().zip(tys) {
                    self.bind_pattern(p, t);
                }
            }
            _ => {}
        }
    }

    pub fn scope_save(&self) -> ScopeSave {
        self.fns.last().map(|f| ScopeSave { vars: f.vars.clone(), ref_captures: f.ref_captures.clone(), binding_gen: f.binding_gen.clone(), lifted_fns: f.lifted_fns.clone(), deref_names: f.deref_names.clone(), ref_binds: f.ref_binds.clone(), boxed_vars: f.boxed_vars.clone(), box_fns: f.box_fns.clone(), local_fn_params: f.local_fn_params.clone(), nested_outer_generics: f.nested_outer_generics.clone() }).unwrap_or_default()
    }

    /// Leaving a scope: its variable types go, and a `[weak x]` capture that an `if let x`
    /// inside it shadowed is the weak reference again (#176).
    pub fn scope_restore(&mut self, saved: ScopeSave) {
        self.ty_cache_clear();
        if let Some(f) = self.fns.last_mut() {
            f.vars = saved.vars;
            f.ref_captures = saved.ref_captures;
            f.binding_gen = saved.binding_gen;
            f.lifted_fns = saved.lifted_fns;
            f.deref_names.extend(saved.deref_names);
            f.ref_binds = saved.ref_binds;
            f.boxed_vars = saved.boxed_vars;
            f.box_fns = saved.box_fns;
            f.local_fn_params = saved.local_fn_params;
            f.nested_outer_generics = saved.nested_outer_generics;
        }
    }

    /// Parameter types as an initial environment.
    pub fn param_env(&self, ps: &[Param]) -> HashMap<String, Type> {
        ps.iter().filter_map(|p| Some((p.name.as_ref()?.name.clone(), self.norm_ty(&p.ty)))).collect()
    }

    /// Element type of a `for … in seq`.
    pub fn elem_type(&self, seq: &Expr) -> Option<Type> {
        // `for (k, v) in map.iter()` over a std collection (`rust_types.rs`)
        if let Some(t) = self.rust_elem_type(seq) {
            return Some(t);
        }
        match &seq.kind {
            ExprKind::Range(lo, hi, _) => {
                let ends: Vec<&Expr> = lo.iter().chain(hi.iter()).map(|b| &**b).collect();
                self.range_bound_type(&ends)
            }
            ExprKind::Binary(BinOp::RangeHalfOpen | BinOp::RangeClosed, l, r) => self.range_bound_type(&[&**l, &**r]),
            ExprKind::Paren(i) => self.elem_type(i),
            ExprKind::Ownership(_, i) => self.elem_type(i),
            ExprKind::Member(b, n) if n.name == "indices" && self.type_of(b).is_some() => Some(named_type("Int")),
            // `zip(a, b)`: pairs of their elements
            ExprKind::Call(f, args) if matches!(&f.kind, ExprKind::Ident(id, _) if id.name == "zip") && !self.ix.funcs_by_base.contains_key("zip") && args.len() == 2 && args.iter().all(|a| a.label.is_none()) => {
                let (a, b) = (self.elem_type(&args[0].value)?, self.elem_type(&args[1].value)?);
                Some(Type { kind: TypeKind::Tuple(vec![a, b], vec![None, None]), span: seq.span })
            }
            _ => {
                let t = self.norm_ty(&self.type_of(seq)?);
                match t.kind {
                    TypeKind::Array(e) => Some(*e),
                    _ if self.is_type_named(&t, "String") => Some(named_type("Character")),
                    TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == "Set" && segs[0].generic_args.len() == 1 => Some(segs[0].generic_args[0].clone()),
                    // `for (k, v) in d`: `(key: K, value: V)`
                    TypeKind::Dictionary(k, v) => Some(mk(TypeKind::Tuple(vec![*k, *v], vec![Some("key".into()), Some("value".into())]))),
                    // `for x in s` with `S: Sequence` (or a collection protocol): `S.Element` (#384)
                    // (or the program's own collection: `for stock in floor`)
                    _ => self.generic_seq_elem(&t).or_else(|| self.user_seq_elem(&t)),
                }
            }
        }
    }

    fn range_bound_type(&self, ends: &[&Expr]) -> Option<Type> {
        ends.iter().filter(|e| !is_literalish(e)).find_map(|e| self.type_of(e)).or_else(|| {
            if ends.iter().all(|e| is_literalish(e)) { Some(named_type("Int")) } else { None }
        })
    }

    // ───────────────────────────────────────────── expressions

    /// Best-effort Swift type of an expression; `None` when not known.
    ///
    /// Memoized per function context (`FnCtx::ty_cache`): lowering asks for the type of the
    /// same node at every level of a chain, and `type_of` itself recurses into operands, so
    /// without the cache `x[0][0]…` is exponential and `a + b + …` cubic (issue #85).
    /// Does the program's `extension Substring` declare a member another text type's extension
    /// declares too (`super::text_ext_owners`)? Then a substring is typed `Substring`, not `String`.
    pub fn substring_members(&self) -> bool {
        self.ix.text_ext_members.iter().any(|(o, k)| o == "Substring" && super::text_ext_owners(self.ix, "", k).len() > 1)
    }

    pub fn type_of(&self, e: &Expr) -> Option<Type> {
        // a global cell as the marker member `__tsG.x` (#220)
        if let ExprKind::Member(b, n) = &e.kind
            && super::globals::is_cell_marker(b)
        {
            return self.global_cells.get(&n.name).and_then(|p| p.ty.clone());
        }
        if let ExprKind::Member(b, n) = &e.kind
            && super::boxes::is_box_marker(b)
        {
            return self.boxed_var(&n.name).cloned().flatten();
        }
        let Some(key) = self.ty_cache_key(e) else {
            return self.type_of_uncached(e);
        };
        let f = self.fns.last().expect("ty_cache_key needs a function context");
        if let Some(t) = f.ty_cache.borrow().get(&key) {
            return t.clone();
        }
        let t = self.type_of_uncached(e);
        f.ty_cache.borrow_mut().insert(key, t.clone());
        t
    }

    /// The cache key for `e`, or `None` when its type must not be cached: a synthesized node
    /// (empty span: its address may be reused by a different temporary), or while `type_of`
    /// looks into a closure body under parameter types (`ty_overlay`). The key also records
    /// the parts of the environment that change inside one function without a `bind_var`
    /// (which clears the cache): names bound by patterns, tuple labels, and the enclosing
    /// type and generic scopes.
    fn ty_cache_key(&self, e: &Expr) -> Option<TyKey> {
        if e.span.lo >= e.span.hi || !self.ty_overlay.borrow().is_empty() {
            return None;
        }
        // a step of the optional chain being lowered has its unwrapped type there (below)
        if !self.chain_tops.is_empty() && super::expr::chain_spine_has_optional(e) {
            return None;
        }
        let f = self.fns.last()?;
        Some(TyKey {
            addr: e as *const Expr as usize,
            span: e.span,
            kind: std::mem::discriminant(&e.kind),
            env: [self.self_types.len(), self.generic_names.len(), f.locals.len(), f.tuple_labels.len(), f.deref_names.len()],
        })
    }

    /// Forget memoized `type_of` results after the environment changed.
    pub fn ty_cache_clear(&self) {
        if let Some(f) = self.fns.last() {
            f.ty_cache.borrow_mut().clear();
        }
    }

    pub(super) fn type_of_uncached(&self, e: &Expr) -> Option<Type> {
        if let Some(r) = self.dyn_member_rewrite(e) {
            return self.type_of_uncached(&r);
        }
        // too deep to look into: unknown (`expr_with` reports the expression, #84)
        let d = &self.depth_guard.ty;
        if d.get() >= MAX_EXPR_DEPTH {
            return None;
        }
        d.set(d.get() + 1);
        let t = self.type_of_unguarded(e);
        d.set(d.get() - 1);
        t
    }

    /// `t.make()`, `t.init(v: 1)`, `t.label` on a metatype value `t: T.Type` of a generic `T` or
    /// of a struct or enum (no subclasses: its static type is its dynamic one): the same
    /// expression on the type, `T.make()`. A class with a metatype has its own (`meta.rs`).
    pub fn metatype_value_member(&self, e: &Expr) -> Option<Expr> {
        if self.no_metatype_values.get() {
            return None;
        }
        let (b, n, call) = match &e.kind {
            ExprKind::Call(c, args) => match &c.kind {
                ExprKind::Member(b, n) => (b, n, Some(args)),
                _ => return None,
            },
            ExprKind::Member(b, n) => (b, n, None),
            _ => return None,
        };
        if n.name == "self" || !matches!(b.kind, ExprKind::Ident(..) | ExprKind::Member(..) | ExprKind::Paren(_)) {
            return None;
        }
        // (a written type, `S.make()`, is not a value)
        if self.type_ref_of(b).is_some() {
            return None;
        }
        // (no recursion through `type_of` of this expression)
        self.no_metatype_values.set(true);
        let bt = self.type_of(b).map(|t| self.norm_ty(&t));
        self.no_metatype_values.set(false);
        let TypeKind::Path(segs) = &bt?.kind else { return None };
        let [x, ty] = segs.as_slice() else { return None };
        if ty.name.name != "Type" || !x.generic_args.is_empty() {
            return None;
        }
        let xn = &x.name.name;
        let plain = self.is_generic_name(xn) || ((self.ix.structs.contains_key(xn) || self.ix.enums.contains_key(xn)) && !self.ix.classes.contains_key(xn));
        if !plain {
            return None;
        }
        // (synthesized nodes have empty spans, so `type_of` does not cache them by address)
        let at = |s: Span| Span { lo: s.lo, hi: s.lo };
        let tb = Expr { kind: ExprKind::Ident(Ident { name: xn.clone(), span: b.span }, vec![]), span: at(b.span) };
        let m = Expr { kind: ExprKind::Member(Box::new(tb.clone()), n.clone()), span: at(e.span) };
        Some(match call {
            // (`t.init(v: 1)`: `T(v: 1)`)
            Some(args) if n.name == "init" => Expr { kind: ExprKind::Call(Box::new(tb), args.clone()), span: at(e.span) },
            Some(args) => Expr { kind: ExprKind::Call(Box::new(m), args.clone()), span: at(e.span) },
            None => m,
        })
    }

    /// Swift's error for a static member or an initializer used on a value (`s.kind`,
    /// `s.unit()`, `s.init(size: 1)` for `s: any Shape` or `s: Sq`), at the value.
    pub fn static_member_on_instance(&self, e: &Expr) -> Option<rustyswift_syntax::Diagnostic> {
        let (b, n) = match &e.kind {
            ExprKind::Call(c, _) => match &c.kind {
                ExprKind::Member(b, n) => (b, n),
                _ => return None,
            },
            ExprKind::Member(b, n) => (b, n),
            _ => return None,
        };
        if matches!(b.kind, ExprKind::SelfValue | ExprKind::Super) || self.type_ref_of(b).is_some() {
            return None;
        }
        let bt = self.norm_ty(&self.type_of(b)?);
        let owner = match &bt.kind {
            TypeKind::Any(ps) if ps.len() == 1 => crate::index::type_head_name(&ps[0])?,
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = &segs[0].name.name;
                if self.ix.structs.contains_key(n) && !self.ix.classes.contains_key(n) || self.ix.enums.contains_key(n) || self.plain_existential(&bt).is_some() {
                    n.clone()
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        let shown = crate::overloads::type_text(&bt);
        let shown = if self.ix.protocols.contains_key(&owner) && !shown.starts_with("any ") { format!("any {shown}") } else { shown };
        if n.name == "init" && self.ix.inits.get(&owner).is_some_and(|v| !v.is_empty()) {
            return Some(rustyswift_syntax::Diagnostic::error(b.span, "'init' is a member of the type; use 'type(of: ...)' to initialize a new object of the same dynamic type"));
        }
        let owners = self.ix.owners_for(&owner);
        let is_static = owners.iter().any(|o| matches!(self.ix.type_members.get(o).and_then(|m| m.get(&n.name)), Some(crate::index::MemberKind::StaticMethod | crate::index::MemberKind::StaticVar)));
        let instance = owners.iter().any(|o| matches!(self.ix.type_members.get(o).and_then(|m| m.get(&n.name)), Some(crate::index::MemberKind::Method | crate::index::MemberKind::Computed | crate::index::MemberKind::Field)))
            || self.ix.methods_by_base.get(&n.name).is_some_and(|v| v.iter().any(|(o, f)| owners.contains(o) && !f.is_static));
        (is_static && !instance).then(|| rustyswift_syntax::Diagnostic::error(b.span, format!("static member '{}' cannot be used on instance of type '{shown}'", n.name)))
    }

    fn type_of_unguarded(&self, e: &Expr) -> Option<Type> {
        if let Some(v) = self.type_of_hooks(e) {
            return v;
        }
        // `a?.b.c`: the whole chain is optional (`T?` stays `T?`, not `T??`)
        // (except while that chain is being lowered: there each step is the unwrapped value, #135)
        if !matches!(e.kind, ExprKind::OptionalChain(_))
            && super::expr::chain_spine_has_optional(e)
            && !self.chain_tops.contains(&(e.span.lo, e.span.hi))
        {
            let t = self.norm_ty(&self.type_of_plain(e)?);
            return Some(if matches!(t.kind, TypeKind::Optional(_)) { t } else { mk(TypeKind::Optional(Box::new(t))) });
        }
        self.type_of_plain(e)
    }

    /// Split out of `type_of_unguarded` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn type_of_hooks(&self, e: &Expr) -> Option<Option<Type>> {
        if let Some(r) = self.metatype_value_member(e) {
            return Some(self.type_of(&r));
        }
        if let Some(b) = self.disambiguate_by_operand(e, None) {
            return Some(self.type_of(&b));
        }
        if let Some(t) = self.existential_meta_member_type(e) {
            return Some(Some(t));
        }
        // what a common std call returns (`rust_types.rs`): `cmd.output()` under `try` is an
        // `Output`, `map.entry(k).or_insert(v)` the map's value
        match &e.kind {
            ExprKind::Call(..) if let Some((t, false)) = self.rust_call_type(e) => return Some(Some(t)),
            ExprKind::Try(TryKind::Plain | TryKind::Force, i) if let Some((t, true)) = self.rust_call_type(i) => return Some(Some(t)),
            ExprKind::Member(b, n) if let Some(t) = self.rust_field_type(b, &n.name) => return Some(Some(t)),
            _ => {}
        }
        if let Some(t) = self.type_of_hooks_cold(e) {
            return Some(Some(t));
        }
        // `a <> b` with a static operator function: `V.__op_lt_gt(a, b)`
        if let Some(call) = self.operator_member_call(e) {
            return Some(self.type_of(&call));
        }
        None
    }

    /// The rarely taken cases of `type_of_hooks`, split out of it to keep that function's stack
    /// frame small: it is on the recursion of nested expressions.
    #[inline(never)]
    fn type_of_hooks_cold(&self, e: &Expr) -> Option<Type> {
        // `Duration.ZERO`, `Instant.now()` of an imported Rust type: a value of that type
        let rust_self = match &e.kind {
            ExprKind::Member(b, n) if n.name.len() > 1 && n.name.chars().all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_') => Some(b),
            ExprKind::Call(c, args) if args.is_empty() && matches!(&c.kind, ExprKind::Member(_, n) if n.name == "now") => match &c.kind {
                ExprKind::Member(b, _) => Some(b),
                _ => None,
            },
            _ => None,
        };
        if let Some(b) = rust_self
            && let ExprKind::Ident(t, _) = &b.kind
            && self.is_imported_rust_type(b)
        {
            return Some(named_type(&t.name));
        }
        // `type(of: x)` of an `any P` with static requirements: `any P.Type` (`exist_meta.rs`)
        if !self.existential_protos.is_empty()
            && let ExprKind::Call(c, args) = &e.kind
            && let ExprKind::Ident(id, g) = &c.kind
            && id.name == "type"
            && g.is_empty()
            && let [a] = args.as_slice()
            && a.label.as_ref().is_some_and(|l| l.name == "of")
            && let Some(p) = self.type_of(&a.value).map(|t| self.norm_ty(&t)).and_then(|t| match &t.kind {
                TypeKind::Any(ps) if ps.len() == 1 => crate::index::type_head_name(&ps[0]),
                _ => self.plain_existential(&t),
            })
            && self.existential_protos.contains(&p)
            && self.clone_protos.contains(&p)
        {
            return Some(Self::existential_meta_type(&p));
        }
        None
    }

    /// `type_of` without the optional-chain rule (and without the cache).
    pub fn type_of_plain(&self, e: &Expr) -> Option<Type> {
        if matches!(e.kind, ExprKind::Call(..) | ExprKind::Member(..))
            && let Some(t) = self.task_expr_type(e)
        {
            return Some(t);
        }
        if matches!(e.kind, ExprKind::Call(..))
            && let Some(t) = self.stream_expr_type(e)
        {
            return Some(t);
        }
        if let Some(t) = self.key_path_expr_type(e) {
            return t;
        }
        // the variants on the recursion of nested expressions go straight to their own
        // functions, so this function's frame stays small (see `type_of_plain_kind`)
        match &e.kind {
            ExprKind::Paren(i) | ExprKind::Await(i) | ExprKind::Ownership(OwnershipOp::Consume | OwnershipOp::Copy, i) => self.type_of(i),
            ExprKind::Binary(op, l, r) => self.binary_type(*op, l, r),
            ExprKind::Member(base, name) => self.member_expr_type(base, name),
            ExprKind::Call(_, _) => self.type_of_kind_call(e),
            ExprKind::Subscript(_, _) => self.type_of_kind_subscript(e),
            _ => self.type_of_plain_kind(e),
        }
    }

    /// The rest of `type_of_plain`. Split out of it to keep that function's stack frame small:
    /// it is on the recursion of nested expressions, and a debug build gives every local of a
    /// function its own slot.
    #[inline(never)]
    fn type_of_plain_kind(&self, e: &Expr) -> Option<Type> {
        let t = match &e.kind {
            ExprKind::Int(_) => named_type("Int"),
            ExprKind::Float(_) => named_type("Double"),
            ExprKind::Str(_) => named_type("String"),
            // Swift's `#line`, `#file`, … (#427)
            ExprKind::Macro(m) if m.path.len() == 1 && matches!(m.path[0].name.as_str(), "line" | "column") => named_type("Int"),
            ExprKind::Macro(m) if m.path.len() == 1 && matches!(m.path[0].name.as_str(), "file" | "filePath" | "fileID" | "function") => named_type("String"),
            ExprKind::Char(_) => named_type("Character"),
            ExprKind::Bool(_) => named_type("Bool"),
            ExprKind::Ident(id, g) if g.is_empty() && self.fns.last().is_some_and(|f| f.ref_captures.get(&id.name) == Some(&RefOwnership::Weak)) => return self.type_of_kind_ident(e),
            // `Metric.x`: the global of that library
            ExprKind::Ident(id, g) if g.is_empty() && let Some(t) = self.qualifier.get(&id.span.lo).and_then(|q| self.extern_cell_types.get(&(q.clone(), id.name.clone()))) => t.clone(),
            ExprKind::Ident(id, g) if g.is_empty() => return self.type_of_ident(e),
            ExprKind::SelfValue => return self.type_of_kind_self_value(e),
            ExprKind::Dollar(n, _) => self.var_type(&format!("__dollar{n}"))?,
            ExprKind::Paren(i) | ExprKind::Await(i) | ExprKind::Ownership(OwnershipOp::Consume | OwnershipOp::Copy, i) => return self.type_of(i),
            ExprKind::Unary(UnOp::Not, _) => named_type("Bool"),
            ExprKind::Unary(_, i) => return self.type_of(i),
            // inside a chain, `a?` is the unwrapped value
            ExprKind::ForceUnwrap(_) | ExprKind::OptionalChain(_) => return self.type_of_kind_force_unwrap(e),
            ExprKind::Try(TryKind::Plain | TryKind::Force, i) => return self.type_of(i),
            ExprKind::Try(TryKind::Optional, _) => return self.type_of_kind_try(e),
            // `x as Any` (silencing Swift's optional-to-Any warning) keeps the value's type
            ExprKind::Cast(i, CastKind::As, t) if is_bare_any(t) && !self.ix.types.contains("Any") => return self.type_of(i),
            ExprKind::Cast(_, CastKind::As, t) => t.clone(),
            ExprKind::Cast(_, CastKind::AsForce, t) => t.clone(),
            ExprKind::Cast(_, CastKind::AsOptional, t) => mk(TypeKind::Optional(Box::new(t.clone()))),
            ExprKind::Cast(_, CastKind::Is, _) => named_type("Bool"),
            ExprKind::Binary(op, l, r) => return self.binary_type(*op, l, r),
            ExprKind::Ternary(_, a, b) if matches!(a.kind, ExprKind::Nil) != matches!(b.kind, ExprKind::Nil) => return self.type_of_kind_ternary(e),
            ExprKind::Ternary(_, a, b) if let Some(j) = self.class_join_of(&[a, b]) => named_type(&j),
            ExprKind::Ternary(_, _, _) => return self.type_of_ternary(e),
            ExprKind::Tuple(_) => return self.type_of_kind_tuple(e),
            // `[Dog(), Cat()]` is `[Animal]`: the nearest common superclass
            ExprKind::Array(es) if let Some(j) = self.class_join_of(&es.iter().collect::<Vec<_>>()) => mk(TypeKind::Array(Box::new(named_type(&j)))),
            ExprKind::Array(_) => return self.type_of_kind_array(e),
            ExprKind::Dictionary(_) => return self.type_of_kind_dictionary(e),
            ExprKind::Member(base, name) => return self.member_expr_type(base, name),
            // `{ (a: Int) -> String in … }`: its function type, as far as it is written (#317)
            ExprKind::Closure(_) => return self.type_of_kind_closure(e),
            ExprKind::Call(_, _) => return self.type_of_kind_call(e),
            ExprKind::Subscript(_, _) => return self.type_of_kind_subscript(e),
            _ => return None,
        };
        Some(self.norm_ty(&t))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_ident(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Ident(id, g) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            let t = self.var_type(&id.name)?;
            if matches!(t.kind, TypeKind::Optional(_)) { t } else { mk(TypeKind::Optional(Box::new(t))) }
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_ident(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Ident(id, g) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            if let Some(t) = self.var_type(&id.name) {
                t
            } else {
                return self.fn_name_type(&id.name);
            }
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_self_value(&self, e: &Expr) -> Option<Type> {
        let ExprKind::SelfValue = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            if self.fns.last().is_some_and(|f| f.is_static) {
                return None;
            }
            let t = named_type(&self.self_type_name()?);
            // `[weak self]`: an optional reference
            if matches!(self.class_self(), Some(super::ClassSelf::Weak(_))) { mk(TypeKind::Optional(Box::new(t))) } else { t }
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_force_unwrap(&self, e: &Expr) -> Option<Type> {
        let (ExprKind::ForceUnwrap(i) | ExprKind::OptionalChain(i)) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            match self.norm_ty(&self.type_of(i)?).kind {
                TypeKind::Optional(t) => *t,
                _ => return None,
        }
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_try(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Try(TryKind::Optional, i) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            let t = self.norm_ty(&self.type_of(i)?);
            if matches!(t.kind, TypeKind::Optional(_)) { t } else { mk(TypeKind::Optional(Box::new(t))) }
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_ternary(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Ternary(_, a, b) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            // `c ? x : nil` is `T?`
            let other = if matches!(a.kind, ExprKind::Nil) { b } else { a };
            let t = self.norm_ty(&self.type_of(other)?);
            if matches!(t.kind, TypeKind::Optional(_)) { t } else { mk(TypeKind::Optional(Box::new(t))) }
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_ternary(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Ternary(_, a, b) = &e.kind else { unreachable!() };
        let pick = |x: &Expr| if is_literalish(x) { None } else { self.type_of(x) };
        let ta = pick(a);
        // `c ? self : kids.first`: an optional branch makes the whole `T?`
        if let Some(t) = &ta
            && !matches!(t.kind, TypeKind::Optional(_))
            && !is_literalish(b)
            && let Some(tb) = self.type_of(b).filter(|tb| matches!(tb.kind, TypeKind::Optional(_)))
        {
            return Some(tb);
        }
        ta.or_else(|| pick(b)).or_else(|| self.type_of(a))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_tuple(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Tuple(args) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            let ts: Option<Vec<Type>> = args.iter().map(|a| self.type_of(&a.value)).collect();
            let mut ls: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
            if ls.iter().all(Option::is_none) {
                ls.clear();
            }
            mk(TypeKind::Tuple(ts?, ls))
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_array(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Array(es) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            let has_nil = es.iter().any(|x| matches!(x.kind, ExprKind::Nil));
            let typed: Vec<&Expr> = es.iter().filter(|x| !matches!(x.kind, ExprKind::Nil)).collect();
            let el = typed.iter().filter(|x| !is_literalish(x)).find_map(|x| self.type_of(x)).or_else(|| {
                if typed.is_empty() || !typed.iter().all(|x| is_literalish(x)) {
                    None
                } else if typed.iter().any(|x| has_float_literal(x)) {
                    Some(named_type("Double"))
                } else if typed.iter().all(|x| matches!(x.kind, ExprKind::Int(_))) {
                    Some(named_type("Int"))
                } else {
                    typed.iter().find_map(|x| self.type_of(x))
                }
            })?;
            // `[1, nil, 3]` is `[Int?]`
            let el = if has_nil && !matches!(self.norm_ty(&el).kind, TypeKind::Optional(_)) { Type { kind: TypeKind::Optional(Box::new(el)), span: e.span } } else { el };
            mk(TypeKind::Array(Box::new(el)))
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_dictionary(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Dictionary(ps) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            let (k, v) = ps.first()?;
            mk(TypeKind::Dictionary(Box::new(self.type_of(k)?), Box::new(self.type_of(v)?)))
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_closure(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Closure(c) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            // (an unannotated closure that awaits is `async`, as Swift infers: `{ await f() }`
            // is a `() async -> T`)
            let is_async = super::task::closure_is_async(c);
            let ret = match &c.ret {
                Some(t) => t.clone(),
                None if c.params.as_ref().is_some_and(|ps| ps.iter().all(|p| p.ty.is_some())) => self.body_result_type(c)?,
                None if c.params.is_none() && is_async => self.body_result_type(c).unwrap_or_else(infer_ty),
                None => return None,
            };
            let params = match &c.params {
                Some(ps) => ps.iter().map(|p| p.ty.clone().unwrap_or_else(infer_ty)).collect(),
                None if is_async => vec![],
                None => return None,
            };
            let effects = Effects { is_async, ..c.effects.clone() };
            mk(TypeKind::Function { params, effects, ret: Box::new(ret) })
        }))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_call(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Call(callee, args) = &e.kind else { unreachable!() };
        if let Some(v) = self.type_of_call_alias(e, callee, args) {
            return v;
        }
        if let Some(r) = self.resolve_overload(callee, args, e.span, None) {
            let ExprKind::Call(callee, args) = r.ok()?.kind else { return None };
            return self.call_type(&callee, &args);
        }
        self.call_type(callee, args)
    }

    /// Split out of `type_of_kind_call` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn type_of_call_alias(&self, e: &Expr, callee: &Expr, args: &[Arg]) -> Option<Option<Type>> {
        // `Node(key: k)` with a member `typealias Node = ListNode<Key, Value>` (see `call`)
        if let ExprKind::Ident(id, g) = &callee.kind
            && g.is_empty()
            && self.var_type(&id.name).is_none()
            && self.implicit_member(&id.name).is_none()
            && let Some(target) = self.own_member_alias(&id.name)
            && let Some(callee) = super::expr::type_as_expr(&target, callee.span)
        {
            let c = Expr { kind: ExprKind::Call(Box::new(callee), args.to_vec()), span: e.span };
            return Some(self.type_of(&c));
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn type_of_kind_subscript(&self, e: &Expr) -> Option<Type> {
        let ExprKind::Subscript(base, args) = &e.kind else { unreachable!() };
        Some(self.norm_ty(&{
            if let Some(t) = self.collection_slice_type(base, args) {
                return Some(t);
            }
            // an element of a `Slice`
            if let Some(bt) = self.type_of(base).map(|t| self.norm_ty(&t))
                && matches!(self.recv_of(&bt), Recv::Crate(o) if super::is_runtime_slice(self.ix, &o))
            {
                return self.user_collection_elem(&bt);
            }
            if let Some(info) = self.user_subscript(base, args) {
                // `subscript<U>(dynamicMember kp: WritableKeyPath<T, U>) -> U`: `U` is the key
                // path's value type
                if !info.generics.is_empty() {
                    let mut gmap: HashMap<String, Type> = HashMap::default();
                    for (p, a) in info.params.iter().zip(args) {
                        if let Some((_, _, TypeKind::Path(vs))) = self.key_path_type(&p.ty).map(|(k, r, v)| (k, r, v.kind))
                            && let [v] = vs.as_slice()
                            && info.generics.contains(&v.name.name)
                            && let Some((_, _, at)) = self.type_of(&a.value).and_then(|t| self.key_path_type(&t))
                        {
                            gmap.insert(v.name.name.clone(), at);
                        }
                    }
                    if !gmap.is_empty() && let TypeKind::Path(rs) = &info.ret.kind && let [r] = rs.as_slice() && let Some(t) = gmap.get(&r.name.name) {
                        return Some(self.norm_ty(t));
                    }
                }
                // `g[0, 0]` of a `Grid<Double>`: `T` is `Double`; when the receiver's
                // arguments are not known, the type's parameters are left to rustc
                if let Some(bt) = self.type_of(base).map(|t| self.norm_ty(&t))
                    && let TypeKind::Path(segs) = &bt.kind
                    && let [seg] = segs.as_slice()
                    && let Some(si) = self.ix.structs.get(&seg.name.name)
                    && !si.generic_params.is_empty()
                    && mentions(&info.ret, &si.generic_params)
                    // (`self[row: y]` inside `Grid<T>` itself: `T` is in scope)
                    && !(seg.generic_args.is_empty() && si.generic_params.iter().all(|g| self.is_generic_name(g)))
                {
                    let mut map = self.owner_subst(&bt, |_| true);
                    for g in &si.generic_params {
                        map.entry(g.clone()).or_insert_with(infer_ty);
                    }
                    return Some(self.norm_ty(&subst(&info.ret, &map, Some(&bt))));
                }
                return Some(self.norm_ty(&info.ret));
            }
            let bt = self.norm_ty(&self.type_of(base)?);
            let arg = &args.first()?.value;
            match bt.kind {
                TypeKind::Array(el) if !matches!(arg.kind, ExprKind::Range(..) | ExprKind::Binary(BinOp::RangeHalfOpen | BinOp::RangeClosed, ..)) => *el,
                // `chars[1...]`: an `ArraySlice`, which has the Array API (#138)
                TypeKind::Array(el) if args.len() == 1 => mk(TypeKind::Array(el)),
                TypeKind::Dictionary(_, v) if args.len() == 2 => *v,
                TypeKind::Dictionary(_, v) => mk(TypeKind::Optional(v)),
                _ => return None,
            }
        }))
    }


    /// `ring[a..<b]` of the program's own collection, which has no subscript taking that range:
    /// a `Slice<Ring>` (the runtime's, `stream.rs`).
    pub(super) fn collection_slice_type(&self, base: &Expr, args: &[Arg]) -> Option<Type> {
        let [arg] = args else { return None };
        if arg.label.is_some() || !super::expr::is_range_expr(&arg.value) {
            return None;
        }
        // `self[i..<j]` in an `extension Collection`: its `SubSequence`
        if matches!(base.kind, ExprKind::SelfValue) && self.collection_self {
            return Some(super::slice_type(named_type("Self")));
        }
        let bt = self.norm_ty(&self.type_of(base)?);
        let Recv::Crate(o) = self.recv_of(&bt) else { return None };
        if super::is_runtime_slice(self.ix, &o) {
            return Some(bt);
        }
        super::user_collection_trait(self.ix, &o, "ts_count")?;
        if self.ix.subscript_on(&o, &[None]).is_some_and(|s| s.params.len() == 1 && crate::index::type_head_name(&s.params[0].ty).is_some_and(|n| n.contains("Range"))) {
            return None;
        }
        Some(super::slice_type(bt))
    }

    fn binary_type(&self, op: BinOp, l: &Expr, r: &Expr) -> Option<Type> {
        if is_comparison(op) || matches!(op, BinOp::And | BinOp::Or) {
            return Some(named_type("Bool"));
        }
        match op {
            BinOp::NilCoalesce => {
                let lt = self.type_of(l).map(|t| self.norm_ty(&t));
                match lt.map(|t| (t.kind, t.span)) {
                    // `a ?? b` with an optional `b` is optional
                    Some((TypeKind::Optional(i), sp))
                        if !matches!(i.kind, TypeKind::Optional(_))
                            && (matches!(r.kind, ExprKind::Nil) || self.type_of(r).is_some_and(|t| matches!(self.norm_ty(&t).kind, TypeKind::Optional(_)))) =>
                    {
                        Some(Type { kind: TypeKind::Optional(i), span: sp })
                    }
                    Some((TypeKind::Optional(i), _)) => Some(*i),
                    _ => self.type_of(r),
                }
            }
            // `a...b`: `ClosedRange<T>`, `a..<b`: `Range<T>` (#145)
            BinOp::RangeHalfOpen | BinOp::RangeClosed => {
                let lt = if is_literalish(l) { None } else { self.type_of(l) };
                let rt = if is_literalish(r) { None } else { self.type_of(r) };
                let el = match (lt.or(rt), is_literalish(l) && is_literalish(r)) {
                    (Some(t), _) => t,
                    (None, true) if has_float_literal(l) || has_float_literal(r) => named_type("Double"),
                    (None, true) => named_type("Int"),
                    _ => return None,
                };
                let name = if op == BinOp::RangeClosed { "ClosedRange" } else { "Range" };
                Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: name.into(), span: Span::DUMMY }, generic_args: vec![el] }]), span: Span::DUMMY })
            }
            op if is_shift(op) => if is_literalish(l) { Some(named_type("Int")) } else { self.type_of(l) },
            _ => {
                // (an operand of unknown type, such as a reduce accumulator being inferred,
                // takes the other's)
                let known = |t: Option<Type>| t.filter(|t| !matches!(t.kind, TypeKind::Infer));
                let lt = if is_literalish(l) { None } else { known(self.type_of(l)) };
                let rt = if is_literalish(r) { None } else { known(self.type_of(r)) };
                // `k * v` with a concrete `k` and a generic (or protocol `Self`) `v`: a
                // requirement `static func * (lhs: Double, rhs: Self) -> Self` gives `v`'s type
                let generic = |t: &Type| matches!(t.kind, TypeKind::SelfType) || matches!(&self.norm_cow(t).kind, TypeKind::Path(s) if s.len() == 1 && (s[0].name.name == "Self" || self.is_generic_name(&s[0].name.name)));
                if matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem)
                    && let Some(r_ty) = rt.as_ref().filter(|t| generic(t))
                    && !lt.as_ref().is_some_and(generic)
                {
                    return Some(r_ty.clone());
                }
                lt.or(rt).or_else(|| {
                    if !(is_literalish(l) && is_literalish(r)) {
                        None
                    } else if has_float_literal(l) || has_float_literal(r) {
                        Some(named_type("Double"))
                    } else {
                        Some(named_type("Int"))
                    }
                })
            }
        }
    }

    fn member_expr_type(&self, base: &Expr, name: &Ident) -> Option<Type> {
        // `Int?.none`, `Optional<Int>.none`
        if name.name == "none"
            && let Some(t) = super::expr::optional_type_expr(self.ix, base)
        {
            return Some(Type { kind: TypeKind::Optional(Box::new(t)), span: base.span });
        }
        // a computed type property (or `.self`) of a class with a metatype (`meta.rs`)
        if !self.ix.hierarchy.meta.is_empty()
            && let Some((x, _)) = self.meta_base(base)
        {
            if name.name == "self" {
                return Some(super::meta::metatype_of(&x));
            }
            if let Some(t) = std::iter::once(x.clone()).chain(self.ix.hierarchy.ancestors(&x)).find_map(|c| self.ix.property_type(&c, &name.name).cloned()) {
                return Some(self.norm_ty(&t));
            }
        }
        if let Some(t) = self.type_ref_of(base) {
            let tname = match &t {
                TypeRef::Named(n, _) | TypeRef::Builtin(n, _) => n.clone(),
                TypeRef::SelfType => self.self_type_name()?,
            };
            // `S.self` of a struct, an enum, a number type or a class outside a hierarchy: its
            // metatype, `S.Type` (`metatype_value_member`)
            if name.name == "self"
                && matches!(&t, TypeRef::Named(_, g) | TypeRef::Builtin(_, g) if g.is_empty())
                && (self.ix.structs.contains_key(&tname) || self.ix.enums.contains_key(&tname) || (matches!(&t, TypeRef::Builtin(..)) && numeric_rust(&tname).is_some()))
                && (!self.ix.classes.contains_key(&tname) || !self.in_hierarchy(&tname))
            {
                return Some(super::meta::metatype_of(&tname));
            }
            if self.ix.case_in(&tname, &name.name).is_some() {
                return Some(named_type(&tname));
            }
            // `Color.allCases` of a `CaseIterable` enum without its own `allCases`: `[Color]`
            if name.name == "allCases"
                && self.ix.enums.contains_key(&tname)
                && self.ix.conformances.get(&tname).is_some_and(|cs| cs.iter().any(|c| c == "CaseIterable"))
                && self.ix.property_type(&tname, "allCases").is_none()
            {
                return Some(mk(TypeKind::Array(Box::new(named_type(&tname)))));
            }
            if let TypeRef::Builtin(b, _) = &t {
                return match name.name.as_str() {
                    "max" | "min" if numeric_rust(b).is_some() => Some(named_type(b)),
                    "pi" | "infinity" | "nan" | "greatestFiniteMagnitude" | "leastNonzeroMagnitude" | "leastNormalMagnitude" | "ulpOfOne" => Some(named_type(b)),
                    _ => None,
                };
            }
            // `T.zero` with `T: P`: the static property requirement's type, `Self` as `T`
            if self.is_generic_name(&tname) && tname != "Self" && name.name != "self" {
                return self.generic_requirement_type(&tname, &name.name);
            }
            return self.ix.property_type(&tname, &name.name).filter(|t| !mentions(t, &[])).map(|t| self.norm_ty(t));
        }
        // a local initialized from a labeled tuple literal: `t.a` is element `i` of its type,
        // by the labels the lowering uses for `t.a` → `t.i` (#341)
        if let ExprKind::Ident(id, _) = &base.kind
            && let Some(labels) = self.fns.last().and_then(|f| f.tuple_labels.get(&id.name))
        {
            let i = name.name.parse::<usize>().ok().or_else(|| labels.iter().position(|l| l.as_deref() == Some(name.name.as_str())))?;
            let n = labels.len();
            return match self.norm_ty(&self.type_of(base)?).kind {
                TypeKind::Tuple(ts, _) if ts.len() == n => ts.get(i).cloned(),
                _ => None,
            };
        }
        let bt = self.type_of(base)?;
        // `orders.lazy`: a lazy view of the elements, `LazySequence<Order>` (its `filter`/`map`
        // closures take an element)
        if name.name == "lazy"
            && !self.ix.types.contains("LazySequence")
            && self.member_type(&bt, &name.name).is_none()
            && let Some(e) = self.seq_elem(&self.norm_ty(&bt))
        {
            return Some(lazy_sequence(e));
        }
        // `stock?.item.sku`: the step's own type is taken from the base's unwrapped value
        // (`type_of` makes the whole chain optional)
        if let TypeKind::Optional(_) = &self.norm_cow(&bt).kind
            && super::expr::chain_spine_has_optional(base)
            && !matches!(base.kind, ExprKind::OptionalChain(_))
            && let Some(plain) = self.type_of_plain(base)
        {
            return self.member_type(&plain, &name.name);
        }
        self.member_type(&bt, &name.name)
    }

    /// The substitution for a member of a value of type `owner` (`Box<Int>`): its type's
    /// parameters bound to the arguments; for a member that a generic superclass declares, that
    /// superclass's parameters as `owner` sees them (`class IntBox: Box<Int>`: `T` → `Int`).
    pub fn owner_subst(&self, owner: &Type, declares: impl Fn(&str) -> bool) -> HashMap<String, Type> {
        let TypeKind::Path(segs) = &owner.kind else { return HashMap::default() };
        let [seg] = segs.as_slice() else { return HashMap::default() };
        let n = &seg.name.name;
        let mut own: HashMap<String, Type> = self.ix.structs.get(n).map(|i| i.generic_params.iter().cloned().zip(seg.generic_args.iter().cloned()).collect()).unwrap_or_default();
        // a collection's `SubSequence` and `Index` (in what its `extension Collection` methods return)
        if let Some((sub, idx)) = self.collection_assoc_types(owner) {
            own.entry("SubSequence".into()).or_insert(sub);
            if let Some(i) = idx {
                own.entry("Index".into()).or_insert(i);
            }
        }
        self.conformer_assoc_types(n, &mut own);
        if !self.ix.hierarchy.generic_chain(n) || declares(n) {
            return own;
        }
        let Some(d) = self.ix.hierarchy.ancestors(n).into_iter().find(|a| declares(a)) else { return own };
        self.ix.hierarchy.ancestor_subst(n, &d).into_iter().map(|(k, t)| (k, subst(&t, &own, None))).collect()
    }

    /// The associated types of the program's protocols that the program's type `n` conforms
    /// to, as its members bind them (`var value: Double` for `var value: Value { get set }`), or
    /// its member `typealias`: a protocol extension's `func set(_ v: Value)` takes a `Double`.
    /// (Each is in terms of `n`'s own parameters, which `own` already binds.)
    fn conformer_assoc_types(&self, n: &str, own: &mut HashMap<String, Type>) {
        if !self.ix.types.contains(n) || self.ix.protocols.contains_key(n) {
            return;
        }
        let mut bound: Vec<String> = vec![];
        for p in self.ix.owners_for(n) {
            let Some(info) = self.ix.protocols.get(&p) else { continue };
            let mut assocs: Vec<&String> = info.assoc_types.iter().collect();
            assocs.sort();
            for a in assocs {
                if own.contains_key(a) || self.is_generic_name(a) {
                    continue;
                }
                let alias = self.ix.member_aliases.get(n).and_then(|m| m.get(a)).cloned();
                let found = alias.or_else(|| {
                    let reqs = self.ix.member_types.get(&p)?;
                    let wits = self.ix.member_types.get(n)?;
                    let mut names: Vec<&String> = reqs.keys().collect();
                    names.sort();
                    names.into_iter().find_map(|prop| super::item::bind_assoc(&reqs[prop], wits.get(prop)?, a))
                });
                if let Some(t) = found {
                    own.insert(a.clone(), t);
                    bound.push(a.clone());
                }
            }
        }
        // (a binding may name another associated type, `typealias Pair = (Value, Int)`, or the
        // type's own parameters: substitute until nothing changes)
        for _ in 0..4 {
            let mut changed = false;
            for a in &bound {
                let t = subst(&own[a], own, None);
                if crate::overloads::type_text(&t) != crate::overloads::type_text(&own[a]) {
                    own.insert(a.clone(), t);
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
    }

    /// The `SubSequence` (a `Slice`) and `Index` of `t`, the program's own collection or a
    /// `Slice` of one.
    pub fn collection_assoc_types(&self, t: &Type) -> Option<(Type, Option<Type>)> {
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let n = &seg.name.name;
        if super::is_runtime_slice(self.ix, n) {
            let base = seg.generic_args.first()?;
            return Some((t.clone(), self.collection_assoc_types(base).and_then(|(_, i)| i)));
        }
        if self.ix.types.contains("SubSequence") || super::user_collection_trait(self.ix, n, "ts_count").is_none() {
            return None;
        }
        let idx = self.ix.member_types.get(n).and_then(|m| m.get("startIndex")).cloned();
        Some((super::slice_type(t.clone()), idx))
    }

    /// The element type of the program's own collection `t` (its subscript's), or of a `Slice` of one.
    pub fn user_collection_elem(&self, t: &Type) -> Option<Type> {
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        if super::is_runtime_slice(self.ix, &seg.name.name) {
            return self.user_collection_elem(seg.generic_args.first()?);
        }
        let info = self.ix.subscript_on(&seg.name.name, &[None])?;
        let map = self.owner_subst(t, |_| true);
        Some(self.norm_ty(&subst(&info.ret, &map, Some(t))))
    }

    /// Does type `c` itself declare a method named `base`?
    pub fn declares_method(&self, c: &str, base: &str) -> bool {
        self.ix.methods_by_base.get(base).is_some_and(|v| v.iter().any(|(o, _)| o == c))
    }

    /// A generic parameter's property requirement (`x.magnitude` for `x: T`, `T: BinaryInteger`):
    /// its declared type, where the protocol's associated type `A` is `T.A` and `Self` is `T`.
    fn generic_requirement_type(&self, n: &str, name: &str) -> Option<Type> {
        if n == "Self" || !self.is_generic_name(n) {
            return None;
        }
        // the program's protocols, then the core's (`BinaryInteger`)
        let ixs: Vec<&Index> = std::iter::once(self.ix).chain(self.ix.core.as_deref()).collect();
        let protos: Vec<(usize, String)> = self
            .generic_protocols(n)
            .iter()
            .flat_map(|p| ixs.iter().enumerate().filter(|(_, ix)| ix.protocols.contains_key(p)).flat_map(|(i, ix)| ix.owners_for(p).into_iter().map(move |o| (i, o))))
            .collect();
        let t = protos.iter().find_map(|(i, p)| ixs[*i].member_types.get(p)?.get(name))?;
        let is_assoc = |a: &str| protos.iter().any(|(i, p)| ixs[*i].protocols.get(p).is_some_and(|info| info.assoc_types.contains(a)));
        let seg = |s: &str| PathSegment { name: Ident { name: s.to_string(), span: Span::DUMMY }, generic_args: vec![] };
        match &t.kind {
            TypeKind::Path(segs) if let [a] = segs.as_slice() && a.generic_args.is_empty() && is_assoc(&a.name.name) => {
                Some(mk(TypeKind::Path(vec![seg(n), seg(&a.name.name)])))
            }
            _ if super::mentions_self(t) => Some(self.norm_ty(&subst(t, &HashMap::default(), Some(&named_type(n))))),
            TypeKind::Path(segs) if segs.iter().any(|s| is_assoc(&s.name.name)) => None,
            _ => Some(self.norm_ty(t)),
        }
    }

    /// A method requirement's result on a generic `R: P` or a `some P` receiver
    /// (`r.all().count` with `func all() -> [Model]`): its declared type, where an associated
    /// type `A` of the protocol is `R.A` (unknown for `some P`, whose type has no name) and
    /// `Self` is the receiver's type.
    fn requirement_method_ret(&self, o: &Type, name: &str, args: &[Arg]) -> Option<Type> {
        let (f, owners, gname) = self.requirement_method_of(o, name, args)?;
        let ret = f.ret.as_ref()?;
        // on an `any P` of a protocol with associated types: erased, as Swift erases them
        if let Some(map) = self.pat_assoc_map(o) {
            return Some(self.norm_ty(&subst(ret, &map, Some(o))));
        }
        let map: HashMap<String, Type> = owners
            .iter()
            .filter_map(|p| self.ix.protocols.get(p))
            .flat_map(|info| info.assoc_types.iter())
            .map(|a| {
                let seg = |s: &str| PathSegment { name: Ident { name: s.to_string(), span: Span::DUMMY }, generic_args: vec![] };
                (a.clone(), gname.as_deref().map_or_else(|| mk(TypeKind::Infer), |g| mk(TypeKind::Path(vec![seg(g), seg(a)]))))
            })
            .collect();
        Some(self.norm_ty(&subst(ret, &map, Some(o))))
    }

    /// The protocol requirement (or protocol-extension method) `name` of a generic `R: P` or a
    /// `some P` receiver, the protocols it searched, and the generic parameter's name.
    pub fn requirement_method(&self, o: &Type, name: &str, args: &[Arg]) -> Option<FuncInfo> {
        self.requirement_method_of(&self.norm_cow(o), name, args).map(|(f, ..)| f)
    }

    fn requirement_method_of(&self, o: &Type, name: &str, args: &[Arg]) -> Option<(FuncInfo, Vec<String>, Option<String>)> {
        let (gname, protos): (Option<&str>, Vec<String>) = match &o.kind {
            TypeKind::Path(segs) if let [seg] = segs.as_slice() && seg.generic_args.is_empty() && seg.name.name != "Self" && self.is_generic_name(&seg.name.name) => {
                (Some(seg.name.name.as_str()), self.generic_protocols(&seg.name.name))
            }
            TypeKind::Some(ps) => (None, ps.iter().filter_map(|p| single_name(p).map(|(n, _)| n.to_string())).collect()),
            // `rules[0].adjustment(for: o)` on an `any P`: the requirement's declared result
            TypeKind::Any(ps) => (None, ps.iter().filter_map(|p| single_name(p).map(|(n, _)| n.to_string())).collect()),
            _ => return None,
        };
        let owners: Vec<String> = protos.iter().filter(|p| self.ix.protocols.contains_key(*p)).flat_map(|p| self.ix.owners_for(p)).collect();
        let f = owners.iter().find_map(|p| self.method_on(p, name, args))?;
        Some((f, owners, gname.map(str::to_string)))
    }

    /// Type of property `name` on a value of type `owner`.
    pub fn member_type(&self, owner: &Type, name: &str) -> Option<Type> {
        let o = self.norm_cow(owner);
        if name == "description" {
            return Some(named_type("String"));
        }
        // `xs.lazy.first`: an optional element
        if let Some(e) = lazy_elem(&o) {
            return (name == "first").then(|| mk(TypeKind::Optional(Box::new(e))));
        }
        let t = match &o.kind {
            TypeKind::Tuple(ts, ls) => {
                let i = name.parse::<usize>().ok().or_else(|| ls.iter().position(|l| l.as_deref() == Some(name)))?;
                ts.get(i)?.clone()
            }
            TypeKind::Array(e) => match name {
                "count" | "capacity" | "startIndex" | "endIndex" => named_type("Int"),
                "isEmpty" => named_type("Bool"),
                "first" | "last" => mk(TypeKind::Optional(e.clone())),
                _ => self.ix.property_type("Array", name)?.clone(),
            },
            TypeKind::Dictionary(k, v) => match name {
                "count" => named_type("Int"),
                "isEmpty" => named_type("Bool"),
                // the runtime's `ts_keys`/`ts_values` return Arrays: `rooms.values.filter { $0.visits > 0 }`
                // gets its closure parameter's type (#258)
                "keys" => mk(TypeKind::Array(k.clone())),
                "values" => mk(TypeKind::Array(v.clone())),
                _ => self.ix.property_type("Dictionary", name)?.clone(),
            },
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = &segs[0].name.name;
                if let Some(info) = self.ix.structs.get(n) {
                    let map = self.owner_subst(&o, |c| self.ix.member_types.get(c).is_some_and(|m| m.contains_key(name)));
                    if let Some((_, Some(ft))) = info.fields.iter().find(|(f, _)| f == name) {
                        return Some(self.norm_ty(&subst(ft, &map, Some(&o))));
                    }
                    let t = self.ix.property_type(n, name)?;
                    return Some(self.norm_ty(&subst(t, &map, Some(&o))));
                }
                if self.ix.types.contains(n) || self.is_generic_name(n) {
                    if let Some(t) = self.ix.property_type(n, name) {
                        return Some(self.norm_ty(&subst(t, &HashMap::default(), Some(&o))));
                    }
                    return self.generic_requirement_type(n, name);
                }
                match (n.as_str(), name) {
                    ("String", "count") => named_type("Int"),
                    ("String", "isEmpty") => named_type("Bool"),
                    ("String", "first" | "last") => mk(TypeKind::Optional(Box::new(named_type("Character")))),
                    // the runtime's `SwiftCharacter` properties
                    ("Character", "isNumber" | "isLetter" | "isWhitespace" | "isNewline" | "isUppercase" | "isLowercase" | "isPunctuation" | "isASCII" | "isHexDigit") => named_type("Bool"),
                    // (the runtime's copy of the scalars)
                    ("UnicodeScalar", "value") => named_type("UInt32"),
                    ("UnicodeScalar", "isASCII") => named_type("Bool"),
                    ("Character" | "String" | "Substring", "unicodeScalars") => mk(TypeKind::Array(Box::new(named_type("UnicodeScalar")))),
                    ("Character", "asciiValue") => mk(TypeKind::Optional(Box::new(named_type("UInt8")))),
                    ("Character", "wholeNumberValue" | "hexDigitValue") => mk(TypeKind::Optional(Box::new(named_type("Int")))),
                    // an integer's `Magnitude`, the runtime's unsigned type of its width
                    ("Int" | "Int64" | "UInt64", "magnitude") => named_type("UInt64"),
                    ("Int32" | "UInt32", "magnitude") => named_type("UInt32"),
                    ("Int16" | "UInt16", "magnitude") => named_type("UInt16"),
                    ("Int8" | "UInt8", "magnitude") => named_type("UInt8"),
                    ("UInt", "magnitude") => named_type("UInt"),
                    (_, "hashValue") => named_type("Int"),
                    _ => self.ix.property_type(n, name)?.clone(),
                }
            }
            // `shapes.reduce(0) { $0 + $1.area }` over `[any Shape]`: a protocol's property requirement
            // (of a protocol with associated types: erased, `Self` the existential)
            TypeKind::Any(_) if let Some(map) = self.pat_assoc_map(&o) => {
                let (pn, _) = self.pat_of(&o)?;
                let t = self.ix.property_type(&pn, name)?.clone();
                return Some(self.norm_ty(&subst(&t, &map, Some(&o))));
            }
            TypeKind::Any(ps) => ps.iter().find_map(|p| match &p.kind {
                TypeKind::Path(segs) if let [seg] = segs.as_slice() && self.ix.protocols.contains_key(&seg.name.name) => {
                    let t = self.ix.property_type(&seg.name.name, name)?;
                    // (of a class protocol, `Self` the existential: `class_self.rs`)
                    if super::mentions_self(t) {
                        return self.ix.class_protocols.contains(&seg.name.name).then(|| subst(t, &HashMap::default(), Some(&o)));
                    }
                    Some(t.clone())
                }
                _ => None,
            })?,
            _ => return None,
        };
        Some(self.norm_ty(&t))
    }

    /// The crate method a call `recv.name(args)` resolves to, when the receiver type is known.
    pub fn method_on(&self, owner: &str, name: &str, args: &[Arg]) -> Option<FuncInfo> {
        let cands = self.ix.methods_on(owner, name);
        let call_labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        cands
            .iter()
            .find(|f| f.labels == call_labels)
            .or_else(|| cands.iter().find(|f| match_args(&f.params, args).is_some()))
            .map(|f| (*f).clone())
    }

    fn ret_of(&self, f: &FuncInfo, owner: Option<&Type>) -> Option<Type> {
        let r = f.ret.as_ref()?;
        if mentions(r, &f.generics) {
            return None;
        }
        let map = match owner.map(|o| self.norm_ty(o)) {
            Some(o) => self.owner_subst(&o, |c| self.declares_method(c, &f.base)),
            None => HashMap::default(),
        };
        let t = subst(r, &map, owner);
        if matches!(t.kind, TypeKind::SelfType) {
            return None;
        }
        Some(self.norm_ty(&t))
    }

    /// The return type of a call of a generic method (`r.map { "v\($0)" }` → `Ref<String>`), with
    /// the receiver's type arguments substituted and the method's type parameters bound from the
    /// arguments, including a closure argument's result (#117).
    fn generic_method_ret(&self, f: &FuncInfo, owner: &Type, args: &[Arg]) -> Option<Type> {
        self.generic_method_ret_with(f, owner, args, HashMap::default())
    }

    /// `generic_method_ret`, with more of the receiver's names bound (`Element` of an Array
    /// calling a method of an `extension Sequence`).
    fn generic_method_ret_with(&self, f: &FuncInfo, owner: &Type, args: &[Arg], extra: HashMap<String, Type>) -> Option<Type> {
        let r = f.ret.as_ref()?;
        let mut owner_map: HashMap<String, Type> = self.owner_subst(owner, |c| self.declares_method(c, &f.base));
        owner_map.extend(extra);
        // (not the method's own type parameters)
        owner_map.retain(|k, _| !f.generics.contains(k));
        let mapping = match_args(&f.params, args)?;
        let mut map: HashMap<String, Type> = HashMap::default();
        for (p, m) in f.params.iter().zip(mapping) {
            let super::expr::ArgMap::Arg(i) = m else { continue };
            let pt = self.norm_ty(&subst(&p.ty, &owner_map, Some(owner)));
            let at = match (&args[i].value.kind, &pt.kind) {
                (ExprKind::Closure(c), TypeKind::Function { params, effects, ret: _ }) => {
                    if params.iter().any(|t| names_any(t, &f.generics)) {
                        continue;
                    }
                    let Some(rt) = self.closure_result_type(c, params) else { continue };
                    mk(TypeKind::Function { params: params.clone(), effects: effects.clone(), ret: Box::new(rt) })
                }
                (ExprKind::Closure(_), _) => continue,
                // (`borrow xs` binds a `Sequence` parameter to `xs`'s type: its elements are `xs`'s)
                _ => match self.type_of(unborrowed(&args[i].value)).or_else(|| class_metatype_arg(&args[i].value)) {
                    Some(t) => self.norm_ty(&t),
                    None => continue,
                },
            };
            for g in &f.generics {
                if !map.contains_key(g)
                    && let Some(t) = super::item::bind_assoc(&pt, &at, g)
                    && !names_any(&t, &f.generics)
                {
                    map.insert(g.clone(), t);
                }
            }
        }
        if f.generics.iter().any(|g| !map.contains_key(g) && mentions(r, std::slice::from_ref(g))) {
            return None;
        }
        owner_map.extend(map);
        let t = subst(r, &owner_map, Some(owner));
        if matches!(t.kind, TypeKind::SelfType) {
            return None;
        }
        Some(self.norm_ty(&t))
    }

    /// The return type of a call of a generic function, with its type parameters bound from the
    /// arguments' types (`minMax([3, 1])` → `(min: Int, max: Int)?`), when every one is bound.
    fn generic_ret_of(&self, f: &FuncInfo, args: &[Arg]) -> Option<Type> {
        let r = f.ret.as_ref()?;
        let mapping = match_args(&f.params, args)?;
        let mut map = HashMap::default();
        for (p, m) in f.params.iter().zip(mapping.iter()) {
            let super::expr::ArgMap::Arg(i) = *m else { continue };
            if matches!(args[i].value.kind, ExprKind::Closure(_)) {
                continue;
            }
            let Some(at) = self.type_of(unborrowed(&args[i].value)).or_else(|| class_metatype_arg(&args[i].value)) else { continue };
            let (pt, at) = (self.norm_cow(&p.ty), self.norm_cow(&at));
            for g in &f.generics {
                if !map.contains_key(g)
                    && let Some(t) = super::item::bind_assoc(&pt, &at, g)
                    // (an `any P` opened for `T`, SE-0352: the result's `T` is `any P` again)
                    && !names_any(&t, &f.generics)
                {
                    map.insert(g.clone(), t);
                }
            }
        }
        // closure arguments, in order: their parameter types come from their own annotations or
        // from what is bound already, their results from their bodies
        // (`compose({ (s: String) in s.uppercased() }, { $0 + "!" })` → `(String) -> String`)
        for (p, m) in f.params.iter().zip(mapping) {
            let super::expr::ArgMap::Arg(i) = m else { continue };
            let ExprKind::Closure(c) = &args[i].value.kind else { continue };
            let pt = self.norm_cow(&p.ty);
            let TypeKind::Function { params: fps, effects, .. } = &pt.kind else { continue };
            let mut cps = vec![];
            for (k, fp) in fps.iter().enumerate() {
                let declared = c.params.as_ref().and_then(|ps| ps.get(k)).and_then(|cp| cp.ty.as_ref()).map(|t| self.norm_ty(t));
                let t = declared.or_else(|| Some(subst(fp, &map, None)).filter(|t| !names_any(t, &f.generics)));
                let Some(t) = t else { break };
                cps.push(t);
            }
            if cps.len() != fps.len() {
                continue;
            }
            let Some(rt) = self.closure_result_type(c, &cps) else { continue };
            let at = mk(TypeKind::Function { params: cps, effects: effects.clone(), ret: Box::new(rt) });
            for g in &f.generics {
                if !map.contains_key(g)
                    && let Some(t) = super::item::bind_assoc(&pt, &at, g)
                    && !names_any(&t, &f.generics)
                    && !matches!(t.kind, TypeKind::Infer)
                {
                    map.insert(g.clone(), t);
                }
            }
        }
        if f.generics.iter().any(|g| !map.contains_key(g) && mentions(r, std::slice::from_ref(g))) {
            return None;
        }
        // `C.Element` with `C` bound to a String: `Character` (#330)
        let r = self.resolve_assoc_paths(&self.norm_cow(r), &map);
        Some(self.norm_ty(&subst(&r, &map, None)))
    }

    /// The result type of a function value: a function-typed value, or a method of a crate
    /// type's value (`bank.balance`, one method of that name, not overloaded).
    fn function_value_ret(&self, f: &Expr) -> Option<Type> {
        if let ExprKind::Member(b, m) = &f.kind
            && let Some(bt) = self.type_of(b)
            && let TypeKind::Path(segs) = &self.norm_ty(&bt).kind
            && let [seg] = segs.as_slice()
            && let [info] = self.ix.methods_on(&seg.name.name, &m.name).as_slice()
            && !info.is_static
        {
            return Some(info.ret.clone().unwrap_or_else(|| mk(TypeKind::Tuple(vec![], vec![]))));
        }
        match self.norm_ty(&self.type_of(f)?).kind {
            TypeKind::Function { ret, .. } => Some(*ret),
            _ => None,
        }
    }

    /// Is a closure's body one call (`{ try save() }`) of a function of the crate that returns
    /// nothing (every function or method of that name)?
    fn calls_void_function(&self, c: &Closure) -> bool {
        let [Stmt { kind: StmtKind::Expr(e), .. }] = c.body.stmts.as_slice() else { return false };
        let mut e = e;
        while let ExprKind::Try(TryKind::Plain, i) | ExprKind::Await(i) = &e.kind {
            e = i;
        }
        let ExprKind::Call(f, _) = &e.kind else { return false };
        let fs: Vec<&crate::index::FuncInfo> = match &f.kind {
            ExprKind::Ident(id, _) => self.ix.funcs_by_base.get(&id.name).map(|v| v.iter().collect()).unwrap_or_default(),
            ExprKind::Member(_, m) => self.ix.methods.values().flatten().filter(|f| f.base == m.name).collect(),
            _ => vec![],
        };
        !fs.is_empty() && fs.iter().all(|f| f.ret.is_none())
    }

    /// The type of a single-expression closure's result, given its parameter types.
    /// The result type of a closure with a statement body, from its `return`s (not counting
    /// those of nested closures): the closure's locals are typed as the statements go (#272).
    pub fn body_result_type(&self, c: &Closure) -> Option<Type> {
        if let Some(r) = &c.ret {
            return Some(self.norm_ty(r));
        }
        if let [Stmt { kind: StmtKind::Expr(e), .. }] = c.body.stmts.as_slice() {
            return self.type_of(e);
        }
        self.ty_overlay.borrow_mut().push(HashMap::default());
        let t = self.block_result_type(&c.body);
        self.ty_overlay.borrow_mut().pop();
        t
    }

    fn block_result_type(&self, b: &Block) -> Option<Type> {
        for st in &b.stmts {
            let found = match &st.kind {
                StmtKind::Return(Some(e)) => self.type_of(e).filter(|t| !matches!(t.kind, TypeKind::Infer)),
                StmtKind::Item(it) => {
                    let named = match &it.kind {
                        ItemKind::Var(v) => match &v.pattern.kind {
                            PatternKind::Ident(n) => Some((v, n, v.ty.as_ref())),
                            PatternKind::Typed(p, t) => match &p.kind {
                                PatternKind::Ident(n) => Some((v, n, Some(t))),
                                _ => None,
                            },
                            _ => None,
                        },
                        _ => None,
                    };
                    if let Some((v, n, annot)) = named {
                        let t = annot.map(|t| self.norm_ty(t)).or_else(|| v.init.as_ref().and_then(|e| self.type_of(e)));
                        if let Some(t) = t
                            && let Some(top) = self.ty_overlay.borrow_mut().last_mut()
                        {
                            top.insert(n.name.clone(), t);
                        }
                    }
                    None
                }
                StmtKind::While { body, .. } | StmtKind::Repeat { body, .. } | StmtKind::For { body, .. } | StmtKind::Defer(body) => self.block_result_type(body),
                StmtKind::Do { body, catches } => self.block_result_type(body).or_else(|| catches.iter().find_map(|c| self.block_result_type(&c.body))),
                StmtKind::Guard { else_block, .. } => self.block_result_type(else_block),
                _ => None,
            };
            if found.is_some() {
                return found;
            }
        }
        None
    }

    /// What `reduce`'s combining closure returns, from its element parameter alone (the
    /// accumulator's type is what is being found): `{ $0 + $1.price }` → `Double`.
    pub fn reduce_result_type(&self, c: &Closure, elem: &Type) -> Option<Type> {
        if let Some(r) = &c.ret {
            return Some(self.norm_ty(r));
        }
        let [stmt] = c.body.stmts.as_slice() else { return None };
        let (StmtKind::Expr(e) | StmtKind::Return(Some(e))) = &stmt.kind else { return None };
        let (acc, name) = match &c.params {
            Some(ps) if ps.len() == 2 => (ps[0].name.as_ref().map(|n| n.name.clone()), ps[1].name.as_ref()?.name.clone()),
            Some(_) => return None,
            None => (Some("__dollar0".to_string()), "__dollar1".to_string()),
        };
        // the accumulator's type is what is being found: an outer variable of its name is not it
        let mut m = HashMap::from_iter([(name, elem.clone())]);
        if let Some(a) = acc {
            m.insert(a, Type { kind: TypeKind::Infer, span: rustyswift_syntax::Span::DUMMY });
        }
        self.ty_overlay.borrow_mut().push(m);
        let t = self.type_of(e);
        self.ty_overlay.borrow_mut().pop();
        t.filter(|t| !matches!(t.kind, TypeKind::Infer))
    }

    pub fn closure_result_type(&self, c: &Closure, params: &[Type]) -> Option<Type> {
        if let Some(r) = &c.ret {
            return Some(self.norm_ty(r));
        }
        let [stmt] = c.body.stmts.as_slice() else { return None };
        let e = match &stmt.kind {
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => e,
            _ => return None,
        };
        let mut m = HashMap::default();
        match &c.params {
            Some(ps) => {
                if ps.len() != params.len() {
                    return None;
                }
                for (p, t) in ps.iter().zip(params) {
                    if let Some(n) = &p.name {
                        m.insert(n.name.clone(), p.ty.as_ref().map_or_else(|| t.clone(), |t| self.norm_ty(t)));
                    }
                }
            }
            None => {
                for (i, t) in params.iter().enumerate() {
                    m.insert(format!("__dollar{i}"), t.clone());
                }
            }
        }
        self.ty_overlay.borrow_mut().push(m);
        let t = self.type_of(e);
        self.ty_overlay.borrow_mut().pop();
        t
    }

    /// Element type of a builtin sequence (`[T]` → `T`, `String` → `Character`).
    pub fn seq_elem(&self, t: &Type) -> Option<Type> {
        match &t.kind {
            TypeKind::Array(e) => Some((**e).clone()),
            _ if let Some(e) = lazy_elem(t) => Some(e),
            _ if self.is_type_named(t, "String") => Some(named_type("Character")),
            _ => self.generic_seq_elem(t),
        }
    }

    /// The element type of a program's own (non-generic) collection or sequence: the result
    /// of its `subscript(position: Index)` (`struct Floor: Collection` with `subscript(position:
    /// Location) -> Stock?`: `Stock?`), or of its iterator's `next()`.
    pub fn user_seq_elem(&self, t: &Type) -> Option<Type> {
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let n = &seg.name.name;
        let std_seq = |p: &String| (p == "Sequence" || super::is_collection_protocol(p)) && !self.ix.protocols.contains_key(p);
        // a generic collection: `Ring<Int>`, or `self`'s own `Ring` inside it, whose elements are
        // its own `Element` (#233)
        let gps = self.ix.structs.get(n).map(|s| s.generic_params.clone()).unwrap_or_default();
        let map: HashMap<String, Type> = if gps.is_empty() {
            if !seg.generic_args.is_empty() {
                return None;
            }
            HashMap::default()
        } else if seg.generic_args.len() == gps.len() {
            gps.iter().cloned().zip(seg.generic_args.iter().cloned()).collect()
        } else if seg.generic_args.is_empty() && self.self_type_name().as_deref() == Some(n.as_str()) {
            HashMap::default()
        } else {
            return None;
        };
        if !self.ix.conformances.get(n).is_some_and(|ps| ps.iter().any(std_seq)) {
            return None;
        }
        let gps_empty = gps.is_empty();
        let index = self.ix.property_type(n, "startIndex").map(|t| self.norm_ty(t));
        if let Some(index) = index
            && let Some(s) = self.ix.subscripts.get(n).and_then(|subs| {
                subs.iter().find(|s| s.generics.is_empty() && matches!(s.params.as_slice(), [p] if p.label.is_none() && crate::overloads::type_text(&self.norm_cow(&p.ty)) == crate::overloads::type_text(&index)))
            })
        {
            return Some(subst(&s.ret, &map, None));
        }
        if !gps_empty {
            return None;
        }
        // (a sequence that is its own iterator: its `next()`'s)
        let Some(mi) = self.method_on(n, "makeIterator", &[]) else {
            let nx = self.method_on(n, "next", &[])?;
            return match self.norm_ty(&self.ret_of(&nx, Some(t))?).kind {
                TypeKind::Optional(e) => Some(*e),
                _ => None,
            };
        };
        let it = self.norm_ty(&self.ret_of(&mi, Some(t))?);
        let TypeKind::Path(isegs) = &it.kind else { return None };
        let nx = self.method_on(&isegs.last()?.name.name, "next", &[])?;
        match self.norm_ty(&self.ret_of(&nx, Some(&it))?).kind {
            TypeKind::Optional(e) => Some(*e),
            _ => None,
        }
    }

    /// `S.Element` for a type parameter `S` constrained to Swift's `Sequence` or a collection
    /// protocol (#384).
    pub fn generic_seq_elem(&self, t: &Type) -> Option<Type> {
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let n = &seg.name.name;
        let std_seq = |p: &String| (p == "Sequence" || super::is_collection_protocol(p)) && !self.ix.protocols.contains_key(p);
        if !seg.generic_args.is_empty() || !self.is_generic_name(n) || !self.generic_protocols(n).iter().any(std_seq) {
            return None;
        }
        let mut segs = segs.clone();
        segs.push(PathSegment { name: Ident { name: "Element".into(), span: seg.name.span }, generic_args: vec![] });
        Some(mk(TypeKind::Path(segs)))
    }

    /// Return type of `recv.name(args)` for a receiver of type `owner`.
    pub fn method_ret(&self, owner: &Type, name: &str, args: &[Arg]) -> Option<Type> {
        let o = self.norm_ty(owner);
        // a generic `S: Sequence` has an Array's algorithms, with Array results (#384)
        if let Some(el) = self.generic_seq_elem(&o) {
            return self.method_ret(&mk(TypeKind::Array(Box::new(el))), name, args);
        }
        // a generic `T: FloatingPoint` (or `Self` in `extension FloatingPoint`): the floating-point
        // methods that return their receiver's type, and the program's numeric-protocol extensions
        if let Some(float) = self.generic_numeric(&o) {
            if float && matches!(name, "squareRoot" | "rounded" | "truncatingRemainder" | "remainder" | "addingProduct") {
                return Some(o.clone());
            }
            let protos: &[&str] = if float { super::numeric_protocols_of("Double") } else { super::numeric_protocols_of("Int") };
            let f = protos.iter().filter(|p| !self.ix.protocols.contains_key(**p)).find_map(|p| self.method_on(p, name, args))?;
            return self.ret_of(&f, Some(&o));
        }
        // a requirement returning `Self` (or `Self?`) called on an `any P`: an `any P`
        // (`self_reqs.rs`, `existential_self_call`)
        if let TypeKind::Any(ps) = &o.kind
            && let [p] = ps.as_slice()
            && let Some((pn, _)) = single_name(p)
            && self.ix.protocols.contains_key(pn)
            && let Some(f) = self.method_on(pn, name, args)
            && !f.is_static
        {
            match f.ret.as_ref().map(|r| &r.kind) {
                Some(TypeKind::SelfType) => return Some(o.clone()),
                Some(TypeKind::Optional(w)) if matches!(w.kind, TypeKind::SelfType) => return Some(mk(TypeKind::Optional(Box::new(o.clone())))),
                // (`[Self]`, `[String: Self]`, of a class protocol: `class_self.rs`)
                Some(_) if self.ix.class_protocols.contains(pn) && f.ret.as_ref().is_some_and(super::mentions_self_value) => {
                    return f.ret.as_ref().map(|r| subst(r, &HashMap::default(), Some(&o)));
                }
                _ => {}
            }
        }
        // a lazy view (`xs.lazy`): `filter` and `prefix` keep it lazy; `first(where:)`, `min()`
        // and `max(by:)` give an element
        if let Some(e) = lazy_elem(&o) {
            return match name {
                "filter" | "prefix" | "dropFirst" | "drop" => Some(o.clone()),
                "first" | "min" | "max" => Some(mk(TypeKind::Optional(Box::new(e)))),
                // (`xs.lazy.compactMap { … }`: a lazy view of the array's result elements)
                "map" | "compactMap" => match self.method_ret(&mk(TypeKind::Array(Box::new(e))), name, args).map(|t| t.kind) {
                    Some(TypeKind::Array(r)) => Some(lazy_sequence(*r)),
                    _ => None,
                },
                _ => None,
            };
        }
        let owner_name = match self.recv_of(&o) {
            Recv::Crate(n) | Recv::Builtin(n) => n,
            Recv::Unknown => return self.requirement_method_ret(&o, name, args),
        };
        if let Some(f) = self.method_on(&owner_name, name, args) {
            return self.ret_of(&f, Some(&o)).or_else(|| self.generic_method_ret(&f, &o, args));
        }
        // a method of the program's `extension Collection` (or `Sequence`) called on its own
        // collection or a `Slice` of one: `Self`, `SubSequence`, `Index` and `Element` are the receiver's
        if let Some((sub, idx)) = self.collection_assoc_types(&o)
            && let Some(f) = ["Sequence", "Collection", "BidirectionalCollection", "RandomAccessCollection", "MutableCollection", "RangeReplaceableCollection"]
                .iter()
                .filter(|p| !self.ix.protocols.contains_key(**p))
                .find_map(|p| self.method_on(p, name, args))
        {
            let mut extra: HashMap<String, Type> = [("SubSequence".to_string(), sub)].into_iter().collect();
            if let Some(i) = idx {
                extra.insert("Index".into(), i);
            }
            if let Some(e) = self.user_collection_elem(&o) {
                extra.insert("Element".into(), e);
            }
            return self.generic_method_ret_with(&f, &o, args, extra);
        }
        // a member of the program's extension of a numeric protocol the number conforms to
        if let Some(f) = super::numeric_protocols_of(&owner_name).iter().filter(|p| !self.ix.protocols.contains_key(**p)).find_map(|p| self.method_on(p, name, args)) {
            return self.ret_of(&f, Some(&o));
        }
        // a method of the program's `extension Sequence` (or a collection protocol) called on an
        // Array, Set, Dictionary or String: its `Element` is the receiver's element
        if matches!(owner_name.as_str(), "Array" | "Set" | "Dictionary" | "String")
            && let Some(el) = match &o.kind {
                TypeKind::Dictionary(k, v) => Some(mk(TypeKind::Tuple(vec![(**k).clone(), (**v).clone()], vec![Some("key".into()), Some("value".into())]))),
                TypeKind::Path(segs) if owner_name == "Set" => segs[0].generic_args.first().cloned(),
                _ => self.seq_elem(&o),
            }
            && let Some(f) = ["Sequence", "Collection", "BidirectionalCollection", "RandomAccessCollection", "MutableCollection", "RangeReplaceableCollection"]
                .iter()
                .filter(|p| !self.ix.protocols.contains_key(**p))
                .find_map(|p| self.method_on(p, name, args))
        {
            let extra: HashMap<String, Type> = [("Element".to_string(), el)].into_iter().collect();
            return self.generic_method_ret_with(&f, &o, args, extra);
        }
        // an `OptionSet`'s set algebra (#153)
        if self.option_set_type(Some(&o)).is_some() {
            match name {
                "union" | "intersection" | "symmetricDifference" | "subtracting" => return Some(o.clone()),
                "remove" | "update" => return Some(mk(TypeKind::Optional(Box::new(o.clone())))),
                "isSubset" | "isSuperset" | "isDisjoint" => return Some(named_type("Bool")),
                _ => {}
            }
        }
        // `r.get()` of a `Result<T, E>`: its success value
        if name == "get"
            && args.is_empty()
            && let TypeKind::Path(segs) = &o.kind
            && let [seg] = segs.as_slice()
            && seg.name.name == "Result"
            && let [ok, _] = seg.generic_args.as_slice()
        {
            return Some(ok.clone());
        }
        let first = args.first().map(|a| &a.value);
        // `s.reduce(into: [Character: Int]()) { … }`: the accumulator's type, on any sequence
        if name == "reduce"
            && let Some(a) = args.first()
            && a.label.as_ref().is_some_and(|l| l.name == "into")
            && let Some(t) = self.type_of(&a.value)
        {
            return Some(self.norm_ty(&t));
        }
        // `opt.map { $0.area }` / `flatMap`: an Optional of the closure's result
        if let TypeKind::Optional(w) = &self.norm_ty(&o).kind
            && matches!(name, "map" | "flatMap")
            && let [Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }] = args
        {
            let r = self.norm_ty(&self.closure_result_type(c, std::slice::from_ref(&**w))?);
            return Some(match (name, &r.kind) {
                ("flatMap", TypeKind::Optional(_)) => r,
                _ => mk(TypeKind::Optional(Box::new(r))),
            });
        }
        // `xs.map { … }` / `compactMap`: the closure's result type, when it is known
        // (a Dictionary's elements are `(key: K, value: V)` pairs: `counts.map { ($1, $0) }`)
        let pair = |o: &Type| match &o.kind {
            TypeKind::Dictionary(k, v) => Some(mk(TypeKind::Tuple(vec![(**k).clone(), (**v).clone()], vec![Some("key".into()), Some("value".into())]))),
            _ => None,
        };
        if let (Some(el), [Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }]) = (self.seq_elem(&o).or_else(|| pair(&o)), args)
            && matches!(name, "map" | "compactMap")
        {
            // (`dict.map { ($1, $0) }`, `pairs.map { k, v in … }`: one parameter per component)
            let params = match self.norm_ty(&el).kind {
                TypeKind::Tuple(ts, _) if ts.len() >= 2 && closure_params_split(c) => ts,
                _ => vec![el],
            };
            let r = self.closure_result_type(c, &params)?;
            let r = match (name, self.norm_ty(&r).kind) {
                ("compactMap", TypeKind::Optional(i)) => *i,
                ("compactMap", _) => return None,
                _ => r,
            };
            // (a lazy view stays lazy: `orders.lazy.map(\.id)`)
            if lazy_elem(&o).is_some() {
                return Some(lazy_sequence(r));
            }
            return Some(mk(TypeKind::Array(Box::new(r))));
        }
        // `ids.compactMap(bank.balance)`: a function value's result
        if matches!(name, "map" | "compactMap")
            && let [Arg { value: f, label: None, .. }] = args
            && !matches!(f.kind, ExprKind::Closure(_))
            && self.seq_elem(&o).is_some()
            && let Some(ret) = self.function_value_ret(f)
        {
            let r = match (name, self.norm_ty(&ret).kind) {
                ("compactMap", TypeKind::Optional(i)) => *i,
                ("compactMap", _) => return None,
                (_, r) => mk(r),
            };
            if lazy_elem(&o).is_some() {
                return Some(lazy_sequence(r));
            }
            return Some(mk(TypeKind::Array(Box::new(r))));
        }
        // `parts.map(String.init)`: an Array of that type
        if name == "map"
            && let [Arg { value: Expr { kind: ExprKind::Member(t, n), .. }, label: None, .. }] = args
            && n.name == "init"
            && self.seq_elem(&o).is_some()
            && let Some(t) = super::expr::type_of_type_expr(t)
        {
            // a failable initializer gives optionals: a number from text, or a crate type's
            // `init?` taking one unlabeled value
            // `rows.map(Array.init)`: an Array of each element's elements
            let bare = match &t.kind {
                TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() => Some(segs[0].name.name.clone()),
                _ => None,
            };
            if let Some(tname) = bare.filter(|n| matches!(n.as_str(), "Array" | "Set") && !self.ix.structs.contains_key(n) && !self.ix.classes.contains_key(n)) {
                let el = self.seq_elem(&o)?;
                let text = self.is_type_named(&el, "String") || self.is_type_named(&el, "Substring");
                let inner = if text { named_type("Character") } else { self.seq_elem(&el)? };
                let t = if tname == "Array" { mk(TypeKind::Array(Box::new(inner))) } else { set_of(inner) };
                return Some(mk(TypeKind::Array(Box::new(t))));
            }
            let t = self.norm_ty(&t);
            let tname = crate::index::type_head_name(&t).unwrap_or_default();
            let from_text = self.seq_elem(&o).is_some_and(|e| self.is_type_named(&e, "String") || self.is_type_named(&e, "Substring") || self.is_type_named(&e, "Character"));
            let numeric = matches!(tname.as_str(), "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" | "Double" | "Float" | "Bool");
            let failable_init = self.ix.inits.get(&tname).is_some_and(|v| {
                let one: Vec<_> = v.iter().filter(|f| f.labels.len() == 1 && f.labels[0].is_none()).collect();
                !one.is_empty() && one.iter().all(|f| f.failable)
            });
            let t = if (numeric && from_text) || failable_init { mk(TypeKind::Optional(Box::new(t))) } else { t };
            return Some(mk(TypeKind::Array(Box::new(t))));
        }
        // `counts.mapValues { $0 * 2 }`, `compactMapValues`: a Dictionary of the closure's results
        if let (TypeKind::Dictionary(k, v), [Arg { value: Expr { kind: ExprKind::Closure(c), .. }, label: None, .. }]) = (&o.kind, args)
            && matches!(name, "mapValues" | "compactMapValues")
        {
            let r = self.closure_result_type(c, &[(**v).clone()])?;
            let r = match (name, self.norm_ty(&r).kind) {
                ("compactMapValues", TypeKind::Optional(i)) => *i,
                ("compactMapValues", _) => return None,
                _ => r,
            };
            return Some(mk(TypeKind::Dictionary(k.clone(), Box::new(r))));
        }
        // `logs.flatMap { $0.entries }`: an Array, of the closure's elements when they are known
        if let (TypeKind::Array(e), [Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }]) = (&o.kind, args)
            && name == "flatMap"
        {
            let el = match self.closure_result_type(c, &[(**e).clone()]).map(|r| self.norm_ty(&r).kind) {
                Some(TypeKind::Array(i)) => *i,
                _ => infer_ty(),
            };
            return Some(mk(TypeKind::Array(Box::new(el))));
        }
        let t = match (&o.kind, name) {
            (_, "contains" | "hasPrefix" | "hasSuffix" | "isEmpty") => named_type("Bool"),
            (TypeKind::Array(_), "firstIndex" | "lastIndex") => mk(TypeKind::Optional(Box::new(named_type("Int")))),
            (TypeKind::Array(e), "min" | "max" | "popLast" | "randomElement") if args.is_empty() => mk(TypeKind::Optional(e.clone())),
            // `it.next()` of an `AnyIterator<T>` (an `any IteratorProtocol<T>`)
            (TypeKind::Path(segs), "next") if args.is_empty() && segs.len() == 1 && segs[0].name.name == "AnyIterator" && segs[0].generic_args.len() == 1 && !self.ix.types.contains("AnyIterator") => {
                mk(TypeKind::Optional(Box::new(segs[0].generic_args[0].clone())))
            }
            // `first(where:)`, `last(where:)`, `min(by:)`, `max(by:)`
            (TypeKind::Array(e), "first" | "last" | "min" | "max") if matches!(args, [a] if matches!(a.value.kind, ExprKind::Closure(_))) => mk(TypeKind::Optional(e.clone())),
            (TypeKind::Array(e), "removeLast" | "removeFirst") if args.is_empty() => (**e).clone(),
            (TypeKind::Array(e), "remove") => (**e).clone(),
            (TypeKind::Array(_), "sorted" | "filter" | "shuffled" | "dropFirst" | "dropLast" | "prefix" | "suffix" | "reversed") => o.clone(),
            // the runtime's `reversed()`/`filter` on a String return a String
            // (and `dropFirst`/`dropLast`/`prefix`/`suffix`, Swift's `Substring`s, are Strings here)
            // (a program with an `extension Substring` beside another text type's that declares
            // the same member tells them apart: Swift calls the Substring one on these,
            // `super::text_ext_pick`)
            (TypeKind::Path(_), "dropFirst" | "dropLast" | "prefix" | "suffix")
                if self.substring_members() && (self.is_type_named(&o, "String") || self.is_type_named(&o, "Substring")) =>
            {
                named_type("Substring")
            }
            (TypeKind::Path(_), "reversed" | "filter" | "lowercased" | "uppercased" | "replacing" | "dropFirst" | "dropLast" | "prefix" | "suffix" | "trimmingPrefix")
                if self.is_type_named(&o, "String") || self.is_type_named(&o, "Substring") =>
            {
                named_type("String")
            }
            // `s.first { … }`, `s.max(by:)`, `s.randomElement()`: a `Character?`
            (TypeKind::Path(_), "first" | "last" | "min" | "max" | "randomElement")
                if (self.is_type_named(&o, "String") || self.is_type_named(&o, "Substring"))
                    && matches!(args, [] | [Arg { value: Expr { kind: ExprKind::Closure(_), .. }, .. }]) =>
            {
                mk(TypeKind::Optional(Box::new(named_type("Character"))))
            }
            // `firstRange(of:)`: a range of `String.Index`es (`Int` offsets)
            (TypeKind::Path(_), "firstRange") if self.is_type_named(&o, "String") => {
                let range = Type {
                    kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Range".into(), span: Span::DUMMY }, generic_args: vec![named_type("Int")] }]),
                    span: Span::DUMMY,
                };
                mk(TypeKind::Optional(Box::new(range)))
            }
            (TypeKind::Path(_), "sorted") if self.is_type_named(&o, "String") => mk(TypeKind::Array(Box::new(named_type("Character")))),
            // the runtime's `split` on a String returns `[String]` (#262)
            (TypeKind::Path(_), "split") if self.is_type_named(&o, "String") || self.is_type_named(&o, "Substring") => {
                mk(TypeKind::Array(Box::new(named_type(if self.substring_members() { "Substring" } else { "String" }))))
            }
            (TypeKind::Array(_), "joined") => named_type("String"),
            // the standard library's `split(separator:)` / `split(whereSeparator:)`: Arrays
            (TypeKind::Array(e), "split" | "chunks") => mk(TypeKind::Array(Box::new(mk(TypeKind::Array(e.clone()))))),
            // `(offset: Int, element: T)`
            (TypeKind::Array(e), "enumerated") if args.is_empty() => mk(TypeKind::Array(Box::new(mk(TypeKind::Tuple(
                vec![named_type("Int"), (**e).clone()],
                vec![Some("offset".into()), Some("element".into())],
            ))))),
            (TypeKind::Array(e), "reduce") => match first {
                Some(x) if !is_literalish(x) => self.type_of(x)?,
                // `shapes.reduce(0) { $0 + $1.area }`: the closure's result
                Some(_)
                    if let Some(Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }) = args.get(1)
                        && let Some(r) = self.reduce_result_type(c, e).filter(|r| self.numeric_of(r).is_some()) =>
                {
                    r
                }
                Some(_) if self.numeric_of(e).is_some() => (**e).clone(),
                _ => return None,
            },
            (TypeKind::Dictionary(_, v), "removeValue" | "updateValue") => mk(TypeKind::Optional(v.clone())),
            // a Set's algebra keeps its type; `sorted` is an Array (`a.intersection(b).map { $0.name }`)
            (TypeKind::Path(segs), _) if let [seg] = segs.as_slice() && seg.name.name == "Set" && let [e] = seg.generic_args.as_slice() => match name {
                "union" | "intersection" | "subtracting" | "symmetricDifference" | "filter" => o.clone(),
                "sorted" => mk(TypeKind::Array(Box::new(e.clone()))),
                "first" | "min" | "max" | "randomElement" | "popFirst" | "remove" => mk(TypeKind::Optional(Box::new(e.clone()))),
                _ => return None,
            },
            // `counts.sorted { … }`: an Array of `(key: K, value: V)`
            // `d.min { $0.value < $1.value }`, `d.first(where:)`: `(key: K, value: V)?`
            (TypeKind::Dictionary(k, v), "first" | "min" | "max" | "randomElement") if args.len() <= 1 && args.iter().all(|a| matches!(a.value.kind, ExprKind::Closure(_))) => {
                mk(TypeKind::Optional(Box::new(mk(TypeKind::Tuple(vec![(**k).clone(), (**v).clone()], vec![Some("key".into()), Some("value".into())])))))
            }
            // `d.filter { … }` is a Dictionary, as in Swift 4
            (TypeKind::Dictionary(..), "filter") => o.clone(),
            (TypeKind::Dictionary(k, v), "sorted" | "shuffled") => {
                mk(TypeKind::Array(Box::new(mk(TypeKind::Tuple(vec![(**k).clone(), (**v).clone()], vec![Some("key".into()), Some("value".into())])))))
            }
            (TypeKind::Path(_), "uppercased" | "lowercased") => named_type("String"),
            // floating-point methods that return their receiver's type
            (TypeKind::Path(_), "squareRoot" | "rounded" | "truncatingRemainder" | "remainder" | "addingProduct")
                if matches!(self.numeric_of(&o), Some("f64" | "f32")) || self.generic_numeric(&o) == Some(true) =>
            {
                o.clone()
            }
            _ => return None,
        };
        Some(self.norm_ty(&t))
    }

    /// The initializer requirement a construction `T(args)` of a generic parameter `T` (or
    /// `Self` in a protocol extension) calls, by the arguments' labels.
    pub fn generic_init_req(&self, n: &str, args: &[Arg]) -> Option<FuncInfo> {
        if !self.is_generic_name(n) {
            return None;
        }
        let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        self.generic_protocols(n).iter().flat_map(|p| self.ix.owners_for(p)).find_map(|p| self.ix.inits.get(&p).and_then(|v| v.iter().find(|f| f.labels == labels).cloned()))
    }

    fn call_type(&self, callee: &Expr, args: &[Arg]) -> Option<Type> {
        if let Some(v) = self.call_type_hooks(callee, args) {
            return v;
        }
        match &callee.kind {
            // `[Int]()`, `[String: Int]()`, `[Int](seq)`
            ExprKind::Array(_) | ExprKind::Dictionary(_) => self.call_type_kind_array(callee, args),
            ExprKind::Ident(_, _) => self.call_type_kind_ident(callee, args),
            ExprKind::SelfType => self.construct_type(&TypeRef::SelfType, args),
            // `Unicode.Scalar(v)`
            ExprKind::Member(..) if let Some(t) = self.type_ref_of(callee) => self.construct_type(&t, args),
            ExprKind::Member(_, _) => self.call_type_kind_member(callee, args),
            // `curry(add)(1)`: calling a returned closure (#163); `fns[0](2)`, `(f)(1)` (#317)
            ExprKind::Call(..) | ExprKind::Subscript(..) | ExprKind::Paren(..) => self.call_type_kind_call(callee),
            _ => None,
        }
    }

    /// Split out of `call_type` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn call_type_hooks(&self, callee: &Expr, args: &[Arg]) -> Option<Option<Type>> {
        // `std.collections.BTreeMap<String, Int>()`, `std.collections.VecDeque<Int>.new()`: the
        // Rust type, by its path (#442, #444)
        let spec = match &callee.kind {
            ExprKind::Specialize(..) if args.is_empty() => Some(callee),
            ExprKind::Member(b, n) if matches!(b.kind, ExprKind::Specialize(..)) && matches!(n.name.as_str(), "new" | "with_capacity" | "default") => Some(&**b),
            _ => None,
        };
        if let Some(spec) = spec
            && let ExprKind::Specialize(p, gargs) = &spec.kind
            && let Some(path) = self.crate_path(p)
            && path.len() >= 2
            && path.last().is_some_and(|n| n.name.chars().next().is_some_and(|c| c.is_uppercase()))
        {
            let last = path.len() - 1;
            let segs = path.into_iter().enumerate().map(|(i, name)| PathSegment { name, generic_args: if i == last { gargs.clone() } else { vec![] } }).collect();
            return Some(Some(Type { kind: TypeKind::Path(segs), span: callee.span }));
        }
        // a type member of a class with a metatype, through its metatype (`meta.rs`)
        if !self.ix.hierarchy.meta.is_empty() {
            if let ExprKind::Ident(id, g) = &callee.kind
                && id.name == "type"
                && g.is_empty()
                && !self.ix.funcs_by_base.contains_key("type")
                && let [a] = args
                && a.label.as_ref().is_some_and(|l| l.name == "of")
                && let Some(c) = self.type_of(&a.value).and_then(|t| self.class_of_type(&t)).filter(|c| self.is_meta_class(c))
            {
                return Some(Some(super::meta::metatype_of(&c)));
            }
            if let ExprKind::Member(base, name) = &callee.kind
                && let Some((x, recv)) = self.meta_base(base)
            {
                // `t.init()` with `t: V.Type`, `V: Vehicle`: a `V`
                if name.name == "init"
                    && let super::meta::MetaRecv::Generic(v, _) = &recv
                {
                    return Some(Some(named_type(v)));
                }
                if name.name == "init" {
                    // (an `init?` makes an optional, #553)
                    let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                    let failable = self.ix.inits.get(&x).is_some_and(|v| v.iter().any(|f| f.failable && f.labels == labels));
                    let t = named_type(&x);
                    return Some(Some(if failable { Type { span: t.span, kind: TypeKind::Optional(Box::new(t)) } } else { t }));
                }
                if let Some(y) = self.static_declarer(&x, &name.name)
                    && let Some(f) = self.method_on(&y, &name.name, args)
                {
                    let o = named_type(&x);
                    return Some(self.ret_of(&f, Some(&o)).or_else(|| self.generic_method_ret(&f, &o, args)));
                }
            }
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_type_kind_array(&self, callee: &Expr, args: &[Arg]) -> Option<Type> {
        let (ExprKind::Array(_) | ExprKind::Dictionary(_)) = &callee.kind else { unreachable!() };
        let t = super::expr::type_of_type_expr(callee)?;
        let repeating = matches!(args, [a, c] if a.label.as_ref().is_some_and(|l| l.name == "repeating") && c.label.as_ref().is_some_and(|l| l.name == "count"));
        (repeating || args.len() <= 1 && args.iter().all(|a| a.label.is_none())).then(|| self.norm_ty(&t))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_type_kind_ident(&self, callee: &Expr, args: &[Arg]) -> Option<Type> {
        let ExprKind::Ident(id, gargs) = &callee.kind else { unreachable!() };
        // `truncatingRemainder(dividingBy: 1)` in `extension FloatingPoint`: a method of `Self`
        if gargs.is_empty()
            && self.self_type_name().as_deref() == Some("Self")
            && self.generic_numeric(&named_type("Self")).is_some()
            && let Some(t) = self.method_ret(&named_type("Self"), &id.name, args)
        {
            return Some(t);
        }
        // `sorted()` in `extension Collection`: a method of the standard protocol, typed as
        // `self.sorted()` is (the extension's `self` is the receiver's type, `[Element]`)
        if gargs.is_empty()
            && self.self_type_name().is_some_and(|n| (super::is_collection_protocol(&n) || matches!(n.as_str(), "Sequence" | "Array")) && !self.ix.types.contains(&n))
            && self.ix.candidates(&id.name, false).is_empty()
            && self.var_type(&id.name).is_none()
            && let recv = (Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: callee.span }), id.clone()), span: callee.span })
            && let Some(t) = self.call_type(&recv, args)
        {
            return Some(t);
        }
        if gargs.is_empty()
            && let Some(k) = self.implicit_member_of(id)
        {
            let sname = self.self_type_name()?;
            // a requirement (or extension method) called in the protocol's own extension:
            // its declared result, in the protocol's terms (`Value?`)
            if self.ix.protocols.contains_key(&sname)
                && matches!(k, MemberKind::Method)
                && let Some(f) = self.method_on(&sname, &id.name, args)
                && let Some(r) = f.ret.as_ref()
                && f.generics.is_empty()
                && !matches!(r.kind, TypeKind::SelfType)
            {
                return Some(self.norm_ty(r));
            }
            let owner = named_type(&sname);
            return match k {
                MemberKind::Method | MemberKind::StaticMethod => self.method_ret(&owner, &id.name, args),
                _ => None,
            };
        }
        // `withTaskGroup(of: T.self) { group in …; return all }`: the body's result (#272)
        if gargs.is_empty()
            && matches!(id.name.as_str(), "withTaskGroup" | "withThrowingTaskGroup")
            && self.var_type(&id.name).is_none()
            && !self.ix.funcs_by_base.contains_key(&id.name)
        {
            if let Some(a) = args.iter().find(|a| a.label.as_ref().is_some_and(|l| l.name == "returning"))
                && let ExprKind::Member(t, n) = &a.value.kind
                && n.name == "self"
            {
                return super::expr::type_of_type_expr(t).map(|t| self.norm_ty(&t));
            }
            let Some(ExprKind::Closure(c)) = args.last().map(|a| &a.value.kind) else { return None };
            return self.body_result_type(c);
        }
        if let Some(t) = self.type_ref_of_ident(id, gargs) {
            return self.construct_type(&t, args);
        }
        if let Some(t) = self.var_type(&id.name) {
            return match t.kind {
                TypeKind::Function { ret, .. } => Some(self.norm_ty(&ret)),
                // `f(3)` with `callAsFunction` (#154)
                _ => self.method_ret(&t, "callAsFunction", args),
            };
        }
        // a nested function of this or an enclosing body (#317)
        if gargs.is_empty()
            && let Some(r) = self.fns.iter().rev().find_map(|f| f.local_fn_rets.get(&id.name))
        {
            return Some(r.clone());
        }
        if self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) {
            // `c(1)` with `let c = { (a: Int) -> String in … }` (#317)
            return match self.norm_ty(&self.type_of(callee)?).kind {
                TypeKind::Function { ret, .. } => Some(self.norm_ty(&ret)),
                _ => None,
            };
        }
        let cands = self.ix.candidates(&id.name, false);
        if let Some(f) = cands.iter().find(|f| match_args(&f.params, args).is_some()) {
            return self.ret_of(f, None).or_else(|| self.generic_ret_of(f, args));
        }
        if cands.is_empty() && matches!(id.name.as_str(), "abs" | "min" | "max") {
            let vals: Vec<&Expr> = args.iter().map(|a| &a.value).collect();
            return self.range_bound_type(&vals);
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_type_kind_member(&self, callee: &Expr, args: &[Arg]) -> Option<Type> {
        let ExprKind::Member(base, name) = &callee.kind else { unreachable!() };
        if let Some(t) = self.type_ref_of(base) {
            let tname = match &t {
                TypeRef::Named(n, _) | TypeRef::Builtin(n, _) => n.clone(),
                TypeRef::SelfType => self.self_type_name()?,
            };
            if let Some((_, c)) = self.ix.case_in(&tname, &name.name) {
                return Some(match &t {
                    TypeRef::Named(n, g) if !g.is_empty() => Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.clone(), span: Span::DUMMY }, generic_args: g.clone() }]), span: Span::DUMMY },
                    _ => self.infer_case_args(&tname, c, args),
                });
            }
            if name.name == "init" {
                return self.construct_type(&t, args);
            }
            // `T.init_ts…(…)`: the initializer overload resolution chose (#326)
            if super::expr::is_init_overload(&name.name) {
                return self.construct_type_with(&t, args, Some(&name.name));
            }
            // `Double.random(in: 0..<1)`, `Bool.random()`
            if let TypeRef::Builtin(b, _) = &t
                && name.name == "random"
                && (super::ty::is_primitive_numeric(b) || b == "Bool")
            {
                return Some(named_type(b));
            }
            // `T.make()` with `T: P`: the static requirement's result, `Self` as `T`
            if self.is_generic_name(&tname) && tname != "Self" {
                return self.requirement_method_ret(&named_type(&tname), &name.name, args);
            }
            let f = self.method_on(&tname, &name.name, args)?;
            return self.ret_of(&f, Some(&named_type(&tname)));
        }
        // `w.prefix(1).uppercased()`: Swift's case conversions return a String whatever
        // the (text) receiver, unless a crate method of that name could be meant
        let text_method = args.is_empty() && matches!(name.name.as_str(), "uppercased" | "lowercased") && !self.ix.methods.contains_key(&name.name);
        // `line.split_whitespace().map { … }`: Swift's algorithms on a Rust iterator are
        // eager and return an Array (#427)
        let iter_algorithm = matches!(name.name.as_str(), "map" | "filter" | "compactMap" | "flatMap")
            && matches!(args, [Arg { value: Expr { kind: ExprKind::Closure(_), .. }, .. }])
            && !self.ix.methods.contains_key(&name.name)
            && matches!(&base.kind, ExprKind::Call(f, _) if matches!(&f.kind, ExprKind::Member(_, m) if RUST_ITERATOR_METHODS.contains(&m.name.as_str()) && !self.ix.methods.contains_key(&m.name)));
        // `(0..<n).map { … }`: a range's algorithms are a sequence's, with Array results
        let mut range = base;
        while let ExprKind::Paren(i) = &range.kind {
            range = i;
        }
        if matches!(range.kind, ExprKind::Range(..) | ExprKind::Binary(BinOp::RangeHalfOpen | BinOp::RangeClosed, ..))
            && matches!(name.name.as_str(), "map" | "compactMap" | "flatMap" | "filter" | "reversed" | "sorted" | "shuffled")
            && let Some(el) = self.elem_type(range)
            && let Some(t) = self.method_ret(&mk(TypeKind::Array(Box::new(el))), &name.name, args)
        {
            return Some(t);
        }
        // `zip(r, c).map(*)`: an operator over each pair, an Array of the operands' type
        if name.name == "map"
            && let [Arg { value: Expr { kind: ExprKind::OperatorRef(op), .. }, label: None, .. }] = args
            && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem)
            && let Some(TypeKind::Tuple(ts, _)) = self.elem_type(base).map(|t| self.norm_ty(&t).kind)
            && let [a, b] = ts.as_slice()
            && crate::overloads::type_text(a) == crate::overloads::type_text(b)
        {
            return Some(mk(TypeKind::Array(Box::new(a.clone()))));
        }
        let Some(bt) = self.type_of(base) else {
            if iter_algorithm {
                return Some(mk(TypeKind::Array(Box::new(infer_ty()))));
            }
            return text_method.then(|| named_type("String"));
        };
        self.method_ret(&bt, &name.name, args).or_else(|| text_method.then(|| named_type("String")))
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_type_kind_call(&self, callee: &Expr) -> Option<Type> {
        let (ExprKind::Call(..) | ExprKind::Subscript(..) | ExprKind::Paren(..)) = &callee.kind else { unreachable!() };
        match self.norm_ty(&self.type_of(callee)?).kind {
            TypeKind::Function { ret, .. } => Some(self.norm_ty(&ret)),
            _ => None,
    }
    }

    /// The function type of the name of a crate function used as a value (`compose(inc, add)`):
    /// one non-generic, non-throwing function of that name, not shadowed by a local (#163).
    fn fn_name_type(&self, name: &str) -> Option<Type> {
        if self.fns.iter().any(|f| f.locals.contains(name)) {
            return None;
        }
        let [f] = self.ix.funcs_by_base.get(name)?.as_slice() else { return None };
        if !f.generics.is_empty() || f.throws || f.modes.iter().any(|m| *m != ParamMode::Owned) {
            return None;
        }
        let ret = f.ret.clone().unwrap_or_else(|| mk(TypeKind::Tuple(vec![], vec![])));
        Some(mk(TypeKind::Function { params: f.param_types.clone(), effects: Default::default(), ret: Box::new(ret) }))
    }

    /// `Wrapper(value: 1.5)` → `Wrapper<Double>`: generic arguments of a memberwise
    /// construction, from the types of arguments for fields declared as a bare parameter.
    fn infer_struct_args(&self, n: &str, ty: Type, args: &[Arg]) -> Type {
        let Some(info) = self.ix.structs.get(n) else { return ty };
        if info.generic_params.is_empty() || !matches!(&ty.kind, TypeKind::Path(segs) if segs[0].generic_args.is_empty()) {
            return ty;
        }
        let mut found = vec![];
        for gp in &info.generic_params {
            let t = info.fields.iter().find_map(|(f, ft)| {
                let (fname, _) = single_name(ft.as_ref()?)?;
                if fname != gp {
                    return None;
                }
                let a = args.iter().find(|a| a.label.as_ref().is_some_and(|l| &l.name == f))?;
                self.type_of(&a.value)
            });
            match t {
                Some(t) => found.push(t),
                None => return ty,
            }
        }
        Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.to_string(), span: Span::DUMMY }, generic_args: found }]), span: Span::DUMMY }
    }

    /// The type arguments of a generic type constructed through an explicit `init`, bound from
    /// the arguments passed for parameters that mention them: `Node(1)` → `Node<Int>` (#327).
    /// Left bare when a parameter is not bound by the arguments.
    fn infer_init_args(&self, n: &str, ty: Type, f: &FuncInfo, args: &[Arg]) -> Type {
        let Some(info) = self.ix.structs.get(n) else { return ty };
        if info.generic_params.is_empty() || !matches!(&ty.kind, TypeKind::Path(segs) if segs[0].generic_args.is_empty()) {
            return ty;
        }
        let Some(map) = match_args(&f.params, args) else { return ty };
        let mut found = vec![];
        for gp in &info.generic_params {
            // an `init<T>` whose own parameter shadows the type's
            if f.generics.contains(gp) {
                return ty;
            }
            let t = f.params.iter().zip(&map).find_map(|(p, m)| {
                let at = match m {
                    super::expr::ArgMap::Arg(i) => self.type_of(&args[*i].value)?,
                    super::expr::ArgMap::Variadic(ix) => mk(TypeKind::Array(Box::new(self.type_of(&args[*ix.first()?].value)?))),
                    super::expr::ArgMap::Default => return None,
                };
                // a variadic parameter's type is already the array (`T...` is `[T]`)
                super::item::bind_assoc(&p.ty, &self.norm_cow(&at), gp)
            });
            match t {
                Some(t) => found.push(t),
                None => return ty,
            }
        }
        Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.to_string(), span: Span::DUMMY }, generic_args: found }]), span: Span::DUMMY }
    }

    /// The type arguments of a generic enum built by a case with a payload, bound from the
    /// payload values: `Tree.leaf(1)` → `Tree<Int>` (#327). Left bare when one is not bound.
    fn infer_case_args(&self, n: &str, c: &crate::index::CaseInfo, args: &[Arg]) -> Type {
        let bare = named_type(n);
        let Some(gps) = self.ix.enum_generics.get(n) else { return bare };
        if args.len() != c.declared_payload_types.len() {
            return bare;
        }
        let mut found = vec![];
        for gp in gps {
            let t = c.declared_payload_types.iter().zip(args).find_map(|(pt, a)| super::item::bind_assoc(pt, &self.norm_cow(&self.type_of(&a.value)?), gp));
            match t {
                Some(t) => found.push(t),
                None => return bare,
            }
        }
        Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.to_string(), span: Span::DUMMY }, generic_args: found }]), span: Span::DUMMY }
    }

    fn construct_type(&self, t: &TypeRef, args: &[Arg]) -> Option<Type> {
        self.construct_type_with(t, args, None)
    }

    /// The initializer of `n` a construction with `args` calls: the one named `pick` (an
    /// overload's `init_ts…`, #326), else the one its labels choose.
    fn init_for(&self, n: &str, args: &[Arg], pick: Option<&str>) -> Option<FuncInfo> {
        match pick {
            Some(p) => self.ix.inits.get(n)?.iter().find(|f| f.mangled == crate::index::mangle(p, &f.labels)).cloned(),
            None => self.method_on(n, "init", args),
        }
    }

    fn construct_type_with(&self, t: &TypeRef, args: &[Arg], pick: Option<&str>) -> Option<Type> {
        let (n, gargs) = match t {
            TypeRef::Named(n, g) | TypeRef::Builtin(n, g) => (n.clone(), g.clone()),
            TypeRef::SelfType => (self.self_type_name()?, vec![]),
        };
        if let TypeRef::Builtin(b, _) = t {
            return match b.as_str() {
                // an empty collection with its element types written: `Set<Int>()`, `[String: Int]()`
                "Array" if args.is_empty() && gargs.len() == 1 => Some(mk(TypeKind::Array(Box::new(gargs[0].clone())))),
                "Dictionary" if args.is_empty() && gargs.len() == 2 => Some(mk(TypeKind::Dictionary(Box::new(gargs[0].clone()), Box::new(gargs[1].clone())))),
                "Set" if args.is_empty() && gargs.len() == 1 => Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Set".into(), span: Span::DUMMY }, generic_args: gargs }]), span: Span::DUMMY }),
                // `[Int](repeating: 0, count: n)`, `[Int](xs)`: the element type is written
                "Array" if gargs.len() == 1 => Some(mk(TypeKind::Array(Box::new(gargs[0].clone())))),
                "Array" if matches!(args, [a, c] if a.label.as_ref().is_some_and(|l| l.name == "repeating") && c.label.as_ref().is_some_and(|l| l.name == "count")) => {
                    Some(mk(TypeKind::Array(Box::new(self.type_of(&args[0].value)?))))
                }
                "Dictionary" if gargs.len() == 2 => Some(mk(TypeKind::Dictionary(Box::new(gargs[0].clone()), Box::new(gargs[1].clone())))),
                // `Array("abc")`, `Array(xs.prefix(2))`: the sequence's elements (#138)
                "Array" if matches!(args, [a] if a.label.is_none()) => {
                    let st = self.type_of(&args[0].value)?;
                    Some(mk(TypeKind::Array(Box::new(self.seq_elem(&self.norm_cow(&st))?))))
                }
                // `Dictionary(grouping: words, by: { $0.first! })`: `[Key: [Element]]` (#138)
                "Dictionary" if matches!(args, [a, b] if a.label.as_ref().is_some_and(|l| l.name == "grouping") && b.label.as_ref().is_some_and(|l| l.name == "by")) => {
                    let el = self.seq_elem(&self.norm_ty(&self.type_of(&args[0].value)?))?;
                    let ExprKind::Closure(c) = &args[1].value.kind else { return None };
                    let k = self.closure_result_type(c, std::slice::from_ref(&el))?;
                    Some(mk(TypeKind::Dictionary(Box::new(k), Box::new(mk(TypeKind::Array(Box::new(el)))))))
                }
                // `Dictionary(uniqueKeysWithValues: zip(keys, values))`: the pairs' types
                // (`Dictionary(pairs, uniquingKeysWith: { a, _ in a })` too)
                "Dictionary"
                    if matches!(args, [a] if a.label.as_ref().is_some_and(|l| l.name == "uniqueKeysWithValues"))
                        || matches!(args, [a, b] if a.label.is_none() && b.label.as_ref().is_some_and(|l| l.name == "uniquingKeysWith")) =>
                {
                    let el = self.elem_type(&args[0].value)?;
                    let TypeKind::Tuple(ts, _) = self.norm_ty(&el).kind else { return None };
                    let [k, v] = <[Type; 2]>::try_from(ts).ok()?;
                    Some(mk(TypeKind::Dictionary(Box::new(k), Box::new(v))))
                }
                // `Set<Job>(jobs)`, `Set(jobs)`: the sequence's elements
                "Set" if gargs.len() == 1 => Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Set".into(), span: Span::DUMMY }, generic_args: gargs }]), span: Span::DUMMY }),
                "Set" if matches!(args, [a] if a.label.is_none()) => {
                    let st = self.type_of(&args[0].value)?;
                    let el = self.seq_elem(&self.norm_cow(&st))?;
                    Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Set".into(), span: Span::DUMMY }, generic_args: vec![el] }]), span: Span::DUMMY })
                }
                // `Result<Int, any Error>(catching: …)`: the written arguments; `Result { try … }`:
                // the closure's result, and `any Error`
                "Result" if gargs.len() == 2 => Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Result".into(), span: Span::DUMMY }, generic_args: gargs }]), span: Span::DUMMY }),
                "Result" if matches!(args, [a] if a.label.as_ref().is_none_or(|l| l.name == "catching")) => {
                    let ExprKind::Closure(c) = &args[0].value.kind else { return None };
                    let ok = self.body_result_type(c).or_else(|| self.calls_void_function(c).then(|| mk(TypeKind::Tuple(vec![], vec![]))))?;
                    let err = self.do_body_error_type(&c.body).unwrap_or_else(|| mk(TypeKind::Any(vec![named_type("Error")])));
                    Some(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Result".into(), span: Span::DUMMY }, generic_args: vec![ok, err] }]), span: Span::DUMMY })
                }
                "Array" | "Set" | "Dictionary" | "Optional" | "Result" => None,
                // `UnicodeScalar(v)` is failable unless `v` is a `UInt8`
                "UnicodeScalar" => match args {
                    [a] if a.label.is_none() && super::expr::byte_literal(&a.value) => Some(named_type(b)),
                    [a] if a.label.is_none() => match self.type_of(&a.value).as_ref().and_then(|t| self.numeric_of(t)) {
                        Some("u8") => Some(named_type(b)),
                        Some(_) => Some(mk(TypeKind::Optional(Box::new(named_type(b))))),
                        None => None,
                    },
                    _ => None,
                },
                // `Int("12")` is failable
                _ if (super::ty::is_primitive_numeric(b) || b == "Bool") && matches!(args, [a] if a.label.is_none() && (matches!(a.value.kind, ExprKind::Str(_)) || self.type_of(&a.value).is_some_and(|t| self.is_type_named(&t, "String") || self.is_type_named(&t, "Substring")))) => {
                    Some(mk(TypeKind::Optional(Box::new(named_type(b)))))
                }
                // `Int8(exactly: x)` and `Int(_:radix:)` are failable
                _ if super::ty::is_primitive_numeric(b)
                    && (matches!(args, [a] if a.label.as_ref().is_some_and(|l| l.name == "exactly"))
                        || matches!(args, [_, r] if r.label.as_ref().is_some_and(|l| l.name == "radix"))) =>
                {
                    Some(mk(TypeKind::Optional(Box::new(named_type(b)))))
                }
                _ => Some(named_type(b)),
            };
        }
        let ty = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.clone(), span: Span::DUMMY }, generic_args: gargs }]), span: Span::DUMMY };
        // `T(v: 1)` for a generic `T: P`: `P`'s initializer requirement (`init?` makes an optional)
        if let Some(f) = self.generic_init_req(&n, args) {
            return Some(if f.failable { mk(TypeKind::Optional(Box::new(ty))) } else { ty });
        }
        if self.ix.enums.contains_key(&n)
            && let Some(f) = self.init_for(&n, args, pick).filter(|f| f.failable)
        {
            // `E(rawValue: v)`
            let _ = f;
            return Some(mk(TypeKind::Optional(Box::new(ty))));
        }
        if self.ix.structs.contains_key(&n) {
            // an initializer of a protocol extension (`init?(from:)` of `extension Model`), when
            // the struct has none with these labels (as `expr.rs` constructs it)
            let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
            if !self.ix.inits.get(&n).is_some_and(|fs| fs.iter().any(|f| f.labels == labels))
                && let Some(f) = self.ix.owners_for(&n).into_iter().filter(|o| self.ix.protocols.contains_key(o)).find_map(|o| {
                    self.ix.inits.get(&o)?.iter().find(|f| f.labels == labels && f.generics.is_empty() && match_args(&f.params, args).is_some()).cloned()
                })
                && !labels.is_empty()
            {
                return Some(if f.failable { mk(TypeKind::Optional(Box::new(ty))) } else { ty });
            }
            if let Some(f) = self.init_for(&n, args, pick).filter(|f| f.is_static && self.ix.inits.get(&n).is_some_and(|v| v.iter().any(|i| i.mangled == f.mangled))) {
                let ty = self.infer_init_args(&n, ty, &f, args);
                return Some(if f.failable { mk(TypeKind::Optional(Box::new(ty))) } else { ty });
            }
            // (a failable initializer with these labels was not picked: unknown; the memberwise
            // initializer of a struct whose initializers are all in extensions: the struct)
            let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
            if self.ix.inits.get(&n).is_some_and(|v| v.iter().any(|i| i.failable && (i.labels == labels || self.ix.structs[&n].body_init))) {
                return None;
            }
            return Some(self.infer_struct_args(&n, ty, args));
        }
        // `BTreeMap<String, Int>()`: a type that is not the program's, constructed with its type
        // arguments written (`new()`), is that type (#427)
        if matches!(t, TypeRef::Named(..)) && !ty_has_no_args(&ty) && args.is_empty() && !self.ix.types.contains(&n) && !self.is_generic_name(&n) {
            return Some(ty);
        }
        None
    }
}

/// What `scope_save` keeps of the current function's state, for `scope_restore`.
#[derive(Default)]
pub struct ScopeSave {
    vars: HashMap<String, Type>,
    /// nested functions' signatures (`local_fn_params`, `nested_outer_generics`): one declared
    /// in the scope ends with it
    local_fn_params: HashMap<String, Vec<Type>>,
    nested_outer_generics: HashMap<String, Vec<String>>,
    ref_captures: HashMap<String, super::RefOwnership>,
    binding_gen: HashMap<String, u32>,
    lifted_fns: HashMap<String, super::lifted::Lifted>,
    /// names reached through a reference (`inout` parameters, captured cells): a binding of the
    /// same name inside the scope hides one only until the scope ends
    deref_names: crate::fx::HashSet<String>,
    ref_binds: crate::fx::HashSet<String>,
    /// boxed variables (`boxes.rs`): one declared in the scope ends with it, one a binding in it
    /// hides is in scope again
    boxed_vars: HashMap<String, Option<Type>>,
    box_fns: crate::fx::HashSet<String>,
}

fn ty_has_no_args(t: &Type) -> bool {
    matches!(&t.kind, TypeKind::Path(segs) if segs.iter().all(|s| s.generic_args.is_empty()))
}

/// The type `Any`, unqualified.
pub fn is_bare_any(t: &Type) -> bool {
    matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Any" && s[0].generic_args.is_empty())
}

/// `xs` for an argument `borrow xs`, else the argument.
fn unborrowed(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Ownership(OwnershipOp::Borrow, x) => x,
        _ => e,
    }
}

impl<'a> Lcx<'a> {
    /// A custom operator's use (`a <> b`, parsed as `__op_lt_gt(a, b)`) whose function is a
    /// static member of an operand's type (`static func <> (a: V, b: V) -> V`, a protocol's
    /// requirement for `M: Monoid`): the call through that type, `V.__op_lt_gt(a, b)`. `None`
    /// for a free operator function, which the call reaches as it is.
    /// `a <>= b` with `func <>= (lhs: inout V, rhs: V)`: Swift passes an operator's `inout`
    /// operand implicitly, so the call is `__op_lt_gt_eq(&a, b)`.
    /// The implementations of the operator function `name` (`__op_lt_gt`): the free functions,
    /// then each type's static ones, with their parameter types and modes. Overloads renamed
    /// apart (`func ** (Int, Int)` and `func ** (Double, Double)`) count under their shared name.
    pub fn operator_impls(&self, name: &str) -> Vec<OperatorImpl> {
        let mut out = vec![];
        let free_renamed: Vec<&str> = self.overloads.iter().filter(|(k, _)| k.0.is_none() && k.2 == name).flat_map(|(_, cs)| cs.iter().map(|c| c.name.as_str())).collect();
        for n in std::iter::once(name).chain(free_renamed) {
            for f in self.ix.funcs_by_base.get(n).into_iter().flatten() {
                out.push(OperatorImpl { owner: None, params: f.param_types.clone(), modes: f.modes.clone(), generics: f.generics.clone() });
            }
        }
        let member_renamed: Vec<(&str, &str)> = self.overloads.iter().filter(|(k, _)| k.0.is_some() && k.2 == name).flat_map(|(k, cs)| cs.iter().map(move |c| (k.0.as_deref().unwrap_or(""), c.name.as_str()))).collect();
        let bases = std::iter::once((None, name)).chain(member_renamed.iter().map(|(o, n)| (Some(*o), *n)));
        for (only, n) in bases {
            for (owner, f) in self.ix.methods_by_base.get(n).into_iter().flatten() {
                if f.is_static && only.is_none_or(|o| o == owner) {
                    out.push(OperatorImpl { owner: Some(owner.clone()), params: f.param_types.clone(), modes: f.modes.clone(), generics: f.generics.clone() });
                }
            }
        }
        out
    }

    /// The type an operator's operand has, for choosing an implementation (a literal: its
    /// default type).
    fn operand_type(&self, v: &Expr) -> Option<Type> {
        match self.type_of(v) {
            Some(t) => Some(self.norm_ty(&t)),
            None => match &v.kind {
                ExprKind::Str(_) => Some(named_type("String")),
                ExprKind::Int(_) => Some(named_type("Int")),
                ExprKind::Float(_) => Some(named_type("Double")),
                _ => None,
            },
        }
    }

    /// Can an operand go to a parameter of type `p` of `imp`? (Lenient: an operand whose type is
    /// not known, or a generic parameter, fits; an integer literal fits any number type.)
    fn operand_fits(&self, v: &Expr, p: &Type, imp: &OperatorImpl) -> bool {
        let head = |t: &Type| match &t.kind {
            TypeKind::Path(segs) if segs.len() == 1 => Some(segs[0].name.name.clone()),
            TypeKind::Array(_) => Some("Array".into()),
            TypeKind::Dictionary(..) => Some("Dictionary".into()),
            TypeKind::Optional(_) => Some("Optional".into()),
            _ => None,
        };
        let Some(ph) = head(p) else { return true };
        if imp.generics.contains(&ph) || ph == "Self" || !self.ix.types.contains(&ph) && builtin_type(&ph).is_none() && !matches!(ph.as_str(), "Array" | "Dictionary" | "Optional" | "Set") {
            return true;
        }
        // `2 <> x`: an integer literal is any number type's
        if matches!(v.kind, ExprKind::Int(_)) && (matches!(ph.as_str(), "Double" | "Float" | "Float32" | "Float64") || ph.starts_with("Int") || ph.starts_with("UInt")) {
            return true;
        }
        match self.operand_type(v).as_ref().and_then(head) {
            Some(ah) => ah == ph,
            None => true,
        }
    }

    /// The implementations of a call of the operator function `name` that its operands fit.
    fn fitting_operator_impls(&self, name: &str, args: &[Arg]) -> Vec<OperatorImpl> {
        self.operator_impls(name)
            .into_iter()
            .filter(|imp| imp.params.len() == args.len() && args.iter().zip(&imp.params).all(|(a, p)| {
                let v = match &a.value.kind {
                    ExprKind::InOut(v) => &**v,
                    _ => &a.value,
                };
                self.operand_fits(v, p, imp)
            }))
            .collect()
    }

    /// `a <> b` where the implementation it calls takes its first parameter `inout`:
    /// `__op_lt_gt(&a, b)` (the implementation the operands select decides, not any function
    /// of the name).
    pub fn operator_inout_args(&self, e: &Expr) -> Option<Expr> {
        let ExprKind::Call(callee, args) = &e.kind else { return None };
        let (owner, name) = match &callee.kind {
            ExprKind::Ident(id, _) => (None, &id.name),
            ExprKind::Member(o, id) => match &o.kind {
                ExprKind::Ident(oid, _) => (Some(oid.name.clone()), &id.name),
                _ => return None,
            },
            _ => return None,
        };
        if !name.starts_with("__op") || rustyswift_syntax::token::operator_of_fn_name(name).is_none() {
            return None;
        }
        let first = args.first()?;
        if matches!(first.value.kind, ExprKind::InOut(_)) {
            return None;
        }
        let fits = self.fitting_operator_impls(name, args);
        let inout = fits.iter().filter(|i| i.owner == owner).any(|i| i.modes.first() == Some(&ParamMode::Inout));
        if !inout {
            return None;
        }
        let mut args = args.clone();
        let v = args[0].value.clone();
        args[0].value = Expr { kind: ExprKind::InOut(Box::new(v)), span: args[0].value.span };
        Some(Expr { kind: ExprKind::Call(callee.clone(), args), span: e.span })
    }

    /// Does any function, static method or protocol requirement implement the operator function
    /// `name`?
    pub fn operator_implemented(&self, name: &str) -> bool {
        !self.operator_impls(name).is_empty()
            || self.ix.methods_by_base.contains_key(name)
            || self.ix.protocols.values().any(|p| p.methods.iter().any(|m| m == name || m.starts_with(&format!("{name}("))))
    }

    /// `a <> b` with `<>` a static method of an operand's type (or a protocol requirement):
    /// `T.__op_lt_gt(a, b)`, with `T` the type whose implementation the operands fit (and its
    /// generic arguments: `Box<Double>.__op_lt_gt(b, 2)`). `None` when a free function fits.
    pub fn operator_member_call(&self, e: &Expr) -> Option<Expr> {
        let ExprKind::Call(callee, args) = &e.kind else { return None };
        let ExprKind::Ident(id, g) = &callee.kind else { return None };
        if !g.is_empty() || !id.name.starts_with("__op") || rustyswift_syntax::token::operator_of_fn_name(&id.name).is_none() {
            return None;
        }
        if self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) {
            return None;
        }
        let fits = self.fitting_operator_impls(&id.name, args);
        if fits.iter().any(|i| i.owner.is_none()) {
            return None;
        }
        let has_free = self.operator_impls(&id.name).iter().any(|i| i.owner.is_none());
        let has_member = self.ix.methods_by_base.contains_key(&id.name) || self.operator_impls(&id.name).iter().any(|i| i.owner.is_some());
        let requirement = self.ix.protocols.values().any(|p| p.methods.iter().any(|m| m == &id.name || m.starts_with(&format!("{}(", id.name))));
        if !has_member && !requirement || has_free && fits.is_empty() && !requirement {
            return None;
        }
        // each operand's type, in order: the first whose type has a fitting implementation
        // (or, for a protocol requirement, the first with a named type)
        let owner = args.iter().find_map(|a| {
            let t = self.operand_type(&a.value)?;
            let (name, gargs) = match &t.kind {
                TypeKind::Path(segs) if segs.len() == 1 => (segs[0].name.name.clone(), segs[0].generic_args.clone()),
                TypeKind::SelfType => ("Self".to_string(), vec![]),
                TypeKind::Array(e) => ("Array".to_string(), vec![(**e).clone()]),
                TypeKind::Dictionary(k, v) => ("Dictionary".to_string(), vec![(**k).clone(), (**v).clone()]),
                _ => return None,
            };
            // (a generic parameter `M: Monoid` or an existential reaches the requirement)
            let ok = fits.iter().any(|i| i.owner.as_deref() == Some(name.as_str()))
                || requirement && (fits.is_empty() || self.is_generic_name(&name) || self.ix.protocols.contains_key(&name))
                || name == "Self";
            ok.then_some((name, gargs))
        })?;
        let sp = callee.span;
        let owner = Expr { kind: ExprKind::Ident(Ident { name: owner.0, span: sp }, owner.1), span: sp };
        let member = Expr { kind: ExprKind::Member(Box::new(owner), id.clone()), span: sp };
        Some(Expr { kind: ExprKind::Call(Box::new(member), args.clone()), span: e.span })
    }
}

/// One implementation of an operator function: a free function (`owner: None`) or a type's
/// static method.
#[derive(Clone, Debug)]
pub struct OperatorImpl {
    pub owner: Option<String>,
    pub params: Vec<Type>,
    pub modes: Vec<ParamMode>,
    pub generics: Vec<String>,
}

/// `String.UnicodeScalarView` (`Substring.UnicodeScalarView`)
fn scalar_view(segs: &[PathSegment]) -> bool {
    matches!(segs, [a, b] if matches!(a.name.name.as_str(), "String" | "Substring") && a.generic_args.is_empty() && b.name.name == "UnicodeScalarView")
}

/// `A.self` of a class with subclasses has no type here (its metatype is lowered apart), but as
/// an argument for a `T.Type` parameter it binds `T` to `A` (`gen(x, A.self)?.name`).
fn class_metatype_arg(e: &Expr) -> Option<Type> {
    let ExprKind::Member(t, n) = &e.kind else { return None };
    if n.name != "self" {
        return None;
    }
    let TypeKind::Path(segs) = super::expr::type_of_type_expr(t)?.kind else { return None };
    match segs.as_slice() {
        [s] if s.generic_args.is_empty() => Some(super::meta::metatype_of(&s.name.name)),
        _ => None,
    }
}

/// Does the closure take a tuple element as separate parameters (`{ k, v in … }`, `{ ($1, $0) }`)?
fn closure_params_split(c: &Closure) -> bool {
    match &c.params {
        Some(ps) => ps.len() >= 2,
        None => {
            // (the whole body is walked: a nested closure's `$1` is its own, but an outer `$1`
            // after it still counts)
            let (mut nested, mut dollars) = (vec![], vec![]);
            super::class::walk_block(&c.body, &mut |e| {
                match e.kind {
                    ExprKind::Closure(_) => nested.push(e.span),
                    ExprKind::Dollar(n, _) if n >= 1 => dollars.push(e.span),
                    _ => {}
                }
                true
            });
            dollars.iter().any(|d| !nested.iter().any(|s| s.lo <= d.lo && d.hi <= s.hi))
        }
    }
}

/// `Set<T>`.
fn set_of(t: Type) -> Type {
    Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Set".into(), span: Span::DUMMY }, generic_args: vec![t] }]), span: Span::DUMMY }
}
