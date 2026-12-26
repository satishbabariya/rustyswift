//! Mutation through a property with a setter (a computed property, or a stored property with
//! observers), #366. Swift reads the property, mutates the copy, and writes it back through the
//! setter. This applies to a change *below* the property: `s.p.append(x)`, `s.p[i] = v`,
//! `s.p.x += 1`, `f(&s.p)`. An assignment to the property itself (`s.p = v`, `s.p += v`) already
//! calls the setter. The change is lowered as
//!
//! ```text
//! { let __h = v; let mut __v = s.p; __v[i] = __h; s.p = __v }
//! ```
//!
//! The operands (indices, the right side, the arguments) are evaluated first, before the getter,
//! as Swift begins the access after evaluating them. The mutation of `__v` is lowered again, so
//! a chain through several such properties (`a.b.c.append(x)`) nests: get `a.b`, get its `c`,
//! mutate, set `c`, set `b`. A place that is still a getter's temporary when it is mutated is
//! an error (`place`), never a silent copy.

use rustc_ast as r;
use thin_vec::ThinVec;
use rustyswift_syntax::ast::*;

use super::Lcx;
use crate::rb::PExpr;

fn mk(kind: ExprKind, span: rustyswift_syntax::Span) -> Expr {
    Expr { kind, span }
}

/// The components of a place chain, outermost first: `s.p[i].q` → `s.p[i].q`, `s.p[i]`, `s.p`, `s`.
fn chain(e: &Expr) -> Vec<&Expr> {
    let mut out = vec![e];
    let mut at = e;
    while let ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::Paren(b) = &at.kind {
        out.push(b);
        at = b;
    }
    out
}

/// `a.b.c` / `self.c` / `c` as text, for a place made of names only.
fn path_text(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Ident(id, g) if g.is_empty() => Some(id.name.clone()),
        ExprKind::SelfValue => Some("self".into()),
        ExprKind::Member(b, n) => Some(format!("{}.{}", path_text(b)?, n.name)),
        ExprKind::Paren(b) => path_text(b),
        _ => None,
    }
}

/// `e` with its sub-expression `target` (found by address along the chain) replaced by `with`.
fn replace_in_chain(e: &Expr, target: *const Expr, with: &Expr) -> Expr {
    if std::ptr::eq(e, target) {
        return with.clone();
    }
    let kind = match &e.kind {
        ExprKind::Member(b, n) => ExprKind::Member(Box::new(replace_in_chain(b, target, with)), n.clone()),
        ExprKind::Subscript(b, a) => ExprKind::Subscript(Box::new(replace_in_chain(b, target, with)), a.clone()),
        ExprKind::ForceUnwrap(b) => ExprKind::ForceUnwrap(Box::new(replace_in_chain(b, target, with))),
        ExprKind::Paren(b) => ExprKind::Paren(Box::new(replace_in_chain(b, target, with))),
        k => k.clone(),
    };
    mk(kind, e.span)
}

