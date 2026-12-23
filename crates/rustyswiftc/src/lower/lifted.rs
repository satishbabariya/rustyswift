//! Recursive nested functions that capture.
//!
//! A nested `func` that names a local of the enclosing function is a closure (`globals.rs`,
//! `capturing_nested_func`), but a Rust closure cannot call itself. A recursive one is lifted
//! instead: it becomes a nested `fn` item that takes each captured variable as one more
//! parameter, `inout` when its body changes the variable and `borrowing` otherwise, and that
//! declares the enclosing scopes' generic parameters again (a nested `fn` cannot use them):
//!
//! ```swift
//! func topoSort<G: Graph>(_ g: G, roots: [G.Node]) -> [G.Node] {
//!     var seen = Set<G.Node>(); var out: [G.Node] = []
//!     func visit(_ n: G.Node) { … seen.insert(n) … visit(m) … out.append(n) }
//!     for r in roots { visit(r) }
//! ```
//!
//! lowers as if it read
//!
//! ```swift
//!     func visit<G: Graph>(_ n: G.Node, _ g: borrowing G, _ seen: inout Set<G.Node>, _ out: inout [G.Node]) { … visit(m, borrow g, &seen, &out) … }
//!     for r in roots { visit(r, borrow g, &seen, &out) }
//! ```
//!
//! A captured variable that an escaping closure shares (`boxes.rs`) is passed as its box,
//! `__TsBoxParam<T>` (`Rc<rustyswift_rt::Field<T>>`): the function and the closures change one
//! variable.
//!
//! Every call of the function, in its own body and after it in the enclosing one, passes the
//! captures on (`Lcx::lifted_call`). The parameters keep the captured names, so the body is
//! unchanged and, inside it, the extra arguments name its own parameters.

use super::Lcx;
use rustyswift_syntax::ast::*;
use rustyswift_syntax::Span;
use crate::fx::HashSet;

#[derive(Clone, Debug)]
pub struct Lifted {
    /// the function's own parameter count: a call with this many arguments gets the captures
    pub arity: usize,
    /// the function's own parameters: a call names each one, defaults filled in
    pub params: Vec<Param>,
    /// captured variables, in parameter order
    pub caps: Vec<(String, ParamMode)>,
    /// the enclosing generic parameters it declares again, passed explicitly
    pub generics: Vec<String>,
    /// the declarations its captures and its own name were bound to (`FnCtx::binding_gen`),
    /// and the function context it was declared in: a call where one is shadowed is caught
    pub cap_gens: Vec<Option<u32>>,
    pub own_gen: Option<u32>,
    pub depth: usize,
    /// it uses `self` or a member of the enclosing method's type: it takes the receiver first
    /// (`go(self, …)`, see `lift_with_self`)
    pub with_self: bool,
}

/// What a call of a lifted nested function becomes.
pub(super) enum LiftedCall {
    Call(Expr, Vec<Arg>),
    /// a capture is shadowed at the call (`do { let x = 0; go(1) }`)
    Shadowed(String),
}

