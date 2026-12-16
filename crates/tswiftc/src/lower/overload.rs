//! Choosing a function of an overload set by argument types (#266; see `crate::overloads`).

use std::collections::HashMap;

use tswift_syntax::Diagnostic;
use tswift_syntax::ast::*;

use super::Lcx;
use crate::index::MemberKind;
use super::expr::TypeRef;
use crate::overloads::{Candidate, signature, type_text};

fn bind(shape: &[(Option<String>, bool, bool)], args: &[Arg]) -> Option<Vec<Vec<usize>>> {
    let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
    crate::overloads::bind(shape, &labels)
}

/// How well an argument fits a parameter type: `None` when it does not.
const EXACT: u32 = 2;
const CONVERTS: u32 = 1;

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
            for (owner, is_static) in scopes {
                let keys: Vec<&crate::overloads::Key> = self.overloads.keys().filter(|k| &k.0 == owner && k.1 == *is_static && k.2 == name).collect();
                if keys.is_empty() {
                    continue;
                }
                let exact = keys.iter().any(|k| k.3 == labels);
                let mut set: Vec<Candidate> = keys.iter().flat_map(|k| self.overloads[*k].iter().cloned()).collect();
                set.retain(|c| bind(&c.shape, args).is_some());
                if !set.is_empty() || exact {
                    return Some((set, exact));
                }
            }
            None
        };
        match &callee.kind {
            // a local (or parameter) of the name shadows the functions (#317)
            ExprKind::Ident(id, g) if g.is_empty() && !self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) && self.var_type(&id.name).is_none() => {
                let mut scopes = vec![];
                // a method of the enclosing type (implicit `self`), then a top-level function
                if let Some(t) = self.self_type_name() {
                    scopes.push((Some(t.clone()), false));
                    scopes.push((Some(t), true));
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
                let (set, exact) = gather(&[(Some(owner), is_static)], &n.name)?;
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
                .with_note("tswift picks an overload by the argument types of a call")
                .with_note(format!("call it inside a closure to choose one: `{{ {}($0) }}`", id.name)),
        )
    }

    /// The crate type a receiver value has (`Shape` for `s: Shape`, or a class reference).
    fn type_name_of(&self, e: &Expr) -> Option<String> {
        match &self.norm_ty(&self.type_of(e)?).kind {
            TypeKind::Path(segs) if segs.len() == 1 => Some(segs[0].name.name.clone()),
            _ => None,
        }
    }

    /// `.name` where `p` is expected: a member of `p` (or of the type `p` makes optional).
    fn implicit_member_fit(&self, p: &Type, name: &str) -> Option<u32> {
        let p = match &p.kind {
            TypeKind::Optional(i) => self.norm_ty(i),
            _ => p.clone(),
        };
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
        let ret = self.norm_ty(ret);
        // operands of an arithmetic operator must be numbers (or crate types, which may
        // overload it); `+` also takes strings and arrays
        if let ExprKind::Binary(op, l, r) = &e.kind
            && matches!(op, BinOp::Add | BinOp::Sub | BinOp::Mul | BinOp::Div | BinOp::Rem)
        {
            let mut m = HashMap::new();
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
        let p = self.norm_ty(param);
        let numeric = self.numeric_of(&p);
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
            ExprKind::Array(_) if !matches!(p.kind, TypeKind::Array(_)) && !self.is_type_named(&p, "Set") => return None,
            ExprKind::Dictionary(_) if !matches!(p.kind, TypeKind::Dictionary(..)) => return None,
            _ => {}
        }
        let Some(a) = self.type_of(arg).map(|t| self.norm_ty(&t)) else { return Some(CONVERTS) };
        if matches!(a.kind, TypeKind::Infer) {
            return Some(CONVERTS);
        }
        let (pt, at) = (type_text(&p), type_text(&a));
        if pt == at {
            return Some(EXACT);
        }
        // `[_]` from an empty literal, a value promoted to an optional, an existential
        match (&p.kind, &a.kind) {
            (TypeKind::Optional(i), _) if type_text(&self.norm_ty(i)) == at => Some(CONVERTS),
            (TypeKind::Any(_), _) => Some(CONVERTS),
            (TypeKind::Array(_), TypeKind::Array(e)) if matches!(e.kind, TypeKind::Infer) => Some(CONVERTS),
            _ if at.contains('_') => Some(CONVERTS),
            _ => None,
        }
    }

    /// Whether the (normalized) type `a` conforms to protocol `p`, as far as tswift knows: an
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
        let builtin = match p {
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
        };
        builtin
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
    pub fn resolve_overload(&self, callee: &Expr, args: &[Arg], span: tswift_syntax::Span) -> Option<Result<Expr, Diagnostic>> {
        let (set, exact, shown, rebuild) = self.overload_set(callee, args)?;
        // (fit, fewer defaults used, fewer generic parameters): Swift's ranking, roughly
        let mut best: Vec<((u32, i64, i64), &Candidate)> = vec![];
        for c in &set {
            let Some(bound) = bind(&c.shape, args) else { continue };
            let mut score = 0;
            let mut fits = true;
            let mut defaults = 0;
            'params: for (pi, ais) in bound.iter().enumerate() {
                if ais.is_empty() && c.shape[pi].1 {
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
                best.push(((score, -defaults, -(c.generics.len() as i64)), c));
            }
        }
        let top = best.iter().map(|(s, _)| *s).max();
        let winners: Vec<&Candidate> = best.iter().filter(|(s, _)| Some(*s) == top).map(|(_, c)| *c).collect();
        let listed = |cs: &[&Candidate], d: Diagnostic| {
            cs.iter().fold(d, |d, c| {
                let ps: Vec<String> = c.params.iter().map(type_text).collect();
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

fn numeric_name(n: &str) -> bool {
    matches!(n, "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" | "Double" | "Float" | "Float32" | "Float64")
}

/// Whether type `t` mentions one of the generic parameters.
fn mentions(t: &Type, generics: &[(String, Vec<String>)]) -> bool {
    let txt = type_text(t);
    let words: Vec<&str> = txt.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
    generics.iter().any(|(g, _)| words.contains(&g.as_str()))
}
