//! Region isolation (SE-0414), stage 7 of `docs/design/proposals/multithreaded-concurrency.md`
//! (§4, §8): swiftc's "sending … risks causing data races" errors for the closures a task takes
//! and the values a call sends.
//!
//! `Task { }`, `Task.detached { }` and `group.addTask { }` take their closure as a `sending`
//! parameter: the closure, and every non-Sendable value it captures, must not be reachable from
//! the code that starts the task any more. swiftc checks this in a SIL pass (so `-typecheck`
//! does not report it). This is a check over the syntax tree, after lowering, for the common
//! cases:
//! - a closure that captures a non-Sendable parameter, a value the enclosing closure captured,
//!   or a non-Sendable `self`: "passing closure as a 'sending' parameter risks causing data races
//!   between code in the current isolation context and concurrent execution of the closure",
//!   with "closure captures 'x' which is accessible to code in the current isolation context";
//! - a closure that captures a local (a value that nothing else holds, "disconnected") which
//!   the code that started the task uses afterwards, directly or through a value made from it:
//!   "sending value of non-Sendable type '() async -> ()' risks causing data races", with
//!   "Passing value of non-Sendable type … as a 'sending' argument to initializer
//!   'init(name:priority:operation:)' risks causing races in between local and caller code" at
//!   the spawn and "access can happen concurrently" at the later use;
//! - a call that sends a non-Sendable argument (to an actor's method or initializer, to code
//!   isolated to a global actor, from isolated code to a nonisolated `async` (`@concurrent`)
//!   function, or for a `sending` parameter): a later use of the argument's region is "sending
//!   'b' risks causing data races" at the callee, with "sending 'b' to actor-isolated instance
//!   method 'keep' risks causing data races between actor-isolated and local nonisolated uses"
//!   (or "'b' used after being passed as a 'sending' parameter; Later uses could race") and
//!   "access can happen concurrently"; a value the calling code's isolation holds is reported at
//!   once ("… between actor-isolated code and code in the current isolation context");
//! - `async let x = e`: what `e` uses is sent into the child until `x` is read ("sending 'b'
//!   into async let risks causing data races between async let uses and local uses").
//!
//! A `sending` parameter is a value nothing else holds, as a local is. In top-level code only
//! closures are checked, as swiftc does: they run on the main actor, and the top-level variables
//! they use are the main actor's.
//!
//! The lowering records each spawn and send (`record_spawn`, `record_send`, with the types it
//! knows); `check_regions` then follows the enclosing body in evaluation order. Regions merge
//! as in SE-0414 where the syntax shows it (a value made from another, a call's non-Sendable
//! arguments, a closure's captures); "used afterwards" is along any path (branches join, loops
//! run twice). Positions follow swiftc's: a method call is reported at the method's name, a
//! property read at the property, a plain argument at the callee, an assignment at its `=`, a
//! closure at its `{`.
//!
//! The errors are Swift 6's (`-swift-version 6`, `-language-mode 6`); with `--threads` or
//! `-strict-concurrency=complete` they are warnings, as swiftc's Swift 5 mode reports them, since
//! the threaded executor keeps such a task on the worker that started it (§4). Without either,
//! nothing is reported, as in swiftc's Swift 5 mode.
//!
//! A method's receiver is sent with its arguments when the method has another isolation (a
//! `@concurrent` method or protocol requirement from isolated code, a global actor's method); a
//! closure value's call has its type's isolation; a protocol requirement, its protocol's. A
//! closure isolated to a global actor (`Task { @MainActor in … }`) sends each value it captures
//! on its own (`SpawnSite::parts`). A nested function uses what it captures wherever it is
//! called or used as a value (`Flow::local_fns`). Code in a detached task's closure, a task
//! group child's or a `@Sendable` closure is nonisolated.
//!
//! Not covered (no error, where swiftc may report one): a task body whose result type the
//! lowering does not know.

use rustyswift_syntax::ast::*;
use rustyswift_syntax::{Diagnostic, Span};
use crate::fx::{HashMap, HashSet};

use super::Lcx;

/// Whether, and how, the checks report (see the module comment).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum RegionMode {
    #[default]
    Off,
    Warn,
    Error,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SpawnKind {
    Task,
    Detached,
    AddTask,
    /// `async let x = e`: its initializer runs as a child task (`closure` is the initializer)
    AsyncLet,
    /// a call that sends an argument (`SpawnSite::send`)
    Send,
}

/// A call that sends one of its arguments: to code with another isolation (an actor's method,
/// a global actor's function, a `@concurrent` function from isolated code), or as a `sending`
/// parameter.
#[derive(Clone, Debug)]
pub struct SendInfo {
    /// the argument as swiftc names it: `'b'`, `'k.b'`, `'self.mine'`, `value of non-Sendable
    /// type 'Box'` (an element, `bs[0]`)
    pub arg: String,
    /// what is called: `actor-isolated instance method 'keep'` (empty for a `sending` parameter
    /// of a function with the caller's isolation)
    pub callee: String,
    /// the callee's isolation: `actor-isolated`, `main actor-isolated`, `@concurrent`
    pub callee_iso: String,
    /// a `@concurrent` function called from isolated code: swiftc reports only a value that
    /// code's isolation holds
    pub isolated_only: bool,
    /// a value a `Task { @MainActor in … }` closure captures: the closure's isolation
    /// (`main actor-isolated`), and for a capture list entry (`[b] in`), the value's type
    pub captured_by: Option<(String, Option<String>)>,
    /// the receiver is a class-bound existential (`any Q`): swiftc sends the value it opens,
    /// which has no name
    pub opened: bool,
}

/// The isolation of the code that starts the task.
#[derive(Clone, Debug)]
pub enum SpawnCtx {
    Nonisolated,
    /// a global actor (`MainActor`, `@globalActor actor G`)
    Global(String),
    /// an actor's own code
    SelfActor,
}

/// A spawn the lowering saw, with what it knew about the types there.
#[derive(Clone, Debug)]
pub struct SpawnSite {
    /// the callee's name: `Task`, `detached`, `addTask`
    pub at: Span,
    /// the closure expression
    pub closure: Span,
    pub kind: SpawnKind,
    pub ctx: SpawnCtx,
    /// the closure's type, `() async -> Int`, when known
    pub ty: Option<String>,
    /// the non-Sendable values from outside the closure it uses (`self` included), each with
    /// the position of its first use and of the name there, in evaluation order (for a send,
    /// the argument's root)
    pub caps: Vec<(String, Span, Span)>,
    /// the names in scope whose type is not Sendable
    pub nonsendable: HashSet<String>,
    /// `SpawnKind::Send`'s call
    pub send: Option<SendInfo>,
    /// `SpawnKind::AsyncLet`'s name: reading it awaits the child, which ends the send
    pub async_let: Option<String>,
    /// the captured values whose type is a tuple or a (not class-bound) existential: a
    /// closure captures a copy, so swiftc reports them as values the code's isolation can reach
    pub boxed_caps: HashSet<String>,
    /// a closure isolated to a global actor (`Task { @MainActor in … }`): each value it
    /// captures is sent on its own, by these sites (`SendInfo::captured_by`)
    pub parts: Vec<usize>,
    /// such a site's spawn
    pub part_of: Option<usize>,
}