impl Lcx<'_> {
    /// The lifted form of a recursive nested function that captures, and how to call it.
    pub(super) fn lift_nested_func(&self, f: &FuncDecl, span: Span) -> Option<(Item, Lifted)> {
        let fcx = self.fns.last()?;
        let body = f.body.as_ref()?;
        if fcx.top_level || !f.generics.params.is_empty() || f.params.iter().any(|p| p.variadic) {
            return None;
        }
        let dump = format!("{body:?}");
        let uses = |n: &str| dump.contains(&format!("Ident(Ident {{ name: {n:?}, span: Span {{"));
        // in a method, a function that uses `self`, `Self` or a member (`count`, `step()`)
        // takes the receiver as its first parameter (one that calls itself or is only called,
        // outside an actor and not `async`); one that uses only locals is lifted like any other
        let recursive = uses(&f.name.name);
        let call_only = self.call_only_nested_fn.as_deref() == Some(f.name.name.as_str());
        let mut with_self = false;
        if fcx.self_ref {
            let params: Vec<&str> = f.params.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.as_str())).collect();
            let mut own = vec![];
            super::task::declared_names(body, &mut own);
            let member = ident_names(&dump).any(|n| n != f.name.name && !params.contains(&n) && !own.iter().any(|o| o == n) && self.implicit_member(n).is_some());
            // (or calls a lifted function that takes the receiver)
            let calls_with_self = self.fns.iter().flat_map(|f| f.lifted_fns.iter()).any(|(n, l)| l.with_self && n != &f.name.name && uses(n));
            if member || calls_with_self || dump.contains("SelfType") || dump.contains("SelfValue") {
                let in_actor = self.self_types.last().is_some_and(|c| self.actors.contains(c));
                if !(recursive || call_only) || in_actor || fcx.is_async || f.effects.is_async || dump.contains("Super") || fcx.actor_turn == Some(true) {
                    return None;
                }
                with_self = true;
            }
        }
        if !(recursive || call_only) || (dump.contains("SelfValue") && !with_self) {
            return None;
        }
        let params: HashSet<&str> = f.params.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.as_str())).collect();
        let mut names: Vec<String> = fcx.locals.iter().chain(fcx.deref_names.iter()).filter(|l| !params.contains(l.as_str()) && *l != &f.name.name && uses(l)).cloned().collect();
        // a call of an earlier lifted function passes its captures on
        for (n, l) in self.fns.iter().flat_map(|f| f.lifted_fns.iter()) {
            if n != &f.name.name && uses(n) {
                names.extend(l.caps.iter().map(|(c, _)| c.clone()).filter(|c| !params.contains(c.as_str())));
            }
        }
        names.sort();
        names.dedup();
        if names.is_empty() && !with_self {
            return None;
        }
        // a name the body also declares may be a capture used outside that declaration's
        // scope: it stays a parameter (the declaration shadows it where it is in scope), but
        // which binding a change is to is not known, so a changed one is not lifted
        let mut own = vec![];
        super::task::declared_names(body, &mut own);
        let mut mutated = mutated_roots(body, self);
        for (n, l) in self.fns.iter().flat_map(|f| f.lifted_fns.iter()) {
            if n != &f.name.name && uses(n) {
                mutated.extend(l.caps.iter().filter(|(_, m)| *m == ParamMode::Inout).map(|(c, _)| c.clone()));
            }
        }
        if names.iter().any(|n| own.contains(n) && mutated.contains(n)) {
            return None;
        }
        // (a function that neither calls itself nor changes a capture stays a closure)
        if !recursive && !with_self && !names.iter().any(|n| mutated.contains(n)) {
            return None;
        }
        let mut caps = vec![];
        // (every call passes every argument: `lifted_call` fills in the defaults)
        let mut new_params: Vec<Param> = f.params.iter().map(|p| Param { default: None, ..p.clone() }).collect();
        for n in &names {
            // an enclosing local out of scope here (`for c in …` before the declaration),
            // which the body declares again: not a capture
            let Some(t) = self.var_type(n) else {
                if own.contains(n) {
                    continue;
                }
                return None;
            };
            let t = self.norm_ty(&t);
            if matches!(t.kind, TypeKind::Infer) {
                return None;
            }
            // a function value is lent as `inout` (calling a Rust closure needs `&mut`)
            let is_fn = matches!(t.kind, TypeKind::Function { .. }) || self.fcx_ref().fn_params.contains(n);
            // a variable an escaping closure shares (`boxes.rs`): the function gets a reference
            // to its box (an owned parameter, `__TsBoxParam<T>`)
            let boxed = fcx.boxed_vars.contains_key(n);
            let mode = if boxed {
                ParamMode::Owned
            } else if mutated.contains(n) || is_fn {
                ParamMode::Inout
            } else {
                ParamMode::Borrowing
            };
            let t = if boxed {
                Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: super::boxes::BOX_PARAM_TYPE.into(), span }, generic_args: vec![t] }]), span }
            } else {
                t
            };
            caps.push((n.clone(), mode));
            new_params.push(Param {
                label: None,
                name: Some(Ident { name: n.clone(), span }),
                mode,
                ty: t,
                default: None,
                variadic: false,
                escaping: false,
                autoclosure: false,
                builder: None,
                isolated: false,
                sending: false,
                span,
            });
        }
        // the enclosing generic parameters, when the signature names one
        let mut generics = Generics { params: vec![], where_clause: vec![], span };
        let sig = format!("{:?}{:?}", new_params, f.ret);
        for d in 1..=self.generic_names.len() {
            if let Some(g) = self.generic_decls.get(&d) {
                // (an inner scope, such as an enclosing lifted function, declares an outer
                // one's parameters again: the outer declaration is kept)
                for p in &g.params {
                    if !generics.params.iter().any(|q| q.name.name == p.name.name) {
                        generics.params.push(p.clone());
                    }
                }
                for w in &g.where_clause {
                    let key = format!("{w:?}");
                    if !generics.where_clause.iter().any(|x| format!("{x:?}") == key) {
                        generics.where_clause.push(w.clone());
                    }
                }
            }
        }
        let mentioned = generics.params.iter().any(|p| sig.contains(&format!("name: {:?}", p.name.name)) || dump.contains(&format!("name: {:?}", p.name.name)));
        if !mentioned && !with_self {
            generics.params.clear();
            generics.where_clause.clear();
        }
        let gnames: Vec<String> = generics.params.iter().map(|p| p.name.name.clone()).collect();
        let decl = FuncDecl { name: f.name.clone(), generics, params: new_params, effects: f.effects.clone(), ret: f.ret.clone(), body: Some(body.clone()) };
        // (lowered as a method of the enclosing type, then made a function: `lift_with_self`)
        let mods = Modifiers { is_mutating: with_self && fcx.mutating_self, ..Default::default() };
        let item = Item { attrs: vec![], vis: Visibility::Default, mods, kind: ItemKind::Func(decl), span };
        let cap_gens = caps.iter().map(|(n, _)| fcx.binding_gen.get(n).copied()).collect();
        let own_gen = fcx.binding_gen.get(&f.name.name).copied();
        Some((item, Lifted { arity: f.params.len(), params: f.params.clone(), caps, generics: gnames, cap_gens, own_gen, depth: self.fns.len() - 1, with_self }))
    }

    fn fcx_ref(&self) -> &super::FnCtx {
        self.fns.last().expect("in a function")
    }

    /// A call of a lifted nested function, with its captures added: `visit(m)` →
    /// `visit<G>(m, borrow g, &seen, &out)`.
    pub(super) fn lifted_call(&self, id: &Ident, args: &[Arg]) -> Option<LiftedCall> {
        let l = self.fns.iter().rev().find_map(|f| f.lifted_fns.get(&id.name))?;
        if args.len() > l.arity || self.lowering_lifted_call == Some(id.span) {
            return None;
        }
        let map = super::expr::match_args(&l.params, args)?;
        // which declaration a name means here: the one in the function context the lifted
        // function was declared in, unless a function or closure inside it binds it again
        let rebound = |n: &str, g0: Option<u32>| {
            self.fns[l.depth].binding_gen.get(n).copied() != g0 || self.fns[l.depth + 1..].iter().any(|f| f.binding_gen.contains_key(n))
        };
        // a local declared after it, of the same name, is called instead
        if rebound(&id.name, l.own_gen) {
            return None;
        }
        if let Some((n, _)) = l.caps.iter().zip(&l.cap_gens).find(|((n, _), g)| rebound(n, **g)).map(|(c, _)| c) {
            return Some(LiftedCall::Shadowed(n.clone()));
        }
        let sp = id.span;
        let mut out: Vec<Arg> = vec![];
        for (p, m) in l.params.iter().zip(&map) {
            match m {
                super::expr::ArgMap::Arg(i) => out.push(args[*i].clone()),
                super::expr::ArgMap::Default => out.push(Arg { label: p.label.clone(), value: p.default.clone()?, span: sp }),
                super::expr::ArgMap::Variadic(_) => return None,
            }
        }
        for (n, mode) in &l.caps {
            let v = Expr { kind: ExprKind::Ident(Ident { name: n.clone(), span: sp }, vec![]), span: sp };
            let value = match mode {
                ParamMode::Inout => Expr { kind: ExprKind::InOut(Box::new(v)), span: sp },
                // a boxed variable's box (`boxes.rs`)
                ParamMode::Owned => Expr { kind: ExprKind::Ident(Ident { name: format!("{}{n}", super::boxes::BOX_RC_PREFIX), span: sp }, vec![]), span: sp },
                _ => Expr { kind: ExprKind::Ownership(OwnershipOp::Borrow, Box::new(v)), span: sp },
            };
            out.push(Arg { label: None, value, span: sp });
        }
        let gargs = l.generics.iter().map(|g| crate::index::named_type(g)).collect();
        Some(LiftedCall::Call(Expr { kind: ExprKind::Ident(id.clone(), gargs), span: sp }, out))
    }
}

