//! Element closures that borrow (`rustyswift_rt::element_ref`).
//!
//! `records.filter { $0.score > 90 }` is `records.ts_filter_ref(|__dollar0| (*__dollar0).score > 90.0)`
//! when the closure provably only reads its element: the runtime lends each element instead of
//! copying it, and copies only what the method returns. The proof is syntactic and conservative.
//! Every use of the element parameter must be one of these:
//! - a borrow: a comparison operand of a builtin type, a method receiver of a builtin type, a
//!   member base, an interpolated value, or the operand of `copy`;
//! - a member chain whose value is a `Copy` scalar (read through the reference).
//!
//! A `map`/`compactMap`/`reduce` body that is a member chain of a non-`Copy` type
//! (`records.map { $0.name }`) becomes `copy $0.name`, which copies the escaping field once.
//! Anything else keeps the owned form: a parameter passed as an argument, returned whole, stored,
//! captured by a nested closure, or of a generic, class, tuple, function or optional element type;
//! a closure with written parameter types; a function value. The visiting order and count are
//! the owned form's, so a closure's effects on captured state are unchanged.

use rustyswift_syntax::ast::*;

use super::Lcx;
use super::ty::builtin_type;

/// The element parameter, and the closure to lower in place of the argument (a rewritten
/// body), when the closure argument `i` of `base` only reads its element.
pub struct RefClosure {
    pub param: String,
    pub closure: Option<Expr>,
}

#[derive(Clone, Copy)]
enum Param<'a> {
    Named(&'a str),
    Dollar(u32),
}

impl Param<'_> {
    fn is(&self, e: &Expr) -> bool {
        match (self, &e.kind) {
            (Param::Named(n), ExprKind::Ident(id, g)) => id.name == *n && g.is_empty(),
            (Param::Dollar(i), ExprKind::Dollar(j, _)) => i == j,
            _ => false,
        }
    }
}

/// The lowered method name of the borrowing form, for a runtime method of an Array.
pub fn ref_method(mname: &str) -> Option<&'static str> {
    Some(match mname {
        "ts_map" => "ts_map_ref",
        "compactMap" => "compactMap_ref",
        "ts_filter" => "ts_filter_ref",
        "ts_reduce" => "ts_reduce_ref",
        "forEach" => "forEach_ref",
        "contains__where" => "contains__where_ref",
        "allSatisfy" => "allSatisfy_ref",
        "first__where" => "first__where_ref",
        "count__where" => "count__where_ref",
        _ => return None,
    })
}