impl Lcx<'_> {
    /// Record a spawn (`task.rs`) before its closure is lowered; returns its index, for the
    /// closure's type (`set_spawn_type`).
    pub(super) fn record_spawn(&mut self, kind: SpawnKind, at: Span, closure: Span, c: &Closure) -> Option<usize> {
        if self.region_mode == RegionMode::Off || self.fns.last().is_none_or(|f| f.top_level) {
            return None;
        }
        let ctx = self.spawn_ctx(at);
        // `{ @MainActor in … }`: the closure runs on that actor (nothing is sent when the code
        // that starts it does too)
        let actor = match &c.global_actor {
            Some(a) if !self.isolations.actors.contains(&a.name) => return None,
            Some(a) if matches!(&ctx, SpawnCtx::Global(g) if *g == a.name) => return None,
            Some(a) => Some(a.name.clone()),
            None => None,
        };
        let outer: HashSet<String> = self.fns.last().map(|f| f.locals.iter().cloned().collect()).unwrap_or_default();
        let mut own: HashSet<String> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
        declared_in_block(&c.body, &mut own);
        // (a capture list entry is the closure's own name for the value it copies)
        own.extend(c.captures.iter().map(|k| k.name.name.clone()));
        let src = |a: Span, b: Span| self.eq_position(a, b);
        let mut fl = Flow::collecting(&src);
        fl.local_fns = self.local_fns_in_scope();
        fl.block(&c.body, &mut State::live());
        let collected = std::mem::take(&mut fl.collected);
        // (the values used through a nested function, which is a nonisolated closure)
        let via_fn = std::mem::take(&mut fl.via_fn);
        drop(fl);
        let mut uses: Vec<(String, Span, Span)> = collected.into_iter().filter(|(n, _, _)| !own.contains(n)).collect();
        // a capture list entry (`[c] in`) of a local captures it, used where the body first
        // uses it (a copied property of `self`, `[k]`, is a value of its own)
        for cap in &c.captures {
            if outer.contains(&cap.name.name) && cap.ownership.is_none() {
                let first = fl_first(&c.body, &cap.name.name, &src).unwrap_or(cap.name.span);
                uses.push((cap.name.name.clone(), first, first));
            }
        }
        let self_non_sendable = self.self_non_sendable();
        // every local the closure uses (whether its type is Sendable is decided by its region,
        // `check_regions`), and `self` when it is not Sendable
        let mut caps: Vec<(String, Span, Span)> = vec![];
        let mut uses_self = false;
        for (n, sp, ident) in uses {
            if caps.iter().any(|(c, _, _)| *c == n) {
                continue;
            }
            if n == "self" {
                uses_self = true;
                if self_non_sendable && !caps.iter().any(|(c, _, _)| c == "self") {
                    caps.push(("self".into(), sp, ident));
                }
            } else if outer.contains(&n) {
                caps.push((n, sp, ident));
            } else if matches!(self.implicit_member(&n), Some(crate::index::MemberKind::Field | crate::index::MemberKind::Computed | crate::index::MemberKind::Method)) {
                // an implicit `self.x`: `self` is used at `x`
                uses_self = true;
                if self_non_sendable && !caps.iter().any(|(c, _, _)| c == "self") {
                    caps.push(("self".into(), ident, ident));
                }
            }
        }
        // `Task { }` inherits a global actor's isolation, and an actor's when it uses `self`:
        // its closure then runs on that actor, and nothing is sent
        let inherits = kind == SpawnKind::Task && (matches!(ctx, SpawnCtx::Global(_)) || matches!(ctx, SpawnCtx::SelfActor) && uses_self);
        if actor.is_none() && !inherits && !matches!(ctx, SpawnCtx::Nonisolated) {
            self.detached_closures.push(closure);
        }
        if actor.is_none() && inherits {
            return None;
        }
        let nonsendable = self.nonsendable_in_scope();
        let async_let = None;
        let site = self.spawn_sites.len();
        let boxed_caps = caps
            .iter()
            .filter(|(n, _, _)| {
                self.fns.last().and_then(|f| f.vars.get(n)).is_some_and(|t| {
                    let t = self.norm_ty(t);
                    let class_bound = |ps: &[Type]| ps.iter().any(|p| crate::index::type_head_name(p).is_some_and(|p| p == "AnyObject" || self.ix.class_protocols.contains(&p)));
                    match &t.kind {
                        TypeKind::Tuple(ts, _) => !ts.is_empty(),
                        TypeKind::Any(ps) => !class_bound(ps),
                        TypeKind::Path(segs) if segs.len() == 1 => self.ix.protocols.contains_key(&segs[0].name.name) && !class_bound(std::slice::from_ref(&t)),
                        _ => false,
                    }
                })
            })
            .map(|(n, _, _)| n.clone())
            .collect();
        self.spawn_sites.push(SpawnSite { at, closure, kind, ctx: ctx.clone(), ty: None, caps: caps.clone(), nonsendable: nonsendable.clone(), send: None, async_let, boxed_caps, parts: vec![], part_of: None });
        if let Some(a) = actor {
            // each captured value is sent to the closure's actor, reported at its first use there
            let words = super::isolation::isolated_words(&a);
            for (n, ident, _) in caps {
                // (a value a nested function uses is captured by that function, which has the
                // isolation of the code around it)
                let words = if via_fn.contains(&n) {
                    match &ctx {
                        SpawnCtx::Nonisolated => "nonisolated".to_string(),
                        SpawnCtx::Global(g) => super::isolation::isolated_words(g),
                        SpawnCtx::SelfActor => "actor-isolated".to_string(),
                    }
                } else {
                    words.clone()
                };
                let listed = c.captures.iter().any(|k| k.name.name == n).then(|| {
                    let t = self.fns.last().and_then(|f| f.vars.get(&n).cloned());
                    t.map_or_else(|| "_".into(), |t| super::globals::type_source(&self.norm_ty(&t)))
                });
                let arg = match &listed {
                    Some(t) => format!("value of non-Sendable type '{t}'"),
                    None => format!("'{n}'"),
                };
                let info = SendInfo { arg, callee: String::new(), callee_iso: String::new(), isolated_only: false, captured_by: Some((words, listed)), opened: false };
                let k = self.spawn_sites.len();
                self.spawn_sites[site].parts.push(k);
                self.spawn_sites.push(SpawnSite {
                    at: ident,
                    closure,
                    kind: SpawnKind::Send,
                    ctx: ctx.clone(),
                    ty: None,
                    caps: vec![(n, ident, ident)],
                    nonsendable: nonsendable.clone(),
                    send: Some(info),
                    async_let: None,
                    boxed_caps: HashSet::default(),
                    parts: vec![],
                    part_of: Some(site),
                });
            }
        }
        Some(site)
    }

    /// A nested function: what it uses from outside, for the closures and calls that use it.
    pub(super) fn note_local_fn(&mut self, f: &FuncDecl) {
        if self.region_mode == RegionMode::Off {
            return;
        }
        let src = |a: Span, b: Span| self.eq_position(a, b);
        let caps = local_fn_captures(f, &src, &self.local_fns_in_scope());
        if let Some(fcx) = self.fns.last_mut() {
            fcx.local_fn_caps.insert(f.name.name.clone(), caps);
        }
    }

    fn local_fns_in_scope(&self) -> HashMap<String, Vec<(String, Span)>> {
        let mut m = HashMap::default();
        for f in &self.fns {
            m.extend(f.local_fn_caps.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        m
    }

    /// The names in scope whose type is not Sendable (`self` too, when it is not).
    fn nonsendable_in_scope(&self) -> HashSet<String> {
        let mut nonsendable: HashSet<String> = HashSet::default();
        if let Some(f) = self.fns.last() {
            for (n, t) in &f.vars {
                if self.region_non_sendable(t) {
                    nonsendable.insert(n.clone());
                }
            }
        }
        if self.self_non_sendable() {
            nonsendable.insert("self".into());
        }
        nonsendable
    }

    /// The isolation of the code being lowered, as region isolation sees it.
    fn spawn_ctx(&self, pos: Span) -> SpawnCtx {
        if self.in_detached(pos) {
            return SpawnCtx::Nonisolated;
        }
        match self.context_isolation() {
            Some(g) => SpawnCtx::Global(g),
            None if self.in_actor_code() => SpawnCtx::SelfActor,
            None => SpawnCtx::Nonisolated,
        }
    }

    /// Is `pos` in the closure of a task that does not take its starter's isolation?
    /// (or in a `@Sendable` closure, which is nonisolated unless it names a global actor)
    fn in_detached(&self, pos: Span) -> bool {
        if self.detached_closures.iter().any(|c| c.lo < pos.lo && pos.hi <= c.hi) {
            return true;
        }
        for f in self.fns.iter().rev() {
            if !matches!(f.isolation, super::isolation::Isolation::Inherit) {
                return false;
            }
            if f.sendable_closure {
                return true;
            }
        }
        false
    }

    /// The isolation of the code at `pos`, as `context_isolation` (`None` in a detached task's
    /// closure).
    fn isolation_at(&self, pos: Span) -> Option<String> {
        if self.in_detached(pos) { None } else { self.context_isolation() }
    }

    /// Record `async let x = init` (`task.rs`), its initializer wrapped as the child's closure `c`.
    pub(super) fn record_async_let(&mut self, name: &str, init: &Expr, c: &Closure) {
        let at = Span::new(init.span.lo, init.span.lo);
        if let Some(i) = self.record_spawn(SpawnKind::AsyncLet, at, init.span, c) {
            self.spawn_sites[i].async_let = Some(name.to_string());
        }
    }

    /// Record a call that sends a non-Sendable argument (`SendInfo`), before it is lowered.
    pub(super) fn record_send(&mut self, e: &Expr) {
        if self.region_mode == RegionMode::Off || self.fns.last().is_none_or(|f| f.top_level) {
            return;
        }
        let ExprKind::Call(c, args) = &e.kind else { return };
        let at = match &c.kind {
            ExprKind::Ident(id, _) => id.span,
            ExprKind::Member(_, m) => m.span,
            _ => return,
        };
        if self.spawn_sites.iter().any(|s| s.kind == SpawnKind::Send && s.at == at) {
            return;
        }
        let here = self.isolation_at(at);
        let ctx = self.spawn_ctx(at);
        // (callee, its isolation, whether only isolated values are reported)
        let mut target: Option<(String, String, bool)> = None;
        let local = |n: &str| self.fns.iter().any(|f| f.locals.contains(n));
        if let ExprKind::Member(b, m) = &c.kind
            && self.outside_receiver(b).is_some_and(|a| !self.actor_free.contains(&(a, m.name.clone())))
        {
            target = Some((format!("actor-isolated instance method '{}'", m.name), "actor-isolated".into(), false));
        } else if let ExprKind::Ident(t, _) = &c.kind
            && self.actors.contains(&t.name)
            && !self.isolations.types.contains_key(&t.name)
            && !local(&t.name)
        {
            // an actor's initializer
            let name = super::isolation::init_name(args.iter().map(|a| a.label.as_ref().map(|l| l.name.as_str())));
            target = Some((format!("actor-isolated initializer '{name}'"), "actor-isolated".into(), false));
        } else {
            use super::isolation::DeclKind;
            let t = match self.isolated_call(c, args) {
                Some(t) => t,
                None => self.isolated_target(c).filter(|t| matches!(t.kind, DeclKind::GlobalFunction | DeclKind::InstanceMethod | DeclKind::StaticMethod)),
            };
            if let Some(t) = t
                && here.as_deref() != Some(t.actor.as_str())
            {
                let w = super::isolation::isolated_words(&t.actor);
                target = Some((format!("{w} {} '{}'", super::isolation::kind_words(t.kind), t.name), w, false));
            }
        }
        let func = self.callee_func(c, args);
        // a protocol requirement called on an existential or generic value: its protocol's
        // isolation
        if target.is_none()
            && let Some(f) = &func
            && self.ix.protocols.contains_key(&f.owner)
            && let Some(actor) = self.isolations.requirements.get(&(f.owner.clone(), f.base.clone())).cloned()
            && here.as_deref() != Some(actor.as_str())
        {
            let w = super::isolation::isolated_words(&actor);
            target = Some((format!("{w} instance method '{}'", swift_fn_name(f)), w, false));
        }
        // a closure value called: its type's isolation (`@MainActor (Box) async -> Void`), or a
        // nonisolated `async` one that runs on the global executor
        if target.is_none()
            && func.is_none()
            && !matches!(&c.kind, ExprKind::Ident(t, _) if self.ix.types.contains(&t.name) && !local(&t.name))
            && let Some(TypeKind::Function { effects, .. }) = self.type_of(c).map(|t| self.norm_ty(&t).kind)
        {
            match &effects.global_actor {
                Some(g) if here.as_deref() != Some(g.as_str()) => {
                    let w = super::isolation::isolated_words(g);
                    target = Some((format!("{w} callee"), w, false));
                }
                None if effects.is_async && !matches!(ctx, SpawnCtx::Nonisolated) => {
                    target = Some(("@concurrent callee".into(), "@concurrent".into(), true));
                }
                _ => {}
            }
        }
        // a nonisolated `async` function runs on the global executor (`@concurrent`): calling it
        // from isolated code sends its arguments
        if target.is_none()
            && !matches!(ctx, SpawnCtx::Nonisolated)
            && let Some(f) = &func
            && f.is_async
            && !self.isolations.requirements.contains_key(&(f.owner.clone(), f.base.clone()))
            && !self.actors.contains(&f.owner)
            && !self.isolations.types.contains_key(&f.owner)
            && self.isolated_call(c, args).is_none_or(|t| t.is_none())
            && self.isolated_target(c).is_none()
        {
            let what = if f.owner.is_empty() {
                "global function"
            } else if f.is_static {
                "static method"
            } else {
                "instance method"
            };
            target = Some((format!("@concurrent {what} '{}'", swift_fn_name(f)), "@concurrent".into(), true));
        }
        let sending: Vec<bool> = match &func {
            Some(f) if f.params.len() == args.len() => f.params.iter().map(|p| p.sending).collect(),
            _ => vec![],
        };
        if target.is_none() && !sending.contains(&true) {
            return;
        }
        let nonsendable = self.nonsendable_in_scope();
        // an instance method's receiver is sent too (not an actor), after its arguments
        let receiver = match (&c.kind, &target) {
            (ExprKind::Member(b, _), Some((callee, w, _)))
                if w != "actor-isolated" && callee.contains("instance method") && !matches!(&b.kind, ExprKind::Ident(t, _) if self.ix.types.contains(&t.name) && !local(&t.name)) =>
            {
                Some(Arg { label: None, value: (**b).clone(), span: b.span })
            }
            _ => None,
        };
        for (i, a) in args.iter().chain(receiver.iter()).enumerate() {
            let is_sending = i < args.len() && sending.get(i) == Some(&true);
            let (callee, callee_iso, isolated_only) = match &target {
                Some((c, w, only)) => (c.clone(), w.clone(), *only && !is_sending),
                None if is_sending => (String::new(), String::new(), false),
                None => continue,
            };
            // a closure literal made in isolated code is that isolation's (unless `@Sendable`):
            // sent to a `@concurrent` callee as a value without a name
            if isolated_only
                && let ExprKind::Closure(cl) = &a.value.kind
                && !cl.sendable
                && let Some(t) = func.as_ref().and_then(|f| f.param_types.get(i)).map(|t| self.norm_ty(t))
                && matches!(&t.kind, TypeKind::Function { effects, .. } if !effects.sendable)
            {
                let arg = format!("value of non-Sendable type '{}'", super::globals::type_source(&t));
                let info = SendInfo { arg, callee, callee_iso, isolated_only, captured_by: None, opened: true };
                self.spawn_sites.push(SpawnSite {
                    at,
                    closure: at,
                    kind: SpawnKind::Send,
                    ctx: ctx.clone(),
                    ty: None,
                    caps: vec![(String::new(), at, at)],
                    nonsendable: nonsendable.clone(),
                    send: Some(info),
                    async_let: None,
                    boxed_caps: HashSet::default(),
                    parts: vec![],
                    part_of: None,
                });
                continue;
            }
            let Some((mut arg, root, ident)) = self.sent_arg(&a.value) else { continue };
            let mut opened = false;
            if i == args.len()
                && let Some(t) = self.type_of(&a.value).map(|t| self.norm_ty(&t))
                && let TypeKind::Any(ps) = &t.kind
                && ps.iter().any(|p| crate::index::type_head_name(p).is_some_and(|p| p == "AnyObject" || self.ix.class_protocols.contains(&p)))
            {
                opened = true;
                arg = format!("value of non-Sendable type '{}'", super::globals::type_source(&t));
            }
            let info = SendInfo { arg, callee, callee_iso, isolated_only, captured_by: None, opened };
            self.spawn_sites.push(SpawnSite {
                at,
                closure: at,
                kind: SpawnKind::Send,
                ctx: ctx.clone(),
                ty: None,
                caps: vec![(root, ident, ident)],
                nonsendable: nonsendable.clone(),
                send: Some(info),
                async_let: None,
                boxed_caps: HashSet::default(),
                parts: vec![],
                part_of: None,
            });
        }
    }

    /// An argument a call can send: a local, `self`, or a stored property of either, of a type
    /// that is not Sendable. Its name as swiftc writes it, its root's, and where the root is.
    fn sent_arg(&self, e: &Expr) -> Option<(String, String, Span)> {
        let mut x = e;
        while let ExprKind::Paren(b) | ExprKind::Ownership(_, b) = &x.kind {
            x = b;
        }
        // (a closure's `$0` too)
        let local = |n: &str| n.starts_with("__dollar") || self.fns.last().is_some_and(|f| f.locals.contains(n));
        let p = place_root(x)?;
        if matches!(x.kind, ExprKind::OptionalChain(_) | ExprKind::ForceUnwrap(_)) {
            return None;
        }
        let t = self.type_of(x)?;
        if !self.region_non_sendable(&t) {
            return None;
        }
        // (an element is a value without a name)
        let element = matches!(x.kind, ExprKind::Subscript(..));
        let snippet = || {
            if element {
                return Some(format!("value of non-Sendable type '{}'", super::globals::type_source(&self.norm_ty(&t))));
            }
            self.sess.source_map().span_to_snippet(self.sp(x.span)).ok().map(|s| format!("'{s}'"))
        };
        let (arg, root) = if local(&p.name) || p.name == "self" {
            let arg = if matches!(x.kind, ExprKind::Ident(..) | ExprKind::SelfValue) { format!("'{}'", p.name) } else { snippet()? };
            let arg = if let ExprKind::Dollar(n, _) = &x.kind { format!("'${n}'") } else { arg };
            (arg, p.name.clone())
        } else if matches!(self.implicit_member(&p.name), Some(crate::index::MemberKind::Field)) && !element {
            let s = snippet()?;
            (format!("'self.{}", &s[1..]), "self".to_string())
        } else {
            return None;
        };
        Some((arg, root, p.ident))
    }

    /// The function or method a call names, when the index knows it.
    fn callee_func(&self, c: &Expr, args: &[Arg]) -> Option<crate::index::FuncInfo> {
        let local = |n: &str| self.fns.iter().any(|f| f.locals.contains(n));
        match &c.kind {
            ExprKind::Ident(id, _) => {
                if local(&id.name) {
                    return None;
                }
                if matches!(self.implicit_member(&id.name), Some(crate::index::MemberKind::Method)) {
                    let t = self.self_types.last()?;
                    return self.method_on(t, &id.name, args);
                }
                let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                let cands = self.ix.funcs_by_base.get(&id.name)?;
                cands.iter().find(|f| f.labels == labels).or(if cands.len() == 1 { cands.first() } else { None }).cloned()
            }
            ExprKind::Member(b, m) => {
                let owner = match &b.kind {
                    ExprKind::Ident(t, _) if self.ix.types.contains(&t.name) && !local(&t.name) => t.name.clone(),
                    ExprKind::SelfValue => self.self_types.last()?.clone(),
                    _ => {
                        let t = self.norm_ty(&self.type_of(b)?);
                        // `any P`, `some P`, a generic `T: P`: a requirement of `P`
                        let protos: Vec<String> = match &t.kind {
                            TypeKind::Any(ts) | TypeKind::Some(ts) | TypeKind::Composition(ts) => ts.iter().filter_map(crate::index::type_head_name).collect(),
                            TypeKind::Path(segs) if segs.len() == 1 && !self.generic_protocols(&segs[0].name.name).is_empty() => self.generic_protocols(&segs[0].name.name),
                            _ => vec![],
                        };
                        if let Some(f) = protos.iter().filter(|p| self.ix.protocols.contains_key(*p)).find_map(|p| self.method_on(p, &m.name, args)) {
                            return Some(f);
                        }
                        crate::index::type_head_name(&t)?
                    }
                };
                self.method_on(&owner, &m.name, args)
            }
            _ => None,
        }
    }

    /// The closure's type for a recorded spawn: `() async [throws] -> T`.
    pub(super) fn set_spawn_type(&mut self, site: Option<usize>, throws: bool, value: Option<String>) {
        if let Some(i) = site
            && let Some(v) = value
        {
            self.spawn_sites[i].ty = Some(format!("() async{} -> {v}", if throws { " throws" } else { "" }));
        }
    }

    /// Code of an actor's own (isolated to `self`).
    fn in_actor_code(&self) -> bool {
        !self.fns.iter().any(|f| f.is_static) && self.self_types.last().is_some_and(|t| self.actors.contains(t)) && self.actor_self_isolated()
    }

    /// Is `self` here a value that is not Sendable (an instance of a plain class)?
    fn self_non_sendable(&self) -> bool {
        if self.fns.iter().any(|f| f.is_static || f.init.is_some()) {
            return false;
        }
        let Some(t) = self.self_types.last() else { return false };
        self.region_non_sendable(&crate::index::named_type(t))
    }

    /// Is `t` known not to be Sendable? (A task handle, a `@Sendable` function, including an
    /// `async` one, and a class isolated to a global actor are Sendable.)
    fn region_non_sendable(&self, t: &Type) -> bool {
        let t = self.norm_ty(t);
        match &t.kind {
            TypeKind::Function { effects, .. } if effects.sendable => false,
            TypeKind::Optional(e) | TypeKind::Array(e) => self.region_non_sendable(e),
            TypeKind::Path(s) if s.len() == 1 && (s[0].name.name == "Task" || self.isolations.types.contains_key(&s[0].name.name)) => false,
            _ => self.non_sendable_type(&t),
        }
    }

    /// The position of the `=` between an assignment's sides.
    fn eq_position(&self, lhs: Span, rhs: Span) -> Span {
        let text = self.sess.source_map().span_to_snippet(self.sp(Span::new(lhs.hi, rhs.lo))).unwrap_or_default();
        match text.find('=') {
            Some(i) => Span::new(lhs.hi + i as u32, lhs.hi + i as u32 + 1),
            None => Span::new(lhs.hi, lhs.hi),
        }
    }

    /// After lowering: follow each body that starts a recorded task, and report.
    pub fn check_regions(&mut self, file: &File) {
        if self.spawn_sites.is_empty() || self.diags.iter().any(|d| d.level == rustyswift_syntax::diag::Level::Error) {
            return;
        }
        let mut bodies: Vec<Body> = vec![];
        collect_items(&file.items, &mut bodies);
        // (a `{ @Sendable in … }` value is Sendable, whatever type the lowering gave it)
        let mut sendable_closures: HashSet<String> = HashSet::default();
        sendable_closure_vars(&file.items, &mut sendable_closures);
        // each site belongs to the innermost body around it
        let mut by_body: HashMap<usize, Vec<usize>> = HashMap::default();
        for (i, s) in self.spawn_sites.iter().enumerate() {
            // (a closure's captures belong to its spawn's body)
            if s.part_of.is_some() {
                continue;
            }
            let inner = bodies
                .iter()
                .enumerate()
                .filter(|(_, b)| b.span.lo <= s.at.lo && s.at.hi <= b.span.hi)
                .min_by_key(|(_, b)| b.span.hi - b.span.lo)
                .map(|(j, _)| j);
            if let Some(j) = inner {
                by_body.entry(j).or_default().push(i);
            }
        }
        let mut order: Vec<usize> = by_body.keys().copied().collect();
        order.sort_by_key(|j| bodies[*j].span.lo);
        let sites = std::mem::take(&mut self.spawn_sites);
        let mut out: Vec<Diagnostic> = vec![];
        for j in order {
            let b = &bodies[j];
            let mine = &by_body[&j];
            let mut nonsendable: HashSet<String> = HashSet::default();
            let mine: Vec<usize> = mine.iter().flat_map(|&i| std::iter::once(i).chain(sites[i].parts.iter().copied())).collect();
            for &i in &mine {
                nonsendable.extend(sites[i].nonsendable.iter().filter(|n| !sendable_closures.contains(*n)).cloned());
            }
            let mut declared: HashSet<String> = HashSet::default();
            declared_in_block(b.block, &mut declared);
            // (a `sending` parameter is a value nothing else holds, as a local is)
            declared.extend(b.sending.iter().cloned());
            let src = |a: Span, b: Span| self.eq_position(a, b);
            let mut fl = Flow::checking(&src, &sites, HashMap::default());
            for &i in &mine {
                if sites[i].part_of.is_some() {
                    continue;
                }
                match sites[i].kind {
                    SpawnKind::Send => fl.sends.entry(sites[i].at.lo).or_default().push(i),
                    SpawnKind::AsyncLet => {
                        fl.lets.insert(sites[i].closure.lo, i);
                    }
                    _ => {
                        fl.at.insert(sites[i].at.lo, i);
                    }
                }
            }
            fl.isolated_ctx = mine.iter().any(|&i| !matches!(sites[i].ctx, SpawnCtx::Nonisolated));
            fl.tracked = nonsendable.iter().filter(|n| declared.contains(*n) && (!b.params.contains(*n) || b.sending.contains(*n))).cloned().collect();
            let mut st = State::live();
            for n in &nonsendable {
                if !fl.tracked.contains(n) {
                    st.region.insert(n.clone(), ISOLATED);
                }
            }
            for n in &b.sending {
                if fl.tracked.contains(n) {
                    st.fresh(n);
                }
            }
            fl.block(b.block, &mut st);
            out.extend(self.region_reports(&sites, fl.reports));
        }
        self.diags.extend(out);
    }

    fn region_reports(&self, sites: &[SpawnSite], reports: Vec<Report>) -> Vec<Diagnostic> {
        let warn = self.region_mode == RegionMode::Warn;
        let make = |msg: String, at: Span| {
            if warn { Diagnostic::warning(at, format!("{msg}; this is an error in the Swift 6 language mode")) } else { Diagnostic::error(at, msg) }
        };
        let mut sent = vec![];
        let mut closures = vec![];
        // the reports for a global-actor closure's captures go in the order of the captures, at
        // the place of the first
        let mut reports = reports;
        // (and so do a call's sends: its arguments', then its receiver's)
        let part_key = |r: &Report| match r {
            Report::Sent { site, .. } | Report::Isolated { site, .. } => match sites[*site].part_of {
                Some(p) => Some((p, *site)),
                None if sites[*site].kind == SpawnKind::Send => Some((usize::MAX - sites[*site].at.lo as usize, *site)),
                None => None,
            },
        };
        let first_of: HashMap<usize, usize> = {
            let mut m = HashMap::default();
            for (i, r) in reports.iter().enumerate() {
                if let Some((p, _)) = part_key(r) {
                    m.entry(p).or_insert(i);
                }
            }
            m
        };
        // (stable: other reports keep their order)
        let mut keyed: Vec<(usize, usize, Report)> = reports.drain(..).enumerate().map(|(i, r)| match part_key(&r) {
            Some((p, k)) => (first_of[&p], k, r),
            None => (i, 0, r),
        }).collect();
        keyed.sort_by_key(|(a, b, _)| (*a, *b));
        for (_, _, r) in keyed {
            match r {
                Report::Sent { site, use_at } => {
                    let s = &sites[site];
                    if let Some(note) = sent_note(s) {
                        let name = match &s.send {
                            Some(info) => info.arg.clone(),
                            None => format!("'{}'", s.caps.first().map(|c| c.0.as_str()).unwrap_or_default()),
                        };
                        sent.push(make(format!("sending {name} risks causing data races"), s.at).with_label(s.at, note).with_label(use_at, "access can happen concurrently"));
                        continue;
                    }
                    let Some(ty) = &s.ty else { continue };
                    let callee = match s.kind {
                        SpawnKind::Task => "initializer 'init(name:priority:operation:)'",
                        SpawnKind::Detached => "static method 'detached(name:priority:operation:)'",
                        SpawnKind::AddTask => "instance method 'addTask(priority:operation:)'",
                        SpawnKind::AsyncLet | SpawnKind::Send => continue,
                    };
                    sent.push(
                        make(format!("sending value of non-Sendable type '{ty}' risks causing data races"), s.at)
                            .with_label(s.at, format!("Passing value of non-Sendable type '{ty}' as a 'sending' argument to {callee} risks causing races in between local and caller code"))
                            .with_label(use_at, "access can happen concurrently"),
                    );
                }
                Report::Isolated { site, name, at, ident, merged } => {
                    let s = &sites[site];
                    if let Some(Some((_, Some(_)))) = s.send.as_ref().map(|i| &i.captured_by) {
                        // a capture list's copy of a value the calling code holds
                        sent.push(make("task or actor-isolated value cannot be sent".into(), at_char(s.closure.lo)));
                        continue;
                    }
                    if let Some(note) = isolated_note(s, &name) {
                        let (name, pos) = match &s.send {
                            Some(info) => (info.arg.clone(), s.at),
                            None => (format!("'{name}'"), ident),
                        };
                        let _ = at;
                        sent.push(make(format!("sending {name} risks causing data races"), pos).with_label(pos, note));
                        continue;
                    }
                    let (code, holder) = match &s.ctx {
                        SpawnCtx::Nonisolated => ("code in the current isolation context".to_string(), None),
                        SpawnCtx::Global(g) => (format!("{} code", super::isolation::isolated_words(g)), Some(super::isolation::isolated_words(g))),
                        SpawnCtx::SelfActor => ("'self'-isolated code".into(), Some("'self'-isolated".to_string())),
                    };
                    // (a local in the isolated region is "accessible to" that code; a parameter
                    // or `self` is that isolation's own)
                    let note = match holder {
                        Some(h) if !merged => format!("closure captures {h} '{name}'"),
                        _ => format!("closure captures '{name}' which is accessible to {code}"),
                    };
                    closures.push(
                        make(format!("passing closure as a 'sending' parameter risks causing data races between {code} and concurrent execution of the closure"), s.at).with_label(at, note),
                    );
                }
            }
        }
        // (swiftc reports a body's use-after-send errors before its captured-value ones)
        sent.extend(closures);
        sent
    }
}

/// A function as swiftc names it in these notes: `load()`, `take`, `put(into:)`.
fn swift_fn_name(f: &crate::index::FuncInfo) -> String {
    if f.labels.is_empty() {
        format!("{}()", f.base)
    } else if f.labels.iter().all(|l| l.is_none()) {
        f.base.clone()
    } else {
        format!("{}({})", f.base, f.labels.iter().map(|l| format!("{}:", l.as_deref().unwrap_or("_"))).collect::<String>())
    }
}

/// How a send site's use-after-send note reads (`None` for a task's closure).
fn sent_note(s: &SpawnSite) -> Option<String> {
    let here = match &s.ctx {
        SpawnCtx::Nonisolated => "nonisolated".to_string(),
        SpawnCtx::Global(g) => super::isolation::isolated_words(g),
        SpawnCtx::SelfActor => "actor-isolated".to_string(),
    };
    if let Some(SendInfo { arg, captured_by: Some((c, listed)), .. }) = &s.send {
        return Some(match listed {
            Some(_) => format!("sending {arg} to {c} closure due to closure capture risks causing races in between {c} and {here} uses"),
            None => format!("{arg} is captured by a {c} closure. {c} uses in closure may race against later {here} uses"),
        });
    }
    match (&s.kind, &s.send) {
        (SpawnKind::AsyncLet, _) => {
            let name = s.caps.first().map(|c| c.0.as_str()).unwrap_or_default();
            Some(format!("sending '{name}' into async let risks causing data races between async let uses and local uses"))
        }
        (SpawnKind::Send, Some(info)) if info.callee.is_empty() => Some(format!("{} used after being passed as a 'sending' parameter; Later uses could race", info.arg)),
        (SpawnKind::Send, Some(info)) => {
            Some(format!("sending {} to {} risks causing data races between {} and local {here} uses", info.arg, info.callee, info.callee_iso))
        }
        _ => None,
    }
}

/// How the note reads for a send site's value that the calling code's isolation holds (`None`
/// for a task's closure).
fn isolated_note(s: &SpawnSite, name: &str) -> Option<String> {
    // the isolation that holds the value: `None` for nonisolated code's (task-isolated)
    let holder = match &s.ctx {
        SpawnCtx::Nonisolated => None,
        SpawnCtx::Global(g) => Some(super::isolation::isolated_words(g)),
        SpawnCtx::SelfActor => Some("'self'-isolated".to_string()),
    };
    if let Some(SendInfo { arg, captured_by: Some((c, _)), .. }) = &s.send {
        let here = match &s.ctx {
            SpawnCtx::Nonisolated => return Some(format!("{arg} is captured by a {c} closure. {c} uses in closure may race against code in the current isolation context")),
            SpawnCtx::Global(g) => super::isolation::isolated_words(g),
            SpawnCtx::SelfActor => "actor-isolated".to_string(),
        };
        return Some(format!("{} {arg} is captured by a {c} closure. {c} uses in closure may race against later {here} uses", holder.unwrap_or_default()));
    }
    if let Some(info) = s.send.as_ref().filter(|i| i.opened) {
        return Some(match &holder {
            None => format!("sending {} to {} risks causing races in between code in the current isolation context and {} uses", info.arg, info.callee, info.callee_iso),
            Some(h) => format!("sending {h} {} to {} risks causing races in between {h} and {} uses", info.arg, info.callee, info.callee_iso),
        });
    }
    match (&s.kind, &s.send) {
        (SpawnKind::AsyncLet, _) => Some(match &holder {
            None => format!("sending '{name}' into async let risks causing data races between nonisolated code and code in the current isolation context"),
            Some(h) => format!("sending {h} '{name}' into async let risks causing data races between nonisolated and {h} uses"),
        }),
        (SpawnKind::Send, Some(info)) if info.callee.is_empty() => Some(match &holder {
            None => format!("{} is passed as a 'sending' parameter; Uses in callee may race with code in the current isolation context", info.arg),
            Some(h) => format!("{h} {} is passed as a 'sending' parameter; Uses in callee may race with later {h} uses", info.arg),
        }),
        (SpawnKind::Send, Some(info)) => Some(match &holder {
            None => format!("sending {} to {} risks causing data races between {} code and code in the current isolation context", info.arg, info.callee, info.callee_iso),
            Some(h) => format!("sending {h} {} to {} risks causing data races between {} and {h} uses", info.arg, info.callee, info.callee_iso),
        }),
        _ => None,
    }
}

/// The region every parameter, captured value and `self` of the body belongs to: the code
/// that runs the body can reach it, so it can never be sent.
const ISOLATED: u32 = 0;

/// A function's, accessor's or closure's body.
struct Body<'a> {
    span: Span,
    params: HashSet<String>,
    /// the `sending` parameters
    sending: HashSet<String>,
    block: &'a Block,
}