/// The variables a function body changes: assigned (also through a member or subscript),
/// passed `inout`, or the receiver of a mutating method.
fn mutated_roots(body: &Block, cx: &Lcx<'_>) -> HashSet<String> {
    // (what a function nested in it changes, it changes)
    let mut inner = vec![];
    nested_funcs(body, &mut inner);
    let mut out = changed_in(body, cx);
    for f in &inner {
        if let Some(b) = &f.body {
            out.extend(changed_in(b, cx));
        }
    }
    out
}

/// What a body changes itself (not counting the functions nested in it).
pub(super) fn changed_in(body: &Block, cx: &Lcx<'_>) -> HashSet<String> {
    fn root(e: &Expr) -> Option<&str> {
        match &e.kind {
            ExprKind::Ident(id, _) => Some(&id.name),
            ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Paren(b) => root(b),
            _ => None,
        }
    }
    let mutating_method = |m: &str| {
        super::expr::MUTATING_BUILTINS.contains(&m) || cx.ix.methods.values().flatten().any(|f| f.base == m && f.mutating)
    };
    let mut out = HashSet::default();
    super::class::walk_block(body, &mut |e| {
        let r = match &e.kind {
            ExprKind::Assign(_, l, _) | ExprKind::InOut(l) => root(l),
            ExprKind::Call(f, _) => match &f.kind {
                ExprKind::Member(b, m) if mutating_method(&m.name) => root(b),
                _ => None,
            },
            _ => None,
        };
        if let Some(r) = r {
            out.insert(r.to_string());
        }
        true
    });
    out
}

