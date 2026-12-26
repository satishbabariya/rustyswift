//! Key paths as values (`docs/design/decisions/key-paths.md`).
//!
//! A key path literal (`\Person.name`) where a function is expected is the closure the parser
//! made of it (SE-0249, unchanged). Anywhere else it is a value of the runtime's
//! `::rustyswift_rt::KeyPath<Root, Value>`, built from two closures this module writes as
//! RustySwift and lowers like any other closure:
//!
//! ```text
//! \Person.address.city  →  KeyPath::ts_writable("Person", String::from(".address.city"), (),
//!     |__key_path_root: &Person, __kp_args: &()| -> String { copy root.address.city },
//!     |__key_path_root: &mut Person, __kp_args: &(), __kp_value: String| root.address.city = __kp_value)
//! ```
//!
//! The arguments of the subscripts in the path (`\.[i]`, `\.scores["math"]`) are evaluated when
//! the key path is made, into the tuple `__kp_args` the closures read them from, so neither
//! closure captures anything. Which Swift class the path is (`KeyPath`, `WritableKeyPath`,
//! `ReferenceWritableKeyPath`) is worked out from its components here (`key_path_shape`): it
//! decides whether there is a setter, and whether that setter needs a mutable root.
//!
//! `x[keyPath: kp]` reads through the getter; `x[keyPath: kp] = v` and `op=` write through the
//! setter; a change below the value (`x[keyPath: kp].append(1)`) is a get, a change and a set,
//! as for a computed property with a setter (`writeback.rs`).

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;
use super::tyenv::{Recv, infer_ty};
use crate::fx::HashMap;
use crate::rb::PExpr;

/// What a key path can do: Swift's `KeyPath`, `WritableKeyPath` or `ReferenceWritableKeyPath`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum KpKind {
    ReadOnly,
    Writable,
    RefWritable,
}

impl KpKind {
    fn type_name(self) -> &'static str {
        match self {
            KpKind::ReadOnly => "KeyPath",
            KpKind::Writable => "WritableKeyPath",
            KpKind::RefWritable => "ReferenceWritableKeyPath",
        }
    }
}

/// The root parameter of a key path's closures (the parser's name for a written root).
pub const KP_ROOT: &str = "__key_path_root";
const KP_ARGS: &str = "__kp_args";
const KP_VALUE: &str = "__kp_value";

