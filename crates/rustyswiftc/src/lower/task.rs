//! Tasks (`docs/DESIGN.md`, "Concurrency"): `Task { … }`, `Task.detached { … }`, a task's
//! `value` / `cancel()` / `isCancelled`, the `Task` statics (`sleep`, `yield`, `isCancelled`,
//! `checkCancellation`) and `async let`. Everything lowers to calls of `::rustyswift_rt::task`.
//!
//! A task body is lowered like an escaping closure (it owns what it captures) and then turned
//! into an `async move { … }` block. A body that throws makes a `Task<Result<T, any Error>>`,
//! whose `value` is read with `try`.

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;

/// `Task<_, Never>` / `Task<_, Error>`: the Swift type the lowering gives a task handle.
fn task_type(value: Option<Type>, throws: bool) -> Type {
    let err = if throws { "Error" } else { "Never" };
    let seg = |n: &str, g: Vec<Type>| PathSegment { name: Ident { name: n.into(), span: Span::DUMMY }, generic_args: g };
    let errt = Type { kind: TypeKind::Path(vec![seg(err, vec![])]), span: Span::DUMMY };
    Type { kind: TypeKind::Path(vec![seg("Task", vec![value.unwrap_or_else(super::tyenv::infer_ty), errt])]), span: Span::DUMMY }
}

/// Does a task body throw (a `try` or `throw` outside a `do` that catches everything)? Swift
/// infers a closure's `throws` from its body.
pub fn body_throws(b: &Block) -> bool {
    b.stmts.iter().any(stmt_throws)
}

fn stmt_throws(s: &Stmt) -> bool {
    match &s.kind {
        StmtKind::Throw(_) => true,
        StmtKind::Do { body, catches } => {
            let catch_all = catches.iter().any(|c| c.patterns.is_empty() && c.where_clause.is_none());
            (!catch_all && body_throws(body)) || catches.iter().any(|c| body_throws(&c.body))
        }
        StmtKind::Labeled(_, s) => stmt_throws(s),
        // (a `try` inside a closure, such as a child task's body, is that closure's)
        _ => {
            let mut found = false;
            stmt_tries(s, &mut found);
            found
        }
    }
}

/// Is there a plain `try` in `s` outside nested closures?
fn stmt_tries(s: &Stmt, found: &mut bool) {
    // (the walk can't skip a subtree: tries inside a closure's span don't count)
    let mut closures = vec![];
    let mut tries = vec![];
    super::class::walk_stmt(s, &mut |e| {
        match &e.kind {
            ExprKind::Try(TryKind::Plain, _) => tries.push(e.span),
            ExprKind::Closure(_) => closures.push(e.span),
            _ => {}
        }
        true
    });
    *found = tries.iter().any(|t| !closures.iter().any(|c| c.lo <= t.lo && t.hi <= c.hi));
}

/// Does a task body `return` a value somewhere (so it is not a `Void` body)?
/// Does a body `return nil` somewhere (outside nested closures)? A closure with no written
/// result type that does has an optional result, as Swift infers it.
pub fn returns_nil(stmts: &[Stmt]) -> bool {
    fn in_expr(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::If(i) => {
                returns_nil(&i.then_block.stmts)
                    || match &i.else_branch {
                        Some(ElseBranch::If(x)) => in_expr(x),
                        Some(ElseBranch::Block(b)) => returns_nil(&b.stmts),
                        None => false,
                    }
            }
            ExprKind::Switch(s) => s.cases.iter().any(|c| returns_nil(&c.body)),
            _ => false,
        }
    }
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Return(Some(e)) => matches!(e.kind, ExprKind::Nil),
        StmtKind::Expr(e) => in_expr(e),
        StmtKind::Guard { else_block, .. } => returns_nil(&else_block.stmts),
        StmtKind::While { body, .. } | StmtKind::Repeat { body, .. } | StmtKind::For { body, .. } => returns_nil(&body.stmts),
        StmtKind::Do { body, catches } => returns_nil(&body.stmts) || catches.iter().any(|c| returns_nil(&c.body.stmts)),
        StmtKind::Labeled(_, s) => returns_nil(std::slice::from_ref(&**s)),
        _ => false,
    })
}

pub fn returns_value(stmts: &[Stmt]) -> bool {
    fn in_expr(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::If(i) => {
                returns_value(&i.then_block.stmts)
                    || match &i.else_branch {
                        Some(ElseBranch::If(x)) => in_expr(x),
                        Some(ElseBranch::Block(b)) => returns_value(&b.stmts),
                        None => false,
                    }
            }
            ExprKind::Switch(s) => s.cases.iter().any(|c| returns_value(&c.body)),
            _ => false,
        }
    }
    // a body that ends by throwing has no `Ok(())` tail either: its type comes from the
    // context (`group.addTask { try await Task.sleep(…); throw E.timedOut }`)
    if matches!(stmts.last().map(|s| &s.kind), Some(StmtKind::Throw(_))) {
        return true;
    }
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Return(e) => e.is_some(),
        StmtKind::Expr(e) => in_expr(e),
        StmtKind::Guard { else_block, .. } => returns_value(&else_block.stmts),
        StmtKind::While { body, .. } | StmtKind::Repeat { body, .. } | StmtKind::For { body, .. } => returns_value(&body.stmts),
        StmtKind::Do { body, catches } => returns_value(&body.stmts) || catches.iter().any(|c| returns_value(&c.body.stmts)),
        StmtKind::Labeled(_, s) => returns_value(std::slice::from_ref(&**s)),
        _ => false,
    })
}

/// Is `e` (`try`/`await` aside) a call through an optional chain (`c?.f()`)?
fn optional_chained(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Try(_, b) | ExprKind::Await(b) | ExprKind::Paren(b) => optional_chained(b),
        ExprKind::Call(c, _) => optional_chained(c),
        ExprKind::Member(b, _) => matches!(b.kind, ExprKind::OptionalChain(_)) || optional_chained(b),
        _ => false,
    }
}

/// `Task { … }`, `Task(priority: …) { … }`, `Task.detached { … }`
pub fn is_task_ctor(callee: &Expr) -> bool {
    match &callee.kind {
        ExprKind::Ident(id, g) => id.name == "Task" && g.is_empty(),
        ExprKind::Member(b, n) => n.name == "detached" && matches!(&b.kind, ExprKind::Ident(id, g) if id.name == "Task" && g.is_empty()),
        _ => false,
    }
}

fn is_task_ident(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Ident(id, g) if id.name == "Task" && g.is_empty())
}