/// The names of the variables a `{ @Sendable in … }` closure initializes, in functions and
/// top-level code (not inside closures).
fn sendable_closure_vars(items: &[Item], out: &mut HashSet<String>) {
    fn block(b: &Block, out: &mut HashSet<String>) {
        for s in &b.stmts {
            stmt(s, out);
        }
    }
    fn stmt(s: &Stmt, out: &mut HashSet<String>) {
        match &s.kind {
            StmtKind::Item(it) => sendable_closure_vars(std::slice::from_ref(&**it), out),
            StmtKind::Guard { else_block: b, .. } | StmtKind::While { body: b, .. } | StmtKind::Repeat { body: b, .. } | StmtKind::For { body: b, .. } | StmtKind::Defer(b) => block(b, out),
            StmtKind::Do { body, catches } => {
                block(body, out);
                for c in catches {
                    block(&c.body, out);
                }
            }
            StmtKind::Labeled(_, s) => stmt(s, out),
            StmtKind::Expr(Expr { kind: ExprKind::If(i), .. }) => {
                block(&i.then_block, out);
                if let Some(ElseBranch::Block(b)) = &i.else_branch {
                    block(b, out);
                }
            }
            _ => {}
        }
    }
    for it in items {
        match &it.kind {
            ItemKind::Var(v) => {
                if let Some(Expr { kind: ExprKind::Closure(c), .. }) = &v.init
                    && c.sendable
                {
                    out.extend(super::expr::bound_names(&v.pattern));
                }
            }
            ItemKind::Func(f) => {
                if let Some(b) = &f.body {
                    block(b, out);
                }
            }
            ItemKind::Init(f) => {
                if let Some(b) = &f.body {
                    block(b, out);
                }
            }
            ItemKind::Struct(d) | ItemKind::Class(d) => sendable_closure_vars(&d.members, out),
            ItemKind::Enum(d) => sendable_closure_vars(&d.members, out),
            ItemKind::Extension(d) => sendable_closure_vars(&d.members, out),
            ItemKind::Stmt(s) => stmt(s, out),
            _ => {}
        }
    }
}