fn mk(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

fn ident(name: &str, span: Span) -> Expr {
    mk(ExprKind::Ident(Ident { name: name.into(), span }, vec![]), span)
}

/// The key path of `x[keyPath: kp]`.
pub fn key_path_arg(args: &[Arg]) -> Option<&Expr> {
    match args {
        [a] if a.label.as_ref().is_some_and(|l| l.name == "keyPath") => Some(&a.value),
        _ => None,
    }
}

/// `x[keyPath: kp]`: `(x, kp)`.
pub fn key_path_subscript(e: &Expr) -> Option<(&Expr, &Expr)> {
    match &e.kind {
        ExprKind::Subscript(b, args) => Some((b, key_path_arg(args)?)),
        ExprKind::Paren(i) => key_path_subscript(i),
        _ => None,
    }
}

/// A key path literal's components, when the closure is one.
pub fn key_path_literal(e: &Expr) -> Option<&KeyPathExpr> {
    match &e.kind {
        ExprKind::Closure(c) => c.key_path.as_deref(),
        ExprKind::Paren(i) => key_path_literal(i),
        _ => None,
    }
}

/// A Swift type as its description spells it, without sugar: `Array<Int>`, `Optional<String>`.
fn type_description(t: &Type) -> String {
    let list = |ts: &[Type]| ts.iter().map(type_description).collect::<Vec<_>>().join(", ");
    match &t.kind {
        TypeKind::Path(segs) => segs
            .iter()
            .map(|s| if s.generic_args.is_empty() { s.name.name.clone() } else { format!("{}<{}>", s.name.name, list(&s.generic_args)) })
            .collect::<Vec<_>>()
            .join("."),
        TypeKind::Array(e) => format!("Array<{}>", type_description(e)),
        TypeKind::Optional(e) => format!("Optional<{}>", type_description(e)),
        TypeKind::Dictionary(k, v) => format!("Dictionary<{}, {}>", type_description(k), type_description(v)),
        TypeKind::Tuple(ts, ls) if !ls.is_empty() => {
            let es: Vec<String> = ts.iter().zip(ls).map(|(t, l)| match l {
                Some(l) => format!("{l}: {}", type_description(t)),
                None => type_description(t),
            }).collect();
            format!("({})", es.join(", "))
        }
        TypeKind::Tuple(ts, _) => format!("({})", list(ts)),
        _ => crate::overloads::type_text(t),
    }
}

/// Does `t` mention `_` (a type left to rustc)?
pub(crate) fn has_infer(t: &Type) -> bool {
    match &t.kind {
        TypeKind::Infer => true,
        TypeKind::Path(segs) => segs.iter().any(|s| s.generic_args.iter().any(has_infer)),
        TypeKind::Array(e) | TypeKind::Optional(e) | TypeKind::Suppressed(e) => has_infer(e),
        TypeKind::Dictionary(k, v) => has_infer(k) || has_infer(v),
        TypeKind::Tuple(ts, _) | TypeKind::Some(ts) | TypeKind::Any(ts) | TypeKind::Composition(ts) => ts.iter().any(has_infer),
        TypeKind::Function { params, ret, .. } => params.iter().any(has_infer) || has_infer(ret),
        TypeKind::SelfType => false,
    }
}

/// What a key path literal is, once its root is known.
struct Shape {
    kind: KpKind,
    /// the value's type, when the type environment knows it
    value: Option<Type>,
    /// an optional chain is part of the path (its value is optional, and it is read-only)
    chained: bool,
}

impl Lcx<'_> {
    /// `KeyPath<R, V>`, `WritableKeyPath<R, V>`, `ReferenceWritableKeyPath<R, V>`: its kind, root
    /// and value type.
    pub fn key_path_type(&self, t: &Type) -> Option<(KpKind, Type, Type)> {
        let t = self.norm_ty(t);
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let kind = match seg.name.name.as_str() {
            "KeyPath" => KpKind::ReadOnly,
            "WritableKeyPath" => KpKind::Writable,
            "ReferenceWritableKeyPath" => KpKind::RefWritable,
            _ => return None,
        };
        if self.ix.types.contains(&seg.name.name) {
            return None;
        }
        match seg.generic_args.as_slice() {
            [r, v] => Some((kind, r.clone(), v.clone())),
            _ => None,
        }
    }

    fn key_path_type_of(kind: KpKind, root: Type, value: Type) -> Type {
        let name = Ident { name: kind.type_name().into(), span: Span::DUMMY };
        Type { kind: TypeKind::Path(vec![PathSegment { name, generic_args: vec![root, value] }]), span: Span::DUMMY }
    }

    /// The root type a key path literal applies to: written (`\Person.name`), or from the type
    /// expected (`let kp: KeyPath<Person, String> = \.name`). Not a type parameter of a callee
    /// (`func f<T>(_ kp: KeyPath<T, Int>)`), which is not in scope here.
    fn key_path_root(&self, kp: &KeyPathExpr, expected: Option<&Type>) -> Option<Type> {
        if let Some(r) = &kp.root {
            return Some(self.norm_ty(r));
        }
        let (_, r, _) = self.key_path_type(expected?)?;
        let r = self.norm_ty(&r);
        if has_infer(&r) {
            return None;
        }
        if let TypeKind::Path(segs) = &r.kind
            && let [seg] = segs.as_slice()
            && seg.generic_args.is_empty()
            && !self.ix.types.contains(&seg.name.name)
            && !self.is_generic_name(&seg.name.name)
            && super::ty::builtin_type(&seg.name.name).is_none()
        {
            return None;
        }
        Some(r)
    }

    /// Can a property `name` of a `t` be written, and how: `RefWritable` through a class
    /// reference, `Writable` in a value; `None` when it is read-only (a `let`, a get-only
    /// computed property, a property of a standard-library type) or not known.
    fn member_writability(&self, t: &Type, name: &str) -> Option<KpKind> {
        let t = self.norm_ty(t);
        if let TypeKind::Tuple(..) = t.kind {
            return Some(KpKind::Writable);
        }
        if let Some(c) = self.class_of_type(&t) {
            let chain: Vec<String> = std::iter::once(c.clone()).chain(self.ix.hierarchy.ancestors(&c)).collect();
            for k in &chain {
                if let Some(p) = self.ix.classes.get(k).and_then(|i| i.prop(name)) {
                    use crate::index::PropKind as P;
                    return (!matches!(p.kind, P::Let | P::UnownedLet)).then_some(KpKind::RefWritable);
                }
                if self.ix.setters.get(k).is_some_and(|s| s.contains(name)) {
                    return Some(KpKind::RefWritable);
                }
            }
            return None;
        }
        let Recv::Crate(s) = self.recv_of(&t) else { return None };
        if let Some(info) = self.ix.structs.get(&s)
            && info.fields.iter().any(|(f, _)| f == name)
        {
            return (!info.let_fields.iter().any(|f| f == name)).then_some(KpKind::Writable);
        }
        self.ix.setters.get(&s).is_some_and(|set| set.contains(name)).then_some(KpKind::Writable)
    }

    /// Can a subscript of a `t` (the base `b`, with these arguments) be written?
    fn subscript_writability(&self, b: &Expr, t: &Type, args: &[Arg]) -> Option<KpKind> {
        let t = self.norm_ty(t);
        match &t.kind {
            TypeKind::Array(_) if args.len() == 1 && args[0].label.is_none() => return Some(KpKind::Writable),
            TypeKind::Dictionary(..) if args.len() == 1 && args[0].label.is_none() => return Some(KpKind::Writable),
            _ => {}
        }
        let info = self.user_subscript(b, args)?;
        if !info.settable {
            return None;
        }
        Some(if self.class_of_type(&t).is_some() { KpKind::RefWritable } else { KpKind::Writable })
    }

    /// The kind and value type of a key path literal on a `root`.
    fn key_path_shape(&self, kp: &KeyPathExpr, root: &Type) -> Shape {
        let mut overlay = HashMap::default();
        overlay.insert(KP_ROOT.to_string(), root.clone());
        self.ty_overlay.borrow_mut().push(overlay);
        let d = Span::DUMMY;
        let mut e = ident(KP_ROOT, d);
        let mut kind = KpKind::Writable;
        let mut chained = false;
        for c in &kp.components {
            let bt = self.type_of(&e);
            let step = |w: Option<KpKind>, kind: KpKind| match w {
                None => KpKind::ReadOnly,
                Some(KpKind::RefWritable) => KpKind::RefWritable,
                Some(_) => kind,
            };
            match c {
                KeyPathComponent::Member(n) => {
                    kind = step(bt.as_ref().and_then(|t| self.member_writability(t, &n.name)), kind);
                    e = mk(ExprKind::Member(Box::new(e), n.clone()), d);
                }
                KeyPathComponent::SelfRef(_) => {}
                KeyPathComponent::Subscript(args, _) => {
                    kind = step(bt.as_ref().and_then(|t| self.subscript_writability(&e, t, args)), kind);
                    e = mk(ExprKind::Subscript(Box::new(e), args.clone()), d);
                }
                KeyPathComponent::Optional(_) => {
                    chained = true;
                    e = mk(ExprKind::OptionalChain(Box::new(e)), d);
                }
                KeyPathComponent::Force(_) => e = mk(ExprKind::ForceUnwrap(Box::new(e)), d),
            }
        }
        let value = self.type_of(&e).map(|t| self.norm_ty(&t));
        self.ty_overlay.borrow_mut().pop();
        if chained {
            kind = KpKind::ReadOnly;
        }
        Shape { kind, value, chained }
    }

    /// `\Person.nope`: Swift's "value of type 'Person' has no member 'nope'", for a property of a
    /// type of the program that it does not declare (anywhere it could: an extension, a
    /// protocol it conforms to, a superclass).
    fn key_path_missing_member(&mut self, kp: &KeyPathExpr, root: &Type) -> bool {
        let mut t = Some(root.clone());
        for c in &kp.components {
            let Some(bt) = t.take().map(|t| self.norm_ty(&t)) else { return false };
            match c {
                KeyPathComponent::Member(n) => {
                    if let TypeKind::Path(segs) = &bt.kind
                        && let [seg] = segs.as_slice()
                        && self.ix.types.contains(&seg.name.name)
                        && !self.is_generic_name(&seg.name.name)
                    {
                        let owner = &seg.name.name;
                        let owners: Vec<String> = std::iter::once(owner.clone()).chain(self.ix.hierarchy.ancestors(owner)).flat_map(|o| self.ix.owners_for(&o)).collect();
                        let declared = owners.iter().any(|o| self.ix.type_members.get(o).is_some_and(|m| m.contains_key(&n.name)))
                            || self.ix.structs.get(owner).is_some_and(|i| i.fields.iter().any(|(f, _)| f == &n.name));
                        if !declared {
                            self.err(n.span, format!("value of type '{}' has no member '{}'", crate::overloads::type_text(&bt), n.name));
                            return true;
                        }
                    }
                    t = self.member_type(&bt, &n.name);
                }
                KeyPathComponent::SelfRef(_) => t = Some(bt),
                KeyPathComponent::Optional(_) | KeyPathComponent::Force(_) => {
                    t = match bt.kind {
                        TypeKind::Optional(i) => Some(*i),
                        _ => None,
                    }
                }
                KeyPathComponent::Subscript(..) => return false,
            }
        }
        false
    }

    /// The static type of a key path literal used as a value, on `root` (or its written root).
    fn key_path_literal_type(&self, kp: &KeyPathExpr, root: Option<&Type>) -> Option<Type> {
        // (a written root wins: `p[keyPath: \Addr.city]` is reported against it)
        let root = self.norm_ty(kp.root.as_ref().or(root)?);
        let s = self.key_path_shape(kp, &root);
        let value = s.value.unwrap_or_else(infer_ty);
        let kind = if s.kind != KpKind::ReadOnly && has_infer(&value) { KpKind::ReadOnly } else { s.kind };
        Some(Self::key_path_type_of(kind, root, value))
    }

    /// The type of a key path expression, for `type_of`: `Some(t)` when `e` is one this module
    /// lowers (a key path literal used as a value, `x[keyPath: kp]`, `kp.appending(path:)`).
    pub fn key_path_expr_type(&self, e: &Expr) -> Option<Option<Type>> {
        match &e.kind {
            ExprKind::Closure(c) => {
                let kp = c.key_path.as_ref()?;
                if kp.call_arg {
                    return None;
                }
                Some(self.key_path_literal_type(kp, None))
            }
            ExprKind::Subscript(b, args) => {
                let k = key_path_arg(args)?;
                Some(self.applied_key_path_type(b, k).map(|(_, _, v)| v).filter(|v| !has_infer(v)))
            }
            ExprKind::Call(callee, args) => {
                let (kp, next) = self.appending_call(callee, args)?;
                Some(self.appending_type(kp, next))
            }
            _ => None,
        }
    }

    /// The type of the key path `k` applied to `b` (`b[keyPath: k]`).
    fn applied_key_path_type(&self, b: &Expr, k: &Expr) -> Option<(KpKind, Type, Type)> {
        let t = match key_path_literal(k) {
            Some(kp) => self.key_path_literal_type(kp, self.type_of(b).as_ref())?,
            None => self.type_of(k)?,
        };
        self.key_path_type(&t)
    }

    /// `kp.appending(path: next)` where `kp` is a key path.
    fn appending_call<'e>(&self, callee: &'e Expr, args: &'e [Arg]) -> Option<(&'e Expr, &'e Expr)> {
        let ExprKind::Member(kp, n) = &callee.kind else { return None };
        if n.name != "appending" {
            return None;
        }
        let [a] = args else { return None };
        if a.label.as_ref().is_none_or(|l| l.name != "path") {
            return None;
        }
        self.key_path_type(&self.type_of(kp)?)?;
        Some((kp, &a.value))
    }

    /// The type of `kp.appending(path: next)`: a reference-writable `next` makes it
    /// reference-writable; otherwise a read-only part makes it read-only, and a
    /// reference-writable `kp` makes it reference-writable.
    fn appending_type(&self, kp: &Expr, next: &Expr) -> Option<Type> {
        let (k1, root, mid) = self.key_path_type(&self.type_of(kp)?)?;
        let t2 = match key_path_literal(next) {
            Some(lit) => self.key_path_literal_type(lit, Some(&mid))?,
            None => self.type_of(next)?,
        };
        let (k2, _, value) = self.key_path_type(&t2)?;
        let kind = match (k1, k2) {
            (_, KpKind::RefWritable) => KpKind::RefWritable,
            (KpKind::ReadOnly, _) | (_, KpKind::ReadOnly) => KpKind::ReadOnly,
            (KpKind::RefWritable, _) => KpKind::RefWritable,
            _ => KpKind::Writable,
        };
        Some(Self::key_path_type_of(kind, root, value))
    }

    /// The lowering hook (`expr_with`): a key path literal used as a value, `x[keyPath: kp]`,
    /// an assignment to it, and `kp.appending(path:)`.
    pub fn key_path_hook(&mut self, e: &Expr, expected: Option<&Type>) -> Option<PExpr> {
        match &e.kind {
            ExprKind::Closure(c) => {
                let kp = c.key_path.as_ref()?;
                let expected_kp = expected.and_then(|t| self.key_path_type(t)).is_some();
                if !expected_kp && (kp.call_arg || expected.is_some_and(|t| matches!(self.norm_ty(t).kind, TypeKind::Function { .. }))) {
                    return None;
                }
                Some(self.key_path_value(kp, expected))
            }
            ExprKind::Subscript(b, args) => {
                let k = key_path_arg(args)?;
                Some(self.key_path_get(b, k, e.span))
            }
            ExprKind::Assign(op, l, rhs) => {
                let (b, k) = key_path_subscript(l)?;
                Some(self.key_path_assign(e, *op, l, b, k, rhs))
            }
            ExprKind::Call(callee, args) => {
                let (kp, next) = self.appending_call(callee, args)?;
                let sp = self.sp(e.span);
                let t = self.type_of(kp)?;
                let (_, _, mid) = self.key_path_type(&t)?;
                let a = self.place(kp, false);
                let a = self.rb.addr_of(false, a, sp);
                let want = Self::key_path_type_of(KpKind::ReadOnly, mid, infer_ty());
                let n = self.expr_with(next, Some(&want));
                let n = self.rb.addr_of(false, n, sp);
                Some(self.rb.call_global(&["rustyswift_rt", "KeyPath", "appending"], thin_vec![a, n], sp))
            }
            _ => None,
        }
    }

    /// Forget the closure-shaping flags a call's argument lowering set for a closure argument:
    /// a key path value is not that closure (its own closures are lowered plainly).
    fn clear_closure_flags(&mut self) {
        self.closure_escaping = false;
        self.closure_annotate = false;
        self.closure_tuple_param = false;
        self.closure_comparator = false;
        self.closure_inout_first = false;
        self.closure_param_hint = vec![];
        self.closure_ref_param = None;
        self.unboxed_fn = false;
    }

    /// A key path literal as a `::rustyswift_rt::KeyPath` value.
    fn key_path_value(&mut self, kp: &KeyPathExpr, expected: Option<&Type>) -> PExpr {
        self.clear_closure_flags();
        let span = kp.span;
        let sp = self.sp(span);
        let Some(root) = self.key_path_root(kp, expected) else {
            self.err(span, "cannot infer key path type from context; consider explicitly specifying a root type");
            return self.rb.err_expr(sp);
        };
        if self.key_path_missing_member(kp, &root) {
            return self.rb.err_expr(sp);
        }
        let shape = self.key_path_shape(kp, &root);
        let value = shape.value.clone().filter(|v| !has_infer(v));
        let mut kind = shape.kind;
        if value.is_none() {
            // (a setter needs the value's type)
            kind = KpKind::ReadOnly;
        }
        // the subscripts' arguments: evaluated now, read by the closures from `__kp_args`
        let mut arg_vals: Vec<(Expr, Option<Type>)> = vec![];
        let mut path_parts: Vec<Result<String, usize>> = vec![];
        let mut text = String::new();
        let mut chain = ident(KP_ROOT, span);
        for c in &kp.components {
            match c {
                KeyPathComponent::Member(n) => {
                    text.push('.');
                    text.push_str(&n.name);
                    chain = mk(ExprKind::Member(Box::new(chain), n.clone()), n.span);
                }
                KeyPathComponent::SelfRef(_) => text.push_str(".self"),
                KeyPathComponent::Subscript(args, s) => {
                    text.push('[');
                    let mut new_args = vec![];
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 {
                            text.push_str(", ");
                        }
                        if let Some(l) = &a.label {
                            text.push_str(&l.name);
                            text.push_str(": ");
                        }
                        path_parts.push(Ok(std::mem::take(&mut text)));
                        let n = arg_vals.len();
                        path_parts.push(Err(n));
                        arg_vals.push((a.value.clone(), self.type_of(&a.value)));
                        let at = a.value.span;
                        let field = mk(ExprKind::Member(Box::new(ident(KP_ARGS, at)), Ident { name: n.to_string(), span: at }), at);
                        new_args.push(Arg { label: a.label.clone(), value: field, span: a.span });
                    }
                    text.push(']');
                    chain = mk(ExprKind::Subscript(Box::new(chain), new_args), *s);
                }
                KeyPathComponent::Optional(s) => {
                    text.push('?');
                    chain = mk(ExprKind::OptionalChain(Box::new(chain)), *s);
                }
                KeyPathComponent::Force(s) => {
                    text.push('!');
                    chain = mk(ExprKind::ForceUnwrap(Box::new(chain)), *s);
                }
            }
        }
        path_parts.push(Ok(text));
        // `(a0, a1, ())`: a tuple whatever the count (a one-element Swift tuple is its element)
        let args_ty: Option<Type> = if arg_vals.is_empty() {
            Some(Type { kind: TypeKind::Tuple(vec![], vec![]), span })
        } else {
            arg_vals
                .iter()
                .map(|(_, t)| t.clone().filter(|t| !has_infer(t)))
                .chain(std::iter::once(Some(Type { kind: TypeKind::Tuple(vec![], vec![]), span })))
                .collect::<Option<Vec<Type>>>()
                .map(|ts| Type { kind: TypeKind::Tuple(ts, vec![]), span })
        };
        let mut st: ThinVec<r::Stmt> = ThinVec::new();
        let args_name = self.gensym("kpa");
        let lowered_args: ThinVec<PExpr> = {
            let mut v: ThinVec<PExpr> = ThinVec::new();
            for (a, t) in &arg_vals {
                let a = if matches!(a.kind, ExprKind::Int(_) | ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Float(_)) {
                    a.clone()
                } else {
                    mk(ExprKind::Ownership(OwnershipOp::Copy, Box::new(a.clone())), a.span)
                };
                v.push(self.expr_with(&a, t.as_ref()));
            }
            if !v.is_empty() {
                v.push(self.rb.unit(sp));
            }
            v
        };
        let tuple = if lowered_args.is_empty() { self.rb.unit(sp) } else { self.rb.tuple(lowered_args, sp) };
        st.push(self.rb.local(self.rb.pat_ident(&args_name, false, sp), None, Some(tuple), None, sp));
        // the path's text: its components, with the subscripts' arguments as `debugDescription`s
        let path = if arg_vals.is_empty() {
            let s = path_parts.iter().filter_map(|p| p.as_ref().ok()).cloned().collect::<String>();
            self.rb.call_global(&["std", "string", "String", "from"], thin_vec![self.rb.str_lit(&s, sp)], sp)
        } else {
            let mut parts: ThinVec<PExpr> = ThinVec::new();
            for p in &path_parts {
                match p {
                    Ok(s) if s.is_empty() => {}
                    Ok(s) => parts.push(self.rb.str_lit(s, sp)),
                    Err(i) => {
                        let field = self.rb.field(self.rb.expr_ident(&args_name, sp), &i.to_string(), sp, sp);
                        let d = self.rb.call_global(&["rustyswift_rt", "DebugDescribe"], thin_vec![self.rb.addr_of(false, field, sp)], sp);
                        let d = self.rb.paren(self.rb.addr_of(false, d, sp), sp);
                        let s = self.rb.method(d, "ts_debug_describe", sp, ThinVec::new(), sp);
                        parts.push(self.rb.addr_of(false, s, sp));
                    }
                }
            }
            let arr = self.rb.addr_of(false, self.rb.array(parts, sp), sp);
            self.rb.call_global(&["rustyswift_rt", "key_path", "ts_path"], thin_vec![arr], sp)
        };
        let param = |name: &str, mode: ParamMode, ty: Option<Type>| ClosureParam { name: Some(Ident { name: name.into(), span }), mode, ty, span };
        let block = |e: Expr| Block { stmts: vec![Stmt { kind: StmtKind::Expr(e), span }], span };
        let closure = |params: Vec<ClosureParam>, ret: Option<Type>, body: Expr| Closure {
            key_path: None,
            global_actor: None,
            sendable: false,
            captures: vec![],
            params: Some(params),
            effects: Effects::default(),
            ret,
            body: block(body),
        };
        let getter = closure(
            vec![param(KP_ROOT, ParamMode::Borrowing, Some(root.clone())), param(KP_ARGS, ParamMode::Borrowing, args_ty.clone())],
            value.clone(),
            // (`(copy root.address)!`: the copy before the unwrap)
            match &chain.kind {
                ExprKind::ForceUnwrap(i) => mk(ExprKind::ForceUnwrap(Box::new(mk(ExprKind::Ownership(OwnershipOp::Copy, i.clone()), i.span))), chain.span),
                _ => mk(ExprKind::Ownership(OwnershipOp::Copy, Box::new(chain.clone())), span),
            },
        );
        let get = self.closure(&getter, None, false, sp);
        let root_text = self.rb.str_lit(&type_description(&root), sp);
        let call = match kind {
            KpKind::ReadOnly => {
                let chained = self.rb.bool_lit(shape.chained, sp);
                self.rb.call_global(&["rustyswift_rt", "KeyPath", "ts_read_only"], thin_vec![root_text, path, chained, self.rb.expr_ident(&args_name, sp), get], sp)
            }
            KpKind::Writable | KpKind::RefWritable => {
                let root_mode = if kind == KpKind::Writable { ParamMode::Inout } else { ParamMode::Borrowing };
                let assign = mk(ExprKind::Assign(AssignOp::Assign, Box::new(chain), Box::new(ident(KP_VALUE, span))), span);
                let setter = closure(
                    vec![param(KP_ROOT, root_mode, Some(root.clone())), param(KP_ARGS, ParamMode::Borrowing, args_ty), param(KP_VALUE, ParamMode::Owned, value)],
                    None,
                    assign,
                );
                // (a mutable root is `&mut R`: its uses are `(*__key_path_root)`)
                self.closure_inout_first = kind == KpKind::Writable;
                let set = self.closure(&setter, None, false, sp);
                self.closure_inout_first = false;
                let f = if kind == KpKind::Writable { "ts_writable" } else { "ts_reference_writable" };
                self.rb.call_global(&["rustyswift_rt", "KeyPath", f], thin_vec![root_text, path, self.rb.expr_ident(&args_name, sp), get, set], sp)
            }
        };
        st.push(self.rb.tail(call));
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    /// The key path of `b[keyPath: k]`, lowered (a literal gets `b`'s type as its root), and its
    /// static type when known. Reports a key path whose root is not `b`'s type.
    fn applied_key_path(&mut self, b: &Expr, k: &Expr) -> (PExpr, Option<(KpKind, Type, Type)>) {
        let bt = self.type_of(b).map(|t| self.norm_ty(&t));
        let kt = self.applied_key_path_type(b, k);
        if let (Some(bt), Some((_, root, _))) = (&bt, &kt) {
            let root = self.norm_ty(root);
            // (only types that cannot convert: not classes, protocols or type parameters)
            let named = |t: &Type| match &t.kind {
                TypeKind::Path(segs)
                    if segs.len() == 1
                        && (self.ix.types.contains(&segs[0].name.name) || super::ty::builtin_type(&segs[0].name.name).is_some())
                        && !self.is_class(&segs[0].name.name)
                        && !self.is_generic_name(&segs[0].name.name) =>
                {
                    Some(segs[0].name.name.clone())
                }
                TypeKind::Array(_) => Some("Array".into()),
                TypeKind::Dictionary(..) => Some("Dictionary".into()),
                _ => None,
            };
            if let (Some(bn), Some(rn)) = (named(bt), named(&root))
                && bn != rn
            {
                let base_text = crate::overloads::type_text(bt);
                let root_text = crate::overloads::type_text(&root);
                if key_path_literal(k).is_some_and(|l| l.root.is_some()) {
                    self.err(k.span, format!("cannot convert key path root type '{root_text}' to contextual type '{base_text}'"));
                } else if let Some((kind, _, value)) = &kt {
                    let value_text = crate::overloads::type_text(value);
                    self.err(k.span, format!("key path of type '{}<{root_text}, {value_text}>' cannot be applied to a base of type '{base_text}'", kind.type_name()));
                }
            }
        }
        let v = if key_path_literal(k).is_some() {
            let want = bt.map(|r| Self::key_path_type_of(KpKind::ReadOnly, r, infer_ty()));
            self.expr_with(k, want.as_ref())
        } else {
            self.place(k, false)
        };
        (v, kt)
    }

    /// `let __hN = k;` for the key path of `b[keyPath: k]`, unless it is a name already.
    pub(super) fn hoist_key_path(&mut self, b: &Expr, k: &Expr, st: &mut ThinVec<r::Stmt>) -> Expr {
        if matches!(k.kind, ExprKind::Ident(..)) {
            return k.clone();
        }
        let t = self.applied_key_path_type(b, k).map(|(kind, r, v)| Self::key_path_type_of(kind, r, v));
        let (v, _) = self.applied_key_path(b, k);
        self.hoist_value(v, t, st, k.span)
    }

    /// `b[keyPath: k]`: `KeyPath::ts_get(&k, &b)`
    fn key_path_get(&mut self, b: &Expr, k: &Expr, span: Span) -> PExpr {
        let sp = self.sp(span);
        let (kv, _) = self.applied_key_path(b, k);
        let kv = self.rb.addr_of(false, kv, sp);
        let bv = self.place(b, false);
        let bv = self.rb.addr_of(false, bv, sp);
        self.rb.call_global(&["rustyswift_rt", "KeyPath", "ts_get"], thin_vec![kv, bv], sp)
    }

    /// Is the key path of `b[keyPath: k]` a read-only one (its static type is `KeyPath`)?
    pub fn key_path_is_read_only(&self, b: &Expr, k: &Expr) -> bool {
        matches!(self.applied_key_path_type(b, k), Some((KpKind::ReadOnly, ..)))
    }

    /// `b[keyPath: k] = v` (`KeyPath::ts_set(&k, &mut b, v)`, or `ts_set_ref(&k, &b, v)` for a
    /// reference-writable path), and `b[keyPath: k] op= v` (get, change, set).
    fn key_path_assign(&mut self, e: &Expr, op: AssignOp, l: &Expr, b: &Expr, k: &Expr, rhs: &Expr) -> PExpr {
        let sp = self.sp(e.span);
        let kt = self.applied_key_path_type(b, k);
        if op != AssignOp::Assign {
            // `{ let __h = v; let mut __v = b[keyPath: k]; __v op= __h; b[keyPath: k] = __v }`
            let mut st = ThinVec::new();
            let k2 = self.hoist_key_path(b, k, &mut st);
            let l = &mk(ExprKind::Subscript(Box::new(b.clone()), vec![Arg { label: Some(Ident { name: "keyPath".into(), span: k.span }), value: k2, span: k.span }]), l.span);
            let vt = kt.as_ref().map(|(_, _, v)| v.clone()).filter(|v| !has_infer(v));
            let ctx = match op {
                AssignOp::Shl | AssignOp::Shr => None,
                _ => Some(vt.clone().filter(|t| !matches!(t.kind, TypeKind::Optional(_))).unwrap_or_else(infer_ty)),
            };
            let v = self.expr_expect(rhs, ctx.as_ref());
            let rt = self.type_of(rhs).or(ctx);
            let h = self.hoist_value(v, rt, &mut st, rhs.span);
            let cur = self.writeback_get(l, &mut st);
            let a = mk(ExprKind::Assign(op, Box::new(cur.clone()), Box::new(h)), e.span);
            let lowered = self.expr(&a);
            st.push(self.rb.semi(lowered));
            self.writeback_set(l, &cur, &mut st);
            return self.rb.block_expr(self.rb.block(st, sp), None);
        }
        let by_ref = match &kt {
            Some((kind, root, _)) => *kind == KpKind::RefWritable || (self.class_of_type(root).is_some() && *kind != KpKind::Writable),
            None => self.class_of_expr(b).is_some(),
        };
        let vt = kt.as_ref().map(|(_, _, v)| v.clone()).filter(|v| !has_infer(v));
        let (kv, _) = self.applied_key_path(b, k);
        let kv = self.rb.addr_of(false, kv, sp);
        let v = self.expr_with(rhs, vt.as_ref());
        // the value first, then the access
        let mut st = ThinVec::new();
        let h = self.gensym("h");
        st.push(self.rb.local(self.rb.pat_ident(&h, false, sp), None, Some(v), None, sp));
        let bv = self.place(b, !by_ref);
        let bv = self.rb.addr_of(!by_ref, bv, sp);
        let f = if by_ref { "ts_set_ref" } else { "ts_set" };
        let call = self.rb.call_global(&["rustyswift_rt", "KeyPath", f], thin_vec![kv, bv, self.rb.expr_ident(&h, sp)], sp);
        st.push(self.rb.tail(call));
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    /// Is `c` (a component of a place) `x[keyPath: kp]` whose value is not a class reference: a
    /// change below it is written back through the key path's setter.
    pub fn is_key_path_writeback(&self, c: &Expr) -> bool {
        key_path_subscript(c).is_some() && !self.class_of_expr(c).is_some()
    }
}