impl Lcx<'_> {
    /// Is `c` (a component of a place) a property whose change must be written back through a
    /// setter? Not a class reference: a change below it goes through the reference.
    fn is_writeback(&self, c: &Expr) -> bool {
        if self.is_key_path_writeback(c) {
            return true;
        }
        // a dynamic member (`bag.items`), or a subscript of the program's (`rows[i]`), with a
        // setter, on a value: its getter's copy is changed and set back
        if let Some(r) = self.dyn_member_rewrite(c) {
            return self.is_user_subscript_writeback(&r);
        }
        if matches!(c.kind, ExprKind::Subscript(..)) {
            return self.is_user_subscript_writeback(c);
        }
        // a `static` computed property with a setter (`T.s`, a bare `s` in a static member)
        if self.static_setter_target(c).is_some() {
            return self.class_of_expr(c).is_none();
        }
        match &c.kind {
            ExprKind::Member(b, _) if self.type_ref_of(b).is_none() => {}
            ExprKind::Ident(id, g) if g.is_empty() && self.implicit_member_of(id).is_some() => {}
            _ => return false,
        }
        if self.class_of_expr(c).is_some() {
            return false;
        }
        self.setter_target(c).is_some()
    }

    fn is_user_subscript_writeback(&self, c: &Expr) -> bool {
        let ExprKind::Subscript(b, args) = &c.kind else { return false };
        super::key_path::key_path_subscript(c).is_none()
            && !self.type_of(b).is_some_and(|t| self.is_class_ref(&t))
            && self.user_subscript(b, args).is_some_and(|i| i.settable)
    }

    /// The component of `e`'s chain nearest its root that is written back through a setter
    /// (`inclusive`: `e` itself counts).
    fn writeback_in<'e>(&self, e: &'e Expr, inclusive: bool) -> Option<&'e Expr> {
        let comps = chain(e);
        comps.into_iter().rev().filter(|c| inclusive || !std::ptr::eq(*c, e)).find(|c| self.is_writeback(c))
    }

    /// The hook: an assignment, a mutating method call or a call with an `inout` argument that
    /// changes part of a property with a setter.
    pub fn writeback_mutation(&mut self, e: &Expr, expected: Option<&Type>) -> Option<PExpr> {
        if let Some(v) = self.read_only_key_path_mutation(e) {
            return Some(v);
        }
        match &e.kind {
            ExprKind::Assign(op, l, rhs) if self.writeback_in(l, false).is_some() => Some(self.writeback_assign(e, *op, l, rhs)),
            ExprKind::Call(c, args)
                if let ExprKind::Member(recv, name) = &c.kind
                    && self.type_ref_of(recv).is_none()
                    && self.writeback_in(recv, true).is_some()
                    && self.is_mutating_call(recv, name, args) =>
            {
                Some(self.writeback_call(e, Some(recv), args, expected))
            }
            ExprKind::Call(_, args) if let Some(v) = self.overlapping_writebacks(e, args) => Some(v),
            ExprKind::Call(_, args) if args.iter().any(|a| matches!(&a.value.kind, ExprKind::InOut(x) if self.writeback_in(x, true).is_some())) => {
                Some(self.writeback_call(e, None, args, expected))
            }
            _ => None,
        }
    }

    /// A change through a read-only key path (`p[keyPath: kp].x = 1`, `p[keyPath: kp] += 1`,
    /// `p[keyPath: kp].append(x)`, `f(&p[keyPath: kp])`): Swift's error. A class reference on
    /// the way is changed through, which needs no write.
    fn read_only_key_path_mutation(&mut self, e: &Expr) -> Option<PExpr> {
        let (place, what, at) = match &e.kind {
            ExprKind::Assign(op, l, _) => {
                let what = match (op, &l.kind) {
                    (AssignOp::Assign, ExprKind::Member(..)) => "cannot assign to property",
                    (AssignOp::Assign, _) => "cannot assign through subscript",
                    _ => "left side of mutating operator isn't mutable",
                };
                (&**l, what, None)
            }
            ExprKind::Call(c, args) => match &c.kind {
                ExprKind::Member(recv, name) if chain(recv).iter().any(|c| super::key_path::key_path_subscript(c).is_some()) && self.type_ref_of(recv).is_none() => {
                    if !self.is_mutating_call(recv, name, args) {
                        return None;
                    }
                    (&**recv, "cannot use mutating member on immutable value", Some(recv.span))
                }
                _ => {
                    let a = args.iter().find(|a| matches!(&a.value.kind, ExprKind::InOut(x) if chain(x).iter().any(|c| super::key_path::key_path_subscript(c).is_some())))?;
                    let ExprKind::InOut(x) = &a.value.kind else { return None };
                    (&**x, "cannot pass immutable value as inout argument", Some(a.value.span))
                }
            },
            _ => return None,
        };
        if !chain(place).iter().any(|c| super::key_path::key_path_subscript(c).is_some()) {
            return None;
        }
        for (i, c) in chain(place).into_iter().enumerate() {
            if i > 0 && self.class_of_expr(c).is_some() {
                return None;
            }
            if let Some((b, k)) = super::key_path::key_path_subscript(c)
                && self.key_path_is_read_only(b, k)
            {
                let who = match &k.kind {
                    ExprKind::Ident(id, _) => format!("'{}' is a read-only key path", id.name),
                    _ => "key path is read-only".into(),
                };
                let at = at.unwrap_or(match &place.kind {
                    ExprKind::Member(_, n) => n.span,
                    _ => k.span,
                });
                self.err(at, format!("{what}: {who}"));
                return Some(self.rb.err_expr(self.sp(e.span)));
            }
        }
        None
    }

    /// Two `inout` arguments inside the same property with a setter (`swap(&t.hits[0],
    /// &t.hits[1])`): each access is the whole property, so they overlap. Swift's error.
    fn overlapping_writebacks(&mut self, e: &Expr, args: &[Arg]) -> Option<PExpr> {
        let mut seen: Vec<String> = vec![];
        for a in args {
            let ExprKind::InOut(x) = &a.value.kind else { continue };
            let Some(p) = self.writeback_in(x, true) else { continue };
            let Some(t) = path_text(p) else { continue };
            if seen.contains(&t) {
                self.err(a.value.span, format!("overlapping accesses to '{t}', but modification requires exclusive access; consider copying to a local variable"));
                return Some(self.rb.err_expr(self.sp(e.span)));
            }
            seen.push(t);
        }
        None
    }

    /// Does `recv.name(args)` call a mutating method of `recv`'s value type?
    fn is_mutating_call(&self, recv: &Expr, name: &Ident, args: &[Arg]) -> bool {
        match self.type_of(recv).map(|t| self.recv_of(&t)) {
            Some(super::tyenv::Recv::Crate(n)) if self.is_class(&n) => false,
            Some(super::tyenv::Recv::Crate(n)) => self.method_on(&n, &name.name, args).is_some_and(|f| f.mutating),
            _ => super::expr::MUTATING_BUILTINS.contains(&name.name.as_str()),
        }
    }

    /// `let mut __vN = <the property's value>;`, with `__vN` bound for later lookups.
    pub(super) fn writeback_get(&mut self, p: &Expr, st: &mut ThinVec<r::Stmt>) -> Expr {
        let sp = self.sp(p.span);
        let ty = self.type_of(p);
        let mut v = self.expr(p);
        // a stored property with observers is read in place: copy it
        let stored = match &p.kind {
            ExprKind::Member(b, n) => self.is_field_access(b, &n.name),
            _ => false,
        };
        if stored || matches!(p.kind, ExprKind::Ident(..)) {
            v = self.rb.method(v, "clone", sp, ThinVec::new(), sp);
        }
        let n = self.gensym("v");
        st.push(self.rb.local(self.rb.pat_ident(&n, true, sp), None, Some(v), None, sp));
        self.fcx().locals.insert(n.clone());
        self.bind_var(&n, ty);
        mk(ExprKind::Ident(Ident { name: n, span: p.span }, vec![]), p.span)
    }

    /// `p = __vN;` through the setter.
    pub(super) fn writeback_set(&mut self, p: &Expr, v: &Expr, st: &mut ThinVec<r::Stmt>) {
        let set = mk(ExprKind::Assign(AssignOp::Assign, Box::new(p.clone()), Box::new(v.clone())), p.span);
        // (inside `plugins[n]?.enabled.toggle()`'s chain, the write back through `plugins[n]?`
        // is an optional chain of its own: the enclosing chain's label is out of reach inside
        // the property's `modify` closure)
        let own_chain = !self.chain_labels.is_empty() && super::expr::chain_spine_has_optional(p);
        let saved = own_chain.then(|| (std::mem::take(&mut self.chain_labels), std::mem::take(&mut self.chain_tops)));
        let s = self.expr(&set);
        if let Some((labels, tops)) = saved {
            self.chain_labels = labels;
            self.chain_tops = tops;
        }
        st.push(self.rb.semi(s));
    }

    fn writeback_assign(&mut self, e: &Expr, op: AssignOp, l: &Expr, rhs: &Expr) -> PExpr {
        let sp = self.sp(e.span);
        let mut st = ThinVec::new();
        let lt = self.type_of(l);
        let ctx = match op {
            AssignOp::Shl | AssignOp::Shr => None,
            AssignOp::Assign => Some(lt.clone().unwrap_or_else(super::tyenv::infer_ty)),
            _ => Some(lt.clone().filter(|t| !matches!(t.kind, TypeKind::Optional(_))).unwrap_or_else(super::tyenv::infer_ty)),
        };
        // the indices, then the right side, then the access
        let l2 = self.hoist_indices(l, &mut st);
        let v = self.expr_expect(rhs, ctx.as_ref());
        let vt = if op == AssignOp::Assign { lt.or_else(|| self.type_of(rhs)) } else { self.type_of(rhs).or(ctx) };
        let h = self.hoist_value(v, vt, &mut st, rhs.span);
        let Some(p) = self.writeback_in(&l2, false).cloned() else {
            let a = mk(ExprKind::Assign(op, Box::new(l2), Box::new(h)), e.span);
            let x = self.expr(&a);
            st.push(self.rb.semi(x));
            return self.rb.block_expr(self.rb.block(st, sp), None);
        };
        let pp = self.writeback_in(&l2, false).map(|x| x as *const Expr).expect("writeback");
        let v = self.writeback_get(&p, &mut st);
        let l3 = replace_in_chain(&l2, pp, &v);
        let a = mk(ExprKind::Assign(op, Box::new(l3), Box::new(h)), e.span);
        let lowered = self.expr(&a);
        st.push(self.rb.semi(lowered));
        self.writeback_set(&p, &v, &mut st);
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    /// A mutating call on (part of) the property (`recv` is `Some`), or a call passing (part of)
    /// it `inout`.
    fn writeback_call(&mut self, e: &Expr, recv: Option<&Expr>, args: &[Arg], expected: Option<&Type>) -> PExpr {
        let sp = self.sp(e.span);
        let ExprKind::Call(callee, _) = &e.kind else { unreachable!() };
        let mut st = ThinVec::new();
        // the arguments first (an `inout` one: its indices)
        let mut target: Option<usize> = None;
        let mut args2: Vec<Arg> = vec![];
        for (j, a) in args.iter().enumerate() {
            if let ExprKind::InOut(x) = &a.value.kind {
                let x2 = self.hoist_indices(x, &mut st);
                if recv.is_none() && target.is_none() && self.writeback_in(&x2, true).is_some() {
                    target = Some(j);
                }
                args2.push(Arg { label: a.label.clone(), value: mk(ExprKind::InOut(Box::new(x2)), a.value.span), span: a.span });
                continue;
            }
            if self.simple_operand(&a.value) || matches!(a.value.kind, ExprKind::Closure(_)) {
                args2.push(a.clone());
                continue;
            }
            let ty = self.type_of(&a.value);
            let v = self.expr(&a.value);
            let v = self.foreign_copy_value(&a.value, v);
            args2.push(Arg { label: a.label.clone(), value: self.hoist_value(v, ty, &mut st, a.value.span), span: a.span });
        }
        let (callee2, p, v) = match (recv, target) {
            (Some(recv), _) => {
                let ExprKind::Member(_, name) = &callee.kind else { unreachable!() };
                let r2 = self.hoist_indices(recv, &mut st);
                let p = self.writeback_in(&r2, true).cloned().expect("writeback");
                let pp = self.writeback_in(&r2, true).map(|x| x as *const Expr).expect("writeback");
                let v = self.writeback_get(&p, &mut st);
                let r3 = replace_in_chain(&r2, pp, &v);
                (mk(ExprKind::Member(Box::new(r3), name.clone()), callee.span), p, v)
            }
            (None, Some(j)) => {
                let ExprKind::InOut(x) = &args2[j].value.kind else { unreachable!() };
                let x = (**x).clone();
                let p = self.writeback_in(&x, true).cloned().expect("writeback");
                let pp = self.writeback_in(&x, true).map(|y| y as *const Expr).expect("writeback");
                let v = self.writeback_get(&p, &mut st);
                let x3 = replace_in_chain(&x, pp, &v);
                args2[j].value = mk(ExprKind::InOut(Box::new(x3)), args2[j].value.span);
                ((**callee).clone(), p, v)
            }
            (None, None) => {
                // the indices moved the writeback out of sight (cannot happen): lower as is
                let c = mk(ExprKind::Call(callee.clone(), args2), e.span);
                return self.expr_expect(&c, expected);
            }
        };
        let call = mk(ExprKind::Call(Box::new(callee2), args2), e.span);
        let r = self.expr_expect(&call, expected);
        let rn = self.gensym("r");
        st.push(self.rb.local(self.rb.pat_ident(&rn, false, sp), None, Some(r), None, sp));
        self.writeback_set(&p, &v, &mut st);
        st.push(self.rb.tail(self.rb.expr_ident(&rn, sp)));
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    /// Is `e` (`base.name`, or an implicit `self.name`) a computed property of a crate type whose
    /// value is not a class reference, so that `e` as a place is a getter's temporary?
    pub fn is_value_property(&self, e: &Expr) -> bool {
        use crate::index::MemberKind as K;
        let (owner, name) = match &e.kind {
            ExprKind::Member(b, n) if self.type_ref_of(b).is_none() => match self.type_of(b).map(|t| self.recv_of(&t)) {
                Some(super::tyenv::Recv::Crate(o)) => (o, &n.name),
                _ => return false,
            },
            ExprKind::Ident(id, g) if g.is_empty() && self.implicit_member_of(id) == Some(K::Computed) => match self.self_type_name() {
                Some(o) => (o, &id.name),
                None => return false,
            },
            _ => return false,
        };
        let chain: Vec<String> = std::iter::once(owner.clone()).chain(self.ix.hierarchy.ancestors(&owner)).collect();
        let kind = chain.iter().flat_map(|c| self.ix.owners_for(c)).find_map(|o| self.ix.type_members.get(&o).and_then(|m| m.get(name)).copied());
        kind == Some(K::Computed) && self.class_of_expr(e).is_none()
    }

    /// A mutating method call on `recv`: an error when the change would land in a getter's
    /// temporary (a computed property on the way, with no class reference after it).
    pub fn check_mutated_chain(&mut self, recv: &Expr) {
        for c in chain(recv) {
            if self.class_of_expr(c).is_some() {
                return;
            }
            let name = match &c.kind {
                ExprKind::Member(_, n) => n.clone(),
                ExprKind::Ident(id, _) => id.clone(),
                _ => continue,
            };
            if self.is_value_property(c) || self.is_requirement_property(c) {
                self.writeback_unsupported(c, &name);
                return;
            }
        }
    }

    /// `x.p` where `x` is a generic parameter, `some P` or `any P`: a protocol requirement,
    /// reached through its getter only.
    pub fn is_requirement_property(&self, e: &Expr) -> bool {
        let ExprKind::Member(b, _) = &e.kind else { return false };
        if self.type_ref_of(b).is_some() || self.class_of_expr(e).is_some() {
            return false;
        }
        match self.type_of(b).map(|t| self.norm_ty(&t)) {
            Some(Type { kind: TypeKind::Path(segs), .. }) if segs.len() == 1 => self.is_generic_name(&segs[0].name.name) || self.ix.protocols.contains_key(&segs[0].name.name),
            Some(Type { kind: TypeKind::Any(_) | TypeKind::Some(_), .. }) => true,
            _ => false,
        }
    }

    /// `place` met a property that is a getter's value where a mutable place is needed: the
    /// change would be lost. Swift's error for a get-only property; otherwise (a shape the
    /// write-back above does not cover) an error rather than a silent copy.
    pub fn writeback_unsupported(&mut self, e: &Expr, name: &Ident) {
        if self.is_requirement_property(e) {
            self.err(name.span, format!("changing the protocol requirement '{}' through a generic or `any` value is not supported in rustyswift yet (#366)", name.name));
        } else if self.setter_target(e).is_some() {
            self.err(name.span, format!("changing '{}' in place here (it has a setter or observers) is not supported in rustyswift yet (#366); read it into a `var`, change that, and assign it back", name.name));
        } else {
            self.err(name.span, format!("cannot use mutating member on immutable value: '{}' is a get-only property", name.name));
        }
    }
}