fn param_names(ps: &[Param]) -> HashSet<String> {
    ps.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect()
}

fn sending_names(ps: &[Param]) -> HashSet<String> {
    ps.iter().filter(|p| p.sending).filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect()
}

fn collect_items<'a>(items: &'a [Item], out: &mut Vec<Body<'a>>) {
    for it in items {
        collect_item(it, out);
    }
}

fn collect_item<'a>(it: &'a Item, out: &mut Vec<Body<'a>>) {
    match &it.kind {
        ItemKind::Func(f) => {
            if let Some(b) = &f.body {
                out.push(Body { span: b.span, params: param_names(&f.params), sending: sending_names(&f.params), block: b });
                collect_block(b, out);
            }
        }
        ItemKind::Init(f) => {
            if let Some(b) = &f.body {
                out.push(Body { span: b.span, params: param_names(&f.params), sending: sending_names(&f.params), block: b });
                collect_block(b, out);
            }
        }
        ItemKind::Deinit(b) => {
            out.push(Body { span: b.span, params: HashSet::default(), sending: HashSet::default(), block: b });
            collect_block(b, out);
        }
        ItemKind::Var(v) => {
            if let Some(e) = &v.init {
                collect_expr(e, out);
            }
            for b in [&v.getter].into_iter().flatten() {
                out.push(Body { span: b.span, params: HashSet::default(), sending: HashSet::default(), block: b });
                collect_block(b, out);
            }
            for a in [&v.setter, &v.will_set, &v.did_set].into_iter().flatten() {
                out.push(Body { span: a.body.span, params: a.param.iter().map(|p| p.name.clone()).collect(), sending: HashSet::default(), block: &a.body });
                collect_block(&a.body, out);
            }
        }
        ItemKind::Subscript(s) => {
            if let Some(b) = &s.getter {
                out.push(Body { span: b.span, params: param_names(&s.params), sending: HashSet::default(), block: b });
                collect_block(b, out);
            }
            if let Some(a) = &s.setter {
                let mut ps = param_names(&s.params);
                ps.extend(a.param.iter().map(|p| p.name.clone()));
                out.push(Body { span: a.body.span, params: ps, sending: HashSet::default(), block: &a.body });
                collect_block(&a.body, out);
            }
        }
        ItemKind::Struct(d) | ItemKind::Class(d) => collect_items(&d.members, out),
        ItemKind::Enum(d) => collect_items(&d.members, out),
        ItemKind::Extension(d) => collect_items(&d.members, out),
        ItemKind::Protocol(d) => collect_items(&d.members, out),
        ItemKind::Stmt(s) => collect_stmt(s, out),
        _ => {}
    }
}

