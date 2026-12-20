//! Task-local values (`docs/DESIGN.md`, "Concurrency", §1.7):
//!
//! ```swift
//! enum Trace {
//!     @TaskLocal static var id: Int = 0
//! }
//! await Trace.$id.withValue(7) { await work() }   // `work` reads `Trace.id` as 7
//! ```
//!
//! The `static var` stays an ordinary global cell, holding the default value. Its cell field
//! (`Trace__static__id`) is the key of the runtime's per-task bindings (`task::local`):
//! - a read of `Trace.id` (`Self.id`, or `id` in the type's members) is
//!   `task_local_get("Trace__static__id", || <the cell's value>)`;
//! - `Trace.$id.withValue(v) { body }` is `with_task_local(key, v, || body)`, or, for a body
//!   that awaits, `with_task_local_async(key, v, async || body).await`; the body borrows what it
//!   captures, as Swift's non-escaping `operation` does;
//! - assigning it is Swift's "get-only property" error.

use rustc_ast as r;
use rustyswift_syntax::ast::*;
use thin_vec::thin_vec;

use super::Lcx;

type PExpr = Box<r::Expr>;

/// Is `m` marked `@TaskLocal`?
pub fn is_task_local(m: &Item) -> bool {
    m.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == "TaskLocal")
}

