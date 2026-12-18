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
//! Every call of the function, in its own body and after it in the enclosing one, passes the
//! captures on (`Lcx::lifted_call`). The parameters keep the captured names, so the body is
//! unchanged and, inside it, the extra arguments name its own parameters.

use super::Lcx;
use rustyswift_syntax::ast::*;
use rustyswift_syntax::Span;
use std::collections::HashSet;

#[derive(Clone, Debug)]
pub struct Lifted {
    /// the function's own parameter count: a call with this many arguments gets the captures
    pub arity: usize,
    /// captured variables, in parameter order
    pub caps: Vec<(String, ParamMode)>,
    /// the enclosing generic parameters it declares again, passed explicitly
    pub generics: Vec<String>,
}

impl Lcx<'_> {
    /// The lifted form of a recursive nested function that captures, and how to call it.
    pub(super) fn lift_nested_func(&self, f: &FuncDecl, span: Span) -> Option<(Item, Lifted)> {
        let fcx = self.fns.last()?;
        let body = f.body.as_ref()?;
        if fcx.top_level
            || fcx.self_ref
            || !f.generics.params.is_empty()
            || f.effects.is_async
            || f.params.iter().any(|p| p.variadic || p.default.is_some())
        {
            return None;
        }
        let dump = format!("{body:?}");
        let uses = |n: &str| dump.contains(&format!("Ident(Ident {{ name: {n:?}, span: Span {{"));
        if !uses(&f.name.name) || dump.contains("SelfValue") {
            return None;
        }
        let params: HashSet<&str> = f.params.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.as_str())).collect();
        let mut names: Vec<String> = fcx.locals.iter().chain(fcx.deref_names.iter()).filter(|l| !params.contains(l.as_str()) && *l != &f.name.name && uses(l)).cloned().collect();
        names.sort();
        names.dedup();
        if names.is_empty() {
            return None;
        }
        // names the body declares itself are not captures (a conservative check: any binding)
        let mut own = vec![];
        super::task::declared_names(body, &mut own);
        names.retain(|n| !own.contains(n));
        if names.is_empty() {
            return None;
        }
        let mutated = mutated_roots(body, self);
        let mut caps = vec![];
        let mut new_params = f.params.clone();
        for n in &names {
            let t = self.var_type(n).map(|t| self.norm_ty(&t))?;
            if matches!(t.kind, TypeKind::Function { .. } | TypeKind::Infer) || self.fcx_ref().fn_params.contains(n) {
                return None;
            }
            let mode = if mutated.contains(n) { ParamMode::Inout } else { ParamMode::Borrowing };
            caps.push((n.clone(), mode));
            new_params.push(Param {
                label: None,
                name: Some(Ident { name: n.clone(), span }),
                mode,
                ty: t,
                default: None,
                variadic: false,
                escaping: false,
                span,
            });
        }
        // the enclosing generic parameters, when the signature names one
        let mut generics = Generics { params: vec![], where_clause: vec![], span };
        let sig = format!("{:?}{:?}", new_params, f.ret);
        for d in 1..=self.generic_names.len() {
            if let Some(g) = self.generic_decls.get(&d) {
                generics.params.extend(g.params.iter().cloned());
                generics.where_clause.extend(g.where_clause.iter().cloned());
            }
        }
        let mentioned = generics.params.iter().any(|p| sig.contains(&format!("name: {:?}", p.name.name)) || dump.contains(&format!("name: {:?}", p.name.name)));
        if !mentioned {
            generics.params.clear();
            generics.where_clause.clear();
        }
        let gnames: Vec<String> = generics.params.iter().map(|p| p.name.name.clone()).collect();
        let decl = FuncDecl { name: f.name.clone(), generics, params: new_params, effects: f.effects.clone(), ret: f.ret.clone(), body: Some(body.clone()) };
        let item = Item { attrs: vec![], vis: Visibility::Default, mods: Modifiers::default(), kind: ItemKind::Func(decl), span };
        Some((item, Lifted { arity: f.params.len(), caps, generics: gnames }))
    }

    fn fcx_ref(&self) -> &super::FnCtx {
        self.fns.last().expect("in a function")
    }

    /// A call of a lifted nested function, with its captures added: `visit(m)` →
    /// `visit<G>(m, borrow g, &seen, &out)`.
    pub(super) fn lifted_call(&self, id: &Ident, args: &[Arg]) -> Option<(Expr, Vec<Arg>)> {
        let l = self.fns.iter().rev().find_map(|f| f.lifted_fns.get(&id.name))?;
        if args.len() != l.arity {
            return None;
        }
        let sp = id.span;
        let mut out = args.to_vec();
        for (n, mode) in &l.caps {
            let v = Expr { kind: ExprKind::Ident(Ident { name: n.clone(), span: sp }, vec![]), span: sp };
            let value = match mode {
                ParamMode::Inout => Expr { kind: ExprKind::InOut(Box::new(v)), span: sp },
                _ => Expr { kind: ExprKind::Ownership(OwnershipOp::Borrow, Box::new(v)), span: sp },
            };
            out.push(Arg { label: None, value, span: sp });
        }
        let gargs = l.generics.iter().map(|g| crate::index::named_type(g)).collect();
        Some((Expr { kind: ExprKind::Ident(id.clone(), gargs), span: sp }, out))
    }
}

/// The variables a function body changes: assigned (also through a member or subscript),
/// passed `inout`, or the receiver of a mutating method.
fn mutated_roots(body: &Block, cx: &Lcx<'_>) -> HashSet<String> {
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
    let mut out = HashSet::new();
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