fn collect_block<'a>(b: &'a Block, out: &mut Vec<Body<'a>>) {
    for s in &b.stmts {
        collect_stmt(s, out);
    }
}

fn collect_stmt<'a>(s: &'a Stmt, out: &mut Vec<Body<'a>>) {
    match &s.kind {
        StmtKind::Item(it) => collect_item(it, out),
        StmtKind::Expr(e) | StmtKind::Throw(e) | StmtKind::Return(Some(e)) => collect_expr(e, out),
        StmtKind::Guard { conds, else_block } => {
            collect_conds(conds, out);
            collect_block(else_block, out);
        }
        StmtKind::While { conds, body, .. } => {
            collect_conds(conds, out);
            collect_block(body, out);
        }
        StmtKind::Repeat { body, cond, .. } => {
            collect_block(body, out);
            collect_expr(cond, out);
        }
        StmtKind::For { seq, where_clause, body, .. } => {
            collect_expr(seq, out);
            if let Some(w) = where_clause {
                collect_expr(w, out);
            }
            collect_block(body, out);
        }
        StmtKind::Do { body, catches } => {
            collect_block(body, out);
            for c in catches {
                collect_block(&c.body, out);
            }
        }
        StmtKind::Defer(b) => collect_block(b, out),
        StmtKind::Labeled(_, s) => collect_stmt(s, out),
        _ => {}
    }
}

fn collect_conds<'a>(cs: &'a [Condition], out: &mut Vec<Body<'a>>) {
    for c in cs {
        match c {
            Condition::Expr(e) | Condition::Case { init: e, .. } => collect_expr(e, out),
            Condition::OptionalBinding { init: Some(e), .. } => collect_expr(e, out),
            _ => {}
        }
    }
}

fn collect_expr<'a>(e: &'a Expr, out: &mut Vec<Body<'a>>) {
    match &e.kind {
        ExprKind::Closure(c) => {
            let params = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
            out.push(Body { span: c.body.span, params, sending: HashSet::default(), block: &c.body });
            collect_block(&c.body, out);
        }
        ExprKind::If(i) => {
            collect_conds(&i.conds, out);
            collect_block(&i.then_block, out);
            match &i.else_branch {
                Some(ElseBranch::If(e)) => collect_expr(e, out),
                Some(ElseBranch::Block(b)) => collect_block(b, out),
                None => {}
            }
        }
        ExprKind::Switch(s) => {
            collect_expr(&s.subject, out);
            for c in &s.cases {
                for st in &c.body {
                    collect_stmt(st, out);
                }
            }
        }
        _ => each_child(e, &mut |x| collect_expr(x, out)),
    }
}

/// The direct subexpressions of `e`, in evaluation order (not a closure's body, an `if`'s or a
/// `switch`'s).
fn each_child<'a>(e: &'a Expr, f: &mut dyn FnMut(&'a Expr)) {
    match &e.kind {
        ExprKind::Member(b, _) | ExprKind::Specialize(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Unary(_, b) | ExprKind::Cast(b, _, _)
        | ExprKind::InOut(b) | ExprKind::Try(_, b) | ExprKind::Await(b) | ExprKind::Ownership(_, b) | ExprKind::Paren(b) => f(b),
        ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => {
            f(c);
            args.iter().for_each(|a| f(&a.value));
        }
        ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => {
            f(a);
            f(b);
        }
        ExprKind::Ternary(a, b, c) => {
            f(a);
            f(b);
            f(c);
        }
        ExprKind::Tuple(args) => args.iter().for_each(|a| f(&a.value)),
        ExprKind::Array(es) => es.iter().for_each(f),
        ExprKind::Dictionary(ps) => ps.iter().for_each(|(k, v)| {
            f(k);
            f(v);
        }),
        ExprKind::Str(parts) => parts.iter().for_each(|p| {
            if let StrPart::Interp(x) = p {
                f(x)
            }
        }),
        ExprKind::Range(a, b, _) => {
            if let Some(a) = a {
                f(a);
            }
            if let Some(b) = b {
                f(b);
            }
        }
        _ => {}
    }
}

/// Every name a body binds (at any depth, outside nested closures): its locals.
fn declared_in_block(b: &Block, out: &mut HashSet<String>) {
    for s in &b.stmts {
        declared_in_stmt(s, out);
    }
}

fn declare_pattern(p: &Pattern, out: &mut HashSet<String>) {
    out.extend(super::expr::bound_names(p));
}

fn declared_in_stmt(s: &Stmt, out: &mut HashSet<String>) {
    match &s.kind {
        StmtKind::Item(it) => match &it.kind {
            ItemKind::Var(v) => {
                declare_pattern(&v.pattern, out);
                if let Some(e) = &v.init {
                    declared_in_expr(e, out);
                }
            }
            ItemKind::Func(f) => {
                out.insert(f.name.name.clone());
            }
            _ => {}
        },
        StmtKind::Expr(e) | StmtKind::Throw(e) | StmtKind::Return(Some(e)) => declared_in_expr(e, out),
        StmtKind::Guard { conds, else_block } => {
            declared_in_conds(conds, out);
            declared_in_block(else_block, out);
        }
        StmtKind::While { conds, body, .. } => {
            declared_in_conds(conds, out);
            declared_in_block(body, out);
        }
        StmtKind::Repeat { body, .. } | StmtKind::Defer(body) => declared_in_block(body, out),
        StmtKind::For { pattern, body, .. } => {
            declare_pattern(pattern, out);
            declared_in_block(body, out);
        }
        StmtKind::Do { body, catches } => {
            declared_in_block(body, out);
            for c in catches {
                out.insert("error".into());
                for p in &c.patterns {
                    declare_pattern(p, out);
                }
                declared_in_block(&c.body, out);
            }
        }
        StmtKind::Labeled(_, s) => declared_in_stmt(s, out),
        _ => {}
    }
}

fn declared_in_conds(cs: &[Condition], out: &mut HashSet<String>) {
    for c in cs {
        match c {
            Condition::Expr(e) => declared_in_expr(e, out),
            Condition::OptionalBinding { pattern, init, .. } => {
                declare_pattern(pattern, out);
                if let Some(e) = init {
                    declared_in_expr(e, out);
                }
            }
            Condition::Case { pattern, init, .. } => {
                declare_pattern(pattern, out);
                declared_in_expr(init, out);
            }
        }
    }
}

fn declared_in_expr(e: &Expr, out: &mut HashSet<String>) {
    match &e.kind {
        ExprKind::Closure(_) => {}
        ExprKind::If(i) => {
            declared_in_conds(&i.conds, out);
            declared_in_block(&i.then_block, out);
            match &i.else_branch {
                Some(ElseBranch::If(e)) => declared_in_expr(e, out),
                Some(ElseBranch::Block(b)) => declared_in_block(b, out),
                None => {}
            }
        }
        ExprKind::Switch(s) => {
            declared_in_expr(&s.subject, out);
            for c in &s.cases {
                for i in &c.items {
                    declare_pattern(&i.pattern, out);
                }
                for st in &c.body {
                    declared_in_stmt(st, out);
                }
            }
        }
        _ => each_child(e, &mut |x| declared_in_expr(x, out)),
    }
}

/// What the flow found.
enum Report {
    /// the region a spawn sent is used afterwards, first at `use_at`
    Sent { site: usize, use_at: Span },
    /// a spawn's closure captures `name`, which the body's own code can reach (first used at
    /// `at`, written at `ident`)
    Isolated { site: usize, name: String, at: Span, ident: Span, merged: bool },
}

/// The regions at one point of a body: each tracked value's region (`ISOLATED` for the
/// parameters' and captured values'), and the values a spawn has sent (with that spawn).
#[derive(Clone, Default)]
struct State {
    live: bool,
    region: HashMap<String, u32>,
    next: u32,
    sent: HashMap<String, usize>,
}

impl State {
    fn live() -> State {
        State { live: true, next: ISOLATED + 1, ..State::default() }
    }

    fn dead() -> State {
        State::default()
    }

    fn fresh(&mut self, name: &str) {
        self.sent.remove(name);
        let r = self.next;
        self.next += 1;
        self.region.insert(name.to_string(), r);
    }

    /// One region for `a` and `b`; when either was sent, so is the other.
    fn merge(&mut self, a: &str, b: &str) {
        let (Some(&ra), Some(&rb)) = (self.region.get(a), self.region.get(b)) else { return };
        if ra == rb {
            return;
        }
        let (keep, drop) = (ra.min(rb), ra.max(rb));
        for r in self.region.values_mut() {
            if *r == drop {
                *r = keep;
            }
        }
        let site = self.sent.get(a).or_else(|| self.sent.get(b)).copied();
        if let Some(site) = site {
            let members: Vec<String> = self.region.iter().filter(|(_, r)| **r == keep).map(|(n, _)| n.clone()).collect();
            for n in members {
                self.sent.entry(n).or_insert(site);
            }
        }
    }

    fn merge_all(&mut self, names: &[String]) {
        for w in names.windows(2) {
            self.merge(&w[0], &w[1]);
        }
    }

    /// The paths of `a` and `b` meet: a value sent on either may have been sent; regions merged
    /// on either are merged.
    fn join(a: State, b: State) -> State {
        if !a.live {
            return State { next: a.next.max(b.next), ..b };
        }
        if !b.live {
            return State { next: a.next.max(b.next), ..a };
        }
        let mut out = a;
        out.next = out.next.max(b.next);
        for n in b.region.keys() {
            if !out.region.contains_key(n) {
                let r = out.next;
                out.next += 1;
                out.region.insert(n.clone(), r);
            }
        }
        let mut groups: HashMap<u32, Vec<String>> = HashMap::default();
        for (n, r) in &b.region {
            groups.entry(*r).or_default().push(n.clone());
        }
        let mut groups: Vec<(u32, Vec<String>)> = groups.into_iter().collect();
        groups.sort();
        for (r, mut g) in groups {
            g.sort();
            if r == ISOLATED {
                g.push(String::new());
                out.region.insert(String::new(), ISOLATED);
            }
            out.merge_all(&g);
            out.region.remove("");
        }
        for (n, s) in b.sent {
            out.sent.entry(n).or_insert(s);
        }
        out
    }
}

/// Methods that change the value they are called on: a call through a stored property
/// (`c.items.append(x)`) accesses it from its root (swiftc reports the root's position).
const MUTATING: &[&str] = &[
    "append",
    "insert",
    "remove",
    "removeAll",
    "removeFirst",
    "removeLast",
    "popLast",
    "popFirst",
    "sort",
    "reverse",
    "shuffle",
    "swapAt",
    "updateValue",
    "removeValue",
    "merge",
    "formUnion",
    "formIntersection",
    "subtract",
    "reserveCapacity",
    "replaceSubrange",
    "toggle",
    "negate",
];

/// Where a `break` or a throw goes.
enum Exit {
    /// a loop or a `switch`: its `break`s go after it
    Breakable(State),
    /// a `do` with `catch` clauses: its throws go there
    Catch(State),
}

/// Follows a body in evaluation order. Also used to list the outer values a closure uses, with
/// the position of each first use (`collecting`).
struct Flow<'a> {
    eq: &'a dyn Fn(Span, Span) -> Span,
    sites: &'a [SpawnSite],
    /// spawn sites of this body, by the callee's position
    at: HashMap<u32, usize>,
    /// send sites of this body, by the callee's position
    sends: HashMap<u32, Vec<usize>>,
    /// `async let` sites of this body, by the initializer's position
    lets: HashMap<u32, usize>,
    /// the `async let` names seen, with their sites
    let_names: HashMap<String, usize>,
    /// non-Sendable locals of this body
    tracked: HashSet<String>,
    collect: bool,
    /// (name, position of the use, position of the name itself)
    collected: Vec<(String, Span, Span)>,
    exits: Vec<Exit>,
    /// the loops whose body runs a second time (`repeat`)
    second_runs: Vec<Span>,
    reports: Vec<Report>,
    reported: HashSet<usize>,
    /// the nested functions in scope: what each uses from outside, with the first use there
    local_fns: HashMap<String, Vec<(String, Span)>>,
    /// (collecting) the values used only through a nested function
    via_fn: HashSet<String>,
    /// the body runs with an actor's isolation: a closure it makes is that actor's
    isolated_ctx: bool,
}

