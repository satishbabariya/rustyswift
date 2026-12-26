//! Choosing a function of an overload set by argument types (#266; see `crate::overloads`).

use crate::fx::HashMap;

use rustyswift_syntax::{Diagnostic, Span};
use rustyswift_syntax::ast::*;

use super::Lcx;
use crate::index::MemberKind;
use super::expr::TypeRef;
use crate::overloads::{Candidate, signature, type_text};

fn bind(shape: &[(Option<String>, bool, bool)], args: &[Arg]) -> Option<Vec<Vec<usize>>> {
    let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
    crate::overloads::bind(shape, &labels)
}

/// How well an argument fits a parameter type: `None` when it does not.
const EXACT: u32 = 4;
/// a value promoted to an optional: worse than the exact type, better than a conversion
const PROMOTED: u32 = 3;
const CONVERTS: u32 = 2;

impl Lcx<'_> {
    /// The overload candidates that `callee(args)` may name (every overload set of the name in
    /// the scope the call resolves in, whatever its labels: defaulted and variadic parameters
    /// make other label lists fit), whether a set has exactly the call's labels, and the callee
    /// rebuilt for a chosen name.
    #[allow(clippy::type_complexity)]
    fn overload_set(&self, callee: &Expr, args: &[Arg]) -> Option<(Vec<Candidate>, bool, String, Box<dyn Fn(&str) -> Expr>)> {
        if self.overloads.is_empty() {
            return None;
        }
        let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        let span = callee.span;
        let gather = |scopes: &[(Option<String>, bool)], name: &str| -> Option<(Vec<Candidate>, bool)> {
            // whether nothing but the overloads has the name: then a call none of them takes is
            // reported here, not left to a lookup that cannot find the renamed functions
            let unshadowed = !self.ix.funcs_by_base.contains_key(name) && !self.ix.methods_by_base.contains_key(name);
            for (owner, is_static) in scopes {
                let keys: Vec<&crate::overloads::Key> = self.overloads.keys().filter(|k| &k.0 == owner && k.1 == *is_static && k.2 == name).collect();
                if keys.is_empty() {
                    continue;
                }
                let exact = keys.iter().any(|k| k.3 == labels);
                let mut set: Vec<Candidate> = keys.iter().flat_map(|k| self.overloads[*k].iter().cloned()).collect();
                set.retain(|c| bind(&c.shape, args).is_some());
                if !set.is_empty() || exact {
                    return Some((set, exact || unshadowed));
                }
            }
            // no overload takes these labels: when nothing else has the name, the error lists
            // the overloads (`f(1, 2)` with `f(_: Int)` and `f(_: String)`, #317)
            if unshadowed && let Some((owner, is_static)) = scopes.iter().find(|(o, st)| self.overloads.keys().any(|k| &k.0 == o && k.1 == *st && k.2 == name)) {
                let all: Vec<Candidate> = self.overloads.iter().filter(|(k, _)| &k.0 == owner && k.1 == *is_static && k.2 == name).flat_map(|(_, v)| v.iter().cloned()).collect();
                return Some((all, true));
            }
            None
        };
        // a construction with initializers overloaded by parameter type (#326): `T(…)`,
        // `Self(…)`, `T.init(…)`, `self.init(…)`; rebuilt as `T.init_ts…(…)`, which the lowering
        // constructs with that initializer
        let ctor_owner = match &callee.kind {
            ExprKind::Ident(id, g) if !self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) => match self.type_ref_of_ident(id, g) {
                Some(TypeRef::Named(t, _)) => Some(t),
                _ => None,
            },
            ExprKind::SelfType => self.self_type_name(),
            ExprKind::Member(b, n) if n.name == "init" => match self.type_ref_of(b) {
                Some(TypeRef::Named(t, _)) => Some(t),
                Some(TypeRef::SelfType) => self.self_type_name(),
                Some(TypeRef::Builtin(..)) => None,
                None if matches!(b.kind, ExprKind::SelfValue) => self.self_type_name(),
                None => None,
            },
            _ => None,
        };
        if let Some(owner) = ctor_owner {
            let (set, exact) = gather(&[(Some(owner.clone()), true)], "init")?;
            let c = callee.clone();
            return Some((
                set,
                exact,
                format!("{owner}.{}", signature("init", &labels)),
                Box::new(move |name: &str| {
                    let base = match &c.kind {
                        ExprKind::Member(b, _) => (**b).clone(),
                        _ => c.clone(),
                    };
                    Expr { kind: ExprKind::Member(Box::new(base), Ident { name: name.to_string(), span: c.span }), span }
                }),
            ));
        }
        match &callee.kind {
            // a local (or parameter) of the name shadows the functions (#317)
            ExprKind::Ident(id, g) if g.is_empty() && !self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) && self.var_type(&id.name).is_none() => {
                let mut scopes = vec![];
                // a method of the enclosing type (implicit `self`), then a top-level function
                if let Some(t) = self.self_type_name() {
                    for o in self.ix.owners_for(&t) {
                        scopes.push((Some(o.clone()), false));
                        scopes.push((Some(o), true));
                    }
                }
                scopes.push((None, false));
                let (set, exact) = gather(&scopes, &id.name)?;
                let id = id.clone();
                Some((
                    set,
                    exact,
                    signature(&id.name, &labels),
                    Box::new(move |n: &str| Expr { kind: ExprKind::Ident(Ident { name: n.to_string(), span: id.span }, vec![]), span }),
                ))
            }
            ExprKind::Member(b, n) => {
                let (owner, is_static) = match self.type_ref_of(b) {
                    Some(TypeRef::Named(t, _)) => (t, true),
                    Some(TypeRef::SelfType) => (self.self_type_name()?, true),
                    Some(TypeRef::Builtin(..)) => return None,
                    None => (self.type_name_of(b)?, false),
                };
                // the type's own members, then those of the protocols it conforms to (overloads
                // declared in a protocol extension, #317)
                let mut owners = self.ix.owners_for(&owner);
                // a generic parameter `T: Named`: its protocols' extensions
                if self.is_generic_name(&owner) {
                    for p in self.generic_protocols(&owner) {
                        owners.extend(self.ix.owners_for(&p));
                    }
                }
                let scopes: Vec<(Option<String>, bool)> = owners.into_iter().map(|o| (Some(o), is_static)).collect();
                let (set, exact) = gather(&scopes, &n.name)?;
                let (b, n) = (b.clone(), n.clone());
                Some((
                    set,
                    exact,
                    signature(&n.name, &labels),
                    Box::new(move |name: &str| Expr { kind: ExprKind::Member(b.clone(), Ident { name: name.to_string(), span: n.span }), span }),
                ))
            }
            _ => None,
        }
    }

    /// `h` written as a value (not called) where `h` names functions overloaded by parameter
    /// type: the error, as no type context picks one.
    pub fn overloaded_reference(&self, id: &Ident) -> Option<Diagnostic> {
        if self.overloads.is_empty() || self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) {
            return None;
        }
        let owner = self.self_type_name();
        let key = self.overloads.keys().find(|k| k.2 == id.name && (k.0.is_none() || k.0 == owner))?;
        Some(
            Diagnostic::error(id.span, format!("ambiguous use of `{}`", signature(&id.name, &key.3)))
                .with_note("rustyswift picks an overload by the argument types of a call")
                .with_note(format!("call it inside a closure to choose one: `{{ {}($0) }}`", id.name)),
        )
    }

    /// The crate type a receiver value has (`Shape` for `s: Shape`, or a class reference).
    fn type_name_of(&self, e: &Expr) -> Option<String> {
        match &self.norm_cow(&self.type_of(e)?).kind {
            TypeKind::Path(segs) if segs.len() == 1 => Some(segs[0].name.name.clone()),
            _ => None,
        }
    }

    /// `.name` where `p` is expected: a member of `p` (or of the type `p` makes optional).
    fn implicit_member_fit(&self, p: &Type, name: &str) -> Option<u32> {
        // through an optional, a promotion: `g(.a)` prefers `g(_: Kind)` to `g(_: Kind?)` (#317)
        if let TypeKind::Optional(i) = &p.kind {
            if matches!(name, "none" | "some") {
                return Some(EXACT);
            }
            let fit = self.implicit_member_fit(&self.norm_cow(i), name)?;
            return Some(fit.min(PROMOTED));
        }
        let p = p.clone();
        match &p.kind {
            TypeKind::Path(segs) if segs.len() == 1 && self.ix.types.contains(&segs[0].name.name) => {
                let t = &segs[0].name.name;
                let case = self.ix.enums.get(t).is_some_and(|cs| cs.iter().any(|(c, _)| c == name));
                let member = self.ix.type_members.get(t).is_some_and(|m| matches!(m.get(name), Some(MemberKind::StaticVar | MemberKind::StaticMethod)));
                (case || member).then_some(EXACT)
            }
            TypeKind::Path(_) => Some(CONVERTS),
            _ => None,
        }
    }

    /// A one-expression closure body typed under the parameter's function type: `Some(None)`
    /// when it contradicts it (`{ $0 * 10 }` for `(String) -> String`: `*` needs numbers),
    /// `Some(Some(EXACT))` when its type is the result type, `None` when it cannot be told.
    fn closure_body_fit(&self, c: &Closure, p: &Type) -> Option<Option<u32>> {
        let TypeKind::Function { params, ret, .. } = &p.kind else { return None };
        let [stmt] = c.body.stmts.as_slice() else { return None };
        let e = match &stmt.kind {
            StmtKind::Expr(e) | StmtKind::Return(Some(e)) => e,
            _ => return None,
        };
        let ps: Vec<Type> = params.iter().map(|t| self.norm_ty(t)).collect();
        let ret = self.norm_cow(ret);
        // operands of an arithmetic operator must be numbers (or crate types, which may
        // overload it); `+` also takes strings and arrays
        if let ExprKind::Binary(op, l, r) = &e.kind
            && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem)
        {
            let mut m = HashMap::default();
            match &c.params {
                Some(cps) => {
                    for (cp, t) in cps.iter().zip(&ps) {
                        if let Some(n) = &cp.name {
                            m.insert(n.name.clone(), cp.ty.as_ref().map_or_else(|| t.clone(), |t| self.norm_ty(t)));
                        }
                    }
                }
                None => {
                    for (i, t) in ps.iter().enumerate() {
                        m.insert(format!("__dollar{i}"), t.clone());
                    }
                }
            }
            self.ty_overlay.borrow_mut().push(m);
            let operand_ok = |x: &Expr| match self.type_of(x).map(|t| self.norm_ty(&t)) {
                Some(t) if matches!(t.kind, TypeKind::Infer) => true,
                Some(t) if self.numeric_of(&t).is_some() => true,
                Some(t) if matches!(op, BinOp::Add) => self.is_type_named(&t, "String") || matches!(t.kind, TypeKind::Array(_)),
                Some(t) => matches!(&t.kind, TypeKind::Path(segs) if segs.len() == 1 && self.ix.types.contains(&segs[0].name.name)),
                None => true,
            };
            let ok = operand_ok(l) && operand_ok(r);
            self.ty_overlay.borrow_mut().pop();
            if !ok {
                return Some(None);
            }
        }
        let got = self.closure_result_type(c, &ps)?;
        if matches!(got.kind, TypeKind::Infer) || type_text(&got).contains('_') {
            return None;
        }
        (type_text(&got) == type_text(&ret)).then_some(Some(EXACT))
    }

    fn arg_fit(&self, param: &Type, arg: &Expr) -> Option<u32> {
        let p = self.norm_cow(param);
        // a literal for an optional: promoted (`f(3)` with `f(_: Int?)`, #317)
        if let TypeKind::Optional(i) = &p.kind
            && matches!(arg.kind, ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Array(_) | ExprKind::Dictionary(_))
        {
            return Some(self.arg_fit(i, arg)?.min(PROMOTED));
        }
        // a literal for the program's own `ExpressibleBy…Literal` type (`["k": [3]]` as a JSON value)
        let literal_proto = match &arg.kind {
            ExprKind::Int(_) => Some("ExpressibleByIntegerLiteral"),
            ExprKind::Float(_) => Some("ExpressibleByFloatLiteral"),
            ExprKind::Str(_) => Some("ExpressibleByStringLiteral"),
            ExprKind::Bool(_) => Some("ExpressibleByBooleanLiteral"),
            ExprKind::Nil => Some("ExpressibleByNilLiteral"),
            ExprKind::Array(_) => Some("ExpressibleByArrayLiteral"),
            ExprKind::Dictionary(_) => Some("ExpressibleByDictionaryLiteral"),
            _ => None,
        };
        if let Some(proto) = literal_proto
            && let TypeKind::Path(segs) = &p.kind
            && let [seg] = segs.as_slice()
            && self.ix.types.contains(&seg.name.name)
            && self.ix.owners_for(&seg.name.name).iter().any(|o| o == proto || (proto == "ExpressibleByIntegerLiteral" && o == "ExpressibleByFloatLiteral"))
        {
            return Some(CONVERTS);
        }
        // a tuple literal fits element by element (`("k", [3])` for `(String, JSON)`)
        if let ExprKind::Tuple(xs) = &arg.kind
            && let TypeKind::Tuple(ts, _) = &p.kind
            && xs.len() == ts.len()
            && xs.iter().all(|x| x.label.is_none())
            && xs.iter().any(|x| matches!(x.value.kind, ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Nil | ExprKind::Array(_) | ExprKind::Dictionary(_)))
        {
            let mut fit = EXACT;
            for (x, t) in xs.iter().zip(ts) {
                fit = fit.min(self.arg_fit(t, &x.value)?);
            }
            return Some(fit);
        }
        let numeric = self.numeric_of(&p);
        let is_set = |t: &Type| matches!(&t.kind, TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == "Set" && !self.ix.types.contains("Set"));
        match &arg.kind {
            ExprKind::Int(_) => {
                return match numeric {
                    Some("i64") => Some(EXACT),
                    Some(_) => Some(CONVERTS),
                    None => None,
                };
            }
            ExprKind::Float(_) => {
                return match numeric {
                    Some("f64") => Some(EXACT),
                    Some("f32") => Some(CONVERTS),
                    _ => None,
                };
            }
            ExprKind::Str(_) => {
                return if self.is_type_named(&p, "String") {
                    Some(EXACT)
                } else if self.is_type_named(&p, "Character") {
                    Some(CONVERTS)
                } else {
                    None
                };
            }
            ExprKind::Bool(_) => return self.is_type_named(&p, "Bool").then_some(EXACT),
            ExprKind::Nil => return matches!(p.kind, TypeKind::Optional(_)).then_some(EXACT),
            ExprKind::ImplicitMember(n) => return self.implicit_member_fit(&p, &n.name),
            ExprKind::Call(c, _) if let ExprKind::ImplicitMember(n) = &c.kind => return self.implicit_member_fit(&p, &n.name),
            ExprKind::Closure(c) => {
                let TypeKind::Function { params, .. } = &p.kind else { return None };
                // a written signature picks among function types (#317)
                let Some(cps) = &c.params else {
                    // `{ $0 + $1 }` takes as many parameters as the highest `$n` it uses
                    let mut max: Option<u32> = None;
                    super::class::walk_block(&c.body, &mut |e| {
                        if let ExprKind::Dollar(n, _) = &e.kind {
                            max = Some(max.map_or(*n, |m| m.max(*n)));
                        }
                        true
                    });
                    let used = max.map_or(0, |m| m as usize + 1);
                    // Swift: a closure cannot implicitly ignore parameters
                    if used != params.len() {
                        return None;
                    }
                    return match self.closure_body_fit(c, &p) {
                        Some(fit) => fit,
                        None => Some(CONVERTS),
                    };
                };
                if cps.len() != params.len() {
                    return None;
                }
                let mut fit = EXACT;
                for (cp, pt) in cps.iter().zip(params) {
                    match &cp.ty {
                        Some(t) if type_text(&self.norm_ty(t)) != type_text(&self.norm_ty(pt)) => return None,
                        Some(_) => {}
                        None => fit = CONVERTS,
                    }
                }
                return match self.closure_body_fit(c, &p) {
                    Some(None) => None,
                    _ => Some(fit),
                };
            }
            // (an array literal also makes a `Set<T>`)
            ExprKind::Array(_) if !matches!(p.kind, TypeKind::Array(_)) && !is_set(&p) => return None,
            // `run([.push(1), .add])`: implicit members fit by the element type's members
            ExprKind::Array(xs)
                if xs.iter().any(|x| matches!(&x.kind, ExprKind::ImplicitMember(_)) || matches!(&x.kind, ExprKind::Call(c, _) if matches!(c.kind, ExprKind::ImplicitMember(_)))) =>
            {
                let el = match &p.kind {
                    TypeKind::Array(el) => (**el).clone(),
                    TypeKind::Path(segs) if is_set(&p) && segs[0].generic_args.len() == 1 => segs[0].generic_args[0].clone(),
                    _ => return None,
                };
                let mut fit = EXACT;
                for x in xs {
                    fit = fit.min(self.arg_fit(&el, x)?);
                }
                return Some(fit);
            }
            ExprKind::Dictionary(_) if !matches!(p.kind, TypeKind::Dictionary(..)) => return None,
            _ => {}
        }
        let Some(a) = self.type_of(arg).map(|t| self.norm_ty(&t)) else {
            // `Set([1, 2])`: a constructor call names its type even when its arguments do not
            // tell the generic arguments (#317)
            if let ExprKind::Call(c, _) = &arg.kind
                && let ExprKind::Ident(t, _) = &c.kind
                && (self.ix.types.contains(&t.name) || matches!(t.name.as_str(), "Set" | "Array" | "Dictionary" | "String" | "Int" | "Double" | "Bool" | "Character"))
            {
                let head = |p: &Type| match &p.kind {
                    TypeKind::Array(_) => Some("Array".to_string()),
                    TypeKind::Dictionary(..) => Some("Dictionary".to_string()),
                    TypeKind::Path(segs) if segs.len() == 1 => Some(segs[0].name.name.clone()),
                    _ => None,
                };
                let inner = match &p.kind {
                    TypeKind::Optional(i) => self.norm_cow(i),
                    _ => p.clone(),
                };
                return match head(&inner) {
                    Some(h) if h == t.name => Some(CONVERTS),
                    Some(_) => None,
                    None => Some(CONVERTS),
                };
            }
            return Some(CONVERTS);
        };
        if matches!(a.kind, TypeKind::Infer) {
            return Some(CONVERTS);
        }
        let (pt, at) = (type_text(&p), type_text(&a));
        if pt == at {
            return Some(EXACT);
        }
        // `[_]` from an empty literal, a value promoted to an optional, an existential
        match (&p.kind, &a.kind) {
            (TypeKind::Optional(i), _) if !matches!(a.kind, TypeKind::Optional(_)) && type_text(&self.norm_cow(i)) == at => Some(PROMOTED),
            (TypeKind::Optional(i), _) if !matches!(a.kind, TypeKind::Optional(_)) && loose_match(&self.norm_cow(i), &a) => Some(CONVERTS),
            (TypeKind::Any(_), _) => Some(CONVERTS),
            _ if loose_match(&p, &a) => Some(CONVERTS),
            _ => None,
        }
    }

    /// Whether the (normalized) type `a` conforms to protocol `p`, as far as rustyswift knows: an
    /// unknown answer is yes (rustc checks the bound of the chosen overload).
    fn conforms_to(&self, a: &Type, p: &str) -> bool {
        let Some((n, ga)) = (match &a.kind {
            TypeKind::Path(segs) if segs.len() == 1 => Some((segs[0].name.name.as_str(), segs[0].generic_args.len())),
            _ => None,
        }) else {
            return match (&a.kind, p) {
                (TypeKind::Array(_) | TypeKind::Dictionary(..), "Sequence" | "Collection") => true,
                (TypeKind::Array(_) | TypeKind::Dictionary(..) | TypeKind::Optional(_) | TypeKind::Tuple(..), "Numeric" | "BinaryInteger" | "FloatingPoint" | "StringProtocol" | "Comparable" | "SignedNumeric") => false,
                (TypeKind::Function { .. }, _) => false,
                _ => true,
            };
        };
        if self.is_generic_name(n) {
            return true;
        }
        if self.ix.owners_for(n).iter().any(|o| o == p) {
            return true;
        }
        if self.ix.types.contains(n) {
            // a crate type conforms to a builtin protocol by declaring it (or one refining it)
            return false;
        }
        let numeric = numeric_name(n);
        let integer = numeric && !matches!(n, "Double" | "Float" | "Float32" | "Float64");
        
        match p {
            "Equatable" | "Hashable" => numeric || matches!(n, "String" | "Character" | "Bool" | "Substring"),
            "Comparable" => numeric || matches!(n, "String" | "Character" | "Substring"),
            "CustomStringConvertible" | "CustomDebugStringConvertible" | "LosslessStringConvertible" => numeric || matches!(n, "String" | "Character" | "Bool" | "Substring"),
            "Numeric" | "AdditiveArithmetic" | "SignedNumeric" => numeric,
            "BinaryInteger" | "FixedWidthInteger" | "SignedInteger" | "UnsignedInteger" => integer,
            "FloatingPoint" | "BinaryFloatingPoint" => numeric && !integer,
            "StringProtocol" => matches!(n, "String" | "Substring"),
            "Sequence" | "Collection" => matches!(n, "String" | "Set" | "Substring") || ga > 0,
            "Error" => false,
            // a crate protocol: conformed to only by declaration (`extension Int: P`)
            _ if self.ix.conformances.contains_key(p) || self.ix.types.contains(p) => false,
            _ => true,
        }
    }

    /// How an argument fits a parameter type that mentions the candidate's generic parameters:
    /// the generic parameter takes any type that meets its constraints, and fits worse than a
    /// concrete parameter type (Swift prefers the non-generic overload).
    fn generic_fit(&self, param: &Type, arg: &Expr, arg_ty: Option<&Type>, generics: &[(String, Vec<String>)]) -> Option<u32> {
        if let TypeKind::Path(segs) = &param.kind
            && segs.len() == 1
            && segs[0].generic_args.is_empty()
            && let Some((_, ps)) = generics.iter().find(|(g, _)| *g == segs[0].name.name)
        {
            let Some(a) = arg_ty.map(|t| self.norm_ty(t)) else { return Some(0) };
            if matches!(a.kind, TypeKind::Infer) || type_text(&a).contains('_') {
                return Some(0);
            }
            return ps.iter().all(|p| self.conforms_to(&a, p)).then_some(0);
        }
        let a = arg_ty.map(|t| self.norm_ty(t));
        match (&param.kind, a.as_ref().map(|a| &a.kind)) {
            (TypeKind::Array(pe), Some(TypeKind::Array(ae))) => self.generic_fit(pe, arg, Some(ae), generics),
            (TypeKind::Array(_), _) if matches!(arg.kind, ExprKind::Array(_)) => Some(0),
            (TypeKind::Array(_), Some(_)) => None,
            (TypeKind::Optional(pe), Some(TypeKind::Optional(ae))) => self.generic_fit(pe, arg, Some(ae), generics),
            (TypeKind::Optional(pe), _) if matches!(arg.kind, ExprKind::Nil) => {
                let _ = pe;
                Some(0)
            }
            (TypeKind::Optional(pe), _) => self.generic_fit(pe, arg, a.as_ref(), generics),
            (TypeKind::Dictionary(..), Some(TypeKind::Dictionary(..))) => Some(0),
            (TypeKind::Dictionary(..), Some(_)) => None,
            (TypeKind::Function { .. }, _) => (matches!(arg.kind, ExprKind::Closure(_)) || matches!(a.as_ref().map(|a| &a.kind), Some(TypeKind::Function { .. }) | None)).then_some(0),
            _ => Some(0),
        }
    }

    /// `callee(args)` with an overloaded name: the call of the overload its argument types
    /// choose, or the error when none or several fit.
    /// Whether `e` is a call of functions overloaded by result type that only the context type
    /// `t` decides (`value()` for an `Int` with `value() -> Int` and `value() -> String`).
    pub fn chosen_by_result(&self, e: &Expr, t: &Type) -> bool {
        let ExprKind::Call(callee, args) = &e.kind else { return false };
        matches!(self.resolve_overload(callee, args, e.span, None), Some(Err(_))) && matches!(self.resolve_overload(callee, args, e.span, Some(t)), Some(Ok(_)))
    }

    /// `value() + 1` with `value` overloaded by result type: the operand that chooses one by the
    /// other operand, as Swift's solver does (a literal's default type first: `Int` for `1`,
    /// `Double` for `1.5`), rewritten as a coercion (`value() as Int + 1`).
    pub fn disambiguate_by_operand(&self, e: &Expr, expected: Option<&Type>) -> Option<Expr> {
        let ExprKind::Binary(op, l, r) = &e.kind else { return None };
        if !*self.ret_overloads.get_or_init(|| self.overloads.values().flatten().any(|c| c.ret.is_some())) {
            return None;
        }
        if !matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem | BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) {
            return None;
        }
        let ambiguous = |x: &Expr| match &x.kind {
            ExprKind::Call(c, args) => matches!(self.resolve_overload(c, args, x.span, None), Some(Err(_))),
            _ => false,
        };
        let (call, other, left) = if ambiguous(l) { (l, r, true) } else if ambiguous(r) { (r, l, false) } else { return None };
        let named = |n: &str| crate::index::named_type(n);
        let arith = matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem);
        let mut tries: Vec<Type> = match &other.kind {
            ExprKind::Int(_) => ["Int", "Double", "Float", "Int64", "Int32", "Int16", "Int8", "UInt", "UInt64", "UInt32", "UInt16", "UInt8"].iter().map(|n| named(n)).collect(),
            ExprKind::Float(_) => ["Double", "Float"].iter().map(|n| named(n)).collect(),
            ExprKind::Str(_) => vec![named("String")],
            ExprKind::Bool(_) => vec![named("Bool")],
            _ if ambiguous(other) => return None,
            _ => vec![self.type_of(other)?],
        };
        // the context's type first (`func half() -> Double { value() / 2 }`)
        if let (true, Some(x)) = (arith, expected) {
            tries.insert(0, x.clone());
        }
        let t = tries.into_iter().find(|t| self.chosen_by_result(call, t))?;
        let cast = Expr { kind: ExprKind::Cast(call.clone(), CastKind::As, t), span: Span { lo: call.span.lo, hi: call.span.lo } };
        let (l2, r2) = if left { (Box::new(cast), r.clone()) } else { (l.clone(), Box::new(cast)) };
        Some(Expr { kind: ExprKind::Binary(*op, l2, r2), span: Span { lo: e.span.lo, hi: e.span.lo } })
    }

    /// `expected`, the type the call's context gives its result (an annotation, a parameter, an
    /// `as` coercion), chooses among overloads that differ only by result type.
    pub fn resolve_overload(&self, callee: &Expr, args: &[Arg], span: rustyswift_syntax::Span, expected: Option<&Type>) -> Option<Result<Expr, Diagnostic>> {
        let (set, exact, shown, rebuild) = self.overload_set(callee, args)?;
        // (fit, fewer defaults used, fewer generic parameters): Swift's ranking, roughly
        // (fit, fewer bare generic parameters taking arguments: `[T]` is more specialized than
        // `T`, fewer defaults used, fewer generic parameters, fewer variadic parameters: a
        // result builder's `buildBlock(_ a: T)` over its `buildBlock(_ parts: T...)`)
        let mut best: Vec<((u32, i64, i64, i64, i64), &Candidate)> = vec![];
        for c in &set {
            let Some(bound) = bind(&c.shape, args) else { continue };
            let mut score = 0;
            let mut fits = true;
            let mut defaults = 0;
            'params: for (pi, ais) in bound.iter().enumerate() {
                // (an omitted variadic argument counts as a default: `init(name:)` over
                // `init(name:tricks:)` with `tricks: String...`)
                if ais.is_empty() && (c.shape[pi].1 || c.shape[pi].2) {
                    defaults += 1;
                }
                let p = &c.params[pi];
                let generic = !c.generics.is_empty() && mentions(p, &c.generics);
                for &ai in ais {
                    let v = match &args[ai].value.kind {
                        ExprKind::InOut(x) => x,
                        _ => &args[ai].value,
                    };
                    let fit = if generic { self.generic_fit(p, v, self.type_of(v).as_ref(), &c.generics) } else { self.arg_fit(p, v) };
                    match fit {
                        Some(s) => score += s,
                        None => {
                            fits = false;
                            break 'params;
                        }
                    }
                }
            }
            if fits {
                let bare = bound
                    .iter()
                    .enumerate()
                    .filter(|(pi, ais)| !ais.is_empty() && matches!(&c.params[*pi].kind, TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && c.generics.iter().any(|(g, _)| *g == segs[0].name.name)))
                    .count() as i64;
                let variadic = c.shape.iter().filter(|p| p.2).count() as i64;
                best.push(((score, -bare, -defaults, -(c.generics.len() as i64), -variadic), c));
            }
        }
        let top = best.iter().map(|(s, _)| *s).max();
        let mut winners: Vec<&Candidate> = best.iter().filter(|(s, _)| Some(*s) == top).map(|(_, c)| *c).collect();
        // overloads by result type (`func value() -> Int`, `func value() -> String`): the one
        // whose result is the expected type, else the one whose result it makes optional; with
        // no context that decides, Swift's error
        if winners.len() > 1 && winners.iter().any(|c| c.ret.is_some()) {
            // (a generic type's method: its parameters as the receiver's type binds them,
            // `T` → `String` for a `G<String>`)
            let owner_map = match &callee.kind {
                ExprKind::Member(b, _) => self.type_of(b).map(|t| self.norm_ty(&t)).map(|t| self.owner_subst(&t, |_| true)).unwrap_or_default(),
                _ => HashMap::default(),
            };
            let ret_of = |c: &Candidate| c.ret.as_ref().map(|t| type_text(&self.norm_ty(&super::tyenv::subst(t, &owner_map, None))));
            // (Swift's error when a concrete expected type fits none of them)
            let mut fits_none: Option<String> = None;
            if let Some(exp) = expected.map(|t| self.norm_ty(t)).filter(|t| !type_text(t).contains('_')) {
                let exact: Vec<&Candidate> = winners.iter().copied().filter(|c| ret_of(c).as_deref() == Some(type_text(&exp).as_str())).collect();
                let promoted: Vec<&Candidate> = match &exp.kind {
                    TypeKind::Optional(i) => {
                        let i = type_text(&self.norm_cow(i));
                        winners.iter().copied().filter(|c| ret_of(c).as_deref() == Some(i.as_str())).collect()
                    }
                    _ => vec![],
                };
                let concrete = |t: &Type| {
                    let txt = type_text(t);
                    let words: Vec<&str> = txt.split(|c: char| !(c.is_alphanumeric() || c == '_')).filter(|w| !w.is_empty()).collect();
                    !words.iter().any(|w| matches!(*w, "Any" | "AnyObject" | "Self" | "any" | "some") || self.is_generic_name(w) || self.ix.protocols.contains_key(*w))
                };
                if !exact.is_empty() {
                    winners = exact;
                } else if !promoted.is_empty() {
                    winners = promoted;
                } else if winners.iter().all(|c| c.ret.is_some()) && concrete(&exp) {
                    fits_none = Some(type_text(&exp));
                }
            }
            if winners.len() > 1 && winners.iter().all(|c| c.ret.is_some()) {
                let base = shown.split('(').next().unwrap_or_default().rsplit('.').next().unwrap_or_default().to_string();
                let at = match &callee.kind {
                    ExprKind::Member(_, n) => n.span,
                    _ => callee.span,
                };
                let found = |d: Diagnostic| winners.iter().fold(d, |d, c| d.with_note(format!("found candidate returning {}", ret_of(c).unwrap_or_default())));
                if let Some(exp) = fits_none {
                    return Some(Err(found(Diagnostic::error(at, format!("no '{base}' candidates produce the expected contextual result type '{exp}'")))));
                }
                // (Swift: the base name alone when every argument is unlabeled)
                let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                let quoted = if !labels.is_empty() && labels.iter().all(Option::is_none) { base } else { signature(&base, &labels) };
                let d = found(Diagnostic::error(at, format!("ambiguous use of '{quoted}'")));
                return Some(Err(d.with_note("give the result a type: an annotation (`let x: Int = …`) or a coercion (`… as Int`)")));
            }
        }
        let listed = |cs: &[&Candidate], d: Diagnostic| {
            cs.iter().fold(d, |d, c| {
                let ps: Vec<String> = c.params.iter().zip(&c.shape).map(|(t, (_, _, variadic))| format!("{}{}", type_text(t), if *variadic { "..." } else { "" })).collect();
                d.with_note(format!("found candidate with parameter types ({})", ps.join(", ")))
            })
        };
        Some(match winners.as_slice() {
            [c] => Ok(Expr { kind: ExprKind::Call(Box::new(rebuild(&c.name)), args.to_vec()), span }),
            [] if !exact => return None,
            [] => Err(listed(&set.iter().collect::<Vec<_>>(), Diagnostic::error(span, format!("no exact matches in call to `{shown}`")))),
            cs => Err(listed(cs, Diagnostic::error(span, format!("ambiguous use of `{shown}`")))),
        })
    }
}

