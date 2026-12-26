//! Statements and control flow.

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::ast::*;

use super::item::{FnKind, is_void};
use super::ty::TyPos;
use super::{BreakKind, Breakable, DeferScope, Lcx};

impl<'a> Lcx<'a> {
    /// `guard let x = it.next()` in the standard library's `extension Sequence`: its iterators
    /// (`SwiftElements::ts_elems`, a sequence parameter's `into_iter`) give elements by value, so
    /// `x` is not rebound through `Unref` (#470)
    fn core_owned_next(&self, pattern: &Pattern, init: Option<&Expr>) -> bool {
        self.core_sequence_self
            && matches!(pattern.kind, PatternKind::Ident(_))
            && init.is_some_and(|i| matches!(&i.kind, ExprKind::Call(c, a) if a.is_empty()
                && matches!(&c.kind, ExprKind::Member(b, n) if n.name == "next" && matches!(b.kind, ExprKind::Ident(..)))))
    }

    pub fn block(&mut self, b: &Block) -> Box<r::Block> {
        let scope = self.scope_save();
        let mut stmts = ThinVec::new();
        self.stmts_into(&b.stmts, &mut stmts);
        self.scope_restore(scope);
        self.rb.block(stmts, self.sp(b.span))
    }

    /// Lower a statement list as one `defer` scope: its `defer` blocks run (in reverse order)
    /// at the end of the list, and are copied to every exit that leaves it (`return`, `throw`,
    /// `try`, `break`, `continue`).
    pub fn stmts_into(&mut self, stmts: &[Stmt], out: &mut ThinVec<r::Stmt>) {
        let f = self.fcx();
        let scope = DeferScope { blocks: vec![], breakables: f.breakables.len(), dos: f.do_labels.len() };
        f.defers.push(scope);
        // two `let`s of one name in one scope: Swift's error (Rust would shadow); once per
        // declaration, as a block can be lowered more than once
        for d in super::redeclared_vars(stmts.iter().filter_map(|s| match &s.kind {
            StmtKind::Item(it) => Some(&**it),
            _ => None,
        })) {
            if !self.diags.iter().any(|e| e.span == d.span && e.message == d.message) {
                self.diags.push(d);
            }
        }
        // the variables escaping closures share (`boxes.rs`)
        self.find_boxed_vars(stmts);
        for (i, s) in stmts.iter().enumerate() {
            // a nested function the rest of the block returns (`return next`, or `next` as the
            // last expression): it escapes, so its closure owns what it captures
            if let StmtKind::Item(item) = &s.kind
                && let ItemKind::Func(f) = &item.kind
            {
                let n = f.name.name.as_str();
                let is_name = |e: &Expr| matches!(&e.kind, ExprKind::Ident(id, g) if id.name == n && g.is_empty());
                let rest = &stmts[i + 1..];
                let returned = rest.iter().any(|r| matches!(&r.kind, StmtKind::Return(Some(e)) if is_name(e)))
                    || rest.last().is_some_and(|r| matches!(&r.kind, StmtKind::Expr(e) if is_name(e)));
                // one a task the rest of the block starts uses: its closure owns what it
                // captures too, as the task outlives the block's borrows
                if !returned && used_in_task(n, rest) && self.capturing_nested_func(f, item.span).is_some() {
                    self.fcx().task_nested_fns.insert(n.to_string());
                    self.closure_escaping = true;
                    self.closure_copies_all = true;
                    self.stmt_into(s, out);
                    self.closure_escaping = false;
                    self.closure_copies_all = false;
                    continue;
                }
                if returned {
                    self.returned_nested_fn = Some(n.to_string());
                    self.stmt_into(s, out);
                    self.returned_nested_fn = None;
                    continue;
                }
                // one the rest of the block only calls (never uses as a value) can be lifted
                // even when it does not call itself: one that changes a variable the block also
                // uses takes it `inout` (`func flush() { out.append(buf); buf = "" }`)
                let dump = format!("{rest:?}");
                let named = dump.matches(&format!("Ident(Ident {{ name: {n:?}, span:")).count();
                let called = dump.matches(&format!("Call(Expr {{ kind: Ident(Ident {{ name: {n:?}, span:")).count();
                if named == called {
                    self.call_only_nested_fn = Some(n.to_string());
                    self.stmt_into(s, out);
                    self.call_only_nested_fn = None;
                    continue;
                }
            }
            // `let work = { … }` that a task the rest of the block starts captures: the
            // closure must own what it captures, as the task outlives the block's borrows
            if self.closure_for_task(s, &stmts[i + 1..]) {
                self.closure_escaping = true;
                self.stmt_into(s, out);
                self.closure_escaping = false;
                continue;
            }
            self.stmt_into(s, out);
        }
        let scope = self.fcx().defers.pop().unwrap_or_default();
        let diverges = stmts.last().is_some_and(|s| matches!(s.kind, StmtKind::Return(_) | StmtKind::Throw(_) | StmtKind::Break(_) | StmtKind::Continue(_)));
        if !diverges {
            for b in scope.blocks.iter().rev() {
                let blk = self.block(b);
                out.push(self.rb.semi(self.rb.block_expr(blk, None)));
            }
        }
    }

    /// Is `s` `let x = { … }` (a closure literal without a type annotation, so not boxed) that
    /// reads a local of the enclosing function, while a task body in `rest` (`Task { }`,
    /// `Task.detached { }`, `group.addTask { }`) uses `x`? The task takes a copy of `x`
    /// (`copies.rs`), which must not borrow the function's locals.
    fn closure_for_task(&self, s: &Stmt, rest: &[Stmt]) -> bool {
        let StmtKind::Item(item) = &s.kind else { return false };
        let ItemKind::Var(v) = &item.kind else { return false };
        let (PatternKind::Ident(x), None, Some(Expr { kind: ExprKind::Closure(c), .. })) = (&v.pattern.kind, &v.ty, &v.init) else { return false };
        let Some(locals) = self.fns.last().map(|f| &f.locals) else { return false };
        let reads_local = !super::class::walk_block(&c.body, &mut |e| !matches!(&e.kind, ExprKind::Ident(id, g) if g.is_empty() && locals.contains(&id.name)));
        if !reads_local {
            return false;
        }
        used_in_task(&x.name, rest)
    }

    /// The deferred blocks an exit runs: those of every scope `leaves` selects, innermost first.
    pub fn defer_stmts(&mut self, leaves: impl Fn(&DeferScope) -> bool) -> ThinVec<r::Stmt> {
        let blocks: Vec<Block> = self.fns.last().map_or(vec![], |f| f.defers.iter().rev().filter(|s| leaves(s)).flat_map(|s| s.blocks.iter().rev().cloned()).collect());
        let mut out = ThinVec::new();
        for b in &blocks {
            let blk = self.block(b);
            out.push(self.rb.semi(self.rb.block_expr(blk, None)));
        }
        out
    }

    /// `{ deferred…; exit }`, or just `exit` when nothing is deferred.
    pub fn with_defers(&mut self, mut pre: ThinVec<r::Stmt>, exit: Box<r::Expr>, sp: rustc_span::Span) -> Box<r::Expr> {
        if pre.is_empty() {
            return exit;
        }
        pre.push(self.rb.semi(exit));
        self.rb.block_expr(self.rb.block(pre, sp), None)
    }

    pub fn stmt_into(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>) {
        // the hidden variables of lent temporaries that must outlive the statement
        // (`Lcx::hoist_args`, #427) are declared before it
        let saved = self.stmt_temps.replace(vec![]);
        let start = out.len();
        self.stmt_into_inner(s, out);
        let temps = std::mem::replace(&mut self.stmt_temps, saved).unwrap_or_default();
        let sp = self.sp(s.span).shrink_to_lo();
        for (i, name) in temps.into_iter().enumerate() {
            out.insert(start + i, self.rb.local(self.rb.pat_ident(&name, false, sp), None, None, None, sp));
        }
    }

