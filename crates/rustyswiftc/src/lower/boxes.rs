//! Captured variables an escaping closure shares (Swift captures a `var` by reference).
//!
//! A closure that may outlive the statement that makes it (one returned, stored, or passed to
//! an `@escaping` parameter, and a nested function used that way) is a `move` closure, which
//! owns copies of what it captures. That is Swift's behaviour only while nobody changes the
//! variable: when the closure changes it, or the enclosing code changes it after the closure
//! is made, the two must see one variable. Such a `var` lives in a box,
//! `Rc<rustyswift_rt::Field<T>>`, which the closure shares (`let n = Rc::clone(&n);` before
//! it), and every use goes through the box as a class property's would (`class.rs`):
//! `n.get("n")`, `n.set("n", v)`, `n.modify("n", |__p| …)`, the marker member `__tsBox.n`.
//!
//! A variable no escaping closure captures, or that nothing changes once one has, keeps its
//! plain lowering. The box is an `Rc`, as a shared closure is (`ts_shared_fn`): a `@Sendable`
//! closure, the only kind another thread runs, cannot capture a `var` it or anyone changes.

use crate::fx::HashSet;
use rustyswift_syntax::ast::*;

use super::Lcx;

/// The base of the marker member `__tsBox.n` for a boxed variable `n`.
pub const BOX_MARKER: &str = "__tsBox";
/// The "class" a boxed variable is a property of (`class_prop_of`).
pub const BOX_CLASS: &str = "$box";

/// The type of a lifted nested function's parameter that receives a box (`lifted.rs`):
/// `__TsBoxParam<T>` is `Rc<rustyswift_rt::Field<T>>`.
pub const BOX_PARAM_TYPE: &str = "__TsBoxParam";
/// `__tsBoxRc_n`: a new reference to the box of `n` (`Rc::clone(&n)`), the argument a lifted
/// function's call passes for it.
pub const BOX_RC_PREFIX: &str = "__tsBoxRc_";

/// `__TsBoxParam<T>`'s `T`.
pub fn box_param_inner(t: &Type) -> Option<&Type> {
    match &t.kind {
        TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == BOX_PARAM_TYPE => segs[0].generic_args.first(),
        _ => None,
    }
}

/// Is `e` the marker base of a boxed variable (`__tsBox` in `__tsBox.n`)?
pub fn is_box_marker(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Ident(id, g) if g.is_empty() && id.name == BOX_MARKER)
}

/// Every expression in `s`, nested closures and nested functions included.
fn deep_stmt(s: &Stmt, f: &mut dyn FnMut(&Expr)) {
    match &s.kind {
        StmtKind::Item(it) => deep_item(it, f),
        StmtKind::Expr(e) | StmtKind::Throw(e) => deep_expr(e, f),
        StmtKind::Return(e) => e.iter().for_each(|e| deep_expr(e, f)),
        StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => {}
        StmtKind::Guard { conds, else_block } => {
            deep_conds(conds, f);
            deep_block(else_block, f);
        }
        StmtKind::While { conds, body, .. } => {
            deep_conds(conds, f);
            deep_block(body, f);
        }
        StmtKind::Repeat { body, cond, .. } => {
            deep_block(body, f);
            deep_expr(cond, f);
        }
        StmtKind::For { seq, where_clause, body, .. } => {
            deep_expr(seq, f);
            where_clause.iter().for_each(|w| deep_expr(w, f));
            deep_block(body, f);
        }
        StmtKind::Do { body, catches } => {
            deep_block(body, f);
            for c in catches {
                c.where_clause.iter().for_each(|w| deep_expr(w, f));
                deep_block(&c.body, f);
            }
        }
        StmtKind::Defer(b) => deep_block(b, f),
        StmtKind::Labeled(_, s) => deep_stmt(s, f),
    }
}

fn deep_item(it: &Item, f: &mut dyn FnMut(&Expr)) {
    match &it.kind {
        ItemKind::Var(v) => v.init.iter().for_each(|e| deep_expr(e, f)),
        ItemKind::Func(fd) => fd.body.iter().for_each(|b| deep_block(b, f)),
        ItemKind::Stmt(s) => deep_stmt(s, f),
        _ => {}
    }
}

fn deep_block(b: &Block, f: &mut dyn FnMut(&Expr)) {
    b.stmts.iter().for_each(|s| deep_stmt(s, f));
}

