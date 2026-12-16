//! Statements and control flow.

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use tswift_syntax::ast::*;

use super::item::{FnKind, is_void};
use super::ty::TyPos;
use super::{BreakKind, Breakable, Lcx};

impl<'a> Lcx<'a> {
    pub fn block(&mut self, b: &Block) -> Box<r::Block> {
        let mut stmts = ThinVec::new();
        for s in &b.stmts {
            self.stmt_into(s, &mut stmts);
        }
        self.rb.block(stmts, self.sp(b.span))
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
            StmtKind::For { label, pattern, seq, where_clause, body } => {
                let label = label.as_ref().map(|l| l.name.clone()).or_else(|| self.pending_label.take());
                let rl = self.loop_label(label.as_deref());
                let iter = self.expr(seq);
                let pat = self.pat_irrefutable(pattern, false);
                self.unshadow(pattern);
                self.fcx().breakables.push(Breakable { swift_label: label, rust_label: rl.clone(), kind: BreakKind::Loop });
                let mut stmts: ThinVec<r::Stmt> = self.rebind_stmts(pattern, false).into_iter().collect();
                if let Some(w) = where_clause {
                    let c = self.expr(w);
                    let csp = c.span;
                    let not = self.rb.not(c, csp);
                    let cont = self.rb.continue_(Some(&rl), csp);
                    let skip = self.rb.if_(not, self.rb.block(thin_vec![self.rb.semi(cont)], csp), None, csp);
                    stmts.push(self.rb.semi(skip));
                }
                for st in &body.stmts {
                    self.stmt_into(st, &mut stmts);
                }
                self.fcx().breakables.pop();
                let b = self.rb.block(stmts, self.sp(body.span));
                let f = self.rb.for_(pat, iter, b, Some(&rl), sp);
                out.push(self.rb.semi(f));
            }
            StmtKind::Do { body, catches } => {
                let e = self.do_catch(body, catches, sp);
                out.push(self.rb.semi(e));
            }
            StmtKind::Defer(_) => {
                self.err_with_note(s.span, "`defer` is not supported yet", "Rust runs cleanup through `Drop`; restructure the code or use a guard value");
            }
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
                let pat = self.pat_irrefutable(&v.pattern, !v.is_let);
                let annot = v.ty.as_ref().or(match &v.pattern.kind {
                    PatternKind::Typed(_, t) => Some(t),
                    _ => None,
                });
                let ty = annot.map(|t| self.ty(t, TyPos::Other));
                let init = v.init.as_ref().map(|e| {
                    if annot.is_none() && is_int_literal(e) {
                        self.int_literal_i64(e)
                    } else {
                        self.expr_expect(e, annot)
                    }
                });
                self.unshadow(&v.pattern);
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

    /// `5` / `-5` → `5i64` (Swift `Int`; Rust would fall back to `i32`)
    fn int_literal_i64(&mut self, e: &Expr) -> Box<r::Expr> {
        let sp = self.sp(e.span);
        match &e.kind {
            ExprKind::Int(t) => self.rb.int(t, Some("i64"), sp),
            ExprKind::Unary(UnOp::Neg, i) => {
                let v = self.int_literal_i64(i);
                self.rb.unary(r::UnOp::Neg, v, sp)
            }
            _ => self.expr(e),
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
            return self.rb.ret(Some(val), sp);
        }
        let val = v.map(|e| self.expr_expect(e, ret.as_ref()));
        let val = if throws {
            let inner = val.unwrap_or_else(|| self.rb.unit(sp));
            Some(self.ok(inner))
        } else {
            if val.is_some() && is_void(ret.as_ref()) && self.fns.len() > 1 && v.is_some_and(|e| !matches!(e.kind, ExprKind::Tuple(ref a) if a.is_empty())) {
                // returning a value from a Void function: let rustc report the type error
            }
            val
        };
        self.rb.ret(val, sp)
    }

    fn throw_expr(&mut self, e: &Expr, sp: rustc_span::Span) -> Box<r::Expr> {
        let v = self.expr(e);
        let do_target = self.fns.last().and_then(|f| f.do_labels.last().cloned());
        match do_target {
            Some((label, typed)) => {
                let v = if typed { v } else { self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![v], sp) };
                let err = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![v], sp);
                self.rb.break_(Some(&label), Some(err), sp)
            }
            None => {
                if !self.fns.last().is_some_and(|f| f.throws) {
                    self.err_with_note(self.tsp(sp), "error is not handled because the enclosing function is not declared `throws`", "add `throws` to the function, or wrap it in `do { … } catch { … }`");
                }
                let conv = self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![v], sp);
                let err = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![conv], sp);
                self.rb.ret(Some(err), sp)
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
        let Some(t) = target else {
            let what = if is_continue { "continue" } else { "break" };
            let msg = match label {
                Some(l) => format!("use of unknown label `{}`", l.name),
                None => format!("`{what}` is only allowed inside a loop{}", if is_continue { "" } else { " or switch" }),
            };
            self.err(self.tsp(sp), msg);
            return None;
        };
        Some(match (&t.kind, is_continue) {
            (BreakKind::Repeat { body_label }, true) => self.rb.break_(Some(body_label), None, sp),
            (BreakKind::Loop, true) => self.rb.continue_(Some(&t.rust_label), sp),
            (_, true) => {
                self.err(self.tsp(sp), "`continue` can only target a loop");
                return None;
            }
            (_, false) => self.rb.break_(Some(&t.rust_label), None, sp),
        })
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
                    let _ = ty;
                    let inner = self.pat_irrefutable(pattern, !*is_let);
                    let p = self.rb.pat_some(inner, csp);
                    let els = self.block(else_block);
                    self.unshadow(pattern);
                    out.push(self.rb.local(p, None, Some(init), Some(els), csp));
                    out.extend(self.rebind_stmts(pattern, !*is_let));
                }
                Condition::Case { pattern, init, span } => {
                    let csp = self.sp(*span);
                    let init = self.expr(init);
                    let p = self.pat_refutable(pattern, None, None);
                    let els = self.block(else_block);
                    out.push(self.rb.local(p, None, Some(init), Some(els), csp));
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
        let typed = catches.iter().any(|c| c.pattern.as_ref().is_some_and(|p| !is_catch_all(p)));
        let dl = self.gensym("do").trim_start_matches('_').to_string();
        self.fcx().do_labels.push((dl.clone(), typed));
        let mut stmts = ThinVec::new();
        for s in &body.stmts {
            self.stmt_into(s, &mut stmts);
        }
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
            let inner_pat = match &c.pattern {
                None => {
                    if c.where_clause.is_none() {
                        has_catch_all = true;
                    }
                    self.fcx().locals.insert("error".into());
                    self.rb.pat_ident("error", false, csp)
                }
                Some(p) => {
                    if is_catch_all(p) && c.where_clause.is_none() {
                        has_catch_all = true;
                    }
                    self.pat_refutable(p, None, None)
                }
            };
            let pat = self.rb.pat_tuple_struct(err_path(), thin_vec![*inner_pat], csp);
            let guard = c.where_clause.as_ref().map(|w| self.expr(w));
            let b = self.block(&c.body);
            arms.push(self.rb.arm(pat, guard, self.rb.block_expr(b, None), csp));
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
                        self.rb.break_(Some(&l), Some(err), sp)
                    }
                    None => {
                        let conv = self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![v], sp);
                        let err = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![conv], sp);
                        self.rb.ret(Some(err), sp)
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

fn is_int_literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) => true,
        ExprKind::Unary(UnOp::Neg, i) => is_int_literal(i),
        _ => false,
    }
}
