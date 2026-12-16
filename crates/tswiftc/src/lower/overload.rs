//! Choosing a function of an overload set by argument types (#266; see `crate::overloads`).

use tswift_syntax::Diagnostic;
use tswift_syntax::ast::*;

use super::Lcx;
use crate::index::MemberKind;
use super::expr::TypeRef;
use crate::overloads::{Candidate, signature, type_text};

/// How well an argument fits a parameter type: `None` when it does not.
const EXACT: u32 = 2;
const CONVERTS: u32 = 1;

impl Lcx<'_> {
    /// The overload set that `callee(args)` names, with the callee rebuilt for a chosen name.
    fn overload_set(&self, callee: &Expr, args: &[Arg]) -> Option<(Vec<Candidate>, String, Box<dyn Fn(&str) -> Expr>)> {
        if self.overloads.is_empty() {
            return None;
        }
        let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        let span = callee.span;
        match &callee.kind {
            ExprKind::Ident(id, g) if g.is_empty() => {
                let mut keys = vec![];
                // a method of the enclosing type (implicit `self`), then a top-level function
                if let Some(t) = self.self_type_name() {
                    keys.push((Some(t.clone()), false, id.name.clone(), labels.clone()));
                    keys.push((Some(t), true, id.name.clone(), labels.clone()));
                }
                keys.push((None, false, id.name.clone(), labels.clone()));
                let key = keys.into_iter().find(|k| self.overloads.contains_key(k))?;
                let id = id.clone();
                Some((
                    self.overloads[&key].clone(),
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
                let key = (Some(owner), is_static, n.name.clone(), labels.clone());
                let set = self.overloads.get(&key)?.clone();
                let (b, n) = (b.clone(), n.clone());
                Some((
                    set,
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
            ExprKind::Closure(_) => return matches!(p.kind, TypeKind::Function { .. }).then_some(EXACT),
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

    /// `callee(args)` with an overloaded name: the call of the overload its argument types
    /// choose, or the error when none or several fit.
    pub fn resolve_overload(&self, callee: &Expr, args: &[Arg], span: tswift_syntax::Span) -> Option<Result<Expr, Diagnostic>> {
        let (set, shown, rebuild) = self.overload_set(callee, args)?;
        let mut best: Vec<(u32, &Candidate)> = vec![];
        for c in &set {
            if c.params.len() != args.len() {
                continue;
            }
            let mut score = 0;
            let mut fits = true;
            for (p, a) in c.params.iter().zip(args) {
                let v = match &a.value.kind {
                    ExprKind::InOut(x) => x,
                    _ => &a.value,
                };
                match self.arg_fit(p, v) {
                    Some(s) => score += s,
                    None => {
                        fits = false;
                        break;
                    }
                }
            }
            if fits {
                best.push((score, c));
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
            [] => Err(listed(&set.iter().collect::<Vec<_>>(), Diagnostic::error(span, format!("no exact matches in call to `{shown}`")))),
            cs => Err(listed(cs, Diagnostic::error(span, format!("ambiguous use of `{shown}`")))),
        })
    }
}