/// Does this code start tasks (so `main` must run on the executor)?
/// Is `c` an `async` closure: marked `async`, or (as Swift infers) its own body awaits, outside
/// the closures nested in it (`let f = { await work() }`)?
pub fn closure_is_async(c: &Closure) -> bool {
    if c.effects.is_async {
        return true;
    }
    let (mut closures, mut awaits) = (vec![], vec![]);
    for s in &c.body.stmts {
        super::class::walk_stmt(s, &mut |e| {
            match &e.kind {
                ExprKind::Closure(_) => closures.push(e.span),
                ExprKind::Await(_) => awaits.push(e.span),
                _ => {}
            }
            true
        });
    }
    awaits.iter().any(|a| !closures.iter().any(|c| c.lo <= a.lo && a.hi <= c.hi))
}

pub fn starts_tasks(s: &Stmt) -> bool {
    if let StmtKind::Item(it) = &s.kind
        && it.mods.is_async
    {
        return true;
    }
    !super::class::walk_stmt(s, &mut |e| !matches!(&e.kind, ExprKind::Call(c, _) if is_task_ctor(c)))
}

/// Does any function or method of the file start a task? (`main` then runs on the executor.)
pub fn file_starts_tasks(file: &File) -> bool {
    file.items.iter().any(item_starts_tasks)
}

fn item_starts_tasks(it: &Item) -> bool {
    match &it.kind {
        ItemKind::Func(f) => f.body.as_ref().is_some_and(|b| b.stmts.iter().any(starts_tasks)),
        ItemKind::Init(i) => i.body.as_ref().is_some_and(|b| b.stmts.iter().any(starts_tasks)),
        ItemKind::Struct(d) | ItemKind::Class(d) => d.members.iter().any(item_starts_tasks),
        ItemKind::Enum(d) => d.members.iter().any(item_starts_tasks),
        ItemKind::Extension(d) => d.members.iter().any(item_starts_tasks),
        _ => false,
    }
}

/// Names declared by `let`/`var` anywhere in a block (shadowing names of the enclosing scope).
pub(super) fn declared_names(b: &Block, out: &mut Vec<String>) {
    for s in &b.stmts {
        declared_in_stmt(s, out);
    }
}

fn declared_in_stmt(s: &Stmt, out: &mut Vec<String>) {
    match &s.kind {
        StmtKind::Item(it) => {
            if let ItemKind::Var(v) = &it.kind {
                out.extend(super::expr::bound_names(&v.pattern));
            }
        }
        StmtKind::While { body, .. } | StmtKind::Repeat { body, .. } | StmtKind::Defer(body) => declared_names(body, out),
        StmtKind::For { pattern, body, .. } => {
            out.extend(super::expr::bound_names(pattern));
            declared_names(body, out);
        }
        StmtKind::Do { body, catches } => {
            declared_names(body, out);
            for c in catches {
                declared_names(&c.body, out);
            }
        }
        StmtKind::Guard { else_block, .. } => declared_names(else_block, out),
        StmtKind::Labeled(_, s) => declared_in_stmt(s, out),
        _ => {}
    }
}