    fn stmt_into_inner(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>) {
        let sp = self.sp(s.span);
        match &s.kind {
            StmtKind::Item(item) => self.local_item(item, out),
            StmtKind::Expr(_) => self.stmt_kind_expr(s, out, sp),
            StmtKind::Return(_) => self.stmt_kind_return(s, out, sp),
            StmtKind::Throw(_) => self.stmt_kind_throw(s, out, sp),
            StmtKind::Break(_) => self.stmt_kind_break(s, out, sp),
            StmtKind::Continue(_) => self.stmt_kind_continue(s, out, sp),
            StmtKind::Guard { conds, else_block } => self.guard(conds, else_block, out, sp),
            StmtKind::While { label: _, conds: _, body: _ } => self.stmt_kind_while(s, out, sp),
            StmtKind::Repeat { label: _, body: _, cond: _ } => self.stmt_kind_repeat(s, out, sp),
            StmtKind::For { label: _, is_case: _, is_await: _, pattern: _, seq: _, where_clause: _, body: _ } => self.stmt_kind_for(s, out, sp),
            StmtKind::Do { body: _, catches: _ } => self.stmt_kind_do(s, out, sp),
            StmtKind::Fallthrough => self.err(s.span, "`fallthrough` is only allowed as the last statement of a `switch` case"),
            StmtKind::Defer(_) => self.stmt_kind_defer(s),
            StmtKind::Labeled(_, _) => self.stmt_kind_labeled(s, out, sp),
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_expr(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::Expr(e) = &s.kind else { unreachable!() };
        let v = match &e.kind {
            ExprKind::If(i) => self.if_expr(i, false, None, self.sp(e.span)),
            ExprKind::Switch(sw) => self.switch(sw, false, None, None, self.sp(e.span)),
            _ => self.expr(e),
        };
        let v = self.discarded_set_insert(e, v);
        out.push(self.rb.semi(v));
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_return(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::Return(v) = &s.kind else { unreachable!() };
        // a task body's value, for region isolation's message (`region.rs`)
        if let Some(x) = v
            && self.region_ret.last().is_some_and(|(d, t)| *d == self.fns.len() && t.is_none())
        {
            let t = self.type_of(x);
            if let Some(slot) = self.region_ret.last_mut() {
                slot.1 = t;
            }
        }
        let e = self.return_expr(v.as_ref(), sp);
        out.push(self.rb.semi(e));
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_throw(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::Throw(e) = &s.kind else { unreachable!() };
        let v = self.throw_expr(e, sp);
        out.push(self.rb.semi(v));
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_break(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::Break(label) = &s.kind else { unreachable!() };
        if let Some(e) = self.break_expr(label.as_ref(), false, sp) {
            out.push(self.rb.semi(e));
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_continue(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::Continue(label) = &s.kind else { unreachable!() };
        if let Some(e) = self.break_expr(label.as_ref(), true, sp) {
            out.push(self.rb.semi(e));
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_while(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::While { label, conds, body } = &s.kind else { unreachable!() };
        let label = label.as_ref().map(|l| l.name.clone()).or_else(|| self.pending_label.take());
        let rl = self.loop_label(label.as_deref());
        // `while true { … }` is Rust's `loop`, so a function ending in one whose exits all
        // `return` type-checks (Swift knows it never falls through, #148)
        let forever = matches!(conds.as_slice(), [Condition::Expr(Expr { kind: ExprKind::Bool(true), .. })]);
        let cond = if forever { None } else { Some(self.conditions(conds, sp)) };
        self.fcx().breakables.push(Breakable { swift_label: label, rust_label: rl.clone(), kind: BreakKind::Loop });
        let body = self.block(body);
        self.fcx().breakables.pop();
        let w = match cond {
            Some(cond) => self.rb.while_(cond, body, Some(&rl), sp),
            None => self.rb.loop_(body, Some(&rl), sp),
        };
        out.push(self.rb.semi(w));
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_repeat(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::Repeat { label, body, cond } = &s.kind else { unreachable!() };
        // 'l: loop { 'b: { body } if !(cond) { break 'l; } }
        let label = label.as_ref().map(|l| l.name.clone()).or_else(|| self.pending_label.take());
        let rl = self.loop_label(label.as_deref());
        let bl = format!("{rl}_body");
        self.fcx().breakables.push(Breakable { swift_label: label, rust_label: rl.clone(), kind: BreakKind::Repeat { body_label: bl.clone() } });
        let body = self.block(body);
        self.fcx().breakables.pop();
        let c = self.expr(cond);
        let csp = c.span;
        let not = self.rb.not(c, csp);
        let brk = self.rb.break_(Some(&rl), None, csp);
        let exit = self.rb.if_(not, self.rb.block(thin_vec![self.rb.semi(brk)], csp), None, csp);
        let inner = self.rb.block_expr(body, Some(&bl));
        let lb = self.rb.block(thin_vec![self.rb.semi(inner), self.rb.semi(exit)], sp);
        let l = self.rb.loop_(lb, Some(&rl), sp);
        out.push(self.rb.semi(l));
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_for(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::For { label, is_case, is_await, pattern, seq, where_clause, body } = &s.kind else { unreachable!() };
        // `for t: any Plugin.Type in [A.self, B.self]`: the literal is an Array of the
        // annotated type, `[A.self, B.self] as [any Plugin.Type]`
        if let PatternKind::Typed(_, t) = &pattern.kind
            && matches!(seq.kind, ExprKind::Array(_))
        {
            let arr = Type { kind: TypeKind::Array(Box::new(t.clone())), span: t.span };
            let seq = Expr { kind: ExprKind::Cast(Box::new(seq.clone()), CastKind::As, arr), span: seq.span };
            let f = StmtKind::For { label: label.clone(), is_case: *is_case, is_await: *is_await, pattern: pattern.clone(), seq, where_clause: where_clause.clone(), body: body.clone() };
            self.stmt_into(&Stmt { kind: f, span: s.span }, out);
            return;
        }
        // `for case let k as Key in events { … }` →
        // `for __e in events { guard let k = __e as? Key[, where] else { continue }; … }`
        if *is_case
            && let Some((is_let, name, t)) = match &pattern.kind {
                PatternKind::Cast(inner, t) => match &inner.kind {
                    PatternKind::Binding { is_let, inner } => Some((*is_let, (**inner).clone(), t.clone())),
                    _ => Some((true, (**inner).clone(), t.clone())),
                },
                PatternKind::Binding { is_let, inner } => match &inner.kind {
                    PatternKind::Cast(n, t) => Some((*is_let, (**n).clone(), t.clone())),
                    _ => None,
                },
                PatternKind::Is(t) => Some((true, Pattern { kind: PatternKind::Wildcard, span: pattern.span }, t.clone())),
                _ => None,
            }
        {
            let psp = pattern.span;
            let el = Ident { name: self.gensym("cast_el"), span: psp };
            let el_e = Expr { kind: ExprKind::Ident(el.clone(), vec![]), span: psp };
            let mut conds = if matches!(name.kind, PatternKind::Wildcard) {
                vec![Condition::Expr(Expr { kind: ExprKind::Cast(Box::new(el_e), CastKind::Is, t), span: psp })]
            } else if matches!(name.kind, PatternKind::Ident(_)) {
                let init = Expr { kind: ExprKind::Cast(Box::new(el_e), CastKind::AsOptional, t), span: psp };
                vec![Condition::OptionalBinding { is_let, pattern: name, ty: None, init: Some(init), span: psp }]
            } else {
                // a refutable pattern (`for case E.text("ok") as E in xs`): matched
                // against the downcast value, `case let .some(P) = x as? T`
                let init = Expr { kind: ExprKind::Cast(Box::new(el_e), CastKind::AsOptional, t), span: psp };
                let bound = Pattern { kind: PatternKind::Binding { is_let, inner: Box::new(name) }, span: psp };
                let some = Pattern { kind: PatternKind::OptionalSome(Box::new(bound)), span: psp };
                vec![Condition::Case { pattern: some, init, span: psp }]
            };
            conds.extend(where_clause.iter().cloned().map(Condition::Expr));
            let cont = Stmt { kind: StmtKind::Continue(None), span: psp };
            let guard = Stmt { kind: StmtKind::Guard { conds, else_block: Block { stmts: vec![cont], span: psp } }, span: psp };
            let mut stmts = vec![guard];
            stmts.extend(body.stmts.iter().cloned());
            let pat = Pattern { kind: PatternKind::Ident(el), span: psp };
            let f = StmtKind::For { label: label.clone(), is_case: false, is_await: *is_await, pattern: pat, seq: seq.clone(), where_clause: None, body: Block { stmts, span: body.span } };
            self.stmt_into(&Stmt { kind: f, span: s.span }, out);
            return;
        }
        // `for case (is Int, let y) in pairs { … }` (a cast inside the pattern) →
        // `for __e in pairs { guard case (is Int, let y) = __e[, where] else { continue }; … }`
        if *is_case && super::dyn_cast::has_nested_cast(pattern, true) {
            let psp = pattern.span;
            let el = Ident { name: self.gensym("cast_el"), span: psp };
            let el_e = Expr { kind: ExprKind::Ident(el.clone(), vec![]), span: psp };
            let mut conds = vec![Condition::Case { pattern: pattern.clone(), init: el_e, span: psp }];
            conds.extend(where_clause.iter().cloned().map(Condition::Expr));
            let cont = Stmt { kind: StmtKind::Continue(None), span: psp };
            let guard = Stmt { kind: StmtKind::Guard { conds, else_block: Block { stmts: vec![cont], span: psp } }, span: psp };
            let mut stmts = vec![guard];
            stmts.extend(body.stmts.iter().cloned());
            let pat = Pattern { kind: PatternKind::Ident(el), span: psp };
            let f = StmtKind::For { label: label.clone(), is_case: false, is_await: *is_await, pattern: pat, seq: seq.clone(), where_clause: None, body: Block { stmts, span: body.span } };
            self.stmt_into(&Stmt { kind: f, span: s.span }, out);
            return;
        }
        if !*is_case
            && *is_await
            && let Some(w) = self.for_await(label, pattern, seq, where_clause.as_ref(), body, s.span)
        {
            self.stmt_into(&w, out);
            return;
        }
        if !*is_case
            && !*is_await
            && let Some((x, seq_of)) = self.borrowed_generic_elems(seq)
        {
            self.for_borrowed_generic(label, pattern, seq, &x, seq_of, where_clause.as_ref(), body, sp, out);
            return;
        }
        // under implicit copies, a loop over a sequence that is used again (and that the
        // body does not change) borrows it, as `for x in borrow xs` (`copies.rs`)
        let borrowed_seq;
        let seq = if let Some(op) = self.for_seq(seq) {
            borrowed_seq = Expr { kind: ExprKind::Ownership(op, Box::new(seq.clone())), span: seq.span };
            &borrowed_seq
        } else {
            seq
        };
        let label = label.as_ref().map(|l| l.name.clone()).or_else(|| self.pending_label.take());
        let rl = self.loop_label(label.as_deref());
        let elem = self.elem_type(seq);
        // a generic collection is iterated by its indices, not consumed (#330)
        let generic_collection = self.is_generic_collection(seq);
        let borrowed = self.borrowed_user_collection(seq);
        let generic_collection = generic_collection || borrowed.is_some();
        let iter = if generic_collection { self.collection_elems(borrowed.unwrap_or(seq), self.sp(seq.span)) } else { self.expr(seq) };
        // Swift ranges are copied, not consumed: `for i in r` leaves `r` usable (#175)
        let iter = if generic_collection {
            iter
        } else if matches!(seq.kind, ExprKind::Ident(..))
            && self.type_of(seq).is_some_and(|t| matches!(&self.norm_cow(&t).kind, TypeKind::Path(s) if s.len() == 1 && matches!(s[0].name.name.as_str(), "Range" | "ClosedRange")))
        {
            let isp = iter.span;
            self.rb.method(iter, "clone", isp, ThinVec::new(), isp)
        } else if matches!(seq.kind, ExprKind::SelfValue) && self.fns.last().is_some_and(|f| f.self_ref) {
            // `for x in self` in a method that borrows `self` (an `extension Sequence`,
            // #120): Swift iterates a copy
            let isp = iter.span;
            let r = self.rb.addr_of(false, iter, isp);
            self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], isp)
        } else {
            iter
        };
        // a sequence of class references is not consumed element by element, which
        // would run a `deinit` in the middle of the loop (#394): a variable is iterated
        // by a copy, so its objects live as long as it does (to the end of its scope, or
        // of the program for a top-level one), and any other sequence is kept by the loop
        // until it ends (`ts_keep_alive`), as Swift's iterator keeps the buffer
        let classes = !generic_collection && !matches!(seq.kind, ExprKind::Ownership(OwnershipOp::Borrow, _)) && (elem.as_ref().is_some_and(|t| self.is_class_ref(t))
                || self.type_of(seq).is_some_and(|t| matches!(&self.norm_cow(&t).kind, TypeKind::Dictionary(k, v) if self.is_class_ref(k) || self.is_class_ref(v))));
        // (a variable: a local, not a property read through implicit `self`, which is
        // already a copy)
        let named = classes && matches!(seq.kind, ExprKind::Ident(..)) && matches!(&iter.kind, r::ExprKind::Path(None, p) if p.segments.len() == 1);
        let iter = if named {
            let isp = iter.span;
            let r = self.rb.addr_of(false, iter, isp);
            self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], isp)
        } else {
            iter
        };
        let iter = if generic_collection { iter } else { self.for_in_iter(iter) };
        let iter = if classes && !named {
            let isp = iter.span;
            self.rb.call_global(&["rustyswift_rt", "ts_keep_alive"], thin_vec![iter], isp)
        } else {
            iter
        };
        // the standard library's `for e in self` (`stdlib/Sequence.swift`) that stops
        // early, and leaves the loop only by `return`, iterates internally, as Rust's
        // `any`/`all`/`find` do: `try_for_each` steps a closed range or a Set the way their
        // own `try_fold` does, where a `for` loop calls `next()` (#470)
        let internal = self.core_sequence_self
            && !*is_case
            && where_clause.is_none()
            && matches!(seq.kind, ExprKind::SelfValue)
            && format!("{:?}", body.stmts).contains("Return(")
            && only_returns_leave(body);
        let scope = self.scope_save();
        let mut stmts: ThinVec<r::Stmt> = ThinVec::new();
        let pat = if *is_case {
            // `for case P in seq` → `for __el in seq { let P = __el else { continue }; … }`
            let el = self.gensym("el");
            // a pattern that binds inside an `indirect` payload (`Rc`) matches a borrow
            let through_ref = self.binds_inside_rc(pattern, false);
            if through_ref {
                self.mark_owned_binds(pattern);
            }
            let rp = self.pat_refutable(pattern, None, elem.as_ref());
            let pg = self.take_pat_guard(sp);
            self.unshadow(pattern);
            let cont = self.rb.continue_(Some(&rl), sp);
            let els = self.rb.block(thin_vec![self.rb.semi(cont)], sp);
            let refutable = !matches!(rp.kind, r::PatKind::Ident(..));
            let mut init = self.rb.expr_ident(&el, sp);
            if through_ref {
                init = self.rb.addr_of(false, init, sp);
            }
            stmts.push(self.rb.local(rp, None, Some(init), refutable.then(|| els.clone()), sp));
            if let Some(g) = pg {
                let not = self.rb.unary(r::UnOp::Not, g, sp);
                let e = self.rb.if_(not, els, None, sp);
                stmts.push(self.rb.semi(e));
            }
            self.rb.pat_ident(&el, false, sp)
        } else {
            let p = self.pat_irrefutable(pattern, false);
            self.unshadow(pattern);
            self.bind_pattern(pattern, elem.as_ref());
            // a borrowed sequence's elements are `&T` where `T` is not `Copy`
            if matches!(seq.kind, ExprKind::Ownership(OwnershipOp::Borrow, _)) && borrowed.is_none() {
                let names: Vec<String> = super::expr::bound_idents_mut(pattern, false).into_iter().map(|(id, _)| id.name).collect();
                self.fcx().ref_binds.extend(names);
            }
            p
        };
        self.fcx().breakables.push(Breakable { swift_label: label, rust_label: rl.clone(), kind: BreakKind::Loop });
        // (the standard library's `for e in self` is given each element by value already:
        // `SwiftElements::ts_elems`)
        if !(self.core_sequence_self && !*is_case && matches!(seq.kind, ExprKind::SelfValue) && matches!(pattern.kind, PatternKind::Ident(_))) {
            stmts.extend(self.rebind_in(pattern, false, where_clause));
        }
        if let Some(w) = where_clause {
            let c = self.expr(w);
            let csp = c.span;
            let not = self.rb.not(c, csp);
            let cont = self.rb.continue_(Some(&rl), csp);
            let skip = self.rb.if_(not, self.rb.block(thin_vec![self.rb.semi(cont)], csp), None, csp);
            stmts.push(self.rb.semi(skip));
        }
        let saved_break = std::mem::replace(&mut self.fcx().break_returns, internal);
        self.stmts_into(&body.stmts, &mut stmts);
        self.fcx().break_returns = saved_break;
        self.fcx().breakables.pop();
        self.scope_restore(scope);
        if internal {
            // `if let ControlFlow::Break(r) = Iterator::try_for_each(&mut it, |e| { …;
            // ControlFlow::Continue(()) }) { return r }`
            let unit = self.rb.unit(sp);
            let cont = self.rb.call_global(&["std", "ops", "ControlFlow", "Continue"], thin_vec![unit], sp);
            stmts.push(self.rb.tail(cont));
            let b = self.rb.block(stmts, self.sp(body.span));
            let param = self.rb.param(pat, self.rb.ty_infer(sp), sp);
            let clo = self.rb.closure(thin_vec![param], None, self.rb.block_expr(b, None), false, sp);
            let it = self.rb.addr_of(true, iter, sp);
            let call = self.rb.call_global(&["std", "iter", "Iterator", "try_for_each"], thin_vec![it, clo], sp);
            let r = self.gensym("r");
            let brk = self.rb.pat_tuple_struct(self.rb.global_path(&["std", "ops", "ControlFlow", "Break"], sp), thin_vec![*self.rb.pat_ident(&r, false, sp)], sp);
            let cond = self.rb.let_expr(brk, call, sp);
            let rv = self.rb.expr_ident(&r, sp);
            let ret = self.ret_with_defers(Some(rv), sp);
            let then = self.rb.block(thin_vec![self.rb.semi(ret)], sp);
            let e = self.rb.if_(cond, then, None, sp);
            out.push(self.rb.semi(e));
            return;
        }
        let b = self.rb.block(stmts, self.sp(body.span));
        let f = self.rb.for_(pat, iter, b, Some(&rl), sp);
        out.push(self.rb.semi(f));
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_do(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::Do { body, catches } = &s.kind else { unreachable!() };
        let e = self.do_catch(body, catches, sp);
        out.push(self.rb.semi(e));
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_defer(&mut self, s: &Stmt) {
        let StmtKind::Defer(b) = &s.kind else { unreachable!() };
        match self.fcx().defers.last_mut() {
            Some(scope) => scope.blocks.push(b.clone()),
            None => self.err(s.span, "`defer` is only allowed inside a block"),
    }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn stmt_kind_labeled(&mut self, s: &Stmt, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        let StmtKind::Labeled(label, inner) = &s.kind else { unreachable!() };
        self.pending_label = Some(label.name.clone());
        match &inner.kind {
            StmtKind::Expr(Expr { kind: ExprKind::If(_) | ExprKind::Switch(_), .. }) | StmtKind::Do { .. } => {
                // labeled if/switch/do: `break label` leaves it
                let rl = label.name.clone();
                self.fcx().breakables.push(Breakable { swift_label: Some(rl.clone()), rust_label: rl.clone(), kind: BreakKind::Block });
                let mut stmts = ThinVec::new();
                self.pending_label = None;
                self.stmt_into(inner, &mut stmts);
                self.fcx().breakables.pop();
                let b = self.rb.block(stmts, sp);
                let e = self.rb.block_expr(b, Some(&rl));
                out.push(self.rb.semi(e));
            }
            _ => {
                self.stmt_into(inner, out);
                self.pending_label = None;
            }
        }
    }

    /// `s.insert(x)` on a Set as a statement: its result, `(inserted, memberAfterInsert)`, is not
    /// used, so it is `ts_insert_discarded(x)` (Rust's `HashSet::insert`), which neither looks the
    /// element up twice nor copies it to return it.
    fn discarded_set_insert(&self, e: &Expr, v: Box<r::Expr>) -> Box<r::Expr> {
        let ExprKind::Call(f, args) = &e.kind else { return v };
        if !matches!(args.as_slice(), [a] if a.label.is_none()) {
            return v;
        }
        let recv = match &f.kind {
            ExprKind::Member(b, n) if n.name == "insert" => self.type_of(b),
            ExprKind::Ident(n, g) if n.name == "insert" && g.is_empty() => self.type_of(&Expr { kind: ExprKind::SelfValue, span: f.span }),
            _ => None,
        };
        if !recv.is_some_and(|t| matches!(&self.norm_ty(&t).kind, TypeKind::Path(ps) if ps.len() == 1 && ps[0].name.name == "Set")) {
            return v;
        }
        let mut v = v;
        if let r::ExprKind::MethodCall(m) = &mut v.kind
            && m.seg.ident.name.as_str() == "ts_insert"
            && m.args.len() == 1
        {
            m.seg.ident = self.rb.ident("ts_insert_discarded", m.seg.ident.span);
        }
        v
    }

    /// `for x in borrow s` whose elements are of a generic type `X`: `(X, true)` when `s` is a
    /// sequence parameter seen through `SeqOf` (`S: Sequence where S.Element == X`,
    /// docs/design/proposals/stdlib-in-rustyswift.md §5.2), `(X, false)` when it is a place whose
    /// element is a generic parameter (`for e in borrow self` in `extension Set`).
    fn borrowed_generic_elems(&self, seq: &Expr) -> Option<(Type, bool)> {
        let ExprKind::Ownership(OwnershipOp::Borrow, inner) = &seq.kind else { return None };
        if let ExprKind::Ident(_, ga) = &inner.kind
            && ga.is_empty()
            && let Some(t) = self.type_of(inner)
            && let TypeKind::Path(segs) = &t.kind
            && let [s] = segs.as_slice()
            && s.generic_args.is_empty()
            && let Some((_, x)) = self.seq_elem_subst.iter().rev().find(|(n, _)| *n == s.name.name)
        {
            return Some((x.clone(), true));
        }
        if !matches!(inner.kind, ExprKind::Ident(..) | ExprKind::SelfValue | ExprKind::Member(..)) || self.is_generic_collection(inner) {
            return None;
        }
        let t = self.norm_ty(&self.type_of(inner)?);
        let x = match &t.kind {
            TypeKind::Array(e) => (**e).clone(),
            TypeKind::Path(ps) if ps.len() == 1 && ps[0].name.name == "Set" && ps[0].generic_args.len() == 1 => ps[0].generic_args[0].clone(),
            // `self` in `extension Set` / `extension Array`
            TypeKind::Path(ps) if matches!(inner.kind, ExprKind::SelfValue) && ps.len() == 1 && matches!(ps[0].name.name.as_str(), "Set" | "Array") && ps[0].generic_args.is_empty() => {
                crate::index::named_type("Element")
            }
            _ => return None,
        };
        let xn = self.norm_cow(&x);
        (matches!(&xn.kind, TypeKind::Path(ps) if ps.len() == 1 && ps[0].generic_args.is_empty() && self.is_generic_name(&ps[0].name.name)) && !self.is_class_ref(&xn)).then_some((x, false))
    }

    /// `for x in borrow s` over elements of a generic type `X` (see
    /// [`Self::borrowed_generic_elems`]). Each bound name is a borrow of the element, used as
    /// `(*x)`, as a `borrowing` parameter is, so an element is copied only where the body keeps
    /// it. A sequence parameter's own items, `X`s or `&X`s, are each read in place:
    /// `for __it in SeqOf::ts_items(s) { let x = ElementOf::<X>::ts_element(&__it); … }`, so a
    /// `borrow xs` argument's elements are not copied as they are read. A Set or an Array is
    /// iterated by reference: `for __it in ForIn::new(&s).ts_iter() { let x = __it; … }`.
    #[allow(clippy::too_many_arguments)]
    fn for_borrowed_generic(&mut self, label: &Option<Ident>, pattern: &Pattern, seq: &Expr, x: &Type, seq_of: bool, where_clause: Option<&Expr>, body: &Block, sp: rustc_span::Span, out: &mut ThinVec<r::Stmt>) {
        let ExprKind::Ownership(_, inner) = &seq.kind else { return };
        let label = label.as_ref().map(|l| l.name.clone()).or_else(|| self.pending_label.take());
        let rl = self.loop_label(label.as_deref());
        let isp = self.sp(seq.span);
        let iter = if seq_of {
            let s = self.expr(inner);
            self.rb.call_global(&["rustyswift_rt", "SeqOf", "ts_items"], thin_vec![s], isp)
        } else {
            let s = self.expr(seq);
            self.for_in_iter(s)
        };
        let scope = self.scope_save();
        let mut stmts: ThinVec<r::Stmt> = ThinVec::new();
        let it = self.gensym("it");
        let p = self.pat_irrefutable(pattern, false);
        self.unshadow(pattern);
        self.bind_pattern(pattern, Some(x));
        // each name is a borrow, used as `(*x)`, as a `borrowing` parameter is
        let names = super::expr::bound_names(pattern);
        let outer: Vec<String> = names.iter().filter(|n| self.fns.last().is_some_and(|f| f.deref_names.contains(*n))).cloned().collect();
        self.fcx().deref_names.extend(names.iter().cloned());
        let item = self.rb.expr_ident(&it, isp);
        let init = if seq_of {
            let xt = self.ty(x, TyPos::Other);
            let mut path = self.rb.global_path(&["rustyswift_rt"], isp);
            path.segments.push(self.rb.segment("ElementOf", isp, Some(thin_vec![xt])));
            path.segments.push(self.rb.segment("ts_element", isp, None));
            let item = self.rb.addr_of(false, item, isp);
            self.rb.call(self.rb.expr_path(path), thin_vec![item], isp)
        } else {
            item
        };
        stmts.push(self.rb.local(p, None, Some(init), None, isp));
        self.fcx().breakables.push(Breakable { swift_label: label, rust_label: rl.clone(), kind: BreakKind::Loop });
        if let Some(w) = where_clause {
            let c = self.expr(w);
            let csp = c.span;
            let not = self.rb.not(c, csp);
            let cont = self.rb.continue_(Some(&rl), csp);
            let skip = self.rb.if_(not, self.rb.block(thin_vec![self.rb.semi(cont)], csp), None, csp);
            stmts.push(self.rb.semi(skip));
        }
        self.stmts_into(&body.stmts, &mut stmts);
        self.fcx().breakables.pop();
        self.scope_restore(scope);
        let f = self.fcx();
        for n in &names {
            f.deref_names.remove(n);
        }
        f.deref_names.extend(outer);
        let b = self.rb.block(stmts, self.sp(body.span));
        let pat = self.rb.pat_ident(&it, false, isp);
        let f = self.rb.for_(pat, iter, b, Some(&rl), sp);
        out.push(self.rb.semi(f));
    }

    fn loop_label(&mut self, swift: Option<&str>) -> String {
        match swift {
            Some(l) => l.to_string(),
            None => self.gensym("l").trim_start_matches('_').to_string(),
        }
    }

    fn local_item(&mut self, item: &Item, out: &mut ThinVec<r::Stmt>) {
        let sp = self.sp(item.span);
        if let Some(lsp) = item.mods.lazy
            && !matches!(item.kind, ItemKind::Var(_))
        {
            self.err(lsp, "`lazy` may only be used on `var`");
            return;
        }
        // `let work = { print(x) }`: a closure that returns nothing (a task body that calls it
        // has the type `() async -> ()`, `region.rs`)
        if let ItemKind::Var(v) = &item.kind
            && v.ty.is_none()
            && let (PatternKind::Ident(x), Some(Expr { kind: ExprKind::Closure(c), .. })) = (&v.pattern.kind, &v.init)
            && c.params.as_ref().is_none_or(|p| p.is_empty())
            && super::item::count_returns(&c.body.stmts) == 0
            && match (&c.ret, c.body.stmts.as_slice()) {
                (Some(t), _) => super::item::is_void(Some(t)),
                (None, [Stmt { kind: StmtKind::Expr(e), .. }]) => self.is_void_expr(e),
                (None, _) => true,
            }
        {
            self.fcx().local_void_fns.insert(x.name.clone());
        }
        match &item.kind {
            ItemKind::Var(v) => {
                if v.getter.is_some() {
                    self.err(item.span, "local computed variables are not supported; use a function");
                    return;
                }
                if super::isolation::nonisolated_stored_var(item) {
                    self.nonisolated_var_error(item.span);
                }
                if let Some(lsp) = item.mods.lazy {
                    self.err(lsp, "`lazy` is only supported on a stored property of a struct or class");
                    return;
                }
                if item.mods.is_async {
                    self.async_let(item, v, out);
                    return;
                }
                if let PatternKind::Ident(id) = &v.pattern.kind {
                    let opaque = v.ty.is_none() && v.init.as_ref().is_some_and(|e| self.opaque_assoc_rooted(e));
                    if let Some(f) = self.fns.last_mut() {
                        if opaque {
                            f.opaque_assoc_locals.insert(id.name.clone());
                        } else {
                            f.opaque_assoc_locals.remove(&id.name);
                        }
                    }
                }
                // `weak var w = obj` / `unowned let o = obj`: a `WeakRef` / `Unowned` local
                if let Some(o) = item.mods.ownership {
                    self.ref_local(item, v, o, out);
                    return;
                }
                // a top-level variable that functions use is a global cell (#220)
                if self.fns.last().is_some_and(|f| f.top_level)
                    && let Some(e) = self.global_cell_decl(v)
                {
                    out.push(self.rb.semi(e));
                    return;
                }
                // a top-level `let` that functions use is a function `__g_name()` (#68)
                if self.fns.last().is_some_and(|f| f.top_level)
                    && v.is_let
                    && super::globals::simple_binding(&v.pattern).is_some_and(|id| self.globals.contains_key(&id.name))
                {
                    return;
                }
                let annot = v.ty.as_ref().or(match &v.pattern.kind {
                    PatternKind::Typed(_, t) => Some(t),
                    _ => None,
                });
                // `let inc2 = compose(inc, inc)`: a closure a call returns is a Swift closure value
                // (`Rc<dyn Fn>`), as if annotated, so it can be passed on and used again
                let returned_fn = match (annot, &v.pattern.kind, v.init.as_ref()) {
                    // (and `let again = square`, a second reference to a stored one)
                    (None, PatternKind::Ident(_), Some(init))
                        if (matches!(init.kind, ExprKind::Call(..)) && self.impl_fn_value(init)) || (matches!(init.kind, ExprKind::Ident(..)) && !self.impl_fn_value(init)) =>
                    {
                        self.type_of(init).map(|t| self.norm_ty(&t)).filter(|t| fn_type_known(t, true))
                    }
                    // `let f = { await work() }`: an async closure (Swift infers `async` from the
                    // `await`), stored as one, `Rc<dyn Fn() -> AsyncFnFuture<T>>`, when its type is known
                    (None, PatternKind::Ident(_), Some(init @ Expr { kind: ExprKind::Closure(c), .. })) if super::task::closure_is_async(c) => {
                        self.type_of(init).map(|t| self.norm_ty(&t)).filter(|t| fn_type_known(t, true))
                    }
                    _ => None,
                };
                let annot = annot.or(returned_fn.as_ref());
                // `let incr: () -> Int = { counter += 1; return counter }`: a closure literal that
                // changes what it captures cannot be an `Rc<dyn Fn>`, which owns its captures; it
                // stays a Rust closure that borrows them, as an unannotated `let` would, and the
                // annotation only types its parameters
                let fn_literal_annot = match (annot, &v.pattern.kind, v.init.as_ref()) {
                    (Some(t), PatternKind::Ident(_), Some(Expr { kind: ExprKind::Closure(c), .. }))
                        if v.is_let
                            && c.captures.is_empty()
                            && shareable_fn_type(&self.norm_cow(t))
                            && self.closure_mutates_captures(c) =>
                    {
                        Some(t.clone())
                    }
                    _ => None,
                };
                let annot = if fn_literal_annot.is_some() { None } else { annot };
                let ty = annot.map(|t| self.ty(t, TyPos::Other));
                // the initializer is lowered before the new name is in scope (`let x = x + 1`)
                let var_ty = annot.cloned().or_else(|| v.init.as_ref().and_then(|e| self.type_of(e)));
                // `let s: Set = [1, 2]`: the element type comes from the literal
                let var_ty = match (&var_ty, v.init.as_ref()) {
                    (Some(Type { kind: TypeKind::Path(segs), span }), Some(init))
                        if segs.len() == 1 && segs[0].name.name == "Set" && segs[0].generic_args.is_empty() =>
                    {
                        match self.type_of(init).map(|t| t.kind) {
                            Some(TypeKind::Array(el)) => {
                                let mut segs = segs.clone();
                                segs[0].generic_args = vec![*el];
                                Some(Type { kind: TypeKind::Path(segs), span: *span })
                            }
                            _ => var_ty,
                        }
                    }
                    _ => var_ty,
                };
                let var_ty = var_ty.or(fn_literal_annot.clone());
                let impl_fn = annot.is_none() && v.init.as_ref().is_some_and(|e| matches!(e.kind, ExprKind::Closure(_)) || self.impl_fn_value(e));
                self.closure_shares_boxes = false;
                let mut init = match &fn_literal_annot {
                    // (the declared result type stays on the closure, which an unboxed closure
                    // otherwise leaves to inference)
                    Some(t) => v.init.as_ref().map(|e| match (&e.kind, &self.norm_cow(t).kind) {
                        (ExprKind::Closure(c), TypeKind::Function { ret, effects, .. }) if c.ret.is_none() && effects.throws.is_none() && !effects.is_async && !is_void(Some(ret)) => {
                            let mut c = (**c).clone();
                            c.ret = Some((**ret).clone());
                            let e = Expr { kind: ExprKind::Closure(Box::new(c)), span: e.span };
                            self.expr_unboxed(&e, Some(t))
                        }
                        _ => self.expr_unboxed(e, Some(t)),
                    }),
                    None => v.init.as_ref().map(|e| self.expr_expect(e, annot)),
                };
                // `var x: T?` with no initializer starts as `nil`, as in Swift (#271)
                if init.is_none()
                    && !v.is_let
                    && annot.is_some_and(|t| matches!(self.norm_cow(t).kind, TypeKind::Optional(_)))
                {
                    init = Some(self.rb.expr_path(self.rb.global_path(&["std", "option", "Option", "None"], sp)));
                }
                // `let f = makeCounter()` / `let inc = { n += 1 }`: an unannotated function value
                // is a Rust closure (or `impl FnMut`), which is called through `&mut` (#40)
                let fn_value = annot.is_none()
                    && matches!(v.pattern.kind, PatternKind::Ident(_))
                    && (impl_fn
                        || matches!(var_ty.as_ref().map(|t| self.norm_ty(t).kind), Some(TypeKind::Function { .. }))
                        || matches!(v.init.as_ref().map(|e| &e.kind), Some(ExprKind::Closure(_)))
                        || v.init.as_ref().is_some_and(|e| self.returns_fn_type(e)));
                let pat = self.pat_irrefutable(&v.pattern, !v.is_let || fn_value);
                self.unshadow(&v.pattern);
                self.bind_pattern(&v.pattern, var_ty.as_ref());
                if let PatternKind::Ident(n) = &v.pattern.kind {
                    let shares = std::mem::take(&mut self.closure_shares_boxes) && matches!(v.init.as_ref().map(|e| &e.kind), Some(ExprKind::Closure(_)));
                    let f = self.fcx();
                    if impl_fn { f.impl_fns.insert(n.name.clone()); } else { f.impl_fns.remove(&n.name); }
                    if shares { f.box_fns.insert(n.name.clone()); }
                }
                if let (PatternKind::Ident(n), Some(Expr { kind: ExprKind::Tuple(args), .. })) = (&v.pattern.kind, v.init.as_ref()) {
                    let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                    let f = self.fcx();
                    if labels.iter().any(Option::is_some) { f.tuple_labels.insert(n.name.clone(), labels); } else { f.tuple_labels.remove(&n.name); }
                }
                // a variable an escaping closure shares: `let n = Rc::new(Field::new(v));`
                if let Some(id) = super::globals::simple_binding(&v.pattern)
                    && self.box_decls.contains(&id.span)
                    && let Some(init) = init.take()
                {
                    let isp = init.span;
                    let field = match &ty {
                        Some(t) => self.rb.ty_global_generic(&["rustyswift_rt", "Field"], thin_vec![t.clone()], isp),
                        None => self.rb.ty_infer(isp),
                    };
                    let rc_ty = self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![field], isp);
                    let cell = self.rb.call_global(&["rustyswift_rt", "Field", "new"], thin_vec![init], isp);
                    let rc = self.rb.call_global(&["std", "rc", "Rc", "new"], thin_vec![cell], isp);
                    let pat = self.rb.pat_ident(&id.name, false, self.sp(id.span));
                    out.push(self.rb.local(pat, Some(rc_ty), Some(rc), None, sp));
                    self.fcx().boxed_vars.insert(id.name.clone(), var_ty.clone());
                    return;
                }
                out.push(self.rb.local(pat, ty, init, None, sp));
            }
            ItemKind::Func(f) => {
                if f.effects.is_async {
                    self.fcx().local_async_fns.insert(f.name.name.clone());
                }
                self.note_local_fn(f);
                if f.ret.is_none() {
                    self.fcx().local_void_fns.insert(f.name.name.clone());
                }
                {
                    // (its own type parameters left to inference: `Set<_>`)
                    let map: crate::fx::HashMap<String, Type> = f.generics.params.iter().map(|p| (p.name.name.clone(), super::tyenv::infer_ty())).collect();
                    // (a `borrowing` one as `borrowing·<T>`, which its arguments are lent)
                    let ps = f
                        .params
                        .iter()
                        .map(|p| {
                            let t = super::tyenv::subst(&p.ty, &map, None);
                            if matches!(p.mode, rustyswift_syntax::ast::ParamMode::Borrowing) {
                                let seg = PathSegment { name: Ident { name: rustyswift_syntax::ast::BORROWING_TYPE.to_string(), span: t.span }, generic_args: vec![t.clone()] };
                                Type { kind: TypeKind::Path(vec![seg]), span: t.span }
                            } else {
                                t
                            }
                        })
                        .collect();
                    self.fcx().local_fn_params.insert(f.name.name.clone(), ps);
                }
                // its result type, for `switch kind(x)` over a local function's optional (#317)
                if let Some(r) = &f.ret
                    && f.generics.params.is_empty()
                {
                    let r = self.norm_ty(r);
                    self.fcx().local_fn_rets.insert(f.name.name.clone(), r);
                }
                // a recursive one that captures takes its captures as parameters (`lifted.rs`)
                if let Some((lifted, info)) = self.lift_nested_func(f, item.span) {
                    let with_self = info.with_self;
                    self.fcx().lifted_fns.insert(f.name.name.clone(), info);
                    if let ItemKind::Func(lf) = &lifted.kind
                        && let Some(mut func) = self.func(&lifted, lf, if with_self { FnKind::Method } else { FnKind::Free })
                        && (!with_self || self.lift_with_self(&mut func, sp))
                    {
                        let it = self.rb.item(r::ItemKind::Fn(func), r::AttrVec::new(), false, sp);
                        out.push(self.rb.item_stmt(it));
                    }
                    return;
                }
                // a nested function that uses the enclosing function's locals is a closure (#68)
                if let Some(c) = self.capturing_nested_func(f, item.span) {
                    if self.returned_nested_fn.as_deref() == Some(f.name.name.as_str()) {
                        // `let next = move || …`
                        self.returned_nested_fn = None;
                        self.closure_escaping = true;
                        self.local_item(&c, out);
                        self.closure_escaping = false;
                        return;
                    }
                    self.local_item(&c, out);
                    return;
                }
                // a Rust `fn` item cannot use the enclosing function's type parameters: the ones
                // its signature names (`func go(_ n: Node) -> [T]` in `Tree<T>`) become its own,
                // which rustc infers at each call
                let (outer, outer_reqs) = self.outer_generics_used(f);
                let with_outer;
                let (item, f) = if outer.is_empty() {
                    (item, f)
                } else {
                    let mut g = f.clone();
                    if g.generics.params.is_empty() {
                        let names = outer.iter().map(|p| p.name.name.clone()).collect();
                        self.fcx().nested_outer_generics.insert(f.name.name.clone(), names);
                    }
                    g.generics.params.extend(outer);
                    g.generics.where_clause.extend(outer_reqs);
                    with_outer = Item { kind: ItemKind::Func(g), ..item.clone() };
                    let ItemKind::Func(g) = &with_outer.kind else { unreachable!() };
                    (&with_outer, g)
                };
                if let Some(func) = self.func(item, f, FnKind::Free) {
                    let it = self.rb.item(r::ItemKind::Fn(func), r::AttrVec::new(), false, sp);
                    out.push(self.rb.item_stmt(it));
                }
            }
            ItemKind::Stmt(s) => self.stmt_into(s, out),
            _ => {
                for it in self.lower_items(vec![item]) {
                    out.push(self.rb.item_stmt(it));
                }
            }
        }
    }

    // ───────────────────────────────────────────── return / throw / break

    /// `Box::new(v) as Box<dyn FnMut(A) -> R + '_>`: one type for every returned closure (#218)
    pub(super) fn box_dyn_fn(&mut self, v: Box<r::Expr>, swift_ty: &Type) -> Box<r::Expr> {
        let sp = v.span;
        let TypeKind::Function { params, effects, ret } = self.norm_ty(swift_ty).kind else { return v };
        let inputs: ThinVec<_> = params.iter().map(|t| self.ty(t, TyPos::Other)).collect();
        let ret_ty = self.ty(&ret, TyPos::Other);
        let ret_ty = if effects.throws.is_some() { self.result_ty(ret_ty, &effects, sp) } else { ret_ty };
        let path = self.rb.fn_trait_path("FnMut", inputs, Some(ret_ty), sp);
        let bound = self.rb.trait_bound(path, false);
        // (`'static`: a returned closure owns its captures; the cast also drops the lifetime a
        // getter's opaque closure type carries, `return listener.accepts`, #395)
        let anon = r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, sp) });
        let dynt = self.rb.ty_dyn(thin_vec![bound, anon], sp);
        let boxed_ty = self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec![dynt], sp);
        let b = self.rb.call_global(&["std", "boxed", "Box", "new"], thin_vec![v], sp);
        self.rb.cast(b, boxed_ty, sp)
    }

    /// A function value whose Rust type is an opaque `impl FnMut` that may carry a borrow of
    /// its receiver: a function-typed property read through its getter (`f.accepts`), or a
    /// method's result (`f.negated()`).
    pub(super) fn borrowed_fn_value(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Paren(i) => self.borrowed_fn_value(i),
            ExprKind::Member(..) => self.fn_property_getter(e),
            // `handle` for `self.handle`
            ExprKind::Ident(id, _) => self.implicit_member_of(id).is_some() && self.impl_fn_value(e),
            ExprKind::Call(c, _) => matches!(c.kind, ExprKind::Member(..)) && self.impl_fn_value(e),
            _ => false,
        }
    }

    fn return_expr(&mut self, v: Option<&Expr>, sp: rustc_span::Span) -> Box<r::Expr> {
        if let Some((val, _)) = self.class_init_return(v, sp) {
            return self.ret_with_defers(Some(val), sp);
        }
        let (throws, ret, init) = {
            let f = self.fcx();
            (f.throws, f.ret.clone(), f.init.clone())
        };
        if let Some(init) = init {
            let val = match v {
                Some(Expr { kind: ExprKind::Nil, .. }) if init.failable => {
                    let none = self.rb.expr_global(&["std", "option", "Option", "None"], sp);
                    if init.throws { self.ok(none) } else { none }
                }
                Some(e) => {
                    self.err(e.span, "an initializer can only `return` (or `return nil` when failable)");
                    self.rb.err_expr(sp)
                }
                None => self.init_result(sp),
            };
            return self.ret_with_defers(Some(val), sp);
        }
        // `defer { log.append(…) }; return log`: Swift copies the returned value before the deferred
        // code runs, so a named value that a pending `defer` uses is copied, not moved (#132)
        let copied = v.filter(|e| self.defer_uses(e)).map(|e| Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(e.clone())), span: e.span });
        // `return name` in a method that borrows `self`: a copy of the property (#348)
        let copied = copied.or_else(|| v.and_then(|e| self.copy_self_result(e)));
        let v = copied.as_ref().or(v);
        // `return { b in … }` from a closure whose result is a function type: an `Rc<dyn Fn>` (#142)
        // (and an async function type, which is always stored as an `Rc`, `ty.rs`)
        let boxed = (self.fns.last().is_some_and(|f| f.boxed_ret) && matches!(ret.as_ref().map(|t| &t.kind), Some(TypeKind::Function { .. })))
            || ret.as_ref().is_some_and(|t| self.is_async_fn_type(t));
        let val = v.map(|e| if boxed { self.expr_expect(e, ret.as_ref()) } else { self.expr_unboxed(e, ret.as_ref()) });
        // a closure read from a property, or returned by a method, of a borrowed value has an
        // opaque type tied to that borrow: boxed, it is a plain `'static` closure (#395)
        let borrowed_fn = v.is_some_and(|e| self.borrowed_fn_value(e));
        let val = match (val, ret.as_ref()) {
            (Some(x), Some(rt)) if borrowed_fn || self.fns.last().is_some_and(|f| f.box_fn_ret) => Some(self.box_dyn_fn(x, rt)),
            (val, _) => val,
        };
        let val = if throws {
            let inner = val.unwrap_or_else(|| self.rb.unit(sp));
            Some(self.ok(inner))
        } else {
            if val.is_some() && is_void(ret.as_ref()) && self.fns.len() > 1 && v.is_some_and(|e| !matches!(e.kind, ExprKind::Tuple(ref a) if a.is_empty())) {
                // returning a value from a Void function: let rustc report the type error
            }
            val
        };
        self.ret_with_defers(val, sp)
    }

    /// `return v`, running every deferred block of the function first (after `v` is evaluated).
    /// `recv.name::<T>(args)`
    pub fn method_turbofish(&mut self, recv: Box<r::Expr>, name: &str, t: Box<r::Ty>, args: ThinVec<Box<r::Expr>>, sp: rustc_span::Span) -> Box<r::Expr> {
        let mut seg = r::PathSegment::from_ident(self.rb.ident(name, sp));
        seg.args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
            span: sp,
            args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(t))],
        })));
        self.rb.method_seg(recv, seg, args, sp)
    }

    /// Does a pending `defer` block of the function name the root of the place `e`?
    fn defer_uses(&self, e: &Expr) -> bool {
        let mut root = e;
        while let ExprKind::Member(b, _) | ExprKind::Paren(b) = &root.kind {
            root = b;
        }
        let name = match &root.kind {
            ExprKind::Ident(id, _) => id.name.as_str(),
            ExprKind::SelfValue => "self",
            _ => return false,
        };
        let Some(f) = self.fns.last() else { return false };
        let needle = if name == "self" { "SelfValue".to_string() } else { format!("name: {name:?}") };
        f.defers.iter().any(|d| d.blocks.iter().any(|b| format!("{b:?}").contains(&needle)))
    }

    /// Is `e` a call of a crate function whose declared result is a function type (`compose(f, g)`
    /// returning a generic `(A) -> C`, which the type environment cannot type)? (#143)
    fn returns_fn_type(&self, e: &Expr) -> bool {
        let ExprKind::Call(callee, _) = &e.kind else { return false };
        let ExprKind::Ident(id, _) = &callee.kind else { return false };
        if self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) {
            return false;
        }
        self.ix.funcs_by_base.get(&id.name).is_some_and(|fs| {
            !fs.is_empty() && fs.iter().all(|f| matches!(f.ret.as_ref().map(|t| &t.kind), Some(TypeKind::Function { .. })))
        })
    }

    fn ret_with_defers(&mut self, val: Option<Box<r::Expr>>, sp: rustc_span::Span) -> Box<r::Expr> {
        if self.fns.last().is_some_and(|f| f.break_returns) {
            let v = val.unwrap_or_else(|| self.rb.unit(sp));
            let b = self.rb.call_global(&["std", "ops", "ControlFlow", "Break"], thin_vec![v], sp);
            return self.rb.ret(Some(b), sp);
        }
        let defers = self.defer_stmts(|_| true);
        if defers.is_empty() {
            return self.rb.ret(val, sp);
        }
        let mut stmts = ThinVec::new();
        let val = val.map(|v| {
            let n = self.gensym("ret");
            stmts.push(self.rb.local(self.rb.pat_ident(&n, false, sp), None, Some(v), None, sp));
            self.rb.expr_ident(&n, sp)
        });
        stmts.extend(defers);
        let r = self.rb.ret(val, sp);
        self.with_defers(stmts, r, sp)
    }

    fn throw_expr(&mut self, e: &Expr, sp: rustc_span::Span) -> Box<r::Expr> {
        let v = self.expr(e);
        let do_typed = self.fns.last().and_then(|f| f.do_labels.last().cloned()).map(|(_, typed)| typed);
        let fn_typed = self.fns.last().and_then(|f| f.throws_ty.clone());
        let v = match (do_typed, fn_typed) {
            (Some(true), _) => v,
            // `throws(Failure)` and a thrown `Timeout`: a reference of `Failure`
            (None, Some(t)) => match (self.class_of_type(&t), self.type_of(e).and_then(|x| self.class_of_type(&x))) {
                (Some(d), Some(c)) if d != c && self.is_dispatch_class(&d) => {
                    let dt = self.dispatch_ty_of(&d, &t, sp);
                    self.rb.cast(self.rb.paren(v, sp), dt, sp)
                }
                _ => v,
            },
            _ => self.class_error_value(e, v, sp),
        };
        let do_target = self.fns.last().and_then(|f| f.do_labels.last().cloned());
        match do_target {
            Some((label, typed)) => {
                let v = if typed { v } else { self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![v], sp) };
                let err = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![v], sp);
                let j = self.fcx().do_labels.len() - 1;
                let pre = self.defer_stmts(|s| s.dos > j);
                let brk = self.rb.break_(Some(&label), Some(err), sp);
                self.with_defers(pre, brk, sp)
            }
            None => {
                if !self.fns.last().is_some_and(|f| f.throws) {
                    self.err_with_note(self.tsp(sp), "error is not handled because the enclosing function is not declared `throws`", "add `throws` to the function, or wrap it in `do { … } catch { … }`");
                }
                let conv = self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![v], sp);
                let err = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![conv], sp);
                self.ret_with_defers(Some(err), sp)
            }
        }
    }

    fn break_expr(&mut self, label: Option<&Ident>, is_continue: bool, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        let stack = self.fcx().breakables.clone();
        let target = match label {
            Some(l) => stack.iter().rev().find(|b| b.swift_label.as_deref() == Some(&l.name)),
            None if is_continue => stack.iter().rev().find(|b| matches!(b.kind, BreakKind::Loop | BreakKind::Repeat { .. })),
            None => stack.iter().rev().find(|b| b.kind != BreakKind::Block),
        };
        let ti = target.map(|t| stack.iter().position(|b| std::ptr::eq(b, t)).unwrap_or(0));
        let Some(t) = target else {
            let what = if is_continue { "continue" } else { "break" };
            let msg = match label {
                Some(l) => format!("use of unknown label `{}`", l.name),
                None => format!("`{what}` is only allowed inside a loop{}", if is_continue { "" } else { " or switch" }),
            };
            self.err(self.tsp(sp), msg);
            return None;
        };
        let e = match (&t.kind, is_continue) {
            (BreakKind::Repeat { body_label }, true) => self.rb.break_(Some(body_label), None, sp),
            (BreakKind::Loop, true) => self.rb.continue_(Some(&t.rust_label), sp),
            (_, true) => {
                self.err(self.tsp(sp), "`continue` can only target a loop");
                return None;
            }
            (_, false) => self.rb.break_(Some(&t.rust_label), None, sp),
        };
        let ti = ti.unwrap_or(0);
        let pre = self.defer_stmts(|s| s.breakables > ti);
        Some(self.with_defers(pre, e, sp))
    }

    // ───────────────────────────────────────────── guard / do-catch

    fn guard(&mut self, conds: &[Condition], else_block: &Block, out: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) {
        // (the casts inside a `case` pattern, as conditions after it)
        let expanded = self.expand_cast_conditions(conds);
        let conds = expanded.as_deref().unwrap_or(conds);
        for (ci, c) in conds.iter().enumerate() {
            // a binding read by a later condition counts as used
            let others: Vec<&Condition> = conds.iter().enumerate().filter(|(j, _)| *j != ci).map(|(_, c)| c).collect();
            match c {
                Condition::Expr(e) => {
                    let v = self.expr(e);
                    let csp = v.span;
                    let not = self.rb.not(v, csp);
                    let els = self.block(else_block);
                    let i = self.rb.if_(not, els, None, csp);
                    out.push(self.rb.semi(i));
                }
                Condition::OptionalBinding { pattern: Pattern { kind: PatternKind::Ident(id), .. }, init, span, .. }
                    if id.name == "self" && init.as_ref().is_none_or(|i| matches!(i.kind, ExprKind::SelfValue))
                        && self.guard_let_self(else_block, out, self.sp(*span)) => {}
                Condition::OptionalBinding { is_let, pattern, ty, init, span } => {
                    let csp = self.sp(*span);
                    let owned = *is_let && self.core_owned_next(pattern, init.as_ref());
                    let bound_ty = self.optional_binding_type(pattern, ty.as_ref(), init.as_ref());
                    let init_expr = init.as_ref();
                    let init = match init {
                        Some(i) => self.expr(i),
                        None => match &pattern.kind {
                            PatternKind::Ident(id) => self.expr(&Expr { kind: ExprKind::Ident(id.clone(), vec![]), span: id.span }),
                            _ => {
                                self.err(pattern.span, "shorthand `guard let` needs a simple name");
                                self.rb.err_expr(csp)
                            }
                        },
                    };
                    // `guard let x: Int = r.get("x")`: the annotation binds a generic callee's
                    // result type (`let Some(x): Option<i64> = …`)
                    let annot = match (ty, init_expr) {
                        (Some(t), Some(Expr { kind: ExprKind::Call(..), .. })) => Some(self.ty(&Type { kind: TypeKind::Optional(Box::new(t.clone())), span: t.span }, TyPos::Other)),
                        _ => None,
                    };
                    let inner = self.pat_irrefutable(pattern, !*is_let);
                    let p = self.rb.pat_some(inner, csp);
                    let els = self.block(else_block);
                    self.unshadow(pattern);
                    self.bind_pattern(pattern, bound_ty.as_ref());
                    out.push(self.rb.local(p, annot, Some(init), Some(els), csp));
                    if !owned {
                        out.extend(self.rebind_in(pattern, !*is_let, &others));
                    }
                }
                Condition::Case { pattern, init, span } => {
                    let csp = self.sp(*span);
                    let st = self.type_of(init);
                    let init = self.match_subject_for(init, &[pattern]);
                    let p = self.pat_refutable(pattern, None, st.as_ref());
                    let pg = self.take_pat_guard(csp);
                    let els = self.block(else_block);
                    // a whole-pattern literal lowers to a plain binding: no `else` needed
                    let refutable = !matches!(p.kind, r::PatKind::Ident(..));
                    out.push(self.rb.local(p, None, Some(init), refutable.then(|| els.clone()), csp));
                    if let Some(g) = pg {
                        // `guard case "x" = s else { … }`: the literal's guard, then the same else
                        let not = self.rb.unary(r::UnOp::Not, g, csp);
                        let e = self.rb.if_(not, els, None, csp);
                        out.push(self.rb.semi(e));
                    }
                    out.extend(self.rebind_in(pattern, false, &others));
                }
            }
        }
        let _ = sp;
    }

    /// do { body } catch P where c { … } catch { … }
    /// → { let __r = 'do: { body; Ok(()) }; match __r { Ok(()) => {}, Err(P) if c => {…}, Err(error) => {…} } }
    pub(super) fn do_catch(&mut self, body: &Block, catches: &[CatchClause], sp: rustc_span::Span) -> Box<r::Expr> {
        let label = self.pending_label.take();
        if catches.is_empty() {
            let b = self.block(body);
            return self.rb.block_expr(b, label.as_deref());
        }
        // a body with no `try` or `throw` (`do {} catch E.x {}`): Swift warns, and the clauses
        // never run (there is no error type to match them against)
        if !super::task::body_throws(body) {
            let at = rustyswift_syntax::Span { lo: catches[0].span.lo, hi: catches[0].span.lo + "catch".len() as u32 };
            self.diags.push(rustyswift_syntax::Diagnostic::warning(at, "'catch' block is unreachable because no errors are thrown in 'do' block"));
            let b = self.block(body);
            return self.rb.block_expr(b, label.as_deref());
        }
        // typed when any catch clause matches a specific error pattern
        // (a `let e as T` / `is T` clause downcasts the untyped `any Error` instead)
        let casts = catches.iter().any(|c| c.patterns.iter().any(|p| matches!(p.kind, PatternKind::Cast(..) | PatternKind::Is(_))));
        let typed = !casts && catches.iter().any(|c| c.patterns.iter().any(|p| !is_catch_all(p)));
        // `catch E.case` mixed with `catch let e as T`: every clause becomes a step of the typed
        // catch chain, each downcasting the untyped error to its own type (#127)
        let mixed = casts && catches.iter().flat_map(|c| &c.patterns).any(|p| !is_catch_all(p) && !matches!(p.kind, PatternKind::Cast(..) | PatternKind::Is(_)));
        let mixed_groups = if mixed { self.catch_error_types(catches) } else { None };
        if mixed
            && mixed_groups.is_none()
            && let Some(p) = catches.iter().flat_map(|c| &c.patterns).find(|p| !is_catch_all(p) && !matches!(p.kind, PatternKind::Cast(..) | PatternKind::Is(_)))
        {
            self.err(p.span, "a `do` that catches with `as`/`is` can only also mix in error patterns of a named error type; write `catch E.case`");
        }
        // only catch-all clauses, and every `try` in the body calls a `throws(E)` function with
        // the same `E`: the `do` throws `E`, and `error` is an `E` (#131)
        let body_err = if !casts && !typed && catches.iter().all(|c| c.patterns.iter().all(is_catch_all)) { self.do_body_error_type(body) } else { None };
        let typed = typed || body_err.is_some();
        // Swift: in a function that does not throw, a `do` whose clauses may not catch every
        // error is an error (only a `throws(E)` body whose cases are all caught is complete;
        // top-level code may throw)
        if !catches.iter().any(|c| (c.patterns.is_empty() || c.patterns.iter().any(is_catch_all)) && c.where_clause.is_none())
            && self.fns.last().is_some_and(|f| !f.throws && !f.top_level && f.do_labels.is_empty())
            && self.body_throws_untyped(body)
        {
            self.err_with_note(
                body.span,
                "errors thrown from here are not handled because the enclosing catch is not exhaustive",
                "add a catch-all `catch { … }` clause, or mark the function `throws`",
            );
        }
        let dl = self.gensym("do").trim_start_matches('_').to_string();
        self.fcx().do_labels.push((dl.clone(), typed));
        let mut stmts = ThinVec::new();
        self.stmts_into(&body.stmts, &mut stmts);
        self.fcx().do_labels.pop();
        let bsp = self.sp(body.span);
        // a body that always leaves (`return`/`throw` last) never reaches `Ok`: its `Ok` type is
        // `Infallible`, so the whole `do` diverges when every catch clause does too (#64)
        let diverges = always_leaves(&body.stmts);
        // a body that completes leaves the whole `do` at once (`break 'done`), skipping the catch
        // clauses: the inner block only ever yields an error, so a variable the body initializes
        // (`let x: T; do { x = try f() } catch { return }`) is initialized after the `do` (#255)
        let done = label.clone().unwrap_or_else(|| self.gensym("done").trim_start_matches('_').to_string());
        if !diverges {
            let brk = self.rb.break_(Some(&done), None, bsp.shrink_to_hi());
            stmts.push(self.rb.semi(brk));
        }
        let diverges = true;
        let label = Some(done);
        let inner = self.rb.block_expr(self.rb.block(stmts, bsp), Some(&dl));
        let r_name = self.gensym("r");
        let ok_ty = if diverges { self.rb.ty_path(self.rb.global_path(&["std", "convert", "Infallible"], sp)) } else { self.rb.ty_tuple(ThinVec::new(), sp) };
        let ty = if typed {
            if diverges {
                let inf = self.rb.ty_infer(sp);
                Some(self.rb.ty_global_generic(&["std", "result", "Result"], thin_vec![ok_ty, inf], sp))
            } else {
                None
            }
        } else {
            Some(self.result_ty(ok_ty, &Effects { throws: Some(None), ..Default::default() }, sp))
        };
        let let_r = self.rb.local(self.rb.pat_ident(&r_name, false, sp), ty, Some(inner), None, sp);

        let ok_path = self.rb.global_path(&["std", "result", "Result", "Ok"], sp);
        let rb = self.rb;
        let err_path = || rb.global_path(&["std", "result", "Result", "Err"], sp);
        let ok_arm = if diverges {
            let n = self.gensym("never");
            let m = self.rb.match_(self.rb.expr_ident(&n, sp), ThinVec::new(), sp);
            self.rb.arm(self.rb.pat_tuple_struct(ok_path, thin_vec![*self.rb.pat_ident(&n, false, sp)], sp), None, m, sp)
        } else {
            self.rb.arm(
                self.rb.pat_tuple_struct(ok_path, thin_vec![*self.rb.pat(r::PatKind::Tuple(ThinVec::new()), sp)], sp),
                None,
                self.rb.block_expr(self.rb.block(ThinVec::new(), sp), None),
                sp,
            )
        };
        let mut arms = thin_vec![ok_arm];
        // `catch E.bad(let n)`: match the error as an `E`, typed or untyped (#37)
        if let Some(groups) = mixed_groups.or_else(|| if typed && body_err.is_none() { self.catch_error_types(catches) } else { None }) {
            let e = self.gensym("err");
            let untyped = body_err.is_none() && (!typed || self.body_throws_untyped(body));
            let outer = std::mem::replace(&mut self.fcx().catch_untyped, untyped);
            let chain = self.catch_chain(&e, catches, &groups, 0, sp);
            self.fcx().catch_untyped = outer;
            arms.push(self.rb.arm(self.rb.pat_tuple_struct(err_path(), thin_vec![*self.rb.pat_ident(&e, false, sp)], sp), None, chain, sp));
            let m = self.rb.match_(self.rb.expr_ident(&r_name, sp), arms, sp);
            let b = self.rb.block(thin_vec![let_r, self.rb.semi(m)], sp);
            return self.rb.block_expr(b, label.as_deref());
        }
        let mut has_catch_all = false;
        for c in catches {
            let csp = self.sp(c.span);
            if c.patterns.is_empty() {
                if c.where_clause.is_none() {
                    has_catch_all = true;
                }
                self.fcx().locals.insert("error".into());
                if let Some(t) = &body_err {
                    self.bind_var("error", Some(t.clone()));
                } else if !typed {
                    // an untyped error: `any Error` (`error as? Failure` takes a thrown class object)
                    let any = Type { kind: TypeKind::Any(vec![crate::index::named_type("Error")]), span: c.span };
                    self.bind_var("error", Some(any));
                }
                let pat = self.rb.pat_tuple_struct(err_path(), thin_vec![*self.rb.pat_ident("error", false, csp)], csp);
                let guard = c.where_clause.as_ref().map(|w| self.expr(w));
                let mut b = self.block(&c.body);
                // the implicit `error` binding may go unused, as in Swift
                let e = self.rb.expr_ident("error", csp);
                let r = self.rb.addr_of(false, e, csp);
                b.stmts.insert(0, self.rb.local(self.rb.pat_wild(csp), None, Some(r), None, csp));
                // an untyped error is an `any Error` value: `let error = SwiftError::from_box(error);`
                if body_err.is_none() && !typed {
                    b.stmts.insert(0, self.swift_error_rebind("error", csp));
                }
                arms.push(self.rb.arm(pat, guard, self.rb.block_expr(b, None), csp));
                continue;
            }
            // `catch .a, .b` → one arm per pattern (the body is lowered for each)
            for p in &c.patterns {
                let scope = self.scope_save();
                let (inner_pat, cast_guard, mut pre) = match &p.kind {
                    PatternKind::Cast(_, ty) | PatternKind::Is(ty) if !typed => {
                        // `Err(__e) if __e.is::<T>()`, then `let e = *__e.downcast::<T>().unwrap();`
                        let e = self.gensym("err");
                        let psp = self.sp(p.span);
                        let t = self.ty(ty, super::ty::TyPos::Other);
                        // a thrown class object (`ClassError`): its object, downcast
                        let class = self.class_of_type(ty);
                        let object = |this: &mut Self| {
                            let r_ = this.rb.addr_of(false, this.rb.deref(this.rb.expr_ident(&e, psp), psp), psp);
                            let o = this.rb.call_global(&["rustyswift_rt", "ts_error_object"], thin_vec![r_], psp);
                            this.object_downcast(o, class.as_deref().unwrap_or_default(), ty, psp)
                        };
                        let is = match &class {
                            Some(_) => {
                                let d = object(self);
                                self.rb.method(d, "is_some", psp, ThinVec::new(), psp)
                            }
                            // (through a `SwiftError`: an error caught, stored and thrown again)
                            None => {
                                let r_ = this_err_ref(self, &e, psp);
                                self.method_turbofish(r_, "is", t.clone(), ThinVec::new(), psp)
                            }
                        };
                        let mut pre = ThinVec::new();
                        if let PatternKind::Cast(inner, _) = &p.kind {
                            let v = match &class {
                                Some(_) => {
                                    let d = object(self);
                                    self.rb.method(d, "unwrap", psp, ThinVec::new(), psp)
                                }
                                None => {
                                    let mut path = self.rb.global_path(&["rustyswift_rt", "errors", "ts_error_take"], psp);
                                    path.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
                                        span: psp,
                                        args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(t))],
                                    })));
                                    self.rb.call(self.rb.expr_path(path), thin_vec![self.rb.expr_ident(&e, psp)], psp)
                                }
                            };
                            let ip = self.pat_irrefutable(inner, false);
                            self.unshadow(inner);
                            self.bind_pattern(inner, Some(ty));
                            pre.push(self.rb.local(ip, None, Some(v), None, psp));
                        }
                        (self.rb.pat_ident(&e, false, psp), Some(is), pre)
                    }
                    _ => {
                        if is_catch_all(p) && c.where_clause.is_none() {
                            has_catch_all = true;
                        }
                        let rp = self.pat_refutable(p, None, None);
                        let mut pre: ThinVec<r::Stmt> = ThinVec::new();
                        if let Some(t) = &body_err {
                            self.bind_pattern(p, Some(t));
                        } else if !typed && let Some(n) = binding_name(p) {
                            // `catch let e`: an `any Error` value
                            let any = Type { kind: TypeKind::Any(vec![crate::index::named_type("Error")]), span: p.span };
                            self.bind_pattern(p, Some(&any));
                            pre.push(self.swift_error_rebind(&n, csp));
                        }
                        let pg = self.take_pat_guard(csp);
                        pre.extend(self.rebind_in(p, false, &c.where_clause));
                        (rp, pg, pre)
                    }
                };
                let pat = self.rb.pat_tuple_struct(err_path(), thin_vec![*inner_pat], csp);
                let guard = match (cast_guard, c.where_clause.as_ref()) {
                    (g, None) => g,
                    (None, Some(w)) => Some(self.guard_expr(p, w)),
                    (Some(g), Some(w)) => {
                        // the `where` sees the downcast binding: `__e.is::<T>() && { let e = …; cond }`
                        let mut st = pre.clone();
                        let cond = self.expr(w);
                        let csp2 = cond.span;
                        st.push(self.rb.tail(cond));
                        let blk = self.rb.block_expr(self.rb.block(st, csp2), None);
                        Some(self.rb.binary(r::BinOpKind::And, csp2, g, blk, csp2))
                    }
                };
                let mut b = self.block(&c.body);
                pre.append(&mut b.stmts);
                b.stmts = pre;
                self.scope_restore(scope);
                arms.push(self.rb.arm(pat, guard, self.rb.block_expr(b, None), csp));
            }
        }
        if !has_catch_all {
            // rethrow to the enclosing do / function, if any
            let outer = self.fns.last().and_then(|f| f.do_labels.last().cloned());
            let throws = self.fns.last().is_some_and(|f| f.throws);
            if outer.is_some() || throws {
                let e = self.gensym("e");
                let pat = self.rb.pat_tuple_struct(err_path(), thin_vec![*self.rb.pat_ident(&e, false, sp)], sp);
                let v = self.rb.expr_ident(&e, sp);
                let body = match outer {
                    Some((l, otyped)) => {
                        let v = if otyped { v } else { self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![v], sp) };
                        let err = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![v], sp);
                        let j = self.fcx().do_labels.len() - 1;
                        let pre = self.defer_stmts(|s| s.dos > j);
                        let brk = self.rb.break_(Some(&l), Some(err), sp);
                        self.with_defers(pre, brk, sp)
                    }
                    None => {
                        let conv = self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![v], sp);
                        let err = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![conv], sp);
                        self.ret_with_defers(Some(err), sp)
                    }
                };
                arms.push(self.rb.arm(pat, None, body, sp));
            } else if self.fns.last().is_some_and(|f| f.top_level) {
                // top-level code: an error no clause catches stops the program, as in Swift
                let e = self.gensym("e");
                let pat = self.rb.pat_tuple_struct(err_path(), thin_vec![*self.rb.pat_ident(&e, false, sp)], sp);
                let body = self.rb.call_global(&["rustyswift_rt", "ts_unhandled"], thin_vec![self.rb.expr_ident(&e, sp)], sp);
                arms.push(self.rb.arm(pat, None, body, sp));
            }
        }
        let m = self.rb.match_(self.rb.expr_ident(&r_name, sp), arms, sp);
        let b = self.rb.block(thin_vec![let_r, self.rb.semi(m)], sp);
        self.rb.block_expr(b, label.as_deref())
    }
}