impl Lcx<'_> {
    /// `@TaskLocal` on something other than a `static var` with a value.
    pub(super) fn task_local_misuse(&mut self, m: &Item) {
        let span = m.attrs.iter().find(|a| a.path.len() == 1 && a.name.name == "TaskLocal").map_or(m.span, |a| a.span);
        let msg = if m.mods.is_static { "'@TaskLocal' can only be applied to a stored 'static var'" } else { "'@TaskLocal' can only be applied to 'static' property, or global variables" };
        self.err(span, msg);
    }

    /// A global `@TaskLocal var`, which Swift allows: not supported yet.
    pub(super) fn reject_global_task_locals(&mut self, file: &File) {
        for item in &file.items {
            if matches!(item.kind, ItemKind::Var(_)) && is_task_local(item) {
                let span = item.attrs.iter().find(|a| a.name.name == "TaskLocal").map_or(item.span, |a| a.span);
                self.diags.push(
                    rustyswift_syntax::Diagnostic::error(span, "a global '@TaskLocal' variable is not supported yet")
                        .with_note("declare it as a `static var` of a type: `enum Context { @TaskLocal static var id: Int = 0 }`"),
                );
            }
        }
    }

    /// The cell field of the task-local `name` reached through `base` (`Trace.id`, `Self.id`).
    fn task_local_member(&self, base: &Expr, name: &str) -> Option<String> {
        if self.task_locals.is_empty() {
            return None;
        }
        let t = self.type_ref_of(base)?;
        let field = self.static_cell(&self.type_ref_name(&t), name)?;
        self.task_locals.contains_key(&field).then_some(field)
    }

    /// The cell field of the task-local `e` names: `Trace.id`, `Self.id`, or `id` in a member of
    /// its type.
    pub fn task_local_field(&self, e: &Expr) -> Option<String> {
        if self.task_locals.is_empty() {
            return None;
        }
        match &e.kind {
            ExprKind::Member(b, n) => self.task_local_member(b, &n.name),
            ExprKind::Paren(i) => self.task_local_field(i),
            ExprKind::Ident(id, g) if g.is_empty() && self.implicit_member_of(id) == Some(crate::index::MemberKind::StaticVar) => {
                let field = self.static_cell(&self.self_type_name()?, &id.name)?;
                self.task_locals.contains_key(&field).then_some(field)
            }
            _ => None,
        }
    }

    /// `Trace.$id` (`Self.$id`, `$id` in the type): the task-local's cell field.
    fn task_local_projection(&self, e: &Expr) -> Option<String> {
        if self.task_locals.is_empty() {
            return None;
        }
        match &e.kind {
            ExprKind::Member(b, n) => self.task_local_member(b, n.name.strip_prefix('$')?),
            ExprKind::Ident(id, g) if g.is_empty() => {
                let name = id.name.strip_prefix('$')?;
                let field = self.static_cell(&self.self_type_name()?, name)?;
                self.task_locals.contains_key(&field).then_some(field)
            }
            _ => None,
        }
    }

    /// A read of the task-local `field`, whose default (the cell's value) is `cell`. In threaded
    /// mode a task can read it on any worker, while the cell belongs to the main thread
    /// (`rustyswift_rt::Global`): the default is then the cell's initializer (`__gi_<field>()`, a
    /// `static var`'s cell is lazy), evaluated where it is read. A task-local cannot be assigned,
    /// so it is the same value.
    pub fn task_local_read(&mut self, field: &str, cell: PExpr, sp: rustc_span::Span) -> PExpr {
        let key = self.rb.str_lit(field, sp);
        let cell = match self.global_cells.get(field) {
            Some(c) if self.threads.is_some() && c.default.is_some() => self.rb.call(self.rb.expr_ident(&format!("__gi_{field}"), sp), thin_vec::ThinVec::new(), sp),
            _ => cell,
        };
        let default = self.rb.closure(thin_vec::ThinVec::new(), None, cell, false, sp);
        let cell = self.task_locals_cell(sp);
        self.rb.call_global(&["rustyswift_rt", "task", "task_local_get"], thin_vec![cell, key, default], sp)
    }

    /// The program's `__TsTaskLocals`, the thread-local of the bindings in effect.
    pub fn task_locals_cell(&self, sp: rustc_span::Span) -> PExpr {
        self.rb.expr_ident(super::globals::TASK_LOCALS, sp)
    }

    /// A new task's body: in a program with task-local values, wrapped so that the task gets its
    /// own bindings, the creating task's (`inherit`) or none (`detach`, for `Task.detached`).
    pub fn task_local_scope(&mut self, fut: PExpr, detached: bool, sp: rustc_span::Span) -> PExpr {
        if self.task_locals.is_empty() {
            return fut;
        }
        let cell = self.task_locals_cell(sp);
        let f = if detached { "detach" } else { "inherit" };
        self.rb.call_global(&["rustyswift_rt", "task", "local", f], thin_vec![cell, fut], sp)
    }

    /// `x = v` (or `x += v`) on a task-local: Swift's error.
    pub fn task_local_assign(&mut self, l: &Expr) -> bool {
        if self.task_local_field(l).is_none() {
            return false;
        }
        let name = match &l.kind {
            ExprKind::Member(_, n) => n.name.clone(),
            ExprKind::Ident(id, _) => id.name.clone(),
            _ => return false,
        };
        self.diags.push(
            rustyswift_syntax::Diagnostic::error(l.span, format!("cannot assign to property: '{name}' is a get-only property"))
                .with_note(format!("a task-local value is bound for a scope: `${name}.withValue(v) {{ … }}`")),
        );
        true
    }

    /// `Trace.$id.withValue(v) { body }` / `withValue(v, operation: { body })`; any other use of
    /// the projection is reported.
    pub fn task_local_call(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Member(proj, method) = &callee.kind else { return None };
        let field = self.task_local_projection(proj)?;
        if method.name != "withValue" {
            self.err(method.span, format!("`{}` on a task-local is not supported; use `withValue(_:operation:)`", method.name));
            return Some(self.rb.err_expr(sp));
        }
        let (value, body) = match args {
            [v, Arg { value: Expr { kind: ExprKind::Closure(c), .. }, label, .. }] if v.label.is_none() && label.as_ref().is_none_or(|l| l.name == "operation") => (&v.value, c),
            _ => {
                self.err(callee.span, "`withValue` takes the value and the body: `$x.withValue(v) { … }`");
                return Some(self.rb.err_expr(sp));
            }
        };
        if body.params.as_ref().is_some_and(|p| !p.is_empty()) {
            self.err(body.body.span, "the body of `withValue` takes no parameters");
        }
        let ty = self.task_locals.get(&field).cloned();
        let key = self.rb.str_lit(&field, sp);
        let v = self.expr_expect(value, ty.as_ref());
        let is_async = super::task::closure_is_async(body);
        let throws = body.effects.throws.is_some() || super::task::body_throws(&body.body);
        // (a body that awaits is an `async` closure, `closure_inner`)
        self.closure_force_throws = throws;
        let clo = self.closure(body, None, false, sp);
        let f = if is_async { "with_task_local_async" } else { "with_task_local" };
        // a throwing body's result is a `Result` of the untyped error (`with_task_local::<_, Result<_, …>>`)
        let targs = throws.then(|| {
            let infer = self.rb.ty_infer(sp);
            let res = self.result_ty(infer, &Effects { is_async: false, throws: Some(None), rethrows: false, global_actor: None, sendable: false }, sp);
            thin_vec![self.rb.ty_infer(sp), res]
        });
        let segs = thin_vec![
            r::PathSegment::path_root(sp),
            self.rb.segment("rustyswift_rt", sp, None),
            self.rb.segment("task", sp, None),
            self.rb.segment(f, sp, targs),
        ];
        let path = self.rb.expr_path(self.rb.path_from_segments(segs, sp));
        let cell = self.task_locals_cell(sp);
        let c = self.rb.call(path, thin_vec![cell, key, v, clo], sp);
        let call = if is_async { self.awaited(c, true, sp) } else { c };
        Some(if throws && self.fns.last().is_some_and(|f| f.known_try > 0) { self.apply_try_inner(call, sp) } else { call })
    }

    /// `Trace.$id` anywhere but before `.withValue(…)`.
    pub fn task_local_projection_value(&mut self, e: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        self.task_local_projection(e)?;
        self.err(e.span, "a task-local's `$` projection can only be used to call `withValue(_:operation:)`");
        Some(self.rb.err_expr(sp))
    }
}