/// Whether argument type `a`, with parts rustyswift did not infer (`_`, `Node` for `Node<Int>`,
/// `Set<_>`), can be parameter type `p`; parts that are known must agree (#317).
fn loose_match(p: &Type, a: &Type) -> bool {
    match (&p.kind, &a.kind) {
        (_, TypeKind::Infer) => true,
        (TypeKind::Array(x), TypeKind::Array(y)) | (TypeKind::Optional(x), TypeKind::Optional(y)) => loose_match(x, y),
        (TypeKind::Dictionary(k1, v1), TypeKind::Dictionary(k2, v2)) => loose_match(k1, k2) && loose_match(v1, v2),
        (TypeKind::Tuple(xs, _), TypeKind::Tuple(ys, _)) => xs.len() == ys.len() && xs.iter().zip(ys).all(|(x, y)| loose_match(x, y)),
        (TypeKind::Path(ps), TypeKind::Path(asegs)) if ps.len() == asegs.len() => ps.iter().zip(asegs).all(|(x, y)| {
            x.name.name == y.name.name
                && (y.generic_args.is_empty() || x.generic_args.len() == y.generic_args.len() && x.generic_args.iter().zip(&y.generic_args).all(|(gx, gy)| loose_match(gx, gy)))
        }),
        (TypeKind::Function { params: p1, .. }, TypeKind::Function { params: p2, .. }) => p1.len() == p2.len(),
        _ => type_text(p) == type_text(a),
    }
}

fn numeric_name(n: &str) -> bool {
    matches!(n, "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" | "Double" | "Float" | "Float32" | "Float64")
}

/// Whether type `t` mentions one of the generic parameters.
fn mentions(t: &Type, generics: &[(String, Vec<String>)]) -> bool {
    let txt = type_text(t);
    let words: Vec<&str> = txt.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
    generics.iter().any(|(g, _)| words.contains(&g.as_str()))
}