impl<'a> Lcx<'a> {
    /// The one error type a `do` body throws (#131): every plain `try` in it calls a crate
    /// function or method declared `throws(E)`, all with the same `E`, and the body has no
    /// `throw` statement. `None` when any of that is unknown.
    pub(super) fn do_body_error_type(&self, body: &Block) -> Option<Type> {
        if body.stmts.iter().any(stmt_throws) {
            return None;
        }
        let mut found: Option<Type> = None;
        let mut ok = true;
        let name = |t: &Type| match &t.kind {
            TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() => Some(segs[0].name.name.clone()),
            _ => None,
        };
        super::class::walk_block(body, &mut |e| {
            let ExprKind::Try(TryKind::Plain, inner) = &e.kind else { return true };
            // `try` covers its whole operand (`try parse(s) + 1`): every throwing call in it
            let mut any = false;
            super::class::walk_expr(inner, &mut |x| {
                let ExprKind::Call(c, args) = &x.kind else { return true };
                match self.callee_throws(c, args) {
                    Ok(None) => true,
                    Ok(Some(t)) if name(&t).is_some() && found.as_ref().is_none_or(|f| name(f) == name(&t)) => {
                        found = Some(t);
                        any = true;
                        true
                    }
                    _ => {
                        ok = false;
                        false
                    }
                }
            });
            ok = ok && any;
            ok
        });
        if ok { found } else { None }
    }

