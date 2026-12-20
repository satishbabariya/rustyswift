//! Actors (`docs/DESIGN.md`, "Concurrency"). An `actor` is lowered exactly like a class: with
//! one thread and an executor that switches tasks only at an `await`, the code between two
//! suspension points already runs exclusively, and an actor is re-entrant at each `await`, as
//! in Swift. What the lowering adds is Swift's isolation checking, at compile time: from
//! outside the actor (a receiver other than `self`), its mutable state and its methods are
//! reached only with `await`, and its properties are never mutated.
//!
//! `let` properties and `nonisolated` members are reachable without `await`. `@MainActor` is
//! accepted and has no effect (everything runs on the main thread); `MainActor.run { … }` runs
//! its closure.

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

/// `f(_:from:)`
fn signature(name: &str, args: &[Arg]) -> String {
    let labels: String = args.iter().map(|a| format!("{}:", a.label.as_ref().map_or("_", |l| l.name.as_str()))).collect();
    format!("{name}({labels})")
}

impl Lcx<'_> {
    /// The actor type of `e` when `e` is an actor reference other than `self`.
    pub fn outside_actor(&self, e: &Expr) -> Option<String> {
        if matches!(e.kind, ExprKind::SelfValue) {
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
        match &e.kind {
            ExprKind::Assign(_, l, _) | ExprKind::InOut(l) => {
                let mut cur: &Expr = l;
                loop {
                    match &cur.kind {
                        ExprKind::Member(b, prop) => {
                            if let Some(a) = self.outside_actor(b)
                                && !self.actor_free.contains(&(a, prop.name.clone()))
                            {
                                if self.report_once(cur.span) {
                                    self.err(prop.span, format!("actor-isolated property '{}' can not be mutated from a nonisolated context", prop.name));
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
                let Some(a) = self.outside_actor(b) else { return };
                if self.actor_free.contains(&(a, prop.name.clone())) || !self.report_once(e.span) {
                    return;
                }
                if !in_async {
                    self.err(prop.span, format!("actor-isolated property '{}' can not be referenced from a nonisolated context", prop.name));
                } else if !awaited {
                    self.diags.push(
                        rustyswift_syntax::Diagnostic::error(e.span, "expression is 'async' but is not marked with 'await'")
                            .with_note(format!("property access is 'async': '{}' is isolated to the actor; write `await` before it", prop.name)),
                    );
                }
            }
            ExprKind::Call(c, args) => {
                let ExprKind::Member(b, m) = &c.kind else { return };
                let Some(a) = self.outside_actor(b) else { return };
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
