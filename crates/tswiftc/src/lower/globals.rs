//! Top-level `let`s that functions use (#68).
//!
//! Top-level code is the body of the synthesized `main`, so its `let`s are locals there. A
//! top-level `let` that a function, method or initializer names, and whose initializer is a
//! value built only from literals, operators, value-type initializers and other such `let`s, is
//! lowered to a function instead: `fn __g_limit() -> i64 { 10 }`. Every use, in `main` or
//! elsewhere, calls it. Like a `static let` (see DESIGN.md), it is evaluated on each access, which
//! is the same for such an initializer.

use std::collections::{HashMap, HashSet};

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use tswift_syntax::ast::*;

use super::ty::TyPos;
use super::{FnCtx, Lcx};

/// The Rust name of the function a hoisted top-level `let` lowers to.
pub fn global_fn_name(name: &str) -> String {
    format!("__g_{name}")
}

/// The name bound by a simple `let name` / `let name: T` pattern.
pub fn simple_binding(p: &Pattern) -> Option<&Ident> {
    match &p.kind {
        PatternKind::Ident(id) => Some(id),
        PatternKind::Typed(inner, _) => simple_binding(inner),
        _ => None,
    }
}

impl Lcx<'_> {
    /// Is `name`, here, a hoisted top-level `let` (not shadowed by a local or parameter)?
    pub fn is_global(&self, name: &str) -> bool {
        self.globals.contains_key(name) && self.fns.last().is_none_or(|f| !f.locals.contains(name) && !f.deref_names.contains(name))
    }

    /// `__g_name()`
    pub fn global_use(&mut self, name: &str, sp: rustc_span::Span) -> Box<r::Expr> {
        let f = self.rb.expr_ident(&global_fn_name(name), sp);
        self.rb.call(f, ThinVec::new(), sp)
    }

    /// Finds the top-level `let`s functions use, records them in `self.globals` and returns
    /// their functions.
    pub fn top_level_globals(&mut self, file: &File) -> ThinVec<Box<r::Item>> {
        let mut out = ThinVec::new();
        // candidates, in source order
        let mut cands: Vec<(&Ident, &VarDecl)> = vec![];
        for item in &file.items {
            if let ItemKind::Var(v) = &item.kind
                && v.is_let
                && v.getter.is_none()
                && v.init.is_some()
                && let Some(id) = simple_binding(&v.pattern)
            {
                cands.push((id, v));
            }
        }
        if cands.is_empty() {
            return out;
        }
        // names a declaration (function, type, extension) uses without binding them itself
        // (a parameter, a local, a pattern) and that are no type's members: found in a debug
        // dump of its AST
        let dumps: Vec<String> =
            file.items.iter().filter(|i| !matches!(i.kind, ItemKind::Stmt(_) | ItemKind::Var(_))).map(|i| format!("{i:?}")).collect();
        let is_member = |n: &str| self.ix.type_members.values().any(|m| m.contains_key(n));
        let used = |n: &str| !is_member(n) && dumps.iter().any(|d| uses_free(d, n));
        let cand_names: HashSet<&str> = cands.iter().map(|(id, _)| id.name.as_str()).collect();
        // the wanted set: used by a declaration, plus what their initializers need
        let mut wanted: HashSet<String> = cands.iter().filter(|(id, _)| used(&id.name)).map(|(id, _)| id.name.clone()).collect();
        if wanted.is_empty() {
            return out;
        }
        let mut deps: HashMap<String, Vec<String>> = HashMap::new();
        let mut pure: HashSet<String> = HashSet::new();
        for (id, v) in &cands {
            let mut names = vec![];
            if self.pure_init(v.init.as_ref().expect("init"), &mut names) && names.iter().all(|n| cand_names.contains(n.as_str())) {
                pure.insert(id.name.clone());
            }
            deps.insert(id.name.clone(), names);
        }
        loop {
            let before = wanted.len();
            let add: Vec<String> = wanted.iter().flat_map(|w| deps.get(w).cloned().unwrap_or_default()).collect();
            wanted.extend(add);
            if wanted.len() == before {
                break;
            }
        }
        // keep only pure ones whose dependencies are kept
        loop {
            let drop: Vec<String> =
                wanted.iter().filter(|w| !pure.contains(*w) || deps.get(*w).is_some_and(|d| d.iter().any(|n| !wanted.contains(n) || !pure.contains(n)))).cloned().collect();
            if drop.is_empty() {
                break;
            }
            for d in drop {
                wanted.remove(&d);
            }
        }
        self.fns.push(FnCtx::default());
        for (id, v) in &cands {
            if !wanted.contains(&id.name) {
                continue;
            }
            let init = v.init.as_ref().expect("init");
            let annot = v.ty.as_ref().or(match &v.pattern.kind {
                PatternKind::Typed(_, t) => Some(t),
                _ => None,
            });
            let Some(ty) = annot.cloned().or_else(|| self.type_of(init)) else { continue };
            if matches!(ty.kind, TypeKind::Infer | TypeKind::Function { .. }) {
                continue;
            }
            let sp = self.sp(v.pattern.span);
            let rty = self.ty(&ty, TyPos::Return);
            let body = self.expr_expect(init, Some(&ty));
            let block = self.rb.block(thin_vec![self.rb.tail(body)], sp);
            let name = self.rb.ident(&global_fn_name(&id.name), sp);
            let generics = self.rb.generics(ThinVec::new(), ThinVec::new(), sp);
            let f = self.rb.fn_(name, generics, ThinVec::new(), Some(rty), Some(block), false, sp);
            out.push(self.rb.item(r::ItemKind::Fn(f), r::AttrVec::new(), false, sp));
            self.globals.insert(id.name.clone(), ty);
        }
        self.fns.pop();
        out
    }

    /// Is `e` a value built from literals, operators, value-type initializers and names (pushed
    /// to `names`, to be checked by the caller)?
    fn pure_init(&self, e: &Expr, names: &mut Vec<String>) -> bool {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Char(_) | ExprKind::Bool(_) | ExprKind::Nil => true,
            ExprKind::ImplicitMember(_) => true,
            ExprKind::Str(parts) => parts.iter().all(|p| match p {
                StrPart::Lit(_) => true,
                StrPart::Interp(x) => self.pure_init(x, names),
            }),
            ExprKind::Ident(id, g) => {
                if g.is_empty() && !self.ix.types.contains(&id.name) && !id.name.starts_with(|c: char| c.is_uppercase()) {
                    names.push(id.name.clone());
                }
                true
            }
            // `Color.red`, `Int.max`
            ExprKind::Member(b, _) => matches!(&b.kind, ExprKind::Ident(id, _) if id.name.starts_with(|c: char| c.is_uppercase())),
            ExprKind::Unary(_, x) | ExprKind::Paren(x) => self.pure_init(x, names),
            ExprKind::Binary(_, a, b) => self.pure_init(a, names) && self.pure_init(b, names),
            ExprKind::Ternary(c, a, b) => self.pure_init(c, names) && self.pure_init(a, names) && self.pure_init(b, names),
            ExprKind::Range(a, b, _) => a.as_ref().is_none_or(|a| self.pure_init(a, names)) && b.as_ref().is_none_or(|b| self.pure_init(b, names)),
            ExprKind::Tuple(args) => args.iter().all(|a| self.pure_init(&a.value, names)),
            ExprKind::Array(xs) => xs.iter().all(|x| self.pure_init(x, names)),
            ExprKind::Dictionary(kvs) => kvs.iter().all(|(k, v)| self.pure_init(k, names) && self.pure_init(v, names)),
            // a value type's memberwise initializer, an enum case, or a numeric conversion
            ExprKind::Call(c, args) => {
                let callee_ok = match &c.kind {
                    ExprKind::Ident(id, _) => {
                        self.ix.structs.get(&id.name).is_some_and(|s| s.inits.is_empty())
                            || matches!(id.name.as_str(), "Int" | "Double" | "Float" | "String" | "Character" | "UInt8" | "Int32" | "Int64" | "UInt")
                    }
                    ExprKind::ImplicitMember(_) => true,
                    ExprKind::Member(b, _) => matches!(&b.kind, ExprKind::Ident(id, _) if self.ix.enums.contains_key(&id.name)),
                    _ => false,
                };
                callee_ok && args.iter().all(|a| self.pure_init(&a.value, names))
            }
            _ => false,
        }
    }
}