/// What a nested function uses from outside (through the nested functions it uses too), each
/// with its first use.
fn local_fn_captures(f: &FuncDecl, eq: &dyn Fn(Span, Span) -> Span, fns: &HashMap<String, Vec<(String, Span)>>) -> Vec<(String, Span)> {
    let Some(body) = &f.body else { return vec![] };
    let mut own: HashSet<String> = f.params.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
    declared_in_block(body, &mut own);
    let mut fl = Flow::collecting(eq);
    fl.local_fns = fns.clone();
    // (a recursive call is not a use of anything else)
    fl.local_fns.insert(f.name.name.clone(), vec![]);
    fl.block(body, &mut State::live());
    fl.collected.into_iter().filter(|(n, _, _)| !own.contains(n) && *n != f.name.name).map(|(n, pos, _)| (n, pos)).collect()
}

/// The position of the first use of `name` in `b` (`[c] in` closures).
fn fl_first(b: &Block, name: &str, eq: &dyn Fn(Span, Span) -> Span) -> Option<Span> {
    let mut fl = Flow::collecting(eq);
    fl.block(b, &mut State::live());
    fl.collected.into_iter().find(|(n, _, _)| n == name).map(|(_, s, _)| s)
}

/// A one-character span at `lo`.
fn at_char(lo: u32) -> Span {
    Span::new(lo, lo + 1)
}

impl<'a> Flow<'a> {
    fn collecting(eq: &'a dyn Fn(Span, Span) -> Span) -> Flow<'a> {
        Flow {
            eq,
            sites: &[],
            at: HashMap::default(),
            sends: HashMap::default(),
            lets: HashMap::default(),
            let_names: HashMap::default(),
            tracked: HashSet::default(),
            collect: true,
            collected: vec![],
            exits: vec![],
            second_runs: vec![],
            reports: vec![],
            reported: HashSet::default(),
            local_fns: HashMap::default(),
            via_fn: HashSet::default(),
            isolated_ctx: false,
        }
    }

    /// The tracked names `name` stands for: a nested function's, the values it uses.
    fn names_of(&self, names: &[String]) -> Vec<String> {
        let mut out = vec![];
        for n in names {
            match self.local_fns.get(n) {
                Some(caps) => out.extend(caps.iter().map(|(c, _)| c.clone())),
                None => out.push(n.clone()),
            }
        }
        out
    }

    fn checking(eq: &'a dyn Fn(Span, Span) -> Span, sites: &'a [SpawnSite], at: HashMap<u32, usize>) -> Flow<'a> {
        Flow { collect: false, sites, at, ..Flow::collecting(eq) }
    }

    fn use_name(&mut self, name: &str, pos: Span, st: &mut State) {
        self.use_at(name, pos, pos, st);
    }

    /// A use of `name` at `pos`; `ident` is where the name itself is written.
    fn use_at(&mut self, name: &str, pos: Span, ident: Span, st: &mut State) {
        // a nested function, called or used as a value, uses what it captures (written in it)
        if let Some(caps) = self.local_fns.get(name).cloned() {
            for (c, cpos) in caps {
                if self.collect {
                    if !self.collected.iter().any(|(n, _, _)| *n == c) {
                        self.via_fn.insert(c.clone());
                        self.collected.push((c, cpos, cpos));
                    }
                } else {
                    self.use_at(&c, pos, cpos, st);
                }
            }
            return;
        }
        if self.collect {
            if !self.collected.iter().any(|(n, _, _)| n == name) {
                self.collected.push((name.to_string(), pos, ident));
            }
            return;
        }
        if !st.live {
            return;
        }
        if let Some(&site) = st.sent.get(name) {
            self.report_sent(site, pos, st);
        }
        // reading an `async let` awaits its child: what the child took is no longer in use
        if let Some(&site) = self.let_names.get(name) {
            st.sent.retain(|_, s| *s != site);
        }
    }

    fn report_sent(&mut self, site: usize, pos: Span, st: &mut State) {
        // a value a spawn in a loop sent, used again in the loop's next iteration: swiftc
        // reports the spawn itself (a global-actor closure's capture: the closure)
        let s = &self.sites[site];
        let at = if s.part_of.is_some() { at_char(s.closure.lo) } else { s.at };
        let pos = if self.second_runs.iter().any(|l| l.lo <= at.lo && at.hi <= l.hi) { at } else { pos };
        if self.reported.insert(site) {
            self.reports.push(Report::Sent { site, use_at: pos });
        }
        st.sent.retain(|_, s| *s != site);
    }

    /// `name` gets a new value, which `flows` reach.
    fn bind(&mut self, name: &str, flows: &[String], st: &mut State) {
        if self.collect || !st.live {
            return;
        }
        if !self.tracked.contains(name) {
            st.sent.remove(name);
            st.region.remove(name);
            return;
        }
        st.fresh(name);
        for f in self.names_of(flows) {
            st.merge(name, &f);
        }
    }

    fn merge(&mut self, names: &[String], st: &mut State) {
        if self.collect || !st.live {
            return;
        }
        let ns: Vec<String> = self.names_of(names).into_iter().filter(|n| st.region.contains_key(n)).collect();
        st.merge_all(&ns);
    }

    fn block(&mut self, b: &Block, st: &mut State) {
        for s in &b.stmts {
            self.stmt(s, st);
        }
        // a `defer` runs at the end of its block: what it uses is used there, at the `defer`
        for s in b.stmts.iter().rev() {
            if let StmtKind::Defer(d) = &s.kind {
                let mut inner = Flow::collecting(self.eq);
                inner.local_fns = self.local_fns.clone();
                inner.block(d, &mut State::live());
                let mut own = HashSet::default();
                declared_in_block(d, &mut own);
                for (n, _, ident) in inner.collected {
                    if !own.contains(&n) {
                        self.use_at(&n, Span::new(s.span.lo, s.span.lo + 5), ident, st);
                    }
                }
            }
        }
    }

    /// The current path leaves for `break` (`true`) or a throw.
    fn leave(&mut self, brk: bool, st: &mut State) {
        if st.live {
            let target = self.exits.iter_mut().rev().find(|x| matches!(x, Exit::Breakable(_)) == brk);
            if let Some(Exit::Breakable(s) | Exit::Catch(s)) = target {
                *s = State::join(std::mem::take(s), st.clone());
            }
        }
    }