/// The names `stmts` changes that are not its own declarations: a `var rx` declared in the
/// body, at any nesting depth (an `if`, a loop, a `switch` case, `if let rx`), hides the
/// outer `rx` for the rest of its scope, so changing it there is not a change of the capture.
pub(super) fn changed_outer(stmts: &[Stmt], shadowed: &HashSet<String>, cx: &Lcx<'_>) -> HashSet<String> {
    let mut sh = shadowed.clone();
    let mut out = HashSet::default();
    for st in stmts {
        changed_stmt_outer(st, &sh, cx, &mut out);
        match &st.kind {
            StmtKind::Item(it) => {
                if let ItemKind::Var(v) = &it.kind {
                    sh.extend(super::expr::bound_names(&v.pattern));
                }
            }
            // `guard let rx = …` binds for the rest of the block
            StmtKind::Guard { conds, .. } => sh.extend(cond_names(conds)),
            _ => {}
        }
    }
    out
}

fn cond_names(conds: &[Condition]) -> Vec<String> {
    conds
        .iter()
        .flat_map(|c| match c {
            Condition::OptionalBinding { pattern, .. } | Condition::Case { pattern, .. } => super::expr::bound_names(pattern),
            Condition::Expr(_) => vec![],
        })
        .collect()
}

fn changed_plain(st: &Stmt, sh: &HashSet<String>, cx: &Lcx<'_>, out: &mut HashSet<String>) {
    let b = Block { stmts: vec![st.clone()], span: st.span };
    out.extend(changed_in(&b, cx).into_iter().filter(|n| !sh.contains(n)));
}

