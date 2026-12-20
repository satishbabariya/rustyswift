//! Actors (`docs/DESIGN.md`, "Concurrency"). An `actor` is lowered exactly like a class: with
//! one thread and an executor that switches tasks only at an `await`, the code between two
//! suspension points already runs exclusively, and an actor is re-entrant at each `await`, as
//! in Swift. What the lowering adds is Swift's isolation checking, at compile time: from
//! outside the actor (a receiver other than `self`), its mutable state and its methods are
//! reached only with `await`, and its properties are never mutated.
//!
//! `let` properties and `nonisolated` members are reachable without `await`. `@MainActor` is
//! accepted and has no effect (everything runs on the main thread); `MainActor.run { … }` runs
//! its closure. A function's `isolated` parameter (SE-0313) makes it isolated to that actor.
//!
//! With `--threads N` (stage 4 of docs/design/proposals/multithreaded-concurrency.md) an actor
//! is an `Arc` with `SyncField`s and an `ActorQueue` (`set_threads`), and the places where the
//! checks require `await` take the actor's turn: `isolate_async_body` for an `async` body,
//! `with_actor_turn` for an awaited synchronous access from outside, `task_actor_queue` for a
//! `Task { }` started on an actor. Without `--threads` none of it is emitted.

use crate::fx::HashSet;

use rustc_ast as r;
use thin_vec::ThinVec;
use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;

/// The actors of a file and their members reachable without `await` (`let`s, `nonisolated`).
pub fn collect(file: &File) -> (HashSet<String>, HashSet<(String, String)>) {
    let mut actors = HashSet::default();
    for it in &file.items {
        if let ItemKind::Class(d) = &it.kind
            && it.mods.is_actor
        {
            actors.insert(d.name.name.clone());
        }
    }
    let mut free = HashSet::default();
    let mut note = |owner: &str, members: &[Item]| {
        for m in members {
            let names: Vec<String> = match &m.kind {
                ItemKind::Var(v) if v.is_let || m.mods.is_nonisolated => super::expr::bound_names(&v.pattern),
                ItemKind::Func(f) if m.mods.is_nonisolated || m.mods.is_static => vec![f.name.name.clone()],
                _ => vec![],
            };
            for n in names {
                free.insert((owner.to_string(), n));
            }
        }
    };
    for it in &file.items {
        match &it.kind {
            ItemKind::Class(d) if actors.contains(&d.name.name) => note(&d.name.name, &d.members),
            ItemKind::Extension(x) => {
                if let TypeKind::Path(segs) = &x.ty.kind
                    && let [seg] = segs.as_slice()
                    && actors.contains(&seg.name.name)
                {
                    note(&seg.name.name, &x.members);
                }
            }
            _ => {}
        }
    }
    (actors, free)
}

/// `e` with its node `root` (found by `Lcx::turn_root`, along members, calls' callees,
/// subscripts, `?`, `!` and parentheses) replaced by `by`.
fn replace_root(e: &Expr, root: &Expr, by: &Expr) -> Expr {
    if std::ptr::eq(e, root) {
        return by.clone();
    }
    let kind = match &e.kind {
        ExprKind::Member(b, n) => ExprKind::Member(Box::new(replace_root(b, root, by)), n.clone()),
        ExprKind::Call(c, args) => ExprKind::Call(
            Box::new(replace_root(c, root, by)),
            args.iter().map(|a| Arg { value: replace_root(&a.value, root, by), ..a.clone() }).collect(),
        ),
        ExprKind::Subscript(b, args) => ExprKind::Subscript(Box::new(replace_root(b, root, by)), args.clone()),
        ExprKind::OptionalChain(b) => ExprKind::OptionalChain(Box::new(replace_root(b, root, by))),
        ExprKind::ForceUnwrap(b) => ExprKind::ForceUnwrap(Box::new(replace_root(b, root, by))),
        ExprKind::Paren(b) => ExprKind::Paren(Box::new(replace_root(b, root, by))),
        k => k.clone(),
    };
    Expr { kind, span: e.span }
}

/// The root of a place: `count` in `count[0].x`.
fn place_base(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::Paren(b) | ExprKind::OptionalChain(b) => place_base(b),
        _ => e,
    }
}

/// `f(_:from:)`
fn signature(name: &str, args: &[Arg]) -> String {
    let labels: String = args.iter().map(|a| format!("{}:", a.label.as_ref().map_or("_", |l| l.name.as_str()))).collect();
    format!("{name}({labels})")
}