    fn stmt(&mut self, s: &Stmt, st: &mut State) {
        match &s.kind {
            StmtKind::Item(it) => {
                if let ItemKind::Var(v) = &it.kind
                    && it.mods.is_async
                    && let Some(init) = &v.init
                    && let Some(&i) = self.lets.get(&init.span.lo)
                {
                    self.spawn(i, st);
                    if let Some(n) = &self.sites[i].async_let {
                        self.let_names.insert(n.clone(), i);
                    }
                } else if let ItemKind::Func(f) = &it.kind {
                    let caps = local_fn_captures(f, self.eq, &self.local_fns);
                    self.local_fns.insert(f.name.name.clone(), caps);
                } else if let ItemKind::Var(v) = &it.kind {
                    let flows = match &v.init {
                        Some(e) => self.init_flows(e, st),
                        None => vec![],
                    };
                    // a local closure (`let f = { c.n }`) is not Sendable, unless it is `@Sendable`
                    let sendable_ty = matches!(&v.ty, Some(Type { kind: TypeKind::Function { effects, .. }, .. }) if effects.sendable);
                    if let Some(Expr { kind: ExprKind::Closure(c), .. }) = &v.init
                        && !self.collect
                        && !sendable_ty
                        && !c.sendable
                    {
                        self.tracked.extend(super::expr::bound_names(&v.pattern));
                    }
                    // (and so is a nested function's value, `let g = work`)
                    if let Some(Expr { kind: ExprKind::Ident(id, _), .. }) = &v.init
                        && !self.collect
                        && self.local_fns.get(&id.name).is_some_and(|c| !c.is_empty())
                    {
                        self.tracked.extend(super::expr::bound_names(&v.pattern));
                    }
                    for n in super::expr::bound_names(&v.pattern) {
                        self.bind(&n, &flows, st);
                    }
                    // a closure isolated code makes is in that code's region
                    if self.isolated_ctx
                        && !self.collect
                        && st.live
                        && matches!(&v.init, Some(Expr { kind: ExprKind::Closure(c), .. }) if !c.sendable)
                        && !sendable_ty
                    {
                        for n in super::expr::bound_names(&v.pattern) {
                            if let Some(&r) = st.region.get(&n) {
                                for x in st.region.values_mut() {
                                    if *x == r {
                                        *x = ISOLATED;
                                    }
                                }
                            }
                        }
                    }
                }
            }
            StmtKind::Expr(e) => {
                self.expr(e, st);
            }
            StmtKind::Return(e) => {
                if let Some(e) = e {
                    self.expr(e, st);
                }
                st.live = false;
            }
            StmtKind::Throw(e) => {
                self.expr(e, st);
                self.leave(false, st);
                st.live = false;
            }
            StmtKind::Break(label) => {
                if label.is_none() {
                    self.leave(true, st);
                }
                st.live = false;
            }
            StmtKind::Continue(_) => st.live = false,
            StmtKind::Fallthrough | StmtKind::Defer(_) => {}
            StmtKind::Guard { conds, else_block } => {
                self.conds(conds, st);
                let mut e = st.clone();
                self.block(else_block, &mut e);
            }
            StmtKind::While { conds, body, .. } => {
                self.repeat(s.span, st, &mut |fl, s| {
                    fl.conds(conds, s);
                    fl.block(body, s);
                });
            }
            StmtKind::Repeat { body, cond, .. } => {
                self.repeat(s.span, st, &mut |fl, s| {
                    fl.block(body, s);
                    fl.expr(cond, s);
                });
            }
            StmtKind::For { pattern, seq, where_clause, body, .. } => {
                let flows = self.expr(seq, st);
                let names = super::expr::bound_names(pattern);
                self.repeat(s.span, st, &mut |fl, s| {
                    for n in &names {
                        fl.bind(n, &flows, s);
                    }
                    if let Some(w) = where_clause {
                        fl.expr(w, s);
                    }
                    fl.block(body, s);
                });
            }
            StmtKind::Do { body, catches } => {
                let entry = st.clone();
                if catches.is_empty() {
                    self.block(body, st);
                    return;
                }
                self.exits.push(Exit::Catch(State::dead()));
                self.block(body, st);
                let Some(Exit::Catch(thrown)) = self.exits.pop() else { return };
                let caught = State::join(entry, thrown);
                for c in catches {
                    let mut cs = caught.clone();
                    if let Some(w) = &c.where_clause {
                        self.expr(w, &mut cs);
                    }
                    self.block(&c.body, &mut cs);
                    *st = State::join(std::mem::take(st), cs);
                }
            }
            StmtKind::Labeled(_, s) => self.stmt(s, st),
        }
    }

    /// A loop: its body may run any number of times, so it runs once on the entry state and
    /// once more on what the first run leaves (a value sent in one iteration and used in the
    /// next). A `break` leaves for after the loop.
    fn repeat(&mut self, span: Span, st: &mut State, body: &mut dyn FnMut(&mut Self, &mut State)) {
        let entry = st.clone();
        self.exits.push(Exit::Breakable(State::dead()));
        let mut first = entry.clone();
        body(self, &mut first);
        let mut second = State::join(entry.clone(), first.clone());
        self.second_runs.push(span);
        body(self, &mut second);
        self.second_runs.pop();
        let broken = match self.exits.pop() {
            Some(Exit::Breakable(s)) => s,
            _ => State::dead(),
        };
        let after = State::join(State::join(first, second), broken);
        *st = State::join(entry, after);
    }

    fn conds(&mut self, cs: &[Condition], st: &mut State) {
        for c in cs {
            match c {
                Condition::Expr(e) => {
                    self.expr(e, st);
                }
                Condition::OptionalBinding { pattern, init, .. } => {
                    let flows = match init {
                        Some(e) => self.init_flows(e, st),
                        None => {
                            // `if let x`: reads `x`
                            if let PatternKind::Ident(id) = &pattern.kind {
                                self.use_name(&id.name, id.span, st);
                                vec![id.name.clone()]
                            } else {
                                vec![]
                            }
                        }
                    };
                    for n in super::expr::bound_names(pattern) {
                        self.bind(&n, &flows, st);
                    }
                }
                Condition::Case { pattern, init, .. } => {
                    let flows = self.expr(init, st);
                    for n in super::expr::bound_names(pattern) {
                        self.bind(&n, &flows, st);
                    }
                }
            }
        }
    }

    /// An initializer's value: a property read of a local (`let k = c.child`) is in the local's
    /// region. (Elsewhere a property read is taken to give a Sendable value: `f(c.count)`.)
    fn init_flows(&mut self, e: &Expr, st: &mut State) -> Vec<String> {
        let mut flows = self.expr(e, st);
        let mut x = e;
        while let ExprKind::Try(_, b) | ExprKind::Await(b) | ExprKind::Paren(b) | ExprKind::ForceUnwrap(b) | ExprKind::Ownership(_, b) = &x.kind {
            x = b;
        }
        if let ExprKind::Member(..) = &x.kind
            && let Some(p) = place_root(x)
        {
            flows.push(p.name);
        }
        flows
    }

    /// Evaluate `e`; returns the tracked values its result may reach.
    fn expr(&mut self, e: &Expr, st: &mut State) -> Vec<String> {
        match &e.kind {
            ExprKind::Ident(id, _) => {
                self.use_name(&id.name, id.span, st);
                vec![id.name.clone()]
            }
            ExprKind::SelfValue => {
                self.use_name("self", e.span, st);
                vec!["self".into()]
            }
            ExprKind::Dollar(n, _) => {
                let name = format!("__dollar{n}");
                self.use_name(&name, e.span, st);
                vec![name]
            }
            ExprKind::Member(b, name) => {
                match place_root(b) {
                    // a property read of a local: at the property's name (at the `?` of `c?.n`)
                    Some(p) => {
                        self.chain_inner(b, st);
                        let pos = match (&b.kind, p.first) {
                            (ExprKind::OptionalChain(_), _) => at_char(b.span.hi - 1),
                            (_, Some(first)) => first,
                            (_, None) => name.span,
                        };
                        self.use_at(&p.name, pos, p.ident, st);
                    }
                    None => {
                        self.expr(b, st);
                    }
                }
                vec![]
            }
            ExprKind::Call(callee, args) => self.call(callee, args, st),
            ExprKind::Subscript(b, args) => {
                let flows = self.expr(b, st);
                for a in args {
                    self.expr(&a.value, st);
                }
                flows
            }
            ExprKind::Assign(op, lhs, rhs) => {
                if !self.collect && matches!(lhs.kind, ExprKind::Discard) && matches!(rhs.kind, ExprKind::Ident(..)) {
                    // `_ = x` does nothing with `x` (a closure still captures it)
                    return vec![];
                }
                // `_ = x.n` reads `x` at the `=`
                if matches!(lhs.kind, ExprKind::Discard)
                    && let ExprKind::Member(b, _) = &rhs.kind
                    && super::class::walk_expr(b, &mut |e| !matches!(e.kind, ExprKind::OptionalChain(_)))
                    && let Some(p) = place_root(rhs)
                {
                    self.chain_inner(b, st);
                    let pos = (self.eq)(lhs.span, rhs.span);
                    self.use_at(&p.name, pos, p.ident, st);
                    return vec![];
                }
                let flows = self.expr(rhs, st);
                if let Some(p) = place_root(lhs) {
                    self.chain_inner(lhs, st);
                    let pos = if *op == AssignOp::Assign { (self.eq)(lhs.span, rhs.span) } else { p.ident };
                    // (a new value for a local replaces the one that was sent: not a use)
                    let replaced = *op == AssignOp::Assign && matches!(lhs.kind, ExprKind::Ident(..));
                    if !replaced {
                        self.use_at(&p.name, pos, p.ident, st);
                    }
                    if matches!(lhs.kind, ExprKind::Ident(..)) && *op == AssignOp::Assign {
                        self.bind(&p.name, &flows, st);
                    } else {
                        let mut all = flows;
                        all.push(p.name);
                        self.merge(&all, st);
                    }
                } else if !matches!(lhs.kind, ExprKind::Discard) {
                    self.expr(lhs, st);
                }
                vec![]
            }
            ExprKind::Tuple(args) => {
                let mut flows = vec![];
                for a in args {
                    match &a.value.kind {
                        ExprKind::Ident(id, _) => {
                            // a tuple of plain values is made at its `(`
                            self.use_at(&id.name, at_char(e.span.lo), id.span, st);
                            flows.push(id.name.clone());
                        }
                        _ => flows.extend(self.expr(&a.value, st)),
                    }
                }
                flows
            }
            ExprKind::Array(es) => {
                let mut flows = vec![];
                for x in es {
                    flows.extend(self.expr(x, st));
                }
                flows
            }
            ExprKind::Dictionary(ps) => {
                let mut flows = vec![];
                for (k, v) in ps {
                    flows.extend(self.expr(k, st));
                    flows.extend(self.expr(v, st));
                }
                flows
            }
            ExprKind::Try(TryKind::Plain, b) => {
                let flows = self.expr(b, st);
                // (a throw from here goes to the enclosing `catch`)
                self.leave(false, st);
                flows
            }
            ExprKind::Paren(b)
            | ExprKind::Try(_, b)
            | ExprKind::Await(b)
            | ExprKind::ForceUnwrap(b)
            | ExprKind::OptionalChain(b)
            | ExprKind::Ownership(_, b)
            | ExprKind::Cast(b, _, _)
            | ExprKind::InOut(b) => self.expr(b, st),
            ExprKind::Binary(op, a, b) => {
                let fa = self.expr(a, st);
                let fb = self.expr(b, st);
                if *op == BinOp::NilCoalesce { [fa, fb].concat() } else { vec![] }
            }
            ExprKind::Ternary(c, a, b) => {
                self.expr(c, st);
                let fa = self.expr(a, st);
                let fb = self.expr(b, st);
                [fa, fb].concat()
            }
            ExprKind::Closure(c) => self.closure(c, e.span, st),
            ExprKind::If(i) => {
                self.if_expr(i, st);
                vec![]
            }
            ExprKind::Switch(s) => {
                let flows = self.expr(&s.subject, st);
                let entry = st.clone();
                self.exits.push(Exit::Breakable(State::dead()));
                let mut out = State::dead();
                for c in &s.cases {
                    let mut cs = entry.clone();
                    for i in &c.items {
                        for n in super::expr::bound_names(&i.pattern) {
                            self.bind(&n, &flows, &mut cs);
                        }
                        if let Some(w) = &i.where_clause {
                            self.expr(w, &mut cs);
                        }
                    }
                    for x in &c.body {
                        self.stmt(x, &mut cs);
                    }
                    out = State::join(out, cs);
                }
                if let Some(Exit::Breakable(b)) = self.exits.pop() {
                    out = State::join(out, b);
                }
                if s.cases.is_empty() {
                    out = entry;
                }
                *st = out;
                vec![]
            }
            _ => {
                let mut flows = vec![];
                each_child(e, &mut |x| flows.extend(self.expr(x, st)));
                flows
            }
        }
    }