fn deep_conds(cs: &[Condition], f: &mut dyn FnMut(&Expr)) {
    for c in cs {
        match c {
            Condition::Expr(e) | Condition::Case { init: e, .. } => deep_expr(e, f),
            Condition::OptionalBinding { init, .. } => init.iter().for_each(|e| deep_expr(e, f)),
        }
    }
}

fn deep_expr(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    f(e);
    match &e.kind {
        ExprKind::Member(b, _)
        | ExprKind::ForceUnwrap(b)
        | ExprKind::OptionalChain(b)
        | ExprKind::Unary(_, b)
        | ExprKind::Cast(b, _, _)
        | ExprKind::InOut(b)
        | ExprKind::Try(_, b)
        | ExprKind::Await(b)
        | ExprKind::Ownership(_, b)
        | ExprKind::Paren(b)
        | ExprKind::Specialize(b, _) => deep_expr(b, f),
        ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => {
            deep_expr(c, f);
            args.iter().for_each(|a| deep_expr(&a.value, f));
        }
        ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => {
            deep_expr(a, f);
            deep_expr(b, f);
        }
        ExprKind::Ternary(a, b, c) => {
            deep_expr(a, f);
            deep_expr(b, f);
            deep_expr(c, f);
        }
        ExprKind::Tuple(args) => args.iter().for_each(|a| deep_expr(&a.value, f)),
        ExprKind::Array(es) => es.iter().for_each(|x| deep_expr(x, f)),
        ExprKind::Dictionary(ps) => ps.iter().for_each(|(k, v)| {
            deep_expr(k, f);
            deep_expr(v, f);
        }),
        ExprKind::Str(parts) => parts.iter().for_each(|p| {
            if let StrPart::Interp(x) = p {
                deep_expr(x, f)
            }
        }),
        ExprKind::Range(a, b, _) => {
            a.iter().for_each(|x| deep_expr(x, f));
            b.iter().for_each(|x| deep_expr(x, f));
        }
        ExprKind::Closure(c) => deep_block(&c.body, f),
        ExprKind::If(i) => {
            deep_conds(&i.conds, f);
            deep_block(&i.then_block, f);
            match &i.else_branch {
                Some(ElseBranch::If(e)) => deep_expr(e, f),
                Some(ElseBranch::Block(b)) => deep_block(b, f),
                None => {}
            }
        }
        ExprKind::Switch(s) => {
            deep_expr(&s.subject, f);
            for c in &s.cases {
                c.items.iter().for_each(|i| i.where_clause.iter().for_each(|w| deep_expr(w, f)));
                c.body.iter().for_each(|s| deep_stmt(s, f));
            }
        }
        _ => {}
    }
}

/// The variable a place is rooted at (`x` in `x.a[i]`).
fn root(e: &Expr) -> Option<&str> {
    match &e.kind {
        ExprKind::Ident(id, _) => Some(&id.name),
        ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Paren(b) => root(b),
        _ => None,
    }
}