impl Lcx<'_> {
    /// `--threads N`: the program runs on the threaded executor. Its actors are then `Arc`s of
    /// storage with `SyncField`s and a queue (stage 4 of
    /// docs/design/proposals/multithreaded-concurrency.md): they are lowered as `Sendable`
    /// classes, with `var`s.
    pub fn set_threads(&mut self, threads: Option<usize>) {
        self.threads = threads;
        if threads.is_none() {
            return;
        }
        let ix = self.ix;
        for (n, c) in &ix.classes {
            if c.is_actor && !ix.hierarchy.superclass.contains_key(n) && !ix.hierarchy.subclasses.contains_key(n) {
                self.sendable_classes.insert(n.clone());
            }
        }
    }

    /// Is `n` an actor lowered for the threaded executor (an `Arc` with a queue)?
    pub fn is_threaded_actor(&self, n: &str) -> bool {
        self.threads.is_some() && self.sendable_classes.contains(n) && self.ix.classes.get(n).is_some_and(|c| c.is_actor)
    }

    /// `impl ::rustyswift_rt::task::Actor for A { fn actor_queue(&self) -> &ActorQueue { &self.__ts_queue } }`.
    /// A global actor's instances (`@globalActor actor G`) use the queue of the code isolated to
    /// `G`, `global_actor("G")`: Swift runs `G.shared`'s methods and `@G` code on one executor.
    pub fn actor_queue_impl(&mut self, name: &str, g: &r::Generics, self_ty: Box<r::Ty>, sp: rustc_span::Span) -> Box<r::Item> {
        let queue = if self.isolations.actors.contains(name) && name != "MainActor" {
            format!("::rustyswift_rt::task::global_actor({name:?})")
        } else {
            "&self.__ts_queue".to_string()
        };
        let src = format!("trait __T {{ #[inline] fn actor_queue(&self) -> &::rustyswift_rt::task::ActorQueue {{ {queue} }} }}");
        let f = match crate::tokens::parse_items(&self.sess.psess, &src, sp).pop().map(|i| i.kind) {
            Some(r::ItemKind::Trait(t)) => t.items.into_iter().collect(),
            _ => ThinVec::new(),
        };
        let path = self.rb.global_path(&["rustyswift_rt", "task", "Actor"], sp);
        self.rb.impl_(g.clone(), Some(path), self_ty, f, sp)
    }

    /// Threaded mode: the body of an `async` function isolated to an actor runs on the actor's
    /// queue, `isolated(self, async move { body }).await` for an actor's method (not `nonisolated`,
    /// not `static`), `isolated(global_actor("G"), …)` for one isolated to a global actor other
    /// than `MainActor` (whose code runs on the main thread, `hop_main`). The task holds the
    /// actor's turn while the body runs, and gives it back at each suspension (`task/mt/actor.rs`).
    /// A function with an `isolated` parameter `c` runs on `c`'s queue,
    /// `isolated(Clone::clone(&c), async move { body }).await`.
    pub fn isolate_async_body(&mut self, it: &Item, method: bool, isolation: &super::isolation::Isolation, isolated_param: Option<&str>, body: Box<r::Block>) -> Box<r::Block> {
        if self.threads.is_none() {
            return body;
        }
        let sp = body.span;
        let actor = if method && !it.mods.is_static && !it.mods.is_nonisolated && self.self_types.last().is_some_and(|c| self.is_threaded_actor(c)) {
            self.rb.expr_ident("self", sp)
        } else if let Some(p) = isolated_param {
            let r = self.rb.addr_of(false, self.rb.expr_ident(p, sp), sp);
            self.rb.call_global(&["core", "clone", "Clone", "clone"], thin_vec::thin_vec![r], sp)
        } else if let super::isolation::Isolation::Actor(g) = isolation
            && g != "MainActor"
        {
            self.rb.call_global(&["rustyswift_rt", "task", "global_actor"], thin_vec::thin_vec![self.rb.str_lit(g, sp)], sp)
        } else {
            return body;
        };
        let inner = self.rb.async_block(body, true, sp);
        let call = self.rb.call_global(&["rustyswift_rt", "task", "isolated"], thin_vec::thin_vec![actor, inner], sp);
        let call = self.rb.await_(call, sp);
        self.rb.block(thin_vec::thin_vec![self.rb.tail(call)], sp)
    }

    /// Threaded mode: the body of an `async` closure isolated to a global actor (`{ @G in … }`,
    /// a closure for a `@G () async -> T`) runs on that actor:
    /// `isolated(global_actor("G"), async { body }).await`, or after a hop to the main thread for
    /// `MainActor` (`on_main_thread`). A closure that inherits its context's isolation is left
    /// as it is: a task body takes its queue in `task_call`.
    pub fn isolate_async_closure(&mut self, isolation: &super::isolation::Isolation, body: Box<r::Expr>, sp: rustc_span::Span) -> Box<r::Expr> {
        let super::isolation::Isolation::Actor(g) = isolation else { return body };
        if self.threads.is_none() {
            return body;
        }
        if g == "MainActor" {
            return self.on_main_thread(body, sp);
        }
        let q = self.rb.call_global(&["rustyswift_rt", "task", "global_actor"], thin_vec::thin_vec![self.rb.str_lit(g, sp)], sp);
        let inner = self.rb.async_block(self.rb.block_of_expr(body), false, sp);
        let call = self.rb.call_global(&["rustyswift_rt", "task", "isolated"], thin_vec::thin_vec![q, inner], sp);
        self.rb.await_(call, sp)
    }

    /// Threaded mode: does the code being lowered hold the turn of the actor `self` is (an
    /// actor's method, a `Task { }` started in one, a closure they run in place)? A task body
    /// (`addTask`, `async let`, `Task.detached`) does not.
    pub fn in_actor_turn(&self) -> bool {
        self.threads.is_some() && self.self_types.last().is_some_and(|c| self.is_threaded_actor(c)) && self.actor_self_isolated()
    }

    /// Is the code being lowered isolated to the actor `self` is? Not in a `nonisolated` method,
    /// a task body that does not inherit the isolation (`Task.detached`, `addTask`, `async let`),
    /// or a `@Sendable` closure; a closure or local function is as its context, and an
    /// initializer or accessor is isolated.
    pub fn actor_self_isolated(&self) -> bool {
        self.fns.iter().rev().find_map(|f| f.actor_turn).unwrap_or(true)
    }

    /// The actor `self` is, when the code being lowered is not isolated to it
    /// (`actor_self_isolated`): its state is then reached as from outside, with `await`.
    fn self_outside(&self) -> Option<String> {
        let me = self.self_types.last()?;
        (self.actors.contains(me) && !self.fns.is_empty() && !self.fns.iter().any(|f| f.is_static) && !self.actor_self_isolated()).then(|| me.clone())
    }

    /// The actor type of `b` when an access through it is from outside the actor: an actor
    /// other than `self` (`outside_actor`), or `self` from code not isolated to it.
    pub(super) fn outside_receiver(&self, b: &Expr) -> Option<String> {
        match &b.kind {
            ExprKind::SelfValue => self.self_outside(),
            _ => self.outside_actor(b),
        }
    }

    /// Is the innermost context that decides the isolation a `@Sendable` closure?
    fn in_sendable_closure(&self) -> bool {
        self.fns.iter().rev().find(|f| f.actor_turn.is_some()).is_some_and(|f| f.sendable_closure)
    }

    /// Threaded mode: the queue a `Task { }` created here runs its body on: `self`'s, in an
    /// actor's code (`true`: it holds the actor's turn), or that of the global actor other than
    /// `MainActor` this code is isolated to.
    pub fn task_actor_queue(&mut self, span: Span) -> Option<(bool, Box<r::Expr>)> {
        if self.in_actor_turn() {
            let me = Expr { kind: ExprKind::SelfValue, span };
            return Some((true, self.expr(&me)));
        }
        let g = self.context_isolation().filter(|g| g != "MainActor")?;
        let sp = self.sp(span);
        Some((false, self.rb.call_global(&["rustyswift_rt", "task", "global_actor"], thin_vec::thin_vec![self.rb.str_lit(&g, sp)], sp)))
    }

    /// Threaded mode: the actor type of receiver `b` when an access through it needs the actor's
    /// turn: an actor other than `self`, or `self` where this code does not hold its turn (a task
    /// body started in the actor's method). A receiver already entered (`with_actor_turn`) does
    /// not.
    fn turn_receiver(&self, b: &Expr) -> Option<String> {
        match &b.kind {
            ExprKind::SelfValue => {
                let me = self.self_types.last()?;
                (self.is_threaded_actor(me) && !self.in_actor_turn()).then(|| me.clone())
            }
            ExprKind::Ident(id, _) if self.actor_turn_names.contains(&id.name) => None,
            _ => self.outside_actor(b).filter(|a| self.is_threaded_actor(a)),
        }
    }

    /// Threaded mode: the receiver of the synchronous actor access that `e` (an awaited
    /// expression) starts with: `c` in `await c.value`, `await c.items.count`, `await c.bump()`.
    /// An `async` method's body takes the turn itself (`isolate_async_body`).
    fn turn_root<'e>(&self, e: &'e Expr) -> Option<(&'e Expr, String)> {
        match &e.kind {
            ExprKind::Member(b, n) => match self.turn_receiver(b) {
                Some(a) if self.actor_free.contains(&(a.clone(), n.name.clone())) => None,
                Some(a) => Some((b, a)),
                None => self.turn_root(b),
            },
            ExprKind::Call(c, args) => {
                // `await f(c)` where `f` is a synchronous function with an `isolated` parameter
                if let Some((i, false)) = self.isolated_arg(c, args) {
                    let a = &args[i].value;
                    return self.turn_receiver(a).map(|actor| (a, actor));
                }
                let ExprKind::Member(b, m) = &c.kind else { return None };
                match self.turn_receiver(b) {
                    Some(a) if self.actor_free.contains(&(a.clone(), m.name.clone())) => None,
                    Some(a) => self.method_on(&a, &m.name, args).is_some_and(|f| !f.is_async).then_some((&**b, a)),
                    None => self.turn_root(b),
                }
            }
            ExprKind::Subscript(b, _) | ExprKind::OptionalChain(b) | ExprKind::ForceUnwrap(b) | ExprKind::Paren(b) => self.turn_root(b),
            _ => None,
        }
    }

    /// Threaded mode: an awaited synchronous access to an actor's state (a property read, a call
    /// of a synchronous method) from code that does not hold its turn:
    /// `{ let __ts_a = &c; let __ts_g = enter(__ts_a).await; <e, with `__ts_a` for `c`> }`. The
    /// task waits for the actor's turn and holds it for the access (`task/mt/actor.rs`).
    pub fn with_actor_turn(&mut self, e: &Expr, expected: Option<&Type>) -> Option<Box<r::Expr>> {
        if self.actors.is_empty() || !self.fns.last().is_some_and(|f| f.await_depth > 0) {
            return None;
        }
        let (root, actor) = self.turn_root(e)?;
        let ty = crate::index::named_type(&actor);
        let sp = self.sp(e.span);
        let recv = self.expr(root);
        let a = self.gensym("ts_a");
        let g = self.gensym("ts_g");
        let scope = self.scope_save();
        self.bind_var(&a, Some(ty));
        self.fcx().locals.insert(a.clone());
        self.actor_turn_names.insert(a.clone());
        let id = Expr { kind: ExprKind::Ident(Ident { name: a.clone(), span: root.span }, vec![]), span: root.span };
        let swapped = replace_root(e, root, &id);
        let v = self.expr_with(&swapped, expected);
        self.actor_turn_names.remove(&a);
        self.fcx().locals.remove(&a);
        self.scope_restore(scope);
        let r = self.rb.addr_of(false, recv, sp);
        let enter = self.rb.call_global(&["rustyswift_rt", "task", "enter"], thin_vec::thin_vec![self.rb.expr_ident(&a, sp)], sp);
        let enter = self.rb.await_(enter, sp);
        let stmts = thin_vec::thin_vec![
            self.rb.local(self.rb.pat_ident(&a, false, sp), None, Some(r), None, sp),
            self.rb.local(self.rb.pat_ident(&g, false, sp), None, Some(enter), None, sp),
            self.rb.tail(v),
        ];
        Some(self.rb.block_expr(self.rb.block(stmts, sp), None))
    }

    /// `f(…, c, …)` where `f` is a free function with an `isolated` parameter (SE-0313): the
    /// position of `c`'s argument, and whether `f` is `async`.
    pub fn isolated_arg(&self, callee: &Expr, args: &[Arg]) -> Option<(usize, bool)> {
        let ExprKind::Ident(id, _) = &callee.kind else { return None };
        if self.actors.is_empty() || self.fns.iter().any(|f| f.locals.contains(&id.name)) {
            return None;
        }
        let f = self.ix.funcs_by_base.get(&id.name)?.iter().find(|f| {
            f.params.iter().any(|p| p.isolated)
                && f.labels.len() == args.len()
                && f.labels.iter().zip(args).all(|(l, a)| l.as_deref() == a.label.as_ref().map(|i| i.name.as_str()))
        })?;
        Some((f.params.iter().position(|p| p.isolated)?, f.is_async))
    }

    /// The name of `f`'s `isolated` parameter; an error if its type is not an actor.
    pub fn isolated_param(&mut self, params: &[Param]) -> Option<String> {
        let p = params.iter().find(|p| p.isolated)?;
        let actor = match &self.norm_cow(&p.ty).kind {
            TypeKind::Path(segs) if segs.len() == 1 && self.actors.contains(&segs[0].name.name) => true,
            _ => false,
        };
        if !actor {
            let t = super::globals::type_source(&p.ty);
            self.err(p.ty.span, format!("'isolated' parameter type '{t}' does not conform to 'Actor' or 'DistributedActor'"));
            return None;
        }
        p.name.as_ref().map(|n| n.name.clone())
    }

    /// The actor type of `e` when `e` is an actor reference other than `self` (or the `isolated`
    /// parameter of the function being lowered, or an actor whose turn this code holds).
    pub fn outside_actor(&self, e: &Expr) -> Option<String> {
        if matches!(e.kind, ExprKind::SelfValue) {
            return None;
        }
        if let ExprKind::Ident(id, _) = &e.kind
            && self.actor_turn_names.contains(&id.name)
        {
            return None;
        }
        let t = self.type_of(e)?;
        let TypeKind::Path(segs) = &self.norm_cow(&t).kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        self.actors.contains(&seg.name.name).then(|| seg.name.name.clone())
    }

    fn report_once(&mut self, span: Span) -> bool {
        self.actor_reported.insert((span.lo, span.hi))
    }

    /// Swift's actor isolation rules for the expression about to be lowered.
    pub fn check_actor_access(&mut self, e: &Expr) {
        if self.actors.is_empty() {
            return;
        }
        // top-level code may always `await` (it then runs on the executor)
        let (in_async, awaited) = self.fns.last().map_or((false, false), |f| (f.is_async || f.top_level, f.await_depth > 0));
        // `count`, `bump()` naming a member of `self` alone, from code not isolated to the actor
        let implicit = |id: &Ident| self.implicit_member_of(id).is_some() && !self.fns.iter().any(|f| f.locals.contains(&id.name));
        let self_expr = |span: Span| Expr { kind: ExprKind::SelfValue, span };
        match &e.kind {
            ExprKind::Ident(id, _) if implicit(id) && self.self_outside().is_some() => {
                let m = Expr { kind: ExprKind::Member(Box::new(self_expr(id.span)), id.clone()), span: e.span };
                return self.check_actor_access(&m);
            }
            ExprKind::Call(c, args) if matches!(&c.kind, ExprKind::Ident(id, _) if implicit(id)) && self.self_outside().is_some() => {
                let ExprKind::Ident(id, _) = &c.kind else { return };
                let callee = Expr { kind: ExprKind::Member(Box::new(self_expr(id.span)), id.clone()), span: c.span };
                let call = Expr { kind: ExprKind::Call(Box::new(callee), args.clone()), span: e.span };
                return self.check_actor_access(&call);
            }
            ExprKind::Assign(_, l, _) | ExprKind::InOut(l) if matches!(&place_base(l).kind, ExprKind::Ident(id, _) if implicit(id)) && self.self_outside().is_some() => {
                let ExprKind::Ident(id, _) = &place_base(l).kind else { return };
                let m = Expr { kind: ExprKind::Member(Box::new(self_expr(id.span)), id.clone()), span: id.span };
                if self.actor_free.contains(&(self.self_types.last().cloned().unwrap_or_default(), id.name.clone())) || !self.report_once(m.span) {
                    return;
                }
                let from = if self.in_sendable_closure() { "a Sendable closure" } else { "a nonisolated context" };
                self.err(id.span, format!("actor-isolated property '{}' can not be mutated from {from}", id.name));
                return;
            }
            _ => {}
        }
        let sendable = self.in_sendable_closure();
        let from = if sendable { "a Sendable closure" } else { "a nonisolated context" };
        match &e.kind {
            ExprKind::Assign(_, l, _) | ExprKind::InOut(l) => {
                let mut cur: &Expr = l;
                loop {
                    match &cur.kind {
                        ExprKind::Member(b, prop) => {
                            if let Some(a) = self.outside_receiver(b)
                                && !self.actor_free.contains(&(a, prop.name.clone()))
                            {
                                if self.report_once(cur.span) {
                                    self.err(prop.span, format!("actor-isolated property '{}' can not be mutated from {from}", prop.name));
                                }
                                return;
                            }
                            cur = b;
                        }
                        ExprKind::Subscript(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::Paren(b) | ExprKind::OptionalChain(b) => cur = b,
                        _ => return,
                    }
                }
            }
            ExprKind::Member(b, prop) => {
                let Some(a) = self.outside_receiver(b) else { return };
                if self.actor_free.contains(&(a, prop.name.clone())) || !self.report_once(e.span) {
                    return;
                }
                if !in_async {
                    self.err(prop.span, format!("actor-isolated property '{}' can not be referenced from {from}", prop.name));
                } else if !awaited {
                    self.diags.push(
                        rustyswift_syntax::Diagnostic::error(e.span, "expression is 'async' but is not marked with 'await'")
                            .with_note(format!("property access is 'async': '{}' is isolated to the actor; write `await` before it", prop.name)),
                    );
                }
            }
            ExprKind::Call(c, args) => {
                // a synchronous function with an `isolated` parameter runs on that actor
                if let Some((i, false)) = self.isolated_arg(c, args) {
                    if self.outside_actor(&args[i].value).is_none() || !self.report_once(c.span) {
                        return;
                    }
                    let ExprKind::Ident(f, _) = &c.kind else { return };
                    let sig = &f.name;
                    if !in_async {
                        self.err(f.span, format!("call to actor-isolated global function '{sig}' in a synchronous nonisolated context"));
                    } else if !awaited {
                        self.diags.push(
                            rustyswift_syntax::Diagnostic::error(e.span, "expression is 'async' but is not marked with 'await'")
                                .with_note(format!("calls to global function '{sig}' from outside of its actor context are implicitly asynchronous")),
                        );
                    }
                    return;
                }
                let ExprKind::Member(b, m) = &c.kind else { return };
                let Some(a) = self.outside_receiver(b) else { return };
                if self.actor_free.contains(&(a.clone(), m.name.clone())) || !self.report_once(c.span) {
                    return;
                }
                // an `async` method is checked like any async call (`awaited`)
                if self.method_on(&a, &m.name, args).is_some_and(|f| f.is_async) {
                    return;
                }
                let sig = signature(&m.name, args);
                if !in_async {
                    self.err(m.span, format!("call to actor-isolated instance method '{sig}' in a synchronous nonisolated context"));
                } else if !awaited {
                    self.diags.push(
                        rustyswift_syntax::Diagnostic::error(e.span, "expression is 'async' but is not marked with 'await'")
                            .with_note(format!("calls to instance method '{sig}' from outside of its actor context are implicitly asynchronous")),
                    );
                }
            }
            _ => {}
        }
    }

    /// `await MainActor.run { body }`: every task runs on the main thread, so the body just runs
    /// (in threaded mode, after the task moves to the main thread).
    pub fn main_actor_run(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        let ExprKind::Member(b, n) = &callee.kind else { return None };
        if n.name != "run" || !matches!(&b.kind, ExprKind::Ident(id, g) if id.name == "MainActor" && g.is_empty()) || self.ix.types.contains("MainActor") {
            return None;
        }
        let Some(Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }) = args.last() else {
            self.err(callee.span, "`MainActor.run` takes its body as a trailing closure");
            return Some(self.rb.err_expr(sp));
        };
        if !self.fns.last().is_some_and(|f| f.await_depth > 0) {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(callee.span, "expression is 'async' but is not marked with 'await'")
                    .with_note("call is 'async': write `await` before it"),
            );
        }
        let throws = c.effects.throws.is_some() || super::task::body_throws(&c.body);
        self.closure_force_throws = throws;
        // the body runs on the main actor
        self.closure_isolation_hint = super::isolation::Isolation::Actor("MainActor".into());
        let clo = self.closure(c, None, false, sp);
        let call = self.rb.call(self.rb.paren(clo, sp), ThinVec::new(), sp);
        // threaded mode: the task moves to the main thread for the body
        let call = if self.threads.is_some() { self.on_main_thread(call, sp) } else { call };
        Some(if throws && self.fns.last().is_some_and(|f| f.known_try > 0) { self.apply_try_inner(call, sp) } else { call })
    }
}
