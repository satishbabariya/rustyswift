//! Statements and control flow.

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use tswift_syntax::ast::*;

use super::item::{FnKind, is_void};
use super::ty::TyPos;
use super::{BreakKind, Breakable, DeferScope, Lcx};

impl<'a> Lcx<'a> {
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
        for s in stmts {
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
        let sp = self.sp(s.span);
        match &s.kind {
            StmtKind::Item(item) => self.local_item(item, out),
            StmtKind::Expr(e) => {
                let v = match &e.kind {
                    ExprKind::If(i) => self.if_expr(i, false, None, self.sp(e.span)),
                    ExprKind::Switch(sw) => self.switch(sw, false, None, None, self.sp(e.span)),
                    _ => self.expr(e),
                };
                out.push(self.rb.semi(v));
            }
            StmtKind::Return(v) => {
                let e = self.return_expr(v.as_ref(), sp);
                out.push(self.rb.semi(e));
            }
            StmtKind::Throw(e) => {
                let v = self.throw_expr(e, sp);
                out.push(self.rb.semi(v));
            }
            StmtKind::Break(label) => {
                if let Some(e) = self.break_expr(label.as_ref(), false, sp) {
                    out.push(self.rb.semi(e));
                }
            }
            StmtKind::Continue(label) => {
                if let Some(e) = self.break_expr(label.as_ref(), true, sp) {
                    out.push(self.rb.semi(e));
                }
            }
            StmtKind::Guard { conds, else_block } => self.guard(conds, else_block, out, sp),
            StmtKind::While { label, conds, body } => {
                let label = label.as_ref().map(|l| l.name.clone()).or_else(|| self.pending_label.take());
                let rl = self.loop_label(label.as_deref());
                let cond = self.conditions(conds, sp);
                self.fcx().breakables.push(Breakable { swift_label: label, rust_label: rl.clone(), kind: BreakKind::Loop });
                let body = self.block(body);
                self.fcx().breakables.pop();
                let w = self.rb.while_(cond, body, Some(&rl), sp);
                out.push(self.rb.semi(w));
            }
            StmtKind::Repeat { label, body, cond } => {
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
            StmtKind::For { label, is_case, pattern, seq, where_clause, body } => {
                let label = label.as_ref().map(|l| l.name.clone()).or_else(|| self.pending_label.take());
                let rl = self.loop_label(label.as_deref());
                let elem = self.elem_type(seq);
                let iter = self.expr(seq);
                let iter = self.for_in_iter(iter);
                let scope = self.scope_save();
                let mut stmts: ThinVec<r::Stmt> = ThinVec::new();
                let pat = if *is_case {
                    // `for case P in seq` → `for __el in seq { let P = __el else { continue }; … }`
                    let el = self.gensym("el");
                    let rp = self.pat_refutable(pattern, None, elem.as_ref());
                    let pg = self.take_pat_guard(sp);
                    self.unshadow(pattern);
                    let cont = self.rb.continue_(Some(&rl), sp);
                    let els = self.rb.block(thin_vec![self.rb.semi(cont)], sp);
                    let refutable = !matches!(rp.kind, r::PatKind::Ident(..));
                    stmts.push(self.rb.local(rp, None, Some(self.rb.expr_ident(&el, sp)), refutable.then(|| els.clone()), sp));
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
                    p
                };
                self.fcx().breakables.push(Breakable { swift_label: label, rust_label: rl.clone(), kind: BreakKind::Loop });
                stmts.extend(self.rebind_stmts(pattern, false));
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
                let b = self.rb.block(stmts, self.sp(body.span));
                let f = self.rb.for_(pat, iter, b, Some(&rl), sp);
                out.push(self.rb.semi(f));
            }
            StmtKind::Do { body, catches } => {
                let e = self.do_catch(body, catches, sp);
                out.push(self.rb.semi(e));
            }
            StmtKind::Fallthrough => self.err(s.span, "`fallthrough` is only allowed as the last statement of a `switch` case"),
            StmtKind::Defer(b) => match self.fcx().defers.last_mut() {
                Some(scope) => scope.blocks.push(b.clone()),
                None => self.err(s.span, "`defer` is only allowed inside a block"),
            },
            StmtKind::Labeled(label, inner) => {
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
        }
    }

    fn loop_label(&mut self, swift: Option<&str>) -> String {
        match swift {
            Some(l) => l.to_string(),
            None => self.gensym("l").trim_start_matches('_').to_string(),
        }
    }

    fn local_item(&mut self, item: &Item, out: &mut ThinVec<r::Stmt>) {
        let sp = self.sp(item.span);
        match &item.kind {
            ItemKind::Var(v) => {
                if v.getter.is_some() {
                    self.err(item.span, "local computed variables are not supported; use a function");
                    return;
                }
                let annot = v.ty.as_ref().or(match &v.pattern.kind {
                    PatternKind::Typed(_, t) => Some(t),
                    _ => None,
                });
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
                let init = v.init.as_ref().map(|e| self.expr_expect(e, annot));
                let pat = self.pat_irrefutable(&v.pattern, !v.is_let);
                self.unshadow(&v.pattern);
                self.bind_pattern(&v.pattern, var_ty.as_ref());
                if let (PatternKind::Ident(n), Some(Expr { kind: ExprKind::Tuple(args), .. })) = (&v.pattern.kind, v.init.as_ref()) {
                    let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                    let f = self.fcx();
                    if labels.iter().any(Option::is_some) { f.tuple_labels.insert(n.name.clone(), labels); } else { f.tuple_labels.remove(&n.name); }
                }
                out.push(self.rb.local(pat, ty, init, None, sp));
            }
            ItemKind::Func(f) => {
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

    fn return_expr(&mut self, v: Option<&Expr>, sp: rustc_span::Span) -> Box<r::Expr> {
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
        let val = v.map(|e| self.expr_unboxed(e, ret.as_ref()));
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

    fn ret_with_defers(&mut self, val: Option<Box<r::Expr>>, sp: rustc_span::Span) -> Box<r::Expr> {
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
        for c in conds {
            match c {
                Condition::Expr(e) => {
                    let v = self.expr(e);
                    let csp = v.span;
                    let not = self.rb.not(v, csp);
                    let els = self.block(else_block);
                    let i = self.rb.if_(not, els, None, csp);
                    out.push(self.rb.semi(i));
                }
                Condition::OptionalBinding { is_let, pattern, ty, init, span } => {
                    let csp = self.sp(*span);
                    let bound_ty = self.optional_binding_type(pattern, ty.as_ref(), init.as_ref());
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
                    let inner = self.pat_irrefutable(pattern, !*is_let);
                    let p = self.rb.pat_some(inner, csp);
                    let els = self.block(else_block);
                    self.unshadow(pattern);
                    self.bind_pattern(pattern, bound_ty.as_ref());
                    out.push(self.rb.local(p, None, Some(init), Some(els), csp));
                    out.extend(self.rebind_stmts(pattern, !*is_let));
                }
                Condition::Case { pattern, init, span } => {
                    let csp = self.sp(*span);
                    let st = self.type_of(init);
                    let init = self.match_subject(init);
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
                    out.extend(self.rebind_stmts(pattern, false));
                }
            }
        }
        let _ = sp;
    }

    /// do { body } catch P where c { … } catch { … }
    /// → { let __r = 'do: { body; Ok(()) }; match __r { Ok(()) => {}, Err(P) if c => {…}, Err(error) => {…} } }
    fn do_catch(&mut self, body: &Block, catches: &[CatchClause], sp: rustc_span::Span) -> Box<r::Expr> {
        let label = self.pending_label.take();
        if catches.is_empty() {
            let b = self.block(body);
            return self.rb.block_expr(b, label.as_deref());
        }
        // typed when any catch clause matches a specific error pattern
        // (a `let e as T` / `is T` clause downcasts the untyped `any Error` instead)
        let casts = catches.iter().any(|c| c.patterns.iter().any(|p| matches!(p.kind, PatternKind::Cast(..) | PatternKind::Is(_))));
        let typed = !casts && catches.iter().any(|c| c.patterns.iter().any(|p| !is_catch_all(p)));
        if casts && let Some(p) = catches.iter().flat_map(|c| &c.patterns).find(|p| !is_catch_all(p) && !matches!(p.kind, PatternKind::Cast(..) | PatternKind::Is(_))) {
            self.err(p.span, "a `do` that catches with `as`/`is` can only also use catch-all clauses; match the error's cases inside the `as` clause");
        }
        let dl = self.gensym("do").trim_start_matches('_').to_string();
        self.fcx().do_labels.push((dl.clone(), typed));
        let mut stmts = ThinVec::new();
        self.stmts_into(&body.stmts, &mut stmts);
        self.fcx().do_labels.pop();
        let bsp = self.sp(body.span);
        let unit = self.rb.unit(bsp.shrink_to_hi());
        let okv = self.ok(unit);
        stmts.push(self.rb.tail(okv));
        let inner = self.rb.block_expr(self.rb.block(stmts, bsp), Some(&dl));
        let r_name = self.gensym("r");
        let ty = if typed {
            None
        } else {
            let unit_ty = self.rb.ty_tuple(ThinVec::new(), sp);
            let ok = unit_ty;
            Some(self.result_ty(ok, &Effects { is_async: false, throws: Some(None) }, sp))
        };
        let let_r = self.rb.local(self.rb.pat_ident(&r_name, false, sp), ty, Some(inner), None, sp);

        let ok_path = self.rb.global_path(&["std", "result", "Result", "Ok"], sp);
        let rb = self.rb;
        let err_path = || rb.global_path(&["std", "result", "Result", "Err"], sp);
        let mut arms = thin_vec![self.rb.arm(
            self.rb.pat_tuple_struct(ok_path, thin_vec![*self.rb.pat(r::PatKind::Tuple(ThinVec::new()), sp)], sp),
            None,
            self.rb.block_expr(self.rb.block(ThinVec::new(), sp), None),
            sp
        )];
        let mut has_catch_all = false;
        for c in catches {
            let csp = self.sp(c.span);
            if c.patterns.is_empty() {
                if c.where_clause.is_none() {
                    has_catch_all = true;
                }
                self.fcx().locals.insert("error".into());
                let pat = self.rb.pat_tuple_struct(err_path(), thin_vec![*self.rb.pat_ident("error", false, csp)], csp);
                let guard = c.where_clause.as_ref().map(|w| self.expr(w));
                let mut b = self.block(&c.body);
                // the implicit `error` binding may go unused, as in Swift
                let e = self.rb.expr_ident("error", csp);
                let r = self.rb.addr_of(false, e, csp);
                b.stmts.insert(0, self.rb.local(self.rb.pat_wild(csp), None, Some(r), None, csp));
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
                        let is = self.method_turbofish(self.rb.expr_ident(&e, psp), "is", t.clone(), ThinVec::new(), psp);
                        let mut pre = ThinVec::new();
                        if let PatternKind::Cast(inner, _) = &p.kind {
                            let dc = self.method_turbofish(self.rb.expr_ident(&e, psp), "downcast", t, ThinVec::new(), psp);
                            let un = self.rb.method(dc, "unwrap", psp, ThinVec::new(), psp);
                            let v = self.rb.deref(un, psp);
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
                        let pg = self.take_pat_guard(csp);
                        (rp, pg, self.rebind_stmts(p, false).into_iter().collect())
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
            }
        }
        let m = self.rb.match_(self.rb.expr_ident(&r_name, sp), arms, sp);
        let b = self.rb.block(thin_vec![let_r, self.rb.semi(m)], sp);
        self.rb.block_expr(b, label.as_deref())
    }
}

fn is_catch_all(p: &Pattern) -> bool {
    match &p.kind {
        PatternKind::Wildcard => true,
        PatternKind::Binding { inner, .. } => matches!(inner.kind, PatternKind::Ident(_) | PatternKind::Wildcard),
        _ => false,
    }
}