impl Lcx<'_> {
    /// `x.name` on a `@dynamicMemberLookup` type that has no member `name`: its subscript,
    /// `x[dynamicMember: "name"]`, or `x[dynamicMember: \Root.name]` when that subscript takes a
    /// key path.
    pub fn dyn_member_rewrite(&self, e: &Expr) -> Option<Expr> {
        if self.ix.dyn_member_types.is_empty() {
            return None;
        }
        let ExprKind::Member(b, n) = &e.kind else { return None };
        if n.name.parse::<usize>().is_ok() || matches!(b.kind, ExprKind::SelfType) {
            return None;
        }
        let bt = self.norm_ty(&self.type_of(b)?);
        let TypeKind::Path(segs) = &bt.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let owner = &seg.name.name;
        // (the attributed type or a subclass of it)
        let chain: Vec<String> = std::iter::once(owner.clone()).chain(self.ix.hierarchy.ancestors(owner)).collect();
        if !chain.iter().any(|c| self.ix.dyn_member_types.contains(c)) || self.declares_member(owner, &n.name) {
            return None;
        }
        let sub = chain.iter().find_map(|c| self.ix.subscripts.get(c)?.iter().find(|s| matches!(s.params.as_slice(), [p] if p.label.as_ref().is_some_and(|l| l.name == "dynamicMember"))))?;
        let pty = &sub.params[0].ty;
        let value = match self.key_path_type(pty) {
            Some((_, root, _)) => {
                let map = self.owner_subst(&bt, |_| true);
                let root = super::tyenv::subst(&root, &map, Some(&bt));
                let gps = self.ix.structs.get(owner).map(|i| i.generic_params.clone()).unwrap_or_default();
                let root = (!super::tyenv::mentions(&root, &gps) && !matches!(&root.kind, TypeKind::Path(r) if r.len() == 1 && self.is_generic_name(&r[0].name.name))).then_some(root);
                let rid = Ident { name: "__key_path_root".into(), span: n.span };
                let recv = match &root {
                    Some(_) => mk(ExprKind::Ident(rid.clone(), vec![]), n.span),
                    None => mk(ExprKind::Dollar(0, n.span), n.span),
                };
                let body_e = mk(ExprKind::Member(Box::new(recv), n.clone()), n.span);
                let kp = KeyPathExpr { root: root.clone(), components: vec![KeyPathComponent::Member(n.clone())], call_arg: false, span: n.span };
                let params = root.map(|t| vec![ClosureParam { name: Some(rid), mode: ParamMode::Owned, ty: Some(t), span: n.span }]);
                let body = Block { stmts: vec![Stmt { kind: StmtKind::Expr(body_e), span: n.span }], span: n.span };
                let c = Closure { key_path: Some(Box::new(kp)), global_actor: None, sendable: false, captures: vec![], params, effects: Default::default(), ret: None, body };
                mk(ExprKind::Closure(Box::new(c)), n.span)
            }
            None => mk(ExprKind::Str(vec![StrPart::Lit(n.name.clone())]), n.span),
        };
        let label = Ident { name: "dynamicMember".into(), span: n.span };
        Some(mk(ExprKind::Subscript(b.clone(), vec![Arg { label: Some(label), value, span: n.span }]), e.span))
    }

    /// Does type `owner` (or a superclass, or a protocol it conforms to) declare a member `name`?
    fn declares_member(&self, owner: &str, name: &str) -> bool {
        let chain: Vec<String> = std::iter::once(owner.to_string()).chain(self.ix.hierarchy.ancestors(owner)).collect();
        chain.iter().any(|c| {
            self.ix.structs.get(c).is_some_and(|i| i.fields.iter().any(|(f, _)| f == name))
                || self.ix.property_type(c, name).is_some()
                || !self.ix.methods_on(c, name).is_empty()
                || self.ix.owners_for(c).iter().any(|o| self.ix.member_types.get(o).is_some_and(|m| m.contains_key(name)))
        })
    }
}