    /// What the crate function or method a call resolves to throws: `Ok(None)` for nothing,
    /// `Ok(Some(E))` for `throws(E)`, `Err(())` for untyped `throws`, `rethrows` or an unknown callee.
    /// Does the `do` body certainly throw `any Error`: a `throw`, or a `try` of a crate function
    /// declared with an untyped `throws`?
    fn body_throws_untyped(&self, body: &Block) -> bool {
        if body.stmts.iter().any(stmt_throws) {
            return true;
        }
        // errors a nested `do` with a catch-all handles, or a closure's, do not reach here
        let mut shields = vec![];
        shielded_regions(body, &mut shields);
        let inside = |sp: rustyswift_syntax::Span| shields.iter().any(|s: &rustyswift_syntax::Span| s.lo <= sp.lo && sp.hi <= s.hi);
        !super::class::walk_block(body, &mut |e| {
            let ExprKind::Try(TryKind::Plain, inner) = &e.kind else { return true };
            if inside(e.span) {
                return true;
            }
            super::class::walk_expr(inner, &mut |x| {
                let ExprKind::Call(c, args) = &x.kind else { return true };
                let fs = self.callee_candidates(c, args);
                if fs.is_empty() {
                    // a standard-library algorithm (`forEach`, `map`) rethrows its closure's
                    // errors, which are untyped
                    return !args.iter().any(|a| matches!(&a.value.kind, ExprKind::Closure(cl) if closure_throws(&cl.body)));
                }
                !fs.iter().all(|f| f.throws && f.throws_ty.is_none() && !f.rethrows)
            })
        })
    }