impl Lcx<'_> {
    fn task_free(&self) -> bool {
        !self.ix.types.contains("Task")
    }

    /// `Some(throws)` when `e` is a task handle (`let t = Task { … }`).
    pub fn task_handle_throws(&self, e: &Expr) -> Option<bool> {
        let t = self.type_of(e)?;
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        if seg.name.name != "Task" || !self.task_free() {
            return None;
        }
        Some(!matches!(seg.generic_args.get(1).map(|t| &t.kind), Some(TypeKind::Path(s)) if s.len() == 1 && s[0].name.name == "Never"))
    }

    /// The Swift type of a task-related expression, for `type_of`.
    pub fn task_expr_type(&self, e: &Expr) -> Option<Type> {
        if !self.task_free() {
            return None;
        }
        match &e.kind {
            ExprKind::Call(c, args) if is_task_ctor(c) => {
                let c = match args.last().map(|a| &a.value.kind) {
                    Some(ExprKind::Closure(c)) => c,
                    _ => return None,
                };
                // the value's type, when the body is one expression (`Task { await work() }`) or
                // says it (`Task { () -> Int in … }`)
                let value = match (&c.ret, c.body.stmts.as_slice()) {
                    (Some(t), _) => Some(self.norm_ty(t)),
                    (None, [Stmt { kind: StmtKind::Expr(e), .. }]) => self.type_of(e),
                    _ => None,
                };
                Some(task_type(value, c.effects.throws.is_some() || body_throws(&c.body)))
            }
            // `task.value`: the body's type, when it is known
            ExprKind::Member(b, n) if n.name == "value" => {
                let t = self.type_of(b)?;
                let TypeKind::Path(segs) = &t.kind else { return None };
                match segs.as_slice() {
                    [seg] if seg.name.name == "Task" && !super::tyenv::is_infer(seg.generic_args.first()) => seg.generic_args.first().cloned(),
                    _ => None,
                }
            }
            ExprKind::Member(b, n) if n.name == "isCancelled" && (is_task_ident(b) || self.task_handle_throws(b).is_some()) => {
                Some(crate::index::named_type("Bool"))
            }
            _ => None,
        }
    }

    /// The `try` of a throwing task operation, when the enclosing `try` targets each call.
    fn task_try(&mut self, v: Box<r::Expr>, throws: bool, sp: rustc_span::Span) -> Box<r::Expr> {
        if throws && self.fns.last().is_some_and(|f| f.known_try > 0) { self.apply_try_inner(v, sp) } else { v }
    }

    /// `Task { … }` and the `Task` statics called as functions; `t.cancel()`.
    pub fn task_call(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        if !self.task_free() {
            return None;
        }
        if is_task_ctor(callee) {
            let Some(Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }) = args.last() else {
                self.err(callee.span, "`Task` takes its body as a trailing closure: `Task { … }`");
                return Some(self.rb.err_expr(sp));
            };
            let throws = c.effects.throws.is_some() || body_throws(&c.body);
            // a detached task does not inherit the task-local values, nor its context's actor
            let detached = matches!(callee.kind, ExprKind::Member(..));
            if detached {
                self.closure_isolation_hint = super::isolation::Isolation::Nonisolated;
            }
            // threaded mode: a task started in an actor's code, or in code isolated to a global
            // actor other than `MainActor`, runs its body on that actor's queue (`actor.rs`)
            // (`Task { @G in … }` runs on `G`, which its closure takes, `isolate_async_closure`)
            let on_queue = if detached || self.threads.is_none() || c.global_actor.is_some() { None } else { self.task_actor_queue(callee.span) };
            // it inherits the isolation to the actor `self` is, unless detached or `@G in`
            self.task_inherits_turn = match &on_queue {
                Some((instance, _)) => *instance,
                None => self.threads.is_none() && !detached && c.global_actor.is_none() && self.actor_self_isolated(),
            };
            let site = self.task_site(callee, args, c, detached);
            let fut = self.task_body(c, throws, sp);
            self.task_site_type(site, c);
            let fut = self.task_local_scope(fut, detached, sp);
            if let Some((_, actor)) = on_queue {
                let fut = self.rb.call_global(&["rustyswift_rt", "task", "isolated"], thin_vec![actor, fut], sp);
                return Some(self.spawn_call("Task", "spawn", fut, throws, sp));
            }
            let ctor = if detached {
                "detached"
            } else if self.threads.is_some() && self.task_inherits_actor() {
                // threaded mode: it runs on its creator's thread, as Swift runs it on the actor
                "spawn_local"
            } else {
                "spawn"
            };
            return Some(self.spawn_call("Task", ctor, fut, throws, sp));
        }
        if let ExprKind::Ident(id, g) = &callee.kind
            && g.is_empty()
            && matches!(id.name.as_str(), "withTaskGroup" | "withThrowingTaskGroup")
            && !self.ix.funcs.contains_key(&id.name)
        {
            return Some(self.with_group(id, args, sp));
        }
        let ExprKind::Member(base, name) = &callee.kind else { return None };
        if let Some(throws) = self.group_handle_throws(base) {
            return self.group_call(base, name, args, throws, sp);
        }
        if is_task_ident(base) {
            return match name.name.as_str() {
                "sleep" => {
                    let ns = self.sleep_nanoseconds(args, sp)?;
                    let c = self.rb.call_global(&["rustyswift_rt", "task", "sleep_ns"], thin_vec![ns], sp);
                    let c = self.awaited(c, true, sp);
                    Some(self.task_try(c, true, sp))
                }
                "yield" if args.is_empty() => {
                    let c = self.rb.call_global(&["rustyswift_rt", "task", "yield_now"], ThinVec::new(), sp);
                    Some(self.awaited(c, true, sp))
                }
                "checkCancellation" if args.is_empty() => {
                    let c = self.rb.call_global(&["rustyswift_rt", "task", "check_cancellation"], ThinVec::new(), sp);
                    Some(self.task_try(c, true, sp))
                }
                _ => None,
            };
        }
        if name.name == "cancel" && args.is_empty() && self.task_handle_throws(base).is_some() {
            let b = self.expr(base);
            return Some(self.rb.method(b, "cancel", self.sp(name.span), ThinVec::new(), sp));
        }
        None
    }

    /// `Task.sleep(nanoseconds: n)`, `Task.sleep(for: .milliseconds(n))`: the duration in
    /// nanoseconds, as a `u64`.
    fn sleep_nanoseconds(&mut self, args: &[Arg], sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        let [arg] = args else { return None };
        let (value, scale): (&Expr, u64) = match (arg.label.as_ref().map(|l| l.name.as_str()), &arg.value.kind) {
            (Some("nanoseconds"), _) => (&arg.value, 1),
            (Some("for"), ExprKind::Call(c, inner)) if inner.len() == 1 && inner[0].label.is_none() => match &c.kind {
                ExprKind::ImplicitMember(unit) => match unit.name.as_str() {
                    "nanoseconds" => (&inner[0].value, 1),
                    "microseconds" => (&inner[0].value, 1_000),
                    "milliseconds" => (&inner[0].value, 1_000_000),
                    "seconds" => (&inner[0].value, 1_000_000_000),
                    _ => return None,
                },
                _ => return None,
            },
            _ => {
                self.err(arg.value.span, "`Task.sleep` takes `nanoseconds:` or `for: .milliseconds(n)` (`.seconds`, `.microseconds`, `.nanoseconds`)");
                return Some(self.rb.err_expr(sp));
            }
        };
        let v = self.expr_with(value, Some(&crate::index::named_type("Int")));
        let u64t = self.rb.ty_name("u64", sp);
        let v = self.rb.cast(self.rb.paren(v, sp), u64t, sp);
        Some(if scale == 1 {
            v
        } else {
            let k = self.rb.int(&scale.to_string(), Some("u64"), sp);
            self.rb.binary(r::BinOpKind::Mul, sp, v, k, sp)
        })
    }

    /// `Task.isCancelled`, `t.value`, `t.isCancelled`.
    pub fn task_member(&mut self, base: &Expr, name: &Ident, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        if !self.task_free() {
            return None;
        }
        if is_task_ident(base) {
            return match name.name.as_str() {
                "isCancelled" => Some(self.rb.call_global(&["rustyswift_rt", "task", "is_cancelled"], ThinVec::new(), sp)),
                _ => None,
            };
        }
        if self.group_handle_throws(base).is_some() && matches!(name.name.as_str(), "isEmpty" | "isCancelled") {
            if let Some(child) = self.group_child_type(base) {
                self.check_group_child(&child, &[name.span], None);
            }
            let b = self.expr(base);
            return Some(self.rb.method(b, &name.name, self.sp(name.span), ThinVec::new(), sp));
        }
        let throws = self.task_handle_throws(base)?;
        let nsp = self.sp(name.span);
        match name.name.as_str() {
            "value" => {
                let b = self.expr(base);
                let c = self.rb.method(b, if throws { "try_value" } else { "value" }, nsp, ThinVec::new(), sp);
                let c = self.awaited(c, true, sp);
                Some(self.task_try(c, throws, sp))
            }
            "isCancelled" => {
                let b = self.expr(base);
                Some(self.rb.method(b, "isCancelled", nsp, ThinVec::new(), sp))
            }
            _ => None,
        }
    }

    /// The outer variables a closure body names as `copy x` (and, for a task body, the shared
    /// async closure parameters it calls): a closure that owns its captures gets its own copy of
    /// each, made when it is created (see `clone_captures`).
    pub(super) fn copied_captures(&self, c: &Closure, task: bool) -> Vec<Ident> {
        let outer: crate::fx::HashSet<String> = self.fns.last().map(|f| f.locals.clone()).unwrap_or_default();
        let mut own: Vec<String> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
        declared_names(&c.body, &mut own);
        let mut copied: Vec<Ident> = vec![];
        let shared_fns = if task { self.fns.last().map(|f| f.shared_async_fns.clone()).unwrap_or_default() } else { Default::default() };
        super::class::walk_block(&c.body, &mut |e| {
            if let ExprKind::Ownership(OwnershipOp::Copy, x) = &e.kind
                && let ExprKind::Ident(id, g) = &x.kind
                && g.is_empty()
                && outer.contains(&id.name)
                && !own.contains(&id.name)
                && !copied.iter().any(|c| c.name == id.name)
            {
                copied.push(id.clone());
            }
            // a shared async closure parameter is a reference (Swift closures are): the task
            // holds its own
            // (and so is a stored async closure, an `Rc`, `ty.rs`)
            if let ExprKind::Ident(id, g) = &e.kind
                && g.is_empty()
                && (shared_fns.contains(&id.name)
                    || task && self.fns.last().is_some_and(|f| f.task_nested_fns.contains(&id.name))
                    || task && outer.contains(&id.name) && self.fns.last().and_then(|f| f.vars.get(&id.name)).is_some_and(|t| self.is_async_fn_type(t)))
                && !own.contains(&id.name)
                && !copied.iter().any(|c| c.name == id.name)
            {
                copied.push(id.clone());
            }
            true
        });
        copied
    }

    /// `let x = x.clone();` for each of `copied_captures`, to go before the closure.
    pub(super) fn clone_captures(&mut self, copied: &[Ident]) -> ThinVec<r::Stmt> {
        let mut pre = ThinVec::new();
        for id in copied {
            let isp = self.sp(id.span);
            let v = self.expr(&Expr { kind: ExprKind::Ident(id.clone(), vec![]), span: id.span });
            let r = self.rb.addr_of(false, v, isp);
            let cl = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], isp);
            pre.push(self.rb.local(self.rb.pat_ident(&id.name, false, isp), None, Some(cl), None, isp));
        }
        pre
    }

    /// A task body as an `async move { … }` block. Mutating a captured variable is an error, as
    /// in Swift 6: the task has its own copy.
    fn task_body(&mut self, c: &Closure, throws: bool, sp: rustc_span::Span) -> Box<r::Expr> {
        if c.params.as_ref().is_some_and(|p| !p.is_empty()) {
            self.err(c.body.span, "a task body takes no parameters");
        }
        self.reject_captured_mutation(c);
        // `copy x` in the body: the task gets its own copy, made when the task starts, and the
        // enclosing scope keeps `x` (`{ let x = x.clone(); async move { … } }`)
        let copied = self.copied_captures(c, true);
        let mut pre = self.clone_captures(&copied);
        let saved: Vec<(String, bool)> = copied.iter().map(|id| (id.name.clone(), self.fns.last().is_some_and(|f| f.deref_names.contains(&id.name)))).collect();
        for (n, _) in &saved {
            // the copy is a plain local, even when `x` is an `inout`/`borrowing` parameter
            self.fcx().deref_names.remove(n);
        }
        self.closure_async = true;
        self.closure_force_throws = throws;
        // threaded mode: only a `Task { }` in an actor's code holds the actor's turn (`actor.rs`)
        self.closure_actor_turn = Some(std::mem::take(&mut self.task_inherits_turn));
        self.capture_precopied = copied.iter().map(|id| id.name.clone()).collect();
        let clo = self.closure(c, None, false, sp);
        for (n, was) in saved {
            if was {
                self.fcx().deref_names.insert(n);
            }
        }
        let fut = self.to_async_block(clo, sp);
        if pre.is_empty() {
            return fut;
        }
        pre.push(self.rb.tail(fut));
        self.rb.block_expr(self.rb.block(pre, sp), None)
    }

    fn reject_captured_mutation(&mut self, c: &Closure) {
        let outer: crate::fx::HashSet<String> = self.fns.last().map(|f| f.locals.clone()).unwrap_or_default();
        let mut own: Vec<String> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
        declared_names(&c.body, &mut own);
        let mut bad: Vec<(String, Span)> = vec![];
        super::class::walk_block(&c.body, &mut |e| {
            let target = match &e.kind {
                ExprKind::Assign(_, l, _) => Some(l),
                ExprKind::InOut(l) => Some(l),
                _ => None,
            };
            if let Some(l) = target
                && let Some(root) = super::expr::place_root_of(l)
                && !self.place_through_reference(l)
                && outer.contains(&root)
                && !own.contains(&root)
                && !bad.iter().any(|(n, _)| *n == root)
            {
                bad.push((root, l.span));
            }
            true
        });
        for (n, span) in bad {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(span, format!("mutation of captured var '{n}' in concurrently-executing code"))
                    .with_note("the task works on its own copy; return the new value from the task and read it with `await task.value`"),
            );
        }
    }

    /// Does assigning to the place `l` go through a class reference (`obj.count`, `s.obj.count`,
    /// `objs[0].count`)? Then it changes the object, which the task shares, not the captured
    /// variable, and Swift allows it.
    fn place_through_reference(&self, l: &Expr) -> bool {
        match &l.kind {
            ExprKind::Member(b, _) | ExprKind::Subscript(b, _) => {
                self.type_of(b).is_some_and(|t| self.is_class_ref(&t)) || self.place_through_reference(b)
            }
            ExprKind::Paren(b) | ExprKind::ForceUnwrap(b) => self.place_through_reference(b),
            _ => false,
        }
    }

    /// The closure the lowering built (`move || body`, maybe inside `{ let x = …; move || body }`)
    /// as an async block.
    fn to_async_block(&mut self, e: Box<r::Expr>, sp: rustc_span::Span) -> Box<r::Expr> {
        let e = *e;
        match e.kind {
            r::ExprKind::Closure(c) => {
                let body = self.rb.block_of_expr(c.body);
                self.rb.async_block(body, true, sp)
            }
            r::ExprKind::Block(mut b, label) => {
                if let Some(last) = b.stmts.pop() {
                    let tail = match last.kind {
                        r::StmtKind::Expr(x) => self.to_async_block(x, sp),
                        other => {
                            b.stmts.push(r::Stmt { kind: other, ..last });
                            return self.rb.block_expr(b, label.map(|l| l.ident.as_str().to_string()).as_deref());
                        }
                    };
                    b.stmts.push(self.rb.tail(tail));
                }
                self.rb.expr(r::ExprKind::Block(b, label), sp)
            }
            kind => self.rb.expr(kind, sp),
        }
    }

    /// Does a `Task { }` here inherit an actor's isolation: in top-level code, in code isolated
    /// to a global actor (`@MainActor`), or in an actor's method? In threaded mode such a task
    /// stays on the thread that creates it (`Task::spawn_local`): the main thread for top-level
    /// code, whose global variables live there, and the actor's thread for an actor, which is
    /// not `Send` until stage 4 (docs/design/proposals/multithreaded-concurrency.md §8). Top-level
    /// code counts as the main actor's even when it does not await (Swift 6 isolates top-level
    /// variables to the main actor).
    fn task_inherits_actor(&self) -> bool {
        if self.fns.iter().any(|f| f.top_level) || self.context_isolation().is_some() {
            return true;
        }
        let nonisolated = self.fns.iter().rev().find_map(|f| match f.isolation {
            super::isolation::Isolation::Nonisolated => Some(true),
            super::isolation::Isolation::Actor(_) => Some(false),
            super::isolation::Isolation::Inherit => None,
        });
        nonisolated != Some(true) && self.self_types.last().is_some_and(|t| self.actors.contains(t))
    }

    /// Record a `Task { }` / `Task.detached { }` for region isolation's checks (`region.rs`);
    /// a body that returns a value is watched for its type (`task_site_type`).
    fn task_site(&mut self, callee: &Expr, args: &[Arg], c: &Closure, detached: bool) -> Option<usize> {
        let at = match &callee.kind {
            ExprKind::Member(_, n) => n.span,
            _ => callee.span,
        };
        let kind = if detached { super::region::SpawnKind::Detached } else { super::region::SpawnKind::Task };
        let closure_span = args.last().map_or(callee.span, |a| a.value.span);
        let site = self.record_spawn(kind, at, closure_span, c)?;
        // the value of a one-expression body, typed here, where its names are the context's
        let value = match (&c.ret, c.body.stmts.as_slice()) {
            (Some(t), _) => Some(self.norm_ty(t)),
            (None, [Stmt { kind: StmtKind::Expr(e), .. }]) => {
                // (`c?.f()` has the type `()?`)
                let void = || {
                    let v = crate::index::named_type("()");
                    if optional_chained(e) { Type { kind: TypeKind::Optional(Box::new(v)), span: e.span } } else { v }
                };
                // (a call of a local closure the lowering could not type is `_`)
                let known = self.type_of(e).filter(|t| !(matches!(t.kind, TypeKind::Infer) && self.is_void_expr(e)));
                Some(known.or_else(|| self.is_void_expr(e).then(void)).unwrap_or_else(super::tyenv::infer_ty))
            }
            _ => None,
        };
        self.spawn_sites[site].ty = value.map(|t| super::globals::type_source(&t));
        let depth = self.fns.len() + 1;
        self.region_ret.push((depth, None));
        Some(site)
    }

    /// Does `e` have no value: an assignment, or a call of a function or method that returns
    /// nothing (which `type_of` does not type)?
    pub(super) fn is_void_expr(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Try(_, b) | ExprKind::Await(b) | ExprKind::Paren(b) => self.is_void_expr(b),
            ExprKind::Assign(..) => true,
            ExprKind::Call(callee, args) => match &callee.kind {
                ExprKind::Member(b, m) => {
                    let owner = match &b.kind {
                        ExprKind::SelfValue => self.self_type_name().map(|n| crate::index::named_type(&n)),
                        _ => self.type_of(b),
                    };
                    let Some(owner) = owner else { return false };
                    match self.recv_of(&owner) {
                        super::tyenv::Recv::Crate(n) | super::tyenv::Recv::Builtin(n) => self.method_on(&n, &m.name, args).is_some_and(|f| f.ret.is_none()),
                        super::tyenv::Recv::Unknown => false,
                    }
                }
                ExprKind::Ident(id, _) if matches!(id.name.as_str(), "print" | "debugPrint") => true,
                // a nested function or local closure that returns nothing
                ExprKind::Ident(id, _) if self.fns.iter().any(|f| f.local_void_fns.contains(&id.name)) => true,
                ExprKind::Ident(id, _) => {
                    if self.implicit_member(&id.name).is_some()
                        && let Some(n) = self.self_type_name()
                    {
                        return self.method_on(&n, &id.name, args).is_some_and(|f| f.ret.is_none());
                    }
                    let mut fs = self.ix.funcs.values().filter(|f| f.base == id.name).peekable();
                    fs.peek().is_some() && fs.all(|f| f.ret.is_none())
                }
                _ => false,
            },
            _ => false,
        }
    }

    /// The type of a recorded task's closure, once its body is lowered.
    fn task_site_type(&mut self, site: Option<usize>, c: &Closure) {
        let Some(i) = site else { return };
        let returned = self.region_ret.pop().and_then(|(_, t)| t);
        let value = match self.spawn_sites[i].ty.take() {
            Some(t) => Some(t),
            None if returns_value(&c.body.stmts) => returned.map(|t| super::globals::type_source(&t)),
            None => Some("()".into()),
        };
        // (a value of a type rustc infers, `_`, is not one swiftc would name)
        let value = value.filter(|v| !v.contains('_')).map(|v| if v == "Void" { "()".to_string() } else if v == "Void?" { "()?".to_string() } else { v });
        let throws = c.effects.throws.is_some() || body_throws(&c.body);
        self.set_spawn_type(Some(i), throws, value);
    }

    /// `::rustyswift_rt::task::<ty>::<f>(fut)`, with the error type spelled for a throwing body.
    fn spawn_call(&mut self, ty: &str, f: &str, fut: Box<r::Expr>, throws: bool, sp: rustc_span::Span) -> Box<r::Expr> {
        let args = if throws {
            let infer = self.rb.ty_infer(sp);
            let res = self.result_ty(infer, &Effects { is_async: false, throws: Some(None), rethrows: false, global_actor: None, sendable: false }, sp);
            Some(thin_vec![res])
        } else {
            None
        };
        let segs = thin_vec![
            r::PathSegment::path_root(sp),
            self.rb.segment("rustyswift_rt", sp, None),
            self.rb.segment("task", sp, None),
            self.rb.segment(ty, sp, args),
            self.rb.segment(f, sp, None),
        ];
        let p = self.rb.path_from_segments(segs, sp);
        self.rb.call(self.rb.expr_path(p), thin_vec![fut], sp)
    }

    /// `async let x = e`: `let x = AsyncLet::spawn(async move { e })`; a later use of `x` awaits
    /// the child's value.
    pub fn async_let(&mut self, item: &Item, v: &VarDecl, out: &mut ThinVec<r::Stmt>) {
        let sp = self.sp(item.span);
        let (PatternKind::Ident(id), true, Some(init)) = (&v.pattern.kind, v.is_let, v.init.as_ref()) else {
            self.err(item.span, "`async let` needs a name and a value: `async let x = f()`");
            return;
        };
        if !self.fns.last().is_some_and(|f| f.is_async) {
            self.err(item.span, "'async let' in a function that does not support concurrency");
        }
        // the initializer is in a throwing context of its own: its error surfaces at `try await x`
        let throws = !matches!(init.kind, ExprKind::Try(..)) && super::expr::contains_known_throwing_pub(init, self)
            || matches!(init.kind, ExprKind::Try(TryKind::Plain, _));
        // `async let x = f()` awaits `f()` inside the child, and `try` covers it (`try await f()`)
        let (tried, inner) = match &init.kind {
            ExprKind::Try(TryKind::Plain, i) => (true, (**i).clone()),
            _ => (false, init.clone()),
        };
        let inner = if matches!(inner.kind, ExprKind::Await(_)) || !self.has_async_call(&inner) {
            inner
        } else {
            Expr { kind: ExprKind::Await(Box::new(inner)), span: init.span }
        };
        let body_expr = if throws || tried { Expr { kind: ExprKind::Try(TryKind::Plain, Box::new(inner)), span: init.span } } else { inner };
        let c = Closure {
            key_path: None,
            global_actor: None,
            sendable: false,
            captures: vec![],
            params: None,
            effects: Effects::default(),
            ret: None,
            body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(body_expr), span: init.span }], span: init.span },
        };
        let var_ty = self.type_of(init);
        self.record_async_let(&id.name, init, &c);
        self.async_let_closure = true;
        let fut = self.task_body(&c, throws, sp);
        self.async_let_closure = false;
        let fut = self.task_local_scope(fut, false, sp);
        let spawn = self.spawn_call("AsyncLet", "spawn", fut, throws, sp);
        self.unshadow(&v.pattern);
        self.bind_pattern(&v.pattern, var_ty.as_ref());
        self.fcx().async_lets.insert(id.name.clone(), throws);
        out.push(self.rb.local(self.rb.pat_ident(&id.name, false, self.sp(id.span)), None, Some(spawn), None, sp));
    }

    /// A use of an `async let` name: the child's value, awaited.
    pub fn async_let_use(&mut self, id: &Ident, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        let throws = *self.fns.last()?.async_lets.get(&id.name)?;
        let v = self.rb.expr_ident(&id.name, sp);
        let c = self.rb.method(v, if throws { "try_value" } else { "value" }, sp, ThinVec::new(), sp);
        let c = self.awaited(c, true, sp);
        Some(self.task_try(c, throws, sp))
    }

    /// Does `e` call a known `async` function (outside closures it may contain)?
    fn has_async_call(&self, e: &Expr) -> bool {
        !super::class::walk_expr(e, &mut |x| match &x.kind {
            // an overload by parameter type: the chosen function (#317)
            ExprKind::Call(c, args)
                if let Some(Ok(call)) = self.resolve_overload(c, args, x.span, None)
                    && let ExprKind::Call(rc, _) = &call.kind
                    && !std::ptr::eq(&**rc, &**c) =>
            {
                !self.has_async_call(&Expr { kind: ExprKind::Call(rc.clone(), vec![]), span: x.span })
            }
            // a stored async closure (`async let a = op()`)
            ExprKind::Call(c, _) if self.type_of(c).is_some_and(|t| self.is_async_fn_type(&t)) => false,
            ExprKind::Call(c, args) => !match &c.kind {
                ExprKind::Ident(id, _) => self.ix.candidates(&id.name, false).iter().any(|f| f.is_async),
                ExprKind::Member(b, n) if is_task_ident(b) => matches!(n.name.as_str(), "sleep" | "yield"),
                // an actor's method called from outside the actor (`async let a = c.add(1)`, #317)
                // (or of `self`'s: the child is not isolated to it)
                ExprKind::Member(b, n) if let Some(a) = self.child_actor(b) => !self.actor_free.contains(&(a, n.name.clone())),
                ExprKind::Member(_, n) => {
                    let _ = args;
                    self.ix.candidates(&n.name, true).iter().any(|f| f.is_async)
                }
                _ => false,
            },
            ExprKind::Ident(id, _) => !self.fns.last().is_some_and(|f| f.async_lets.contains_key(&id.name)),
            ExprKind::Member(b, n) if n.name == "value" => self.task_handle_throws(b).is_none(),
            // an actor's property read from outside it (`async let n = self.count`)
            ExprKind::Member(b, n) if let Some(a) = self.child_actor(b) => self.actor_free.contains(&(a, n.name.clone())),
            _ => true,
        })
    }

    /// The actor type of `b` as seen from a child task (`async let`): an actor other than
    /// `self`, or `self` (the child is not isolated to it).
    fn child_actor(&self, b: &Expr) -> Option<String> {
        match &b.kind {
            ExprKind::SelfValue => self.self_types.last().filter(|t| self.actors.contains(*t) && !self.fns.iter().any(|f| f.is_static)).cloned(),
            _ => self.outside_actor(b),
        }
    }

    // ───────────────────────────────────────────── task groups

    /// `Some(throws)` when `e` is a task group handle (the `group` of `withTaskGroup`).
    pub fn group_handle_throws(&self, e: &Expr) -> Option<bool> {
        if !self.task_free() {
            return None;
        }
        let t = self.type_of(e)?;
        let TypeKind::Path(segs) = &t.kind else { return None };
        match segs.as_slice() {
            [seg] if seg.name.name == "TaskGroup" && !self.ix.types.contains("TaskGroup") => Some(false),
            [seg] if seg.name.name == "ThrowingTaskGroup" && !self.ix.types.contains("ThrowingTaskGroup") => Some(true),
            _ => None,
        }
    }

    /// The child type of a task group handle (`TaskGroup<R>`), when known.
    /// (Or, when only the enclosing `withTaskGroup` knows it, the one it reported.)
    fn group_child_type(&self, e: &Expr) -> Option<Type> {
        let known = self.type_of(e).and_then(|t| match &t.kind {
            TypeKind::Path(segs) => segs.last()?.generic_args.first().filter(|a| !matches!(a.kind, TypeKind::Infer)).cloned(),
            _ => None,
        });
        known.or_else(|| self.group_children.last().cloned().flatten())
    }

    /// `withTaskGroup(of: T.self) { group in … }` →
    /// `with_task_group(move |group: TaskGroup<T>| async move { … }).await`
    fn with_group(&mut self, id: &Ident, args: &[Arg], sp: rustc_span::Span) -> Box<r::Expr> {
        let throws = id.name == "withThrowingTaskGroup";
        let Some(Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }) = args.last() else {
            self.err(id.span, format!("`{}` takes its body as a trailing closure", id.name));
            return self.rb.err_expr(sp);
        };
        // (a throwing group whose body catches every error does not throw: `rethrows`)
        let rethrows = throws && body_throws(&c.body);
        // the child result type, from `of: T.self`
        let elem = args.iter().find(|a| a.label.as_ref().is_some_and(|l| l.name == "of")).and_then(|a| match &a.value.kind {
            ExprKind::Member(b, n) if n.name == "self" => super::expr::type_of_type_expr(b),
            _ => None,
        });
        // (`of: (Int, R).self`: a tuple, for the check only)
        let checked = elem.clone().or_else(|| {
            args.iter().find(|a| a.label.as_ref().is_some_and(|l| l.name == "of")).and_then(|a| match &a.value.kind {
                ExprKind::Member(b, n) if n.name == "self" => match &b.kind {
                    ExprKind::Tuple(es) if es.iter().all(|e| e.label.is_none()) => {
                        let ts = es.iter().map(|e| super::expr::type_of_type_expr(&e.value)).collect::<Option<Vec<_>>>()?;
                        let n = ts.len();
                        Some(Type { kind: TypeKind::Tuple(ts, vec![None; n]), span: b.span })
                    }
                    _ => None,
                },
                _ => None,
            })
        });
        let reported = checked.as_ref().is_some_and(|t| {
            let lo = args.last().map_or(id.span.lo, |a| a.value.span.lo);
            self.check_group_child(t, &[id.span], Some(Span { lo, hi: lo + 1 }))
        });
        self.group_children.push(checked.filter(|_| reported));
        let group_name = if throws { "ThrowingTaskGroup" } else { "TaskGroup" };
        let seg = |n: &str, g: Vec<Type>| PathSegment { name: Ident { name: n.into(), span: Span::DUMMY }, generic_args: g };
        let group_ty = Type { kind: TypeKind::Path(vec![seg(group_name, vec![elem.clone().unwrap_or_else(super::tyenv::infer_ty)])]), span: Span::DUMMY };
        if c.params.as_ref().is_none_or(|p| p.len() != 1) {
            self.err(c.body.span, "a task group's body takes the group: `{ group in … }`");
            return self.rb.err_expr(sp);
        }
        // the body runs in place (not concurrently): it may mutate what it captures
        self.closure_scoped_async = true;
        self.closure_force_throws = throws;
        self.closure_param_hint = vec![Some(group_ty)];
        let clo = self.closure(c, None, false, sp);
        self.group_children.pop();
        // the group parameter's Rust type: `TaskGroup<T>` / `ThrowingTaskGroup<T, Box<dyn Error>>`
        let el = match &elem {
            Some(t) => self.ty(t, super::ty::TyPos::Other),
            None => self.rb.ty_infer(sp),
        };
        let mut gargs = thin_vec![el];
        if throws {
            gargs.push(self.any_error_ty(sp));
        }
        let gty = self.rb.ty_global_generic(&["rustyswift_rt", "task", group_name], gargs, sp);
        let body = self.to_async_closure(clo, gty, sp);
        let f = if throws { "with_throwing_task_group" } else { "with_task_group" };
        let c = self.rb.call_global(&["rustyswift_rt", "task", f], thin_vec![body], sp);
        let c = self.awaited(c, true, sp);
        if throws && !rethrows {
            let msg = self.rb.str_lit("a task group body that catches its errors failed", sp);
            return self.rb.method(c, "expect", sp, thin_vec![msg], sp);
        }
        self.task_try(c, throws, sp)
    }

    /// `|g| body` (maybe inside `{ let x = …; … }`) → `async |g: ty| body`: an async closure
    /// that borrows its captures, since the group awaits it in place
    fn to_async_closure(&mut self, e: Box<r::Expr>, param_ty: Box<r::Ty>, sp: rustc_span::Span) -> Box<r::Expr> {
        let mut e = e;
        match &mut e.kind {
            r::ExprKind::Closure(c) => {
                c.coroutine_marker = Some(r::CoroutineMarker::new(r::CoroutineKind::Async, sp));
                if let Some(p) = c.fn_decl.inputs.first_mut() {
                    p.ty = param_ty;
                }
                e
            }
            r::ExprKind::Block(b, _) => {
                if let Some(r::Stmt { kind: r::StmtKind::Expr(x), .. }) = b.stmts.last_mut() {
                    let inner = std::mem::replace(x, self.rb.unit(sp));
                    *x = self.to_async_closure(inner, param_ty, sp);
                }
                e
            }
            _ => e,
        }
    }

    /// `group.addTask { … }`, `group.next()`, `group.waitForAll()`, `group.cancelAll()`
    fn group_call(&mut self, base: &Expr, name: &Ident, args: &[Arg], throws: bool, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        let nsp = self.sp(name.span);
        // (not the `next()` a `for await` over the group calls, `for_await_loop`: reported there)
        if matches!(name.name.as_str(), "addTask" | "next" | "waitForAll" | "cancelAll")
            && name.span != base.span
            && let Some(child) = self.group_child_type(base)
        {
            self.check_group_child(&child, &[name.span], None);
        }
        match name.name.as_str() {
            "addTask" => {
                let Some(Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }) = args.last() else {
                    self.err(name.span, "`addTask` takes the child's body as a trailing closure");
                    return Some(self.rb.err_expr(sp));
                };
                // a group of `Void` children: a one-expression body's value is discarded
                // (`group.addTask { continuation.yield(i) }`)
                let void_children = self.type_of(base).is_some_and(|t| match &t.kind {
                    TypeKind::Path(segs) => segs.last().and_then(|s| s.generic_args.first()).is_some_and(|a| super::item::is_void(Some(a))),
                    _ => false,
                });
                self.closure_void_ret = void_children;
                let closure_span = args.last().map_or(name.span, |a| a.value.span);
                let site = self.record_spawn(super::region::SpawnKind::AddTask, name.span, closure_span, c);
                if site.is_some() {
                    // the closure's type: the group's child type
                    let child = self.type_of(base).and_then(|t| match &t.kind {
                        TypeKind::Path(segs) => segs.last().and_then(|s| s.generic_args.first()).filter(|a| !matches!(a.kind, TypeKind::Infer)).map(super::globals::type_source),
                        _ => None,
                    });
                    self.set_spawn_type(site, c.effects.throws.is_some() || body_throws(&c.body), child);
                }
                let fut = self.task_body(c, throws, sp);
                self.closure_void_ret = false;
                let fut = self.task_local_scope(fut, false, sp);
                let b = self.expr(base);
                Some(self.rb.method(b, "addTask", nsp, thin_vec![fut], sp))
            }
            "next" | "waitForAll" if args.is_empty() => {
                let b = self.expr(base);
                let c = self.rb.method(b, &name.name, nsp, ThinVec::new(), sp);
                let c = self.awaited(c, true, sp);
                Some(self.task_try(c, throws, sp))
            }
            "cancelAll" if args.is_empty() => {
                let b = self.expr(base);
                Some(self.rb.method(b, "cancelAll", nsp, ThinVec::new(), sp))
            }
            // a group is an `AsyncSequence`: its consuming algorithms run over the remaining
            // results, read in completion order (`await group.reduce(into: []) { … }`)
            "reduce" | "contains" | "allSatisfy" | "first" | "min" | "max" if !args.is_empty() || matches!(name.name.as_str(), "contains" | "min" | "max") => {
                let b = self.expr(base);
                let c = self.rb.method(b, "ts_collect", nsp, ThinVec::new(), sp);
                let c = self.awaited(c, true, sp);
                let c = self.task_try(c, throws, sp);
                let elems = self.group_child_type(base).map(|t| Type { kind: TypeKind::Array(Box::new(t)), span: Span::DUMMY });
                let mut st = ThinVec::new();
                let all = self.hoist_value(c, elems, &mut st, base.span);
                let call = Expr { kind: ExprKind::Call(Box::new(Expr { kind: ExprKind::Member(Box::new(all), name.clone()), span: name.span }), args.to_vec()), span: name.span };
                let v = self.expr(&call);
                st.push(self.rb.tail(v));
                Some(self.rb.block_expr(self.rb.block(st, sp), None))
            }
            _ => {
                self.err(name.span, format!("`{}` is not supported on a task group (rustyswift has `addTask`, `next`, `waitForAll`, `cancelAll`, `isEmpty`, `isCancelled`, and `reduce`, `contains`, `allSatisfy`, `first(where:)`, `min`, `max`)", name.name));
                Some(self.rb.err_expr(sp))
            }
        }
    }

    /// `for [try] await x in seq { body }` over an `AsyncSequence` (a user conformance, an
    /// `AsyncStream`), checked by shape as Swift does:
    /// `do { var __it = seq.makeAsyncIterator(); while let x = [try] await __it.next() { body } }`
    #[allow(clippy::too_many_arguments)]
    fn for_await_sequence(&mut self, label: &Option<Ident>, pattern: &Pattern, tried: bool, inner: &Expr, where_clause: Option<&Expr>, body: &Block, seq_span: Span, span: Span) -> Stmt {
        // a value rustyswift knows is not an async sequence (`for await x in [1, 2]`)
        if let Some(t) = self.type_of(inner) {
            let t = self.norm_cow(&t);
            // a generic `S: AsyncSequence` (or `some AsyncSequence`): its iterator may throw, so
            // Swift 5 requires `for try await`
            let generic = match &t.kind {
                TypeKind::Path(segs) if segs.len() == 1 && self.is_generic_name(&segs[0].name.name) => {
                    Some(self.generic_protocols(&segs[0].name.name).iter().any(|p| p == "AsyncSequence"))
                }
                TypeKind::Some(ps) | TypeKind::Any(ps) => Some(ps.iter().any(|p| crate::index::type_head_name(p).as_deref() == Some("AsyncSequence"))),
                _ => None,
            };
            if generic == Some(true) && !tried {
                self.err(
                    inner.span,
                    "call can throw, but it is not marked with 'try' and the error is not handled; the iterator of a generic `AsyncSequence` may throw: use `for try await`",
                );
                return Stmt { kind: StmtKind::Expr(Expr { kind: ExprKind::Error, span }), span };
            }
            let ok = generic == Some(true)
                || self.stream_part(&t).is_some_and(|(p, _, _)| p == super::stream::StreamPart::Stream)
                || crate::index::type_head_name(&t).is_some_and(|n| self.ix.is_local_type(&n) && self.method_on(&n, "makeAsyncIterator", &[]).is_some());
            if !ok {
                self.err(
                    inner.span,
                    format!("for-await-in loop requires `{}` to conform to `AsyncSequence` (a type with `makeAsyncIterator()`)", super::globals::type_source(&t)),
                );
                return Stmt { kind: StmtKind::Expr(Expr { kind: ExprKind::Error, span }), span };
            }
        }
        let it_name = self.gensym("it");
        let isp = inner.span;
        let ident = |n: &str| Ident { name: n.to_string(), span: isp };
        let make = Expr { kind: ExprKind::Member(Box::new(inner.clone()), ident("makeAsyncIterator")), span: isp };
        let make = Expr { kind: ExprKind::Call(Box::new(make), vec![]), span: isp };
        let decl = Item {
            attrs: vec![],
            vis: Visibility::Default,
            mods: Modifiers::default(),
            kind: ItemKind::Var(VarDecl {
                is_let: false,
                pattern: Pattern { kind: PatternKind::Ident(ident(&it_name)), span: isp },
                ty: None,
                init: Some(make),
                getter: None,
                setter: None,
                will_set: None,
                did_set: None,
                settable: false,
            }),
            span: isp,
        };
        let it = Expr { kind: ExprKind::Ident(ident(&it_name), vec![]), span: isp };
        let w = self.for_await_loop(label, pattern, tried, &it, where_clause, body, seq_span, span);
        let stmts = vec![Stmt { kind: StmtKind::Item(Box::new(decl)), span: isp }, w];
        Stmt { kind: StmtKind::Do { body: Block { stmts, span }, catches: vec![] }, span }
    }

    /// `while let x = [try] await it.next() { body }`, with `where w` as a `guard … else { continue }`
    #[allow(clippy::too_many_arguments)]
    fn for_await_loop(&mut self, label: &Option<Ident>, pattern: &Pattern, tried: bool, it: &Expr, where_clause: Option<&Expr>, body: &Block, seq_span: Span, span: Span) -> Stmt {
        let mut body = body.clone();
        if let Some(w) = where_clause {
            let cont = Stmt { kind: StmtKind::Continue(None), span: w.span };
            let guard = Stmt { kind: StmtKind::Guard { conds: vec![Condition::Expr(w.clone())], else_block: Block { stmts: vec![cont], span: w.span } }, span: w.span };
            body.stmts.insert(0, guard);
        }
        let next = Expr { kind: ExprKind::Member(Box::new(it.clone()), Ident { name: "next".into(), span: it.span }), span: it.span };
        let call = Expr { kind: ExprKind::Call(Box::new(next), vec![]), span: it.span };
        let awaited = Expr { kind: ExprKind::Await(Box::new(call)), span: seq_span };
        let init = if tried { Expr { kind: ExprKind::Try(TryKind::Plain, Box::new(awaited)), span: seq_span } } else { awaited };
        let cond = Condition::OptionalBinding { is_let: true, pattern: pattern.clone(), ty: None, init: Some(init), span: seq_span };
        Stmt { kind: StmtKind::While { label: label.clone(), conds: vec![cond], body }, span }
    }

    /// `for await v in group { … }` / `for try await v in group { … }` as
    /// `while let v = [try] await group.next() { … }`; `None` when `seq` is not `await …`.
    pub fn for_await(&mut self, label: &Option<Ident>, pattern: &Pattern, seq: &Expr, where_clause: Option<&Expr>, body: &Block, span: Span) -> Option<Stmt> {
        let (tried, inner) = match &seq.kind {
            ExprKind::Await(i) => (false, i),
            ExprKind::Try(TryKind::Plain, x) => match &x.kind {
                ExprKind::Await(i) => (true, i),
                _ => return None,
            },
            _ => return None,
        };
        match self.group_handle_throws(inner) {
            Some(throws) if throws && !tried => {
                self.err(seq.span, "a throwing task group's results are read with `for try await`");
            }
            Some(_) => {
                if let Some(child) = self.group_child_type(inner) {
                    // (twice, as Swift reports it; the spans differ so that the emitter does
                    // not take the second for a duplicate)
                    let at = Span { lo: span.lo, hi: span.lo + 3 };
                    self.check_group_child(&child, &[at, Span { hi: span.lo + 1, ..at }], None);
                }
            }
            None => return Some(self.for_await_sequence(label, pattern, tried, inner, where_clause, body, seq.span, span)),
        }
        Some(self.for_await_loop(label, pattern, tried, inner, where_clause, body, seq.span, span))
    }
}