/// A body that may outlive the statement making it, with the index of that statement in the
/// block being analyzed.
enum Escaping<'a> {
    Closure(&'a Closure),
    Func(&'a FuncDecl),
}

struct Scan<'a, 'c, 'l> {
    cx: &'c Lcx<'l>,
    /// names used where a function value escapes (`return h`, `register(h)`, `fs.append(h)`)
    escaping_names: HashSet<String>,
    /// (statement index, body)
    found: Vec<(usize, Escaping<'a>)>,
    at: usize,
    /// collecting `escaping_names` (pass 1) or `found` (pass 2)
    collect: bool,
}

impl<'a> Scan<'a, '_, '_> {
    fn block(&mut self, b: &'a Block) {
        // a closure or function body of one expression returns it
        if let [Stmt { kind: StmtKind::Expr(e), .. }] = b.stmts.as_slice() {
            self.expr(e, true);
            return;
        }
        self.stmts(&b.stmts);
    }

    fn stmts(&mut self, ss: &'a [Stmt]) {
        for (i, s) in ss.iter().enumerate() {
            // `return next` / `next` as a block's last expression
            if i + 1 == ss.len()
                && let StmtKind::Expr(e @ Expr { kind: ExprKind::Ident(..), .. }) = &s.kind
            {
                self.expr(e, true);
                continue;
            }
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Item(it) => match &it.kind {
                ItemKind::Var(v) => {
                    let Some(init) = &v.init else { return };
                    let name = super::globals::simple_binding(&v.pattern).map(|id| id.name.clone());
                    // a binding the rest uses as an escaping value escapes itself
                    // (and an annotated function-typed one is a stored `Rc<dyn Fn>` that owns
                    // its captures, unless it is a `let` closure that changes them, `stmt.rs`;
                    // an async or `@Sendable` one cannot change them, as for parameters)
                    let annot = v.ty.as_ref().or(match &v.pattern.kind {
                        PatternKind::Typed(_, t) => Some(t),
                        _ => None,
                    });
                    let stored = annot.is_some_and(|t| matches!(&t.kind, TypeKind::Function { effects, .. } if !effects.is_async && !effects.sendable))
                        && !(v.is_let && matches!(&init.kind, ExprKind::Closure(c) if c.captures.is_empty() && self.cx.closure_mutates_captures(c)));
                    let esc = stored || name.is_some_and(|n| self.escaping_names.contains(&n));
                    self.expr(init, esc);
                }
                ItemKind::Func(f) => {
                    if self.escaping_names.contains(&f.name.name) {
                        if self.collect {
                            f.body.iter().for_each(|b| self.uses_escape(b));
                        } else {
                            self.found.push((self.at, Escaping::Func(f)));
                        }
                    }
                    if let Some(b) = &f.body {
                        self.block(b);
                    }
                }
                ItemKind::Stmt(s) => self.stmt(s),
                _ => {}
            },
            StmtKind::Expr(e) | StmtKind::Throw(e) => self.expr(e, false),
            StmtKind::Return(e) => e.iter().for_each(|e| self.expr(e, true)),
            StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => {}
            StmtKind::Guard { conds, else_block } => {
                self.conds(conds);
                self.stmts(&else_block.stmts);
            }
            StmtKind::While { conds, body, .. } => {
                self.conds(conds);
                self.stmts(&body.stmts);
            }
            StmtKind::Repeat { body, cond, .. } => {
                self.stmts(&body.stmts);
                self.expr(cond, false);
            }
            StmtKind::For { seq, where_clause, body, .. } => {
                self.expr(seq, false);
                where_clause.iter().for_each(|w| self.expr(w, false));
                self.stmts(&body.stmts);
            }
            StmtKind::Do { body, catches } => {
                self.stmts(&body.stmts);
                for c in catches {
                    self.stmts(&c.body.stmts);
                }
            }
            StmtKind::Defer(b) => self.stmts(&b.stmts),
            StmtKind::Labeled(_, s) => self.stmt(s),
        }
    }

    fn conds(&mut self, cs: &'a [Condition]) {
        for c in cs {
            match c {
                Condition::Expr(e) | Condition::Case { init: e, .. } => self.expr(e, false),
                Condition::OptionalBinding { init, .. } => init.iter().for_each(|e| self.expr(e, false)),
            }
        }
    }

    /// Does argument `a` of `callee(…)` go to an escaping parameter?
    fn escaping_arg(&self, callee: &Expr, a: &Arg) -> bool {
        let label = a.label.as_ref().map(|l| l.name.as_str());
        // (an `@escaping` async or `@Sendable` closure may run concurrently with itself: it
        // cannot change what it captures, which rustc reports for its `Fn` closure)
        let matches = |fs: Vec<&crate::index::FuncInfo>| {
            fs.iter().any(|f| {
                f.params.iter().any(|p| {
                    p.escaping
                        && p.label.as_ref().map(|l| l.name.as_str()) == label
                        && !matches!(&p.ty.kind, TypeKind::Function { effects, .. } if effects.is_async || effects.sendable)
                })
            })
        };
        match &callee.kind {
            ExprKind::Ident(id, _) => {
                let n = id.name.as_str();
                // a value a type stores (`Handler(run: { … })`, a memberwise init)
                if self.cx.ix.types.contains(n) || self.cx.ix.classes.contains_key(n) {
                    return true;
                }
                self.cx.ix.funcs_by_base.get(n).is_some_and(|fs| matches(fs.iter().collect()))
            }
            ExprKind::Specialize(b, _) => self.escaping_arg(b, a),
            ExprKind::Member(b, m) => {
                let m = m.name.as_str();
                if matches!(m, "append" | "insert" | "updateValue" | "init") {
                    return true;
                }
                // an enum case's payload (`.handler { … }`, `Event.handler(…)`)
                if self.cx.ix.cases_by_name.contains_key(m) {
                    return true;
                }
                if let ExprKind::Ident(t, _) = &b.kind
                    && self.cx.ix.inits.contains_key(&t.name)
                    && m == "init"
                {
                    return true;
                }
                self.cx.ix.methods_by_base.get(m).is_some_and(|fs| matches(fs.iter().map(|(_, f)| f).collect()))
            }
            ExprKind::ImplicitMember(m) => self.cx.ix.cases_by_name.contains_key(&m.name),
            _ => false,
        }
    }

    fn expr(&mut self, e: &'a Expr, esc: bool) {
        match &e.kind {
            ExprKind::Ident(id, _) if esc && self.collect => {
                self.escaping_names.insert(id.name.clone());
            }
            ExprKind::Closure(c) => {
                if esc && c.key_path.is_none() {
                    if self.collect {
                        self.uses_escape(&c.body);
                    } else {
                        self.found.push((self.at, Escaping::Closure(c)));
                    }
                }
                self.block(&c.body);
            }
            ExprKind::Paren(b) | ExprKind::Try(_, b) | ExprKind::Await(b) | ExprKind::Cast(b, _, _) | ExprKind::Ownership(_, b) => self.expr(b, esc),
            ExprKind::Ternary(c, a, b) => {
                self.expr(c, false);
                self.expr(a, esc);
                self.expr(b, esc);
            }
            ExprKind::Tuple(args) => args.iter().for_each(|a| self.expr(&a.value, esc)),
            ExprKind::Array(es) => es.iter().for_each(|x| self.expr(x, true)),
            ExprKind::Dictionary(ps) => ps.iter().for_each(|(k, v)| {
                self.expr(k, false);
                self.expr(v, true);
            }),
            ExprKind::Assign(_, l, r) => {
                self.expr(l, false);
                self.expr(r, true);
            }
            ExprKind::Call(callee, args) => {
                // a task's body cannot change what it captures (Swift 6): it is not one
                let task = match &callee.kind {
                    ExprKind::Ident(id, _) => id.name == "Task",
                    ExprKind::Member(b, m) => {
                        matches!(m.name.as_str(), "addTask" | "addTaskUnlessCancelled" | "addDiscardingTask")
                            || matches!(&b.kind, ExprKind::Ident(id, _) if id.name == "Task")
                    }
                    ExprKind::Specialize(b, _) => matches!(&b.kind, ExprKind::Ident(id, _) if id.name == "Task"),
                    _ => false,
                };
                self.expr(callee, false);
                for a in args {
                    let esc = !task && self.escaping_arg(callee, a);
                    self.expr(&a.value, esc);
                }
            }
            ExprKind::If(i) => {
                self.conds(&i.conds);
                self.branch(&i.then_block, esc);
                match &i.else_branch {
                    Some(ElseBranch::If(x)) => self.expr(x, esc),
                    Some(ElseBranch::Block(b)) => self.branch(b, esc),
                    None => {}
                }
            }
            ExprKind::Switch(s) => {
                self.expr(&s.subject, false);
                for c in &s.cases {
                    c.items.iter().for_each(|i| i.where_clause.iter().for_each(|w| self.expr(w, false)));
                    self.stmts(&c.body);
                }
            }
            ExprKind::Member(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Unary(_, b) | ExprKind::InOut(b) | ExprKind::Specialize(b, _) => {
                self.expr(b, false)
            }
            ExprKind::Subscript(b, args) => {
                self.expr(b, false);
                args.iter().for_each(|a| self.expr(&a.value, false));
            }
            ExprKind::Binary(_, a, b) => {
                self.expr(a, false);
                self.expr(b, false);
            }
            ExprKind::Str(parts) => parts.iter().for_each(|p| {
                if let StrPart::Interp(x) = p {
                    self.expr(x, false)
                }
            }),
            ExprKind::Range(a, b, _) => {
                a.iter().for_each(|x| self.expr(x, false));
                b.iter().for_each(|x| self.expr(x, false));
            }
            _ => {}
        }
    }

    /// What an escaping body uses escapes with it: a nested function or local closure it calls
    /// is one it captures, which must own (share) what that one captures in turn.
    fn uses_escape(&mut self, b: &Block) {
        let names = &mut self.escaping_names;
        deep_block(b, &mut |e| {
            if let ExprKind::Ident(id, _) = &e.kind {
                names.insert(id.name.clone());
            }
        });
    }

    /// An `if` expression's branch: its value is the parent's.
    fn branch(&mut self, b: &'a Block, esc: bool) {
        if esc {
            self.block(b);
        } else {
            self.stmts(&b.stmts);
        }
    }
}

/// Does `b` name `x`?
fn names(found: &Escaping<'_>, x: &str) -> bool {
    let mut hit = false;
    let mut f = |e: &Expr| {
        if matches!(&e.kind, ExprKind::Ident(id, _) if id.name == x) {
            hit = true;
        }
    };
    match found {
        Escaping::Closure(c) => deep_block(&c.body, &mut f),
        Escaping::Func(fd) => fd.body.iter().for_each(|b| deep_block(b, &mut f)),
    }
    hit
}

impl Lcx<'_> {
    /// Does `e` change variable `x` (assign to it or a part of it, pass it `inout`, call a
    /// mutating method on it)?
    fn changes(&self, visit: impl FnOnce(&mut dyn FnMut(&Expr)), x: &str) -> bool {
        let mut hit = false;
        visit(&mut |e: &Expr| {
            let r = match &e.kind {
                ExprKind::Assign(_, l, _) | ExprKind::InOut(l) => root(l),
                ExprKind::Call(f, _) => match &f.kind {
                    ExprKind::Member(b, m)
                        if super::expr::MUTATING_BUILTINS.contains(&m.name.as_str()) || self.ix.methods_by_base.get(&m.name).is_some_and(|fs| fs.iter().any(|(_, f)| f.mutating)) =>
                    {
                        root(b)
                    }
                    _ => None,
                },
                _ => None,
            };
            if r == Some(x) {
                hit = true;
            }
        });
        hit
    }

    /// The `var` declarations of `stmts` that an escaping closure shares (module docs): their
    /// names' spans, into `box_decls`.
    pub(super) fn find_boxed_vars(&mut self, stmts: &[Stmt]) {
        // (a cheap test first: most blocks make no closure and declare no nested function)
        let candidates: Vec<(usize, &Ident)> = stmts
            .iter()
            .enumerate()
            .filter_map(|(i, s)| match &s.kind {
                StmtKind::Item(it) if it.mods.ownership.is_none() && it.mods.lazy.is_none() && !it.mods.is_async => match &it.kind {
                    ItemKind::Var(v) if !v.is_let && v.init.is_some() && v.getter.is_none() => {
                        let id = super::globals::simple_binding(&v.pattern)?;
                        let annot = v.ty.as_ref().or(match &v.pattern.kind {
                            PatternKind::Typed(_, t) => Some(t),
                            _ => None,
                        });
                        // (a function-typed variable is called as a local: not boxed)
                        if annot.is_some_and(|t| matches!(t.kind, TypeKind::Function { .. })) || matches!(v.init.as_ref().map(|e| &e.kind), Some(ExprKind::Closure(_))) {
                            return None;
                        }
                        Some((i, id))
                    }
                    _ => None,
                },
                _ => None,
            })
            .collect();
        if candidates.is_empty() {
            return;
        }
        let mut any_body = false;
        for s in &stmts[candidates[0].0 + 1..] {
            deep_stmt(s, &mut |e| any_body |= matches!(e.kind, ExprKind::Closure(_)));
            if let StmtKind::Item(it) = &s.kind
                && matches!(it.kind, ItemKind::Func(_))
            {
                any_body = true;
            }
        }
        if !any_body {
            return;
        }
        let mut scan = Scan { cx: self, escaping_names: HashSet::default(), found: vec![], at: 0, collect: true };
        // (aliases: `let f = h; return f`, to a fixed point)
        for _ in 0..4 {
            let before = scan.escaping_names.len();
            scan.stmts(stmts);
            if scan.escaping_names.len() == before {
                break;
            }
        }
        scan.collect = false;
        for (i, s) in stmts.iter().enumerate() {
            scan.at = i;
            if i + 1 == stmts.len()
                && let StmtKind::Expr(e @ Expr { kind: ExprKind::Ident(..), .. }) = &s.kind
            {
                scan.expr(e, true);
                continue;
            }
            scan.stmt(s);
        }
        let mut found = std::mem::take(&mut scan.found);
        // a local closure that changes a variable, called again after the enclosing code used
        // that variable (`let inc = { n += 1 }; inc(); print(n); inc()`): Rust would hold `n`
        // borrowed by the closure all along, so the two share it in a box, as for an escaping one
        // (the block's local closures and nested functions: a closure calling one is left alone,
        // since sharing a box makes it a `move` closure, which would take the one it calls)
        let local_fns: HashSet<&str> = stmts
            .iter()
            .filter_map(|s| match &s.kind {
                StmtKind::Item(it) => match &it.kind {
                    ItemKind::Func(f) => Some(f.name.name.as_str()),
                    ItemKind::Var(v) if matches!(v.init.as_ref().map(|e| &e.kind), Some(ExprKind::Closure(_))) => super::globals::simple_binding(&v.pattern).map(|id| id.name.as_str()),
                    _ => None,
                },
                _ => None,
            })
            .collect();
        for (j, s) in stmts.iter().enumerate() {
            let StmtKind::Item(it) = &s.kind else { continue };
            let ItemKind::Var(v) = &it.kind else { continue };
            let (Some(n), Some(Expr { kind: ExprKind::Closure(c), .. })) = (super::globals::simple_binding(&v.pattern), &v.init) else { continue };
            if c.key_path.is_some() || found.iter().any(|(_, b)| matches!(b, Escaping::Closure(f) if std::ptr::eq(*f, &**c))) {
                continue;
            }
            let mut calls_local = false;
            deep_block(&c.body, &mut |e| calls_local |= matches!(&e.kind, ExprKind::Ident(id, _) if local_fns.contains(id.name.as_str())));
            if calls_local {
                continue;
            }
            let interleaved = candidates.iter().filter(|(i, _)| *i < j).any(|(_, x)| {
                let x = x.name.as_str();
                let names_in = |s: &Stmt, y: &str| {
                    let mut hit = false;
                    deep_stmt(s, &mut |e| hit |= matches!(&e.kind, ExprKind::Ident(id, _) if id.name == y));
                    hit
                };
                if self.changes(|f| deep_block(&c.body, f), x) {
                    return stmts[j + 1..].iter().position(|s| names_in(s, x)).is_some_and(|k| stmts[j + 1 + k..].iter().any(|s| names_in(s, &n.name)));
                }
                // (or one that reads it, called after the enclosing code changed it:
                // `let f = { x * 2 }; x = 20; f()` sees 20)
                let mut reads = false;
                deep_block(&c.body, &mut |e| reads |= matches!(&e.kind, ExprKind::Ident(id, _) if id.name == x));
                reads
                    && stmts[j + 1..]
                        .iter()
                        .position(|s| self.changes(|f| deep_stmt(s, f), x))
                        .is_some_and(|k| stmts[j + 1 + k..].iter().any(|s| names_in(s, &n.name)))
            });
            if interleaved {
                found.push((j, Escaping::Closure(c)));
            }
        }
        let mut boxed = vec![];
        let mut escaping = vec![];
        for (i, id) in candidates {
            let x = id.name.as_str();
            let sharing: Vec<&Escaping<'_>> = found
                .iter()
                .filter(|(j, _)| *j > i)
                .filter(|(_, b)| names(b, x))
                .map(|(_, b)| b)
                .collect();
            let shares = found.iter().filter(|(j, _)| *j > i).any(|(j, b)| {
                names(b, x)
                    && (match b {
                        Escaping::Closure(c) => self.changes(|f| deep_block(&c.body, f), x),
                        Escaping::Func(fd) => self.changes(|f| fd.body.iter().for_each(|b| deep_block(b, f)), x),
                    } || self.changes(|f| stmts[*j..].iter().for_each(|s| deep_stmt(s, f)), x))
            });
            if shares {
                boxed.push(id.span);
                for b in sharing {
                    match b {
                        Escaping::Closure(c) => escaping.push(c.body.span),
                        Escaping::Func(fd) => escaping.extend(fd.body.iter().map(|b| b.span)),
                    }
                }
            }
        }
        self.box_decls.extend(boxed);
        self.box_escaping.extend(escaping);
    }

    /// A boxed variable in scope: its Swift type.
    pub fn boxed_var(&self, name: &str) -> Option<&Option<Type>> {
        self.fns.last()?.boxed_vars.get(name)
    }

    /// A boxed variable named as the marker member `__tsBox.n`, so the class-property lowering
    /// (reads, `modify`, `inout`, mutating calls) applies unchanged.
    pub fn box_member(&self, id: &Ident) -> Expr {
        let base = Expr { kind: ExprKind::Ident(Ident { name: BOX_MARKER.into(), span: id.span.shrink_to_lo() }, vec![]), span: id.span.shrink_to_lo() };
        Expr { kind: ExprKind::Member(Box::new(base), id.clone()), span: id.span }
    }
}