    fn callee_candidates(&self, callee: &Expr, args: &[Arg]) -> Vec<crate::index::FuncInfo> {
        match &callee.kind {
            ExprKind::Ident(id, _) => {
                let free: Vec<crate::index::FuncInfo> = self.ix.candidates(&id.name, false).into_iter().cloned().collect();
                if free.is_empty() { self.ix.candidates(&id.name, true).into_iter().cloned().collect() } else { free }
            }
            ExprKind::Member(base, name) => match self.type_of(base).map(|t| self.recv_of(&t)) {
                Some(super::tyenv::Recv::Crate(n)) => self.method_on(&n, &name.name, args).into_iter().collect(),
                _ => self.ix.candidates(&name.name, true).into_iter().cloned().collect(),
            },
            _ => vec![],
        }
    }

    pub(super) fn callee_throws(&self, callee: &Expr, args: &[Arg]) -> Result<Option<Type>, ()> {
        // a local of function type (`body: () throws(E) -> T`): its type says what it throws
        if let ExprKind::Ident(..) = &callee.kind
            && let Some(Type { kind: TypeKind::Function { effects, .. }, .. }) = self.type_of(callee)
        {
            return match &effects.throws {
                None => Ok(None),
                Some(Some(t)) if !effects.rethrows => Ok(Some((**t).clone())),
                _ => Err(()),
            };
        }
        let fs: Vec<crate::index::FuncInfo> = match &callee.kind {
            ExprKind::Ident(id, _) => {
                let free: Vec<crate::index::FuncInfo> = self.ix.candidates(&id.name, false).into_iter().cloned().collect();
                if free.is_empty() { self.ix.candidates(&id.name, true).into_iter().cloned().collect() } else { free }
            }
            ExprKind::Member(base, name) => match self.type_of(base).map(|t| self.recv_of(&t)) {
                Some(super::tyenv::Recv::Crate(n)) => self.method_on(&n, &name.name, args).into_iter().collect(),
                _ => self.ix.candidates(&name.name, true).into_iter().cloned().collect(),
            },
            _ => vec![],
        };
        let Some(first) = fs.first() else {
            // a type's initializer or a standard-library call: does not throw unless unknown
            return if matches!(&callee.kind, ExprKind::Ident(id, _) if id.name.chars().next().is_some_and(char::is_uppercase)) || matches!(callee.kind, ExprKind::Member(..)) { Ok(None) } else { Err(()) };
        };
        let key = |f: &crate::index::FuncInfo| (f.throws, f.rethrows, f.throws_ty.as_ref().map(|t| format!("{:?}", t.kind)));
        if fs.iter().any(|f| key(f) != key(first)) || first.rethrows || first.throws && first.throws_ty.is_none() {
            return Err(());
        }
        Ok(first.throws_ty.clone())
    }