    /// The subexpressions inside a member chain (`a[i].b`'s `i`).
    fn chain_inner(&mut self, e: &Expr, st: &mut State) {
        match &e.kind {
            ExprKind::Member(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Paren(b) => self.chain_inner(b, st),
            ExprKind::Subscript(b, args) => {
                self.chain_inner(b, st);
                for a in args {
                    self.expr(&a.value, st);
                }
            }
            _ => {}
        }
    }

    fn if_expr(&mut self, i: &IfExpr, st: &mut State) {
        self.conds(&i.conds, st);
        let mut then = st.clone();
        self.block(&i.then_block, &mut then);
        match &i.else_branch {
            Some(ElseBranch::If(e)) => {
                self.expr(e, st);
            }
            Some(ElseBranch::Block(b)) => self.block(b, st),
            None => {}
        }
        *st = State::join(then, std::mem::take(st));
    }

    /// A closure that is not a task's: making it uses what it captures, at its `{`.
    fn closure(&mut self, c: &Closure, span: Span, st: &mut State) -> Vec<String> {
        let mut own: HashSet<String> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
        declared_in_block(&c.body, &mut own);
        let mut inner = Flow::collecting(self.eq);
        inner.local_fns = self.local_fns.clone();
        inner.block(&c.body, &mut State::live());
        let at = at_char(span.lo);
        let mut flows = vec![];
        for (n, _, ident) in inner.collected {
            if own.contains(&n) {
                continue;
            }
            self.use_at(&n, at, ident, st);
            flows.push(n);
        }
        for cap in &c.captures {
            self.use_at(&cap.name.name, at, cap.name.span, st);
            flows.push(cap.name.name.clone());
        }
        flows
    }

    fn call(&mut self, callee: &Expr, args: &[Arg], st: &mut State) -> Vec<String> {
        let name_span = match &callee.kind {
            ExprKind::Ident(id, _) => Some(id.span),
            ExprKind::Member(_, n) => Some(n.span),
            _ => None,
        };
        if !self.collect
            && let Some(site) = name_span.and_then(|s| self.at.get(&s.lo).copied())
        {
            // the spawn's other arguments (`priority:`), then its closure
            for a in args {
                if !matches!(a.value.kind, ExprKind::Closure(_)) {
                    self.expr(&a.value, st);
                }
            }
            if let ExprKind::Member(b, _) = &callee.kind {
                self.expr(b, st);
            }
            self.spawn(site, st);
            return vec![];
        }
        // the receiver of a method call
        let mut flows: Vec<String> = vec![];
        // the values the call itself uses (a plain receiver or argument), with their names'
        // positions
        let mut at_apply: Vec<(String, Span)> = vec![];
        let apply_pos;
        match &callee.kind {
            ExprKind::Member(b, m) => {
                apply_pos = m.span;
                match place_root(b) {
                    Some(p) if matches!(b.kind, ExprKind::OptionalChain(_)) => {
                        // `c?.f()`: at the `?`
                        self.chain_inner(b, st);
                        self.use_at(&p.name, at_char(b.span.hi - 1), p.ident, st);
                        flows.push(p.name);
                    }
                    Some(RootOf { name, first: None, ident }) => at_apply.push((name, ident)),
                    Some(p) => {
                        self.chain_inner(b, st);
                        // a mutating method through a stored property accesses it from the root
                        let pos = if MUTATING.contains(&m.name.as_str()) { p.ident } else { p.first.unwrap_or(m.span) };
                        self.use_at(&p.name, pos, p.ident, st);
                        flows.push(p.name);
                    }
                    None => flows.extend(self.expr(b, st)),
                }
            }
            ExprKind::Ident(id, _) => {
                apply_pos = id.span;
                // a closure value called (`g()`) is used at its name
                self.use_name(&id.name, id.span, st);
                flows.push(id.name.clone());
            }
            _ => {
                apply_pos = at_char(callee.span.lo);
                flows.extend(self.expr(callee, st));
            }
        }
        // `print(x)` converts `x` to `Any` at the argument
        let existential = matches!(&callee.kind, ExprKind::Ident(id, _) if matches!(id.name.as_str(), "print" | "debugPrint" | "dump"));
        for a in args {
            match &a.value.kind {
                ExprKind::Ident(id, _) if !existential => at_apply.push((id.name.clone(), id.span)),
                ExprKind::InOut(x) if matches!(x.kind, ExprKind::Ident(..)) => {
                    if let ExprKind::Ident(id, _) = &x.kind {
                        at_apply.push((id.name.clone(), id.span));
                    }
                }
                ExprKind::SelfValue if !existential => at_apply.push(("self".into(), a.value.span)),
                _ => flows.extend(self.expr(&a.value, st)),
            }
        }
        for (n, ident) in &at_apply {
            self.use_at(n, apply_pos, *ident, st);
        }
        flows.extend(at_apply.into_iter().map(|(n, _)| n));
        // the arguments the call sends go to the callee, each region on its own
        if !self.collect
            && let Some(sends) = self.sends.get(&apply_pos.lo).cloned()
        {
            for i in sends {
                self.send(i, st);
                let root = &self.sites[i].caps[0].0;
                flows.retain(|n| n != root);
            }
        }
        // a call's non-Sendable arguments (and receiver) end up in one region
        self.merge(&flows, st);
        flows
    }

    /// A call sends an argument (`SendInfo`): its region may not be used afterwards, and a value
    /// the body's own code can reach may not be sent at all.
    fn send(&mut self, i: usize, st: &mut State) {
        if !st.live {
            return;
        }
        let site = &self.sites[i];
        let Some(info) = &site.send else { return };
        let (root, _, ident) = site.caps[0].clone();
        match st.region.get(&root) {
            Some(&ISOLATED) => {}
            // an actor's `self`; a closure literal of isolated code (`""`)
            None if root == "self" || root.is_empty() => {}
            Some(&r) if !info.isolated_only => {
                let all: Vec<String> = st.region.iter().filter(|(_, x)| **x == r).map(|(n, _)| n.clone()).collect();
                for n in all {
                    st.sent.insert(n, i);
                }
                return;
            }
            _ => return,
        }
        if self.reported.insert(usize::MAX - i) {
            self.reports.push(Report::Isolated { site: i, name: root, at: ident, ident, merged: false });
        }
    }

    /// A spawn: making its closure uses what it captures; then the closure is sent.
    fn spawn(&mut self, i: usize, st: &mut State) {
        if !st.live {
            return;
        }
        let site = &self.sites[i];
        let caps: Vec<(String, Span, Span)> = site.caps.iter().filter(|(n, _, _)| st.region.contains_key(n)).cloned().collect();
        let closure_at = at_char(site.closure.lo);
        let at = site.at;
        for (n, _, _) in &caps {
            if let Some(&s) = st.sent.get(n) {
                // (in a loop, the same spawn's next iteration is reported at the spawn)
                let pos = if s == i { at } else { closure_at };
                self.report_sent(s, pos, st);
            }
        }
        // a closure isolated to a global actor: each value it captures is sent on its own
        if !site.parts.is_empty() {
            for k in site.parts.clone() {
                if st.region.contains_key(&self.sites[k].caps[0].0) || self.sites[k].caps[0].0 == "self" {
                    self.send(k, st);
                }
            }
            return;
        }
        if caps.is_empty() {
            return;
        }
        let names: Vec<String> = caps.iter().map(|(n, _, _)| n.clone()).collect();
        if let Some((n, pos, ident)) = caps.iter().find(|(n, _, _)| st.region.get(n) == Some(&ISOLATED)) {
            if self.reported.insert(usize::MAX - i) {
                self.reports.push(Report::Isolated { site: i, name: n.clone(), at: *pos, ident: *ident, merged: self.tracked.contains(n) || site.boxed_caps.contains(n) });
            }
            for n in &names {
                st.region.insert(n.clone(), ISOLATED);
            }
            st.merge_all(&names);
            return;
        }
        st.merge_all(&names);
        let r = st.region[&names[0]];
        let all: Vec<String> = st.region.iter().filter(|(_, x)| **x == r).map(|(n, _)| n.clone()).collect();
        for n in all {
            st.sent.insert(n, i);
        }
    }
}

/// The local at the root of a place (`c`, `c.items`, `self.count`, `xs[0].n`).
struct RootOf {
    name: String,
    /// the first member after the root, when there are more (`items` in `c.items.count`)
    first: Option<Span>,
    /// where the root is written
    ident: Span,
}

fn place_root(e: &Expr) -> Option<RootOf> {
    let mut x = e;
    let mut first: Option<Span> = None;
    let mut depth = 0;
    loop {
        match &x.kind {
            ExprKind::Ident(id, _) => return Some(RootOf { name: id.name.clone(), first: first.filter(|_| depth > 0), ident: id.span }),
            ExprKind::SelfValue => return Some(RootOf { name: "self".into(), first: first.filter(|_| depth > 0), ident: x.span }),
            ExprKind::Dollar(n, _) => return Some(RootOf { name: format!("__dollar{n}"), first: first.filter(|_| depth > 0), ident: x.span }),
            ExprKind::Member(b, n) => {
                first = Some(n.span);
                depth += 1;
                x = b;
            }
            ExprKind::Subscript(b, _) => {
                first = Some(at_char(b.span.hi));
                depth += 1;
                x = b;
            }
            ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Paren(b) => x = b,
            _ => return None,
        }
    }
}