fn changed_expr(e: &Expr, sh: &HashSet<String>, cx: &Lcx<'_>, out: &mut HashSet<String>) {
    changed_plain(&Stmt { kind: StmtKind::Expr(e.clone()), span: e.span }, sh, cx, out);
}

/// The conditions in order (each binding is in scope for the next); the names they bind.
fn changed_conds(conds: &[Condition], sh: &HashSet<String>, cx: &Lcx<'_>, out: &mut HashSet<String>) -> HashSet<String> {
    let mut sh = sh.clone();
    for c in conds {
        match c {
            Condition::Expr(e) => changed_expr(e, &sh, cx, out),
            Condition::OptionalBinding { pattern, init, .. } => {
                if let Some(e) = init {
                    changed_expr(e, &sh, cx, out);
                }
                sh.extend(super::expr::bound_names(pattern));
            }
            Condition::Case { pattern, init, .. } => {
                changed_expr(init, &sh, cx, out);
                sh.extend(super::expr::bound_names(pattern));
            }
        }
    }
    sh
}

fn changed_if(i: &IfExpr, sh: &HashSet<String>, cx: &Lcx<'_>, out: &mut HashSet<String>) {
    let inner = changed_conds(&i.conds, sh, cx, out);
    out.extend(changed_outer(&i.then_block.stmts, &inner, cx));
    match &i.else_branch {
        Some(ElseBranch::Block(b)) => out.extend(changed_outer(&b.stmts, sh, cx)),
        Some(ElseBranch::If(e)) => match &e.kind {
            ExprKind::If(i) => changed_if(i, sh, cx, out),
            _ => changed_expr(e, sh, cx, out),
        },
        None => {}
    }
}

fn changed_stmt_outer(st: &Stmt, sh: &HashSet<String>, cx: &Lcx<'_>, out: &mut HashSet<String>) {
    let with = |names: Vec<String>| {
        let mut s = sh.clone();
        s.extend(names);
        s
    };
    match &st.kind {
        StmtKind::Expr(e) => match &e.kind {
            ExprKind::If(i) => changed_if(i, sh, cx, out),
            ExprKind::Switch(sw) => {
                changed_expr(&sw.subject, sh, cx, out);
                for case in &sw.cases {
                    let names: Vec<String> = case.items.iter().flat_map(|it| super::expr::bound_names(&it.pattern)).collect();
                    let inner = with(names);
                    for it in &case.items {
                        if let Some(w) = &it.where_clause {
                            changed_expr(w, &inner, cx, out);
                        }
                    }
                    out.extend(changed_outer(&case.body, &inner, cx));
                }
            }
            _ => changed_plain(st, sh, cx, out),
        },
        StmtKind::While { conds, body, .. } => {
            let inner = changed_conds(conds, sh, cx, out);
            out.extend(changed_outer(&body.stmts, &inner, cx));
        }
        StmtKind::Guard { conds, else_block } => {
            changed_conds(conds, sh, cx, out);
            out.extend(changed_outer(&else_block.stmts, sh, cx));
        }
        StmtKind::Repeat { body, cond, .. } => {
            out.extend(changed_outer(&body.stmts, sh, cx));
            changed_expr(cond, sh, cx, out);
        }
        StmtKind::For { pattern, seq, where_clause, body, .. } => {
            changed_expr(seq, sh, cx, out);
            let inner = with(super::expr::bound_names(pattern));
            if let Some(w) = where_clause {
                changed_expr(w, &inner, cx, out);
            }
            out.extend(changed_outer(&body.stmts, &inner, cx));
        }
        StmtKind::Do { body, catches } => {
            out.extend(changed_outer(&body.stmts, sh, cx));
            for c in catches {
                let mut names: Vec<String> = c.patterns.iter().flat_map(super::expr::bound_names).collect();
                if c.patterns.is_empty() {
                    names.push("error".into());
                }
                out.extend(changed_outer(&c.body.stmts, &with(names), cx));
            }
        }
        StmtKind::Defer(b) => out.extend(changed_outer(&b.stmts, sh, cx)),
        StmtKind::Labeled(_, s) => changed_stmt_outer(s, sh, cx, out),
        _ => changed_plain(st, sh, cx, out),
    }
}