    /// The error type each catch clause matches: `None` for a catch-all clause, `Some(E)` for
    /// `catch E.case(…)` / `catch .case(…)`. `None` overall when a pattern's type is unknown.
    fn catch_error_types(&self, catches: &[CatchClause]) -> Option<Vec<Option<String>>> {
        let mut out = vec![];
        for c in catches {
            if c.patterns.is_empty() || c.patterns.iter().all(is_catch_all) {
                out.push(None);
                continue;
            }
            let mut ty: Option<String> = None;
            for p in &c.patterns {
                let t = self.pattern_error_type(p)?;
                if ty.as_ref().is_some_and(|x| *x != t) {
                    return None;
                }
                ty = Some(t);
            }
            out.push(ty);
        }
        Some(out)
    }

    pub(super) fn pattern_error_type(&self, p: &Pattern) -> Option<String> {
        match &p.kind {
            PatternKind::Binding { inner, .. } => self.pattern_error_type(inner),
            PatternKind::EnumCase { ty: Some(segs), case, .. } => {
                let t = segs.last()?.name.name.clone();
                let t = if t == "Self" { self.self_type_name()? } else { t };
                self.ix.case_in(&t, &case.name).map(|(e, _)| e.to_string())
            }
            PatternKind::EnumCase { ty: None, case, .. } => self.ix.resolve_case(&case.name).map(|(e, _)| e.to_string()),
            // `catch let e as E` / `catch is E` with a crate error type
            PatternKind::Cast(_, t) | PatternKind::Is(t) if matches!(t.kind, TypeKind::Path(ref s) if s.len() == 1 && s[0].generic_args.is_empty()) => {
                crate::index::type_head_name(t).filter(|n| self.ix.types.contains(n))
            }
            _ => None,
        }
    }

