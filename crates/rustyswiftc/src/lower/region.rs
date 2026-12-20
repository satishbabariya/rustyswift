//! Region isolation (SE-0414), stage 7 of `docs/design/proposals/multithreaded-concurrency.md`
//! (§4, §8): swiftc's "sending … risks causing data races" errors for the closures a task takes.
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
//!   the spawn and "access can happen concurrently" at the later use.
//!
//! The lowering records each spawn (`record_spawn`, with the types it knows); `check_regions`
//! then follows the enclosing body in evaluation order. Regions merge as in SE-0414 where the
//! syntax shows it (a value made from another, a call's non-Sendable arguments, a closure's
//! captures); "used afterwards" is along any path (branches join, loops run twice). Positions
//! follow swiftc's: a method call is reported at the method's name, a property read at the
//! property, a plain argument at the callee, an assignment at its `=`, a closure at its `{`.
//!
//! The errors are Swift 6's (`-swift-version 6`, `-language-mode 6`); with `--threads` or
//! `-strict-concurrency=complete` they are warnings, as swiftc's Swift 5 mode reports them, since
//! the threaded executor keeps such a task on the worker that started it (§4). Without either,
//! nothing is reported, as in swiftc's Swift 5 mode.
//!
//! Not covered (no error, where swiftc may report one): top-level code (its variables are
//! globals isolated to the main actor), `Task { @MainActor in … }` closures, `async let`,
//! sending to an actor's method or a global-actor function ("sending 'x' risks causing data
//! races"), values merged through a local function, a `sending` parameter (treated as a
//! parameter), and a task body whose result type the lowering does not know.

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
    /// the position of its first use, in evaluation order
    pub caps: Vec<(String, Span)>,
    /// the names in scope whose type is not Sendable
    pub nonsendable: HashSet<String>,
}