/// The functions declared in a body, at any depth (also inside one another).
fn nested_funcs(b: &Block, out: &mut Vec<FuncDecl>) {
    for s in &b.stmts {
        nested_in_stmt(s, out);
    }
}

fn nested_in_stmt(s: &Stmt, out: &mut Vec<FuncDecl>) {
    match &s.kind {
        StmtKind::Item(it) => match &it.kind {
            ItemKind::Func(f) => {
                out.push(f.clone());
                if let Some(b) = &f.body {
                    nested_funcs(b, out);
                }
            }
            ItemKind::Var(v) => {
                if let Some(e) = &v.init {
                    nested_in_expr(e, out);
                }
            }
            ItemKind::Stmt(s) => nested_in_stmt(s, out),
            _ => {}
        },
        StmtKind::Expr(e) | StmtKind::Throw(e) | StmtKind::Return(Some(e)) => nested_in_expr(e, out),
        StmtKind::Guard { else_block: b, .. } | StmtKind::While { body: b, .. } | StmtKind::Repeat { body: b, .. } | StmtKind::For { body: b, .. } | StmtKind::Defer(b) => nested_funcs(b, out),
        StmtKind::Do { body, catches } => {
            nested_funcs(body, out);
            catches.iter().for_each(|c| nested_funcs(&c.body, out));
        }
        StmtKind::Labeled(_, s) => nested_in_stmt(s, out),
        _ => {}
    }
}

/// The blocks inside an expression (`if`, `switch`, closures) are scanned by their own case,
/// and the walk passes over them (once each, not once per enclosing block).
fn nested_in_expr(e: &Expr, out: &mut Vec<FuncDecl>) {
    let mut done: Option<Span> = None;
    super::class::walk_expr(e, &mut |x| {
        if done.is_some_and(|d| d.lo <= x.span.lo && x.span.hi <= d.hi) {
            return true;
        }
        match &x.kind {
            ExprKind::Closure(c) => nested_funcs(&c.body, out),
            ExprKind::If(i) => {
                nested_funcs(&i.then_block, out);
                match &i.else_branch {
                    Some(ElseBranch::Block(b)) => nested_funcs(b, out),
                    Some(ElseBranch::If(e)) => nested_in_expr(e, out),
                    None => {}
                }
            }
            ExprKind::Switch(sw) => sw.cases.iter().flat_map(|c| c.body.iter()).for_each(|s| nested_in_stmt(s, out)),
            _ => return true,
        }
        done = Some(x.span);
        true
    });
}

/// The names a dumped body uses as identifiers.
fn ident_names(dump: &str) -> impl Iterator<Item = &str> {
    const PAT: &str = "Ident(Ident { name: \"";
    dump.match_indices(PAT).filter_map(|(i, _)| {
        let rest = &dump[i + PAT.len()..];
        rest.find('"').map(|e| &rest[..e])
    })
}

/// Renames the receiver in a method body made a function: `self` → `__ts_self`, `Self` → the
/// type's name.
struct SelfRenamer {
    ty: rustc_span::Symbol,
}