    /// The catch clauses from `from` on, matching the error in the local `err`:
    /// `match (&Catch::<_, E>::new(err)).ts_catch() { Ok(P) if c => {…}, __o => <rest> }` for a run
    /// of clauses of type `E`; `match err { error if c => {…}, __o => <rest> }` for catch-alls;
    /// and at the end, the error is rethrown (or the program stops).
    fn catch_chain(&mut self, err: &str, catches: &[CatchClause], groups: &[Option<String>], from: usize, sp: rustc_span::Span) -> Box<r::Expr> {
        let Some(c) = catches.get(from) else {
            return self.rethrow_caught(err, sp);
        };
        let csp = self.sp(c.span);
        let rest_name = self.gensym("err");
        let rb = self.rb;
        let ok_path = || rb.global_path(&["std", "result", "Result", "Ok"], sp);
        match &groups[from] {
            None => {
                // catch-all clause (`catch`, `catch let e`, `catch _`), maybe with `where`
                let scope = self.scope_save();
                let pat = match c.patterns.first() {
                    None => {
                        self.fcx().locals.insert("error".into());
                        if self.fcx().catch_untyped {
                            let any = Type { kind: TypeKind::Any(vec![crate::index::named_type("Error")]), span: c.span };
                            self.bind_var("error", Some(any));
                        }
                        self.rb.pat_ident("error", false, csp)
                    }
                    Some(p) => self.pat_refutable(p, None, None),
                };
                let guard = c.where_clause.as_ref().map(|w| self.expr(w));
                let mut b = self.block(&c.body);
                if c.patterns.is_empty() {
                    let e = self.rb.expr_ident("error", csp);
                    let r = self.rb.addr_of(false, e, csp);
                    b.stmts.insert(0, self.rb.local(self.rb.pat_wild(csp), None, Some(r), None, csp));
                    // an untyped error is an `any Error` value
                    if self.fcx().catch_untyped {
                        b.stmts.insert(0, self.swift_error_rebind("error", csp));
                    }
                }
                self.scope_restore(scope);
                let mut arms = thin_vec![self.rb.arm(pat, guard.clone(), self.rb.block_expr(b, None), csp)];
                if guard.is_some() {
                    let rest = self.catch_chain(&rest_name, catches, groups, from + 1, sp);
                    arms.push(self.rb.arm(self.rb.pat_ident(&rest_name, false, sp), None, rest, sp));
                }
                self.rb.match_(self.rb.expr_ident(err, sp), arms, sp)
            }
            Some(ety) => {
                let ety = ety.clone();
                let mut arms = ThinVec::new();
                let mut i = from;
                while i < catches.len() && groups[i].as_deref() == Some(ety.as_str()) {
                    let c = &catches[i];
                    let csp = self.sp(c.span);
                    for p in &c.patterns {
                        let scope = self.scope_save();
                        // `let e as E` binds the downcast error; `is E` only tests for it
                        let wild;
                        let (p, expected) = match &p.kind {
                            PatternKind::Cast(inner, t) => (&**inner, Some(t)),
                            PatternKind::Is(t) => {
                                wild = Pattern { kind: PatternKind::Wildcard, span: p.span };
                                (&wild, Some(t))
                            }
                            _ => (p, None),
                        };
                        let rp = self.pat_refutable(p, None, expected);
                        let pg = self.take_pat_guard(csp);
                        let pre: ThinVec<r::Stmt> = self.rebind_in(p, false, &c.where_clause).into_iter().collect();
                        let guard = match c.where_clause.as_ref() {
                            None => pg,
                            // a whole downcast error binding is owned: the guard reads it in place
                            Some(w) if expected.is_some() => Some(self.expr(w)),
                            Some(w) => Some(self.guard_expr(p, w)),
                        };
                        let mut b = self.block(&c.body);
                        let mut st = pre;
                        st.append(&mut b.stmts);
                        b.stmts = st;
                        self.scope_restore(scope);
                        arms.push(self.rb.arm(self.rb.pat_tuple_struct(ok_path(), thin_vec![*rp], csp), guard, self.rb.block_expr(b, None), csp));
                    }
                    i += 1;
                }
                // the rest: back to the `do`'s error type, then the following clauses
                let other = self.gensym("other");
                let unc = self.rb.call_global(&["rustyswift_rt", "ts_uncatch"], thin_vec![self.rb.expr_ident(&other, sp)], sp);
                let rest = self.catch_chain(&rest_name, catches, groups, i, sp);
                let b = self.rb.block(thin_vec![self.rb.local(self.rb.pat_ident(&rest_name, false, sp), None, Some(unc), None, sp), self.rb.tail(rest)], sp);
                arms.push(self.rb.arm(self.rb.pat_ident(&other, false, sp), None, self.rb.block_expr(b, None), sp));
                // `(&::rustyswift_rt::Catch::<_, E>::new(err)).ts_catch()`
                let mut catch_seg = r::PathSegment::from_ident(self.rb.ident("Catch", sp));
                let infer = self.rb.ty_infer(sp);
                // a generic error enum's arguments come from the error being matched (#260)
                let mut et_path = self.rb.path(&[&ety], sp);
                if let Some(ps) = self.ix.enum_generics.get(&ety) {
                    let args = ps.iter().map(|_| r::AngleBracketedArg::Arg(r::GenericArg::Type(self.rb.ty_infer(sp)))).collect();
                    et_path.segments[0].args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: sp, args })));
                }
                let et = self.rb.ty_path(et_path);
                catch_seg.args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
                    span: sp,
                    args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(infer)), r::AngleBracketedArg::Arg(r::GenericArg::Type(et))],
                })));
                let mut path = self.rb.global_path(&["rustyswift_rt"], sp);
                path.segments.push(catch_seg);
                path.segments.push(r::PathSegment::from_ident(self.rb.ident("new", sp)));
                let newc = self.rb.call(self.rb.expr_path(path), thin_vec![self.rb.expr_ident(err, sp)], sp);
                let rf = self.rb.addr_of(false, newc, sp);
                let subject = self.rb.method(self.rb.paren(rf, sp), "ts_catch", sp, ThinVec::new(), sp);
                self.rb.match_(subject, arms, sp)
            }
        }
    }

    /// An error no catch clause matched: to the enclosing `do`, out of a throwing function, or
    /// (nowhere to go) a trap.
    fn rethrow_caught(&mut self, err: &str, sp: rustc_span::Span) -> Box<r::Expr> {
        let outer = self.fns.last().and_then(|f| f.do_labels.last().cloned());
        let throws = self.fns.last().is_some_and(|f| f.throws);
        let v = self.rb.expr_ident(err, sp);
        match outer {
            Some((l, otyped)) => {
                let v = if otyped { v } else { self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![v], sp) };
                let errv = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![v], sp);
                let j = self.fcx().do_labels.len() - 1;
                let pre = self.defer_stmts(|s| s.dos > j);
                let brk = self.rb.break_(Some(&l), Some(errv), sp);
                self.with_defers(pre, brk, sp)
            }
            None if throws => {
                let conv = self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![v], sp);
                let errv = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![conv], sp);
                self.ret_with_defers(Some(errv), sp)
            }
            None => {
                // a typed `do` whose clauses cover every case never gets here
                self.rb.call_global(&["rustyswift_rt", "ts_unhandled"], thin_vec![v], sp)
            }
        }
    }
}

pub(super) fn is_catch_all(p: &Pattern) -> bool {
    match &p.kind {
        PatternKind::Wildcard => true,
        PatternKind::Binding { inner, .. } => matches!(inner.kind, PatternKind::Ident(_) | PatternKind::Wildcard),
        _ => false,
    }
}



/// Does a statement (outside closures) contain a `throw`?
/// The parts of `b` whose errors do not escape it: the bodies of `do` statements with a
/// catch-all clause, and closures.
fn shielded_regions(b: &Block, out: &mut Vec<rustyswift_syntax::Span>) {
    for s in &b.stmts {
        shielded_stmt(s, out);
    }
}

/// The shielded parts of an expression. An `if`, `switch` or closure is scanned whole by its
/// own case, so the walk passes over its subtree (scanning it twice would be exponential in
/// the nesting depth).
fn shielded_expr(e: &Expr, out: &mut Vec<rustyswift_syntax::Span>) {
    let mut done: Option<rustyswift_syntax::Span> = None;
    super::class::walk_expr(e, &mut |x| {
        if done.is_some_and(|d| d.lo <= x.span.lo && x.span.hi <= d.hi) {
            return true;
        }
        match &x.kind {
            ExprKind::Closure(c) => out.push(c.body.span),
            ExprKind::If(i) => {
                for c in &i.conds {
                    match c {
                        Condition::Expr(e) | Condition::OptionalBinding { init: Some(e), .. } => shielded_expr(e, out),
                        Condition::Case { init, .. } => shielded_expr(init, out),
                        _ => {}
                    }
                }
                shielded_regions(&i.then_block, out);
                match &i.else_branch {
                    Some(ElseBranch::Block(b)) => shielded_regions(b, out),
                    Some(ElseBranch::If(e)) => shielded_expr(e, out),
                    None => {}
                }
            }
            ExprKind::Switch(sw) => {
                shielded_expr(&sw.subject, out);
                for c in &sw.cases {
                    c.items.iter().filter_map(|i| i.where_clause.as_ref()).for_each(|w| shielded_expr(w, out));
                    c.body.iter().for_each(|s| shielded_stmt(s, out));
                }
            }
            _ => return true,
        }
        done = Some(x.span);
        true
    });
}