impl Lcx<'_> {
    /// `func helper(_ x: Int) -> Int { x * k }` inside a function, using the local `k`: Rust's
    /// `fn` items cannot capture, so it becomes `let helper = { (x: Int) -> Int in x * k }`.
    /// Not for generic, recursive or variadic functions, or ones with `inout` parameters or
    /// default arguments (those stay `fn` items, which cannot capture).
    pub fn capturing_nested_func(&self, f: &FuncDecl, span: tswift_syntax::Span) -> Option<Item> {
        let fcx = self.fns.last()?;
        let body = f.body.as_ref()?;
        if !f.generics.params.is_empty() || f.params.iter().any(|p| p.variadic || p.default.is_some() || p.mode == ParamMode::Inout) {
            return None;
        }
        let dump = format!("{body:?}");
        let uses = |n: &str| ident_uses(&dump, n).0;
        if uses(&f.name.name) {
            return None;
        }
        let params: HashSet<&str> = f.params.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.as_str())).collect();
        let captures = fcx.locals.iter().chain(fcx.deref_names.iter()).any(|l| !params.contains(l.as_str()) && uses(l));
        if !captures {
            return None;
        }
        let cparams = f
            .params
            .iter()
            .map(|p| ClosureParam { name: p.name.clone(), mode: p.mode, ty: Some(p.ty.clone()), span: p.ty.span })
            .collect();
        let closure = Closure { captures: vec![], params: Some(cparams), effects: f.effects.clone(), ret: f.ret.clone(), body: body.clone() };
        let init = Expr { kind: ExprKind::Closure(Box::new(closure)), span };
        let v = VarDecl {
            is_let: true,
            pattern: Pattern { kind: PatternKind::Ident(f.name.clone()), span: f.name.span },
            ty: None,
            init: Some(init),
            getter: None,
            setter: None,
            will_set: None,
            did_set: None,
        };
        Some(Item { attrs: vec![], vis: Visibility::Default, mods: Modifiers::default(), kind: ItemKind::Var(v), span })
    }
}

/// In the debug dump of an AST, does `n` occur as an expression (`Ident(Ident { name: "n", span:
/// Span { … } }, [])`), and is it bound (a pattern `Ident(Ident { … })`, or a parameter or closure
/// parameter `name: Some(Ident { name: "n", … })`)?
fn ident_uses(dump: &str, n: &str) -> (bool, bool) {
    let key = format!("Ident(Ident {{ name: {n:?}, span: Span {{");
    let (mut used, mut bound) = (false, false);
    let mut rest = dump;
    while let Some(i) = rest.find(&key) {
        rest = &rest[i + key.len()..];
        // `lo: 1, hi: 2 } }` then `,` (an expression's generic arguments follow) or `)` (a pattern)
        if let Some(j) = rest.find("} }") {
            match rest[j + 3..].chars().next() {
                Some(',') => used = true,
                Some(')') => bound = true,
                _ => {}
            }
        }
    }
    if dump.contains(&format!("name: Some(Ident {{ name: {n:?},")) {
        bound = true;
    }
    (used, bound)
}

/// Does a declaration use `n` without binding it anywhere itself?
fn uses_free(dump: &str, n: &str) -> bool {
    let (used, bound) = ident_uses(dump, n);
    used && !bound
}