impl Lcx<'_> {
    /// See the module documentation. `recv` is the receiver's type.
    pub(super) fn element_ref_closure(&self, base: &str, args: &[Arg], i: usize, recv: Option<&Type>) -> Option<RefClosure> {
        let ExprKind::Closure(c) = &args[i].value.kind else { return None };
        let (count, at) = match base {
            "reduce" if args.len() == 2 && args[0].label.is_none() && i == 1 => (2, 1),
            "map" | "compactMap" | "filter" | "forEach" | "allSatisfy" if args.len() == 1 && args[0].label.is_none() => (1, 0),
            "contains" | "first" | "count" if args.len() == 1 && args[0].label.as_ref().is_none_or(|l| l.name == "where") => (1, 0),
            _ => return None,
        };
        let TypeKind::Array(el) = self.norm_ty(recv?).kind else { return None };
        if !self.borrowable_element(&el) {
            return None;
        }
        if !c.captures.is_empty() || c.ret.is_some() || c.effects.is_async || c.effects.throws.is_some() {
            return None;
        }
        let [Stmt { kind: StmtKind::Expr(body), .. }] = c.body.stmts.as_slice() else { return None };
        let param = match &c.params {
            Some(ps) => {
                if ps.len() != count || ps.iter().any(|p| p.ty.is_some() || p.mode != ParamMode::Owned) {
                    return None;
                }
                match &ps[at].name {
                    Some(n) => Param::Named(&n.name),
                    // `{ _ in … }`: the element is never read
                    None => return Some(RefClosure { param: String::new(), closure: None }),
                }
            }
            None => Param::Dollar(at as u32),
        };
        let name = match param {
            Param::Named(n) => n.to_string(),
            Param::Dollar(i) => format!("__dollar{i}"),
        };
        // the body is typed with the parameter bound to the element type
        self.ty_overlay.borrow_mut().push(crate::fx::HashMap::from_iter([(name.clone(), (*el).clone())]));
        let r = self.lent_body(base, c, body, param, &name, args[i].value.span);
        self.ty_overlay.borrow_mut().pop();
        r
    }

    fn lent_body(&self, base: &str, c: &Closure, body: &Expr, param: Param<'_>, name: &str, span: rustyswift_syntax::Span) -> Option<RefClosure> {
        if self.reads_only(body, param, false) {
            return Some(RefClosure { param: name.to_string(), closure: None });
        }
        // `records.map { $0.name }`: the escaping field is copied, the element is not
        if matches!(base, "map" | "compactMap" | "reduce") && self.member_chain_of(body, param) {
            let copied = Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(body.clone())), span: body.span };
            if self.reads_only(&copied, param, false) {
                let mut c2 = c.clone();
                c2.body.stmts[0].kind = StmtKind::Expr(copied);
                return Some(RefClosure { param: name.to_string(), closure: Some(Expr { kind: ExprKind::Closure(Box::new(c2)), span }) });
            }
        }
        None
    }

    /// An element type worth lending: a non-`Copy` value type that is not generic, a class,
    /// a tuple, a function or an optional.
    fn borrowable_element(&self, el: &Type) -> bool {
        let t = self.norm_cow(el);
        match &t.kind {
            TypeKind::Path(segs) => {
                segs.len() == 1 && !self.is_generic_name(&segs[0].name.name) && self.class_of_type(&t).is_none() && self.non_copy(&t)
            }
            TypeKind::Array(_) | TypeKind::Dictionary(..) => true,
            _ => false,
        }
    }

    /// A value of a builtin type: its comparisons and methods take their operands by reference.
    fn builtin_value(&self, t: &Type) -> bool {
        match &self.norm_cow(t).kind {
            TypeKind::Array(_) | TypeKind::Dictionary(..) => true,
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = &segs[0].name.name;
                !self.ix.types.contains(n) && (builtin_type(n).is_some() || matches!(n.as_str(), "String" | "Character" | "Set"))
            }
            _ => false,
        }
    }

    fn copy_scalar(&self, e: &Expr) -> bool {
        self.type_of(e).is_some_and(|t| !self.non_copy(&t) && self.builtin_value(&t))
    }

    /// `p.a.b`: a chain of members on the parameter.
    fn member_chain_of(&self, e: &Expr, p: Param<'_>) -> bool {
        match &e.kind {
            ExprKind::Member(b, n) => n.name.parse::<usize>().is_err() && (p.is(b) || self.member_chain_of(b, p)),
            _ => false,
        }
    }

    /// Does every use of `p` in `e` only read it? `borrow`: `e`'s value is only borrowed.
    fn reads_only(&self, e: &Expr, p: Param<'_>, borrow: bool) -> bool {
        if !mentions(e, p) {
            return true;
        }
        if p.is(e) {
            return borrow;
        }
        match &e.kind {
            ExprKind::Paren(i) => self.reads_only(i, p, borrow),
            ExprKind::Member(b, n) => {
                // a stored or computed member of a builtin or crate value, read in place
                n.name.parse::<usize>().is_err()
                    && self.type_of(b).is_some_and(|t| !matches!(self.norm_cow(&t).kind, TypeKind::Optional(_) | TypeKind::Tuple(..)))
                    && self.reads_only(b, p, true)
                    && (borrow || self.copy_scalar(e))
            }
            ExprKind::Call(callee, args) => {
                // a method of a builtin value: `$0.name.hasPrefix("a")`, `$0.tags.contains(3)`
                let ExprKind::Member(recv, m) = &callee.kind else { return false };
                !super::expr::MUTATING_BUILTINS.contains(&m.name.as_str())
                    && self.type_of(recv).is_some_and(|t| self.builtin_value(&t))
                    && self.reads_only(recv, p, true)
                    && args.iter().all(|a| !matches!(a.value.kind, ExprKind::Closure(_)) && self.reads_only(&a.value, p, false))
            }
            ExprKind::Binary(op, a, b) => match op {
                BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                    let side = |x: &Expr| self.type_of(x).is_some_and(|t| self.builtin_value(&t)) && self.reads_only(x, p, true);
                    side(a) && side(b)
                }
                BinOp::Identical | BinOp::NotIdentical | BinOp::PatternMatch | BinOp::NilCoalesce => false,
                _ => self.reads_only(a, p, false) && self.reads_only(b, p, false),
            },
            ExprKind::Unary(_, a) => self.reads_only(a, p, false),
            ExprKind::Ternary(c, a, b) => self.reads_only(c, p, false) && self.reads_only(a, p, borrow) && self.reads_only(b, p, borrow),
            ExprKind::Str(parts) => parts.iter().all(|part| match part {
                StrPart::Lit(_) => true,
                StrPart::Interp(x) => self.reads_only(x, p, true),
            }),
            ExprKind::Ownership(OwnershipOp::Copy, x) => self.reads_only(x, p, true),
            _ => false,
        }
    }
}

/// Does `e` mention `p` anywhere (conservatively: any expression kind it cannot see into counts)?
fn mentions(e: &Expr, p: Param<'_>) -> bool {
    if p.is(e) {
        return true;
    }
    let m = |x: &Expr| mentions(x, p);
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Char(_) | ExprKind::Bool(_) | ExprKind::Nil => false,
        ExprKind::Ident(..) | ExprKind::Dollar(..) | ExprKind::SelfValue | ExprKind::SelfType | ExprKind::ImplicitMember(_) => false,
        ExprKind::Str(parts) => parts.iter().any(|x| matches!(x, StrPart::Interp(i) if m(i))),
        ExprKind::Member(b, _) | ExprKind::Paren(b) | ExprKind::Unary(_, b) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) => m(b),
        ExprKind::Ownership(_, b) | ExprKind::Await(b) | ExprKind::Try(_, b) | ExprKind::InOut(b) | ExprKind::Cast(b, ..) => m(b),
        ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => m(a) || m(b),
        ExprKind::Ternary(c, a, b) => m(c) || m(a) || m(b),
        ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => m(c) || args.iter().any(|a| m(&a.value)),
        ExprKind::Tuple(args) => args.iter().any(|a| m(&a.value)),
        ExprKind::Array(es) => es.iter().any(m),
        ExprKind::Dictionary(ps) => ps.iter().any(|(k, v)| m(k) || m(v)),
        ExprKind::Range(a, b, _) => a.as_deref().is_some_and(m) || b.as_deref().is_some_and(m),
        _ => true,
    }
}