impl rustc_ast::mut_visit::MutVisitor for SelfRenamer {
    fn visit_path(&mut self, p: &mut rustc_ast::Path) {
        if let Some(first) = p.segments.first_mut() {
            if first.ident.name == rustc_span::kw::SelfLower {
                first.ident = rustc_span::Ident::from_str_and_span(SELF_PARAM, first.ident.span);
            } else if first.ident.name == rustc_span::kw::SelfUpper {
                first.ident = rustc_span::Ident::new(self.ty, first.ident.span);
            }
        }
        rustc_ast::mut_visit::walk_path(self, p)
    }
}

/// Prepends the receiver to the calls of `name` (a lifted function that takes it).
struct SelfArg {
    name: rustc_span::Symbol,
}

impl rustc_ast::mut_visit::MutVisitor for SelfArg {
    fn visit_expr(&mut self, e: &mut rustc_ast::Expr) {
        rustc_ast::mut_visit::walk_expr(self, e);
        if let rustc_ast::ExprKind::Call(f, args) = &mut e.kind
            && let rustc_ast::ExprKind::Path(None, p) = &f.kind
            && let [seg] = p.segments.as_slice()
            && seg.ident.name == self.name
        {
            let sp = f.span.shrink_to_lo();
            let path = rustc_ast::Path::from_ident(rustc_span::Ident::new(rustc_span::kw::SelfLower, sp));
            let recv = rustc_ast::Expr { id: rustc_ast::DUMMY_NODE_ID, kind: rustc_ast::ExprKind::Path(None, path), span: sp, attrs: Default::default(), tokens: None };
            args.insert(0, Box::new(recv));
        }
    }
}

/// The receiver parameter of a lifted function that uses `self`.
const SELF_PARAM: &str = "__ts_self";

impl Lcx<'_> {
    /// A lifted function that uses `self`, lowered as a method of the enclosing type (so its
    /// body reads members as any method does), made a function: its receiver is a first
    /// parameter `__ts_self: &T` (`&mut T` in a `mutating` method), and `Self` is `T`.
    pub(super) fn lift_with_self(&self, func: &mut rustc_ast::Fn, sp: rustc_span::Span) -> bool {
        let Some(tname) = self.self_types.last().cloned() else { return false };
        let Some(first) = func.sig.decl.inputs.first() else { return false };
        let Some(eself) = first.to_self() else { return false };
        let mutbl = match eself.node {
            rustc_ast::SelfKind::Region(_, m) => m == rustc_ast::Mutability::Mut,
            _ => return false,
        };
        let params: Vec<String> = self.ix.structs.get(&tname).map(|i| i.generic_params.clone()).or_else(|| self.ix.enum_generics.get(&tname).cloned()).unwrap_or_default();
        let args: Option<thin_vec::ThinVec<Box<rustc_ast::Ty>>> =
            (!params.is_empty()).then(|| params.iter().map(|g| self.rb.ty_path(self.rb.path(&[g.as_str()], sp))).collect());
        let path = rustc_ast::Path { span: sp, segments: thin_vec::thin_vec![self.rb.segment(&tname, sp, args)] };
        let ty = self.rb.ty_ref(mutbl, self.rb.ty_path(path), sp);
        func.sig.decl.inputs[0] = self.rb.param(self.rb.pat_ident(SELF_PARAM, false, sp), ty, sp);
        if let Some(body) = &mut func.body {
            rustc_ast::mut_visit::MutVisitor::visit_block(&mut SelfRenamer { ty: rustc_span::Symbol::intern(&tname) }, body);
        }
        true
    }

    /// `go(x)` → `go(self, x)` for a lifted function that takes the receiver.
    pub(super) fn add_self_arg(&self, e: &mut rustc_ast::Expr, name: &str) {
        rustc_ast::mut_visit::MutVisitor::visit_expr(&mut SelfArg { name: rustc_span::Symbol::intern(name) }, e);
    }
}