fn shielded_stmt(s: &Stmt, out: &mut Vec<rustyswift_syntax::Span>) {
    let exprs = shielded_expr;
    match &s.kind {
        StmtKind::Do { body, catches } => {
            if catches.iter().any(|c| c.where_clause.is_none() && (c.patterns.is_empty() || c.patterns.iter().all(is_catch_all))) {
                out.push(body.span);
            }
            shielded_regions(body, out);
            catches.iter().for_each(|c| shielded_regions(&c.body, out));
        }
        StmtKind::Guard { else_block: b, .. } | StmtKind::While { body: b, .. } | StmtKind::Repeat { body: b, .. } | StmtKind::For { body: b, .. } | StmtKind::Defer(b) => {
            shielded_regions(b, out)
        }
        StmtKind::Labeled(_, s) => shielded_stmt(s, out),
        StmtKind::Item(it) => match &it.kind {
            ItemKind::Stmt(s) => shielded_stmt(s, out),
            ItemKind::Var(v) => {
                if let Some(e) = &v.init {
                    exprs(e, out)
                }
            }
            _ => {}
        },
        StmtKind::Expr(e) | StmtKind::Throw(e) => exprs(e, out),
        StmtKind::Return(Some(e)) => exprs(e, out),
        _ => {}
    }
}

/// Can a closure body throw (a `throw`, or a `try` outside its own nested closures)?
fn closure_throws(b: &Block) -> bool {
    b.stmts.iter().any(stmt_throws) || !super::class::walk_block(b, &mut |e| !matches!(e.kind, ExprKind::Try(TryKind::Plain, _)))
}

pub(super) fn stmt_throws(s: &Stmt) -> bool {
    let block = |b: &Block| b.stmts.iter().any(stmt_throws);
    match &s.kind {
        StmtKind::Throw(_) => true,
        StmtKind::Item(it) => matches!(&it.kind, ItemKind::Stmt(s) if stmt_throws(s)),
        StmtKind::Guard { else_block, .. } => block(else_block),
        StmtKind::While { body, .. } | StmtKind::Repeat { body, .. } | StmtKind::For { body, .. } | StmtKind::Defer(body) => block(body),
        // (a catch-all clause handles what the body throws)
        StmtKind::Do { body, catches } => {
            let catch_all = catches.iter().any(|c| c.where_clause.is_none() && (c.patterns.is_empty() || c.patterns.iter().all(is_catch_all)));
            (!catch_all && block(body)) || catches.iter().any(|c| block(&c.body))
        }
        StmtKind::Labeled(_, s) => stmt_throws(s),
        StmtKind::Expr(e) => expr_throws(e),
        _ => false,
    }
}

/// Does an `if`/`switch` used as a statement contain a `throw`?
fn expr_throws(e: &Expr) -> bool {
    let block = |b: &Block| b.stmts.iter().any(stmt_throws);
    match &e.kind {
        ExprKind::If(i) => {
            block(&i.then_block)
                || match &i.else_branch {
                    Some(ElseBranch::If(e)) => expr_throws(e),
                    Some(ElseBranch::Block(b)) => block(b),
                    None => false,
                }
        }
        ExprKind::Switch(sw) => sw.cases.iter().any(|c| c.body.iter().any(stmt_throws)),
        _ => false,
    }
}

/// A function type a closure value of which can be shared (`ts_shared_fn<N>`): fully known, not
/// `async`, at most six parameters, none `inout`.
fn shareable_fn_type(t: &Type) -> bool {
    fn_type_known(t, false)
}

/// A function type with at most six parameters, none `inout`, fully known (an `async` one only
/// when `allow_async`).
fn fn_type_known(t: &Type, allow_async: bool) -> bool {
    fn known(t: &Type) -> bool {
        match &t.kind {
            TypeKind::Infer => false,
            TypeKind::Array(e) | TypeKind::Optional(e) => known(e),
            TypeKind::Dictionary(k, v) => known(k) && known(v),
            TypeKind::Tuple(ts, _) => ts.iter().all(known),
            TypeKind::Function { params, ret, .. } => params.iter().all(known) && known(ret),
            TypeKind::Path(segs) => segs.iter().all(|s| s.name.name != rustyswift_syntax::ast::INOUT_TYPE && s.generic_args.iter().all(known)),
            _ => true,
        }
    }
    matches!(&t.kind, TypeKind::Function { params, effects, .. } if (allow_async || !effects.is_async) && params.len() <= 6) && known(t)
}

impl super::Lcx<'_> {
    /// Does a closure literal assign to (or call a mutating builtin on) a variable it captures?
    pub(super) fn closure_mutates_captures(&self, c: &rustyswift_syntax::ast::Closure) -> bool {
        let mut own: crate::fx::HashSet<String> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
        for st in &c.body.stmts {
            if let StmtKind::Item(it) = &st.kind
                && let rustyswift_syntax::ast::ItemKind::Var(v) = &it.kind
            {
                own.extend(super::expr::bound_names(&v.pattern));
            }
        }
        fn root(e: &Expr) -> Option<&str> {
            match &e.kind {
                ExprKind::Ident(id, _) => Some(&id.name),
                ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Paren(b) => root(b),
                _ => None,
            }
        }
        // (a nested closure's parameters are its own too; a change it makes to a capture is
        // one the outer closure makes)
        super::class::walk_block(&c.body, &mut |e| {
            if let ExprKind::Closure(n) = &e.kind {
                own.extend(n.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())));
            }
            true
        });
        let mutating = |m: &str| super::expr::MUTATING_BUILTINS.contains(&m) || self.ix.methods.values().flatten().any(|f| f.base == m && f.mutating);
        let mut found = false;
        super::class::walk_block(&c.body, &mut |e| {
            let r = match &e.kind {
                ExprKind::Assign(_, l, _) | ExprKind::InOut(l) => root(l),
                ExprKind::Call(f, _) => match &f.kind {
                    ExprKind::Member(b, m) if mutating(&m.name) => root(b),
                    _ => None,
                },
                _ => None,
            };
            if let Some(r) = r
                && r != "self"
                && !own.contains(r)
                && self.var_type(r).is_some()
            {
                found = true;
            }
            !found
        });
        found
    }
}

/// The name a plain binding pattern binds (`let e`, `e`, `var e`).
fn binding_name(p: &Pattern) -> Option<String> {
    match &p.kind {
        PatternKind::Ident(id) => Some(id.name.clone()),
        PatternKind::Binding { inner, .. } => binding_name(inner),
        _ => None,
    }
}

/// `::rustyswift_rt::ts_err_ref(&*e)`: the error a thrown box holds.
fn this_err_ref(cx: &mut super::Lcx<'_>, e: &str, sp: rustc_span::Span) -> Box<r::Expr> {
    let r_ = cx.rb.addr_of(false, cx.rb.deref(cx.rb.expr_ident(e, sp), sp), sp);
    cx.rb.call_global(&["rustyswift_rt", "ts_err_ref"], thin_vec![r_], sp)
}

impl super::Lcx<'_> {
    /// `let n = ::rustyswift_rt::SwiftError::from_box(n);`: a caught untyped error as an
    /// `any Error` value.
    fn swift_error_rebind(&mut self, n: &str, sp: rustc_span::Span) -> r::Stmt {
        let v = self.rb.call_global(&["rustyswift_rt", "SwiftError", "from_box"], thin_vec![self.rb.expr_ident(n, sp)], sp);
        self.rb.local(self.rb.pat_ident(n, false, sp), None, Some(v), None, sp)
    }
}

/// Can the body of a loop be the closure of `try_for_each`? It leaves the loop only by `return`
/// (no `break`, `continue`, `throw`, `try`, `await` or `defer`, at any depth), and it assigns no
/// variable outright (`acc = f(acc, e)` moves a captured variable, which a closure cannot do;
/// `n += 1` and `f(&acc, e)` are fine).
fn only_returns_leave(body: &Block) -> bool {
    let text = format!("{:?}", body.stmts);
    !["Break(", "Continue(", "Throw(", "Try(", "Await(", "Defer(", "Fallthrough", "Labeled(", "Assign(Assign,"].iter().any(|k| text.contains(k))
}

/// Does a task body (`Task { }`, `Task.detached { }`, `group.addTask { }`) in `rest` use `x`,
/// directly or through a nested function `rest` declares?
fn used_in_task(x: &str, rest: &[Stmt]) -> bool {
    if task_uses(x, rest) {
        return true;
    }
    rest.iter().enumerate().any(|(i, r)| {
        matches!(&r.kind, StmtKind::Item(item) if matches!(&item.kind, ItemKind::Func(g)
            if g.body.as_ref().is_some_and(|b| !super::class::walk_block(b, &mut |e| !matches!(&e.kind, ExprKind::Ident(id, gs) if gs.is_empty() && id.name == x)))
                && used_in_task(&g.name.name, &rest[i + 1..])))
    })
}

fn task_uses(x: &str, rest: &[Stmt]) -> bool {
    let uses_x = |b: &Block| !super::class::walk_block(b, &mut |e| !matches!(&e.kind, ExprKind::Ident(id, g) if g.is_empty() && id.name == x));
    let task_body = |callee: &Expr| match &callee.kind {
        ExprKind::Ident(id, g) => id.name == "Task" && g.is_empty(),
        ExprKind::Member(b, n) => {
            matches!(n.name.as_str(), "addTask" | "addTaskUnlessCancelled")
                || n.name == "detached" && matches!(&b.kind, ExprKind::Ident(id, g) if id.name == "Task" && g.is_empty())
        }
        _ => false,
    };
    rest.iter().any(|r| {
        !super::class::walk_stmt(r, &mut |e| match &e.kind {
            ExprKind::Call(callee, args) if task_body(callee) => !args.iter().any(|a| matches!(&a.value.kind, ExprKind::Closure(t) if uses_x(&t.body))),
            _ => true,
        })
    })
}

/// Does a body always leave its function (its last statement a `return` or `throw`, or a
/// `switch` / `if`-`else` each of whose branches does)?
fn always_leaves(stmts: &[Stmt]) -> bool {
    match stmts.last().map(|s| &s.kind) {
        Some(StmtKind::Return(_) | StmtKind::Throw(_)) => true,
        Some(StmtKind::Expr(e)) => expr_always_leaves(e),
        _ => false,
    }
}

fn expr_always_leaves(e: &Expr) -> bool {
    match &e.kind {
        // (a `break` in a case may leave only the `switch`)
        ExprKind::Switch(sw) => !sw.cases.is_empty() && sw.cases.iter().all(|c| always_leaves(&c.body) && !format!("{:?}", c.body).contains("Break(")),
        ExprKind::If(i) => {
            always_leaves(&i.then_block.stmts)
                && match &i.else_branch {
                    Some(ElseBranch::If(e)) => expr_always_leaves(e),
                    Some(ElseBranch::Block(b)) => always_leaves(&b.stmts),
                    None => false,
                }
        }
        _ => false,
    }
}

impl Lcx<'_> {
    /// The enclosing scopes' type parameters that nested function `f`'s lowered signature names
    /// (directly, or through a nested type of a generic type), with their protocol bounds.
    /// Also returns the enclosing where-clause requirements on those parameters
    /// (`C.Element: Comparable`).
    fn outer_generics_used(&mut self, f: &FuncDecl) -> (Vec<GenericParam>, Vec<Requirement>) {
        let names: Vec<String> = self.generic_names.iter().flatten().filter(|n| *n != "Self" && !f.generics.params.iter().any(|p| &p.name.name == *n)).cloned().collect();
        if names.is_empty() {
            return (vec![], vec![]);
        }
        // a scan only: the real lowering of the signature reports any errors
        let diags = self.diags.len();
        let mut text = String::new();
        let params = f.params.iter().map(|p| (&p.ty, super::ty::TyPos::Param));
        for (t, pos) in params.chain(f.ret.iter().map(|t| (t, super::ty::TyPos::Return))) {
            let rt = self.ty(t, pos);
            text.push_str(&rustc_ast_pretty::pprust::ty_to_string(&rt));
            text.push(' ');
        }
        self.diags.truncate(diags);
        // without type parameters of its own, uses name the outer ones explicitly
        // (`nested_outer_generics`), so ones only its body names can be taken too
        if f.generics.params.is_empty() {
            let body = format!("{:?}", f.body);
            for n in &names {
                if body.contains(&format!("name: {n:?}")) {
                    text.push_str(n);
                    text.push(' ');
                }
            }
        }
        let words: crate::fx::HashSet<&str> = text.split(|c: char| !(c.is_alphanumeric() || c == '_')).collect();
        let mut out: Vec<GenericParam> = vec![];
        for n in &names {
            if words.contains(n.as_str()) && !out.iter().any(|p| &p.name.name == n) {
                let bounds = self.generic_protocols(n).iter().map(|p| crate::index::named_type(p)).collect();
                out.push(GenericParam { name: Ident { name: n.clone(), span: f.name.span }, bounds });
            }
        }
        let outer_names: crate::fx::HashSet<&String> = names.iter().collect();
        let picked = |t: &Type| match &t.kind {
            TypeKind::Path(segs) => !outer_names.contains(&segs[0].name.name) || out.iter().any(|p| p.name.name == segs[0].name.name),
            _ => true,
        };
        let mut reqs: Vec<Requirement> = vec![];
        let mut depths: Vec<&usize> = self.generic_decls.keys().collect();
        depths.sort();
        for d in depths {
            for req in &self.generic_decls[d].where_clause {
                let ok = match req {
                    Requirement::Conforms(t, _) => matches!(&t.kind, TypeKind::Path(s) if out.iter().any(|p| p.name.name == s[0].name.name)),
                    Requirement::SameType(a, b) => {
                        matches!(&a.kind, TypeKind::Path(s) if out.iter().any(|p| p.name.name == s[0].name.name)) && picked(b)
                    }
                };
                if ok {
                    reqs.push(req.clone());
                }
            }
        }
        (out, reqs)
    }
}