impl Lcx<'_> {
    /// Record a spawn (`task.rs`) before its closure is lowered; returns its index, for the
    /// closure's type (`set_spawn_type`).
    pub(super) fn record_spawn(&mut self, kind: SpawnKind, at: Span, closure: Span, c: &Closure) -> Option<usize> {
        if self.region_mode == RegionMode::Off || self.fns.iter().any(|f| f.top_level) || c.global_actor.is_some() {
            return None;
        }
        let ctx = match self.context_isolation() {
            Some(g) => SpawnCtx::Global(g),
            None if self.in_actor_code() => SpawnCtx::SelfActor,
            None => SpawnCtx::Nonisolated,
        };
        let outer: HashSet<String> = self.fns.last().map(|f| f.locals.iter().cloned().collect()).unwrap_or_default();
        let mut own: HashSet<String> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
        declared_in_block(&c.body, &mut own);
        // (a capture list entry is the closure's own name for the value it copies)
        own.extend(c.captures.iter().map(|k| k.name.name.clone()));
        let src = |a: Span, b: Span| self.eq_position(a, b);
        let mut fl = Flow::collecting(&src);
        fl.block(&c.body, &mut State::live());
        let collected = std::mem::take(&mut fl.collected);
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
        let mut caps: Vec<(String, Span)> = vec![];
        let mut uses_self = false;
        for (n, sp, ident) in uses {
            if caps.iter().any(|(c, _)| *c == n) {
                continue;
            }
            if n == "self" {
                uses_self = true;
                if self_non_sendable && !caps.iter().any(|(c, _)| c == "self") {
                    caps.push(("self".into(), sp));
                }
            } else if outer.contains(&n) {
                caps.push((n, sp));
            } else if matches!(self.implicit_member(&n), Some(crate::index::MemberKind::Field | crate::index::MemberKind::Computed | crate::index::MemberKind::Method)) {
                // an implicit `self.x`: `self` is used at `x`
                uses_self = true;
                if self_non_sendable && !caps.iter().any(|(c, _)| c == "self") {
                    caps.push(("self".into(), ident));
                }
            }
        }
        // `Task { }` inherits a global actor's isolation, and an actor's when it uses `self`:
        // its closure then runs on that actor, and nothing is sent
        if kind == SpawnKind::Task && (matches!(ctx, SpawnCtx::Global(_)) || matches!(ctx, SpawnCtx::SelfActor) && uses_self) {
            return None;
        }
        let mut nonsendable: HashSet<String> = HashSet::default();
        if let Some(f) = self.fns.last() {
            for (n, t) in &f.vars {
                if self.region_non_sendable(t) {
                    nonsendable.insert(n.clone());
                }
            }
        }
        if self_non_sendable {
            nonsendable.insert("self".into());
        }
        self.spawn_sites.push(SpawnSite { at, closure, kind, ctx, ty: None, caps, nonsendable });
        Some(self.spawn_sites.len() - 1)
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
        // each site belongs to the innermost body around it
        let mut by_body: HashMap<usize, Vec<usize>> = HashMap::default();
        for (i, s) in self.spawn_sites.iter().enumerate() {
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
            for &i in mine {
                nonsendable.extend(sites[i].nonsendable.iter().cloned());
            }
            let mut declared: HashSet<String> = HashSet::default();
            declared_in_block(b.block, &mut declared);
            let at: HashMap<u32, usize> = mine.iter().map(|&i| (sites[i].at.lo, i)).collect();
            let src = |a: Span, b: Span| self.eq_position(a, b);
            let mut fl = Flow::checking(&src, &sites, at);
            fl.tracked = nonsendable.iter().filter(|n| declared.contains(*n) && !b.params.contains(*n)).cloned().collect();
            let mut st = State::live();
            for n in &nonsendable {
                if !fl.tracked.contains(n) {
                    st.region.insert(n.clone(), ISOLATED);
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
        for r in reports {
            match r {
                Report::Sent { site, use_at } => {
                    let s = &sites[site];
                    let Some(ty) = &s.ty else { continue };
                    let callee = match s.kind {
                        SpawnKind::Task => "initializer 'init(name:priority:operation:)'",
                        SpawnKind::Detached => "static method 'detached(name:priority:operation:)'",
                        SpawnKind::AddTask => "instance method 'addTask(priority:operation:)'",
                    };
                    sent.push(
                        make(format!("sending value of non-Sendable type '{ty}' risks causing data races"), s.at)
                            .with_label(s.at, format!("Passing value of non-Sendable type '{ty}' as a 'sending' argument to {callee} risks causing races in between local and caller code"))
                            .with_label(use_at, "access can happen concurrently"),
                    );
                }
                Report::Isolated { site, name, at } => {
                    let s = &sites[site];
                    let (code, note) = match &s.ctx {
                        SpawnCtx::Nonisolated => ("code in the current isolation context".to_string(), format!("closure captures '{name}' which is accessible to code in the current isolation context")),
                        SpawnCtx::Global(g) if g == "MainActor" => ("main actor-isolated code".into(), format!("closure captures main actor-isolated '{name}'")),
                        SpawnCtx::Global(g) => (format!("global actor '{g}'-isolated code"), format!("closure captures global actor '{g}'-isolated '{name}'")),
                        SpawnCtx::SelfActor => ("'self'-isolated code".into(), format!("closure captures 'self'-isolated '{name}'")),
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

/// The region every parameter, captured value and `self` of the body belongs to: the code
/// that runs the body can reach it, so it can never be sent.
const ISOLATED: u32 = 0;

/// A function's, accessor's or closure's body.
struct Body<'a> {
    span: Span,
    params: HashSet<String>,
    block: &'a Block,
}

fn param_names(ps: &[Param]) -> HashSet<String> {
    ps.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect()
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
                out.push(Body { span: b.span, params: param_names(&f.params), block: b });
                collect_block(b, out);
            }
        }
        ItemKind::Init(f) => {
            if let Some(b) = &f.body {
                out.push(Body { span: b.span, params: param_names(&f.params), block: b });
                collect_block(b, out);
            }
        }
        ItemKind::Deinit(b) => {
            out.push(Body { span: b.span, params: HashSet::default(), block: b });
            collect_block(b, out);
        }
        ItemKind::Var(v) => {
            if let Some(e) = &v.init {
                collect_expr(e, out);
            }
            for b in [&v.getter].into_iter().flatten() {
                out.push(Body { span: b.span, params: HashSet::default(), block: b });
                collect_block(b, out);
            }
            for a in [&v.setter, &v.will_set, &v.did_set].into_iter().flatten() {
                out.push(Body { span: a.body.span, params: a.param.iter().map(|p| p.name.clone()).collect(), block: &a.body });
                collect_block(&a.body, out);
            }
        }
        ItemKind::Subscript(s) => {
            if let Some(b) = &s.getter {
                out.push(Body { span: b.span, params: param_names(&s.params), block: b });
                collect_block(b, out);
            }
            if let Some(a) = &s.setter {
                let mut ps = param_names(&s.params);
                ps.extend(a.param.iter().map(|p| p.name.clone()));
                out.push(Body { span: a.body.span, params: ps, block: &a.body });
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
            out.push(Body { span: c.body.span, params, block: &c.body });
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
    /// a spawn's closure captures `name`, which the body's own code can reach
    Isolated { site: usize, name: String, at: Span },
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
            tracked: HashSet::default(),
            collect: true,
            collected: vec![],
            exits: vec![],
            second_runs: vec![],
            reports: vec![],
            reported: HashSet::default(),
        }
    }

    fn checking(eq: &'a dyn Fn(Span, Span) -> Span, sites: &'a [SpawnSite], at: HashMap<u32, usize>) -> Flow<'a> {
        Flow { collect: false, sites, at, ..Flow::collecting(eq) }
    }

    fn use_name(&mut self, name: &str, pos: Span, st: &mut State) {
        self.use_at(name, pos, pos, st);
    }

    /// A use of `name` at `pos`; `ident` is where the name itself is written.
    fn use_at(&mut self, name: &str, pos: Span, ident: Span, st: &mut State) {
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
    }

    fn report_sent(&mut self, site: usize, pos: Span, st: &mut State) {
        // a value a spawn in a loop sent, used again in the loop's next iteration: swiftc
        // reports the spawn itself
        let at = self.sites[site].at;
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
        for f in flows {
            st.merge(name, f);
        }
    }

    fn merge(&mut self, names: &[String], st: &mut State) {
        if self.collect || !st.live {
            return;
        }
        let ns: Vec<String> = names.iter().filter(|n| st.region.contains_key(*n)).cloned().collect();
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
                if let ItemKind::Var(v) = &it.kind {
                    let flows = match &v.init {
                        Some(e) => self.init_flows(e, st),
                        None => vec![],
                    };
                    // a local closure (`let f = { c.n }`) is not Sendable
                    if let Some(Expr { kind: ExprKind::Closure(_), .. }) = &v.init
                        && !self.collect
                    {
                        self.tracked.extend(super::expr::bound_names(&v.pattern));
                    }
                    for n in super::expr::bound_names(&v.pattern) {
                        self.bind(&n, &flows, st);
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
                if matches!(lhs.kind, ExprKind::Discard) && matches!(rhs.kind, ExprKind::Ident(..)) {
                    // `_ = x` does nothing with `x`
                    return vec![];
                }
                let flows = self.expr(rhs, st);
                if let Some(p) = place_root(lhs) {
                    self.chain_inner(lhs, st);
                    let pos = if *op == AssignOp::Assign { (self.eq)(lhs.span, rhs.span) } else { p.ident };
                    self.use_at(&p.name, pos, p.ident, st);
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
        // a call's non-Sendable arguments (and receiver) end up in one region
        self.merge(&flows, st);
        flows
    }

    /// A spawn: making its closure uses what it captures; then the closure is sent.
    fn spawn(&mut self, i: usize, st: &mut State) {
        if !st.live {
            return;
        }
        let site = &self.sites[i];
        let caps: Vec<(String, Span)> = site.caps.iter().filter(|(n, _)| st.region.contains_key(n)).cloned().collect();
        let closure_at = at_char(site.closure.lo);
        let at = site.at;
        for (n, _) in &caps {
            if let Some(&s) = st.sent.get(n) {
                // (in a loop, the same spawn's next iteration is reported at the spawn)
                let pos = if s == i { at } else { closure_at };
                self.report_sent(s, pos, st);
            }
        }
        if caps.is_empty() {
            return;
        }
        let names: Vec<String> = caps.iter().map(|(n, _)| n.clone()).collect();
        if let Some((n, pos)) = caps.iter().find(|(n, _)| st.region.get(n) == Some(&ISOLATED)) {
            if self.reported.insert(usize::MAX - i) {
                self.reports.push(Report::Isolated { site: i, name: n.clone(), at: *pos });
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
