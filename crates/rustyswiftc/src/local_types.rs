//! Local types (#294): a struct, class or enum declared inside a function body (or any other
//! block) is hoisted to the top level. It keeps its name unless another top-level name or local
//! type has it; then it is `Name__local__N`, and the names in its scope (the rest of the block,
//! nested blocks and closures, the other local types hoisted with it) are renamed
//! (`docs/DESIGN.md`, "Nested types"). Printing and diagnostics show `Name` ([`source_name`]).
//!
//! The pass runs after `nested::hoist`, which resolves a local type's references to its
//! enclosing type's nested types in place. A local type's own nested types are hoisted by a
//! second `nested::hoist` (see `main.rs`).
//!
//! As in Swift, a local type cannot be declared in a generic context, and a protocol cannot be
//! local.

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::{Diagnostic, Span};
use rustyswift_syntax::ast::*;

use crate::module::Unit;

const SEP: &str = "__local__";

/// `Point__local__3` → `Point`; any other name unchanged. Also inside a path
/// (`Shape__local__1__nested__Kind` → `Shape__nested__Kind`).
pub fn source_name(n: &str) -> String {
    let mut out = String::with_capacity(n.len());
    let mut rest = n;
    while let Some(i) = rest.find(SEP) {
        out.push_str(&rest[..i]);
        let after = &rest[i + SEP.len()..];
        let digits = after.len() - after.trim_start_matches(|c: char| c.is_ascii_digit()).len();
        if digits == 0 {
            out.push_str(SEP);
        }
        rest = &after[digits..];
    }
    out.push_str(rest);
    out
}

pub fn is_local(n: &str) -> bool {
    source_name(n).len() != n.len()
}

#[derive(Clone)]
struct Ctx {
    /// the enclosing function (`f`, `init`), for the generic-context error
    func: Option<String>,
    /// inside a generic function or a generic type's member
    generic: bool,
}

struct Hoister<'a> {
    next: usize,
    /// top-level generic types (an extension of one is a generic context)
    generic_types: HashSet<String>,
    /// top-level names: a local type keeps its own name unless it is one of these or another
    /// local type has it too (a derive macro or an error message then shows the plain name)
    taken: HashSet<String>,
    /// how many local types have each name (filled by a first, counting pass)
    counts: HashMap<String, usize>,
    counting: bool,
    diags: &'a mut Vec<Diagnostic>,
}

/// Hoist every file's local types. Returns errors, and whether a hoisted type has nested types
/// (then `nested::hoist` runs again).
pub fn hoist(units: &mut [Unit]) -> (Vec<Diagnostic>, bool) {
    let mut diags = vec![];
    let generic_types: HashSet<String> = units
        .iter()
        .flat_map(|u| u.file.items.iter())
        .filter_map(|it| match &it.kind {
            ItemKind::Struct(s) | ItemKind::Class(s) if !s.generics.params.is_empty() => Some(s.name.name.clone()),
            ItemKind::Enum(e) if !e.generics.params.is_empty() => Some(e.name.name.clone()),
            _ => None,
        })
        .collect();
    let taken: HashSet<String> = units.iter().flat_map(|u| u.file.items.iter()).filter_map(top_name).collect();
    let top = Ctx { func: None, generic: false };
    let counts = {
        let mut scratch = vec![];
        let mut h = Hoister { next: 0, generic_types: generic_types.clone(), taken: HashSet::default(), counts: HashMap::default(), counting: true, diags: &mut scratch };
        for u in units.iter() {
            for it in u.file.items.clone().iter_mut() {
                h.item(it, &top);
            }
        }
        h.counts
    };
    let mut h = Hoister { next: 0, generic_types, taken, counts, counting: false, diags: &mut diags };
    let mut has_nested = false;
    for u in units.iter_mut() {
        let mut hoisted = vec![];
        for it in u.file.items.iter_mut() {
            hoisted.extend(h.item(it, &top));
        }
        has_nested |= hoisted.iter().any(|it| type_members(it).iter().any(is_type_decl));
        u.file.items.extend(hoisted);
    }
    (diags, has_nested)
}

fn top_name(it: &Item) -> Option<String> {
    Some(match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => s.name.name.clone(),
        ItemKind::Enum(e) => e.name.name.clone(),
        ItemKind::Protocol(p) => p.name.name.clone(),
        ItemKind::TypeAlias(t) => t.name.name.clone(),
        ItemKind::Func(f) => f.name.name.clone(),
        _ => return None,
    })
}

fn is_type_decl(it: &Item) -> bool {
    matches!(it.kind, ItemKind::Struct(_) | ItemKind::Class(_) | ItemKind::Enum(_) | ItemKind::Protocol(_))
}

fn type_members(it: &Item) -> &[Item] {
    match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => &s.members,
        ItemKind::Enum(e) => &e.members,
        _ => &[],
    }
}

fn decl_name(it: &mut Item) -> Option<&mut Ident> {
    match &mut it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => Some(&mut s.name),
        ItemKind::Enum(e) => Some(&mut e.name),
        ItemKind::Protocol(p) => Some(&mut p.name),
        _ => None,
    }
}

impl Hoister<'_> {
    /// Walk an item's bodies; returns the local types hoisted from them.
    fn item(&mut self, it: &mut Item, ctx: &Ctx) -> Vec<Item> {
        let mut out = vec![];
        match &mut it.kind {
            ItemKind::Func(f) => {
                let c = Ctx { func: Some(f.name.name.clone()), generic: ctx.generic || !f.generics.params.is_empty() };
                for p in &mut f.params {
                    if let Some(d) = &mut p.default {
                        out.extend(self.expr(d, ctx));
                    }
                }
                if let Some(b) = &mut f.body {
                    out.extend(self.stmts(&mut b.stmts, &c));
                }
            }
            ItemKind::Init(f) => {
                let c = Ctx { func: Some("init".into()), generic: ctx.generic || !f.generics.params.is_empty() };
                if let Some(b) = &mut f.body {
                    out.extend(self.stmts(&mut b.stmts, &c));
                }
            }
            ItemKind::Var(v) => {
                if let Some(e) = &mut v.init {
                    out.extend(self.expr(e, ctx));
                }
                if let Some(b) = &mut v.getter {
                    out.extend(self.stmts(&mut b.stmts, ctx));
                }
                for a in [&mut v.setter, &mut v.will_set, &mut v.did_set].into_iter().flatten() {
                    out.extend(self.stmts(&mut a.body.stmts, ctx));
                }
            }
            ItemKind::Struct(s) | ItemKind::Class(s) => {
                let c = Ctx { func: ctx.func.clone(), generic: ctx.generic || !s.generics.params.is_empty() };
                for m in &mut s.members {
                    out.extend(self.item(m, &c));
                }
            }
            ItemKind::Enum(e) => {
                let c = Ctx { func: ctx.func.clone(), generic: ctx.generic || !e.generics.params.is_empty() };
                for m in &mut e.members {
                    out.extend(self.item(m, &c));
                }
            }
            ItemKind::Extension(x) => {
                let generic = match &x.ty.kind {
                    TypeKind::Path(segs) => segs.last().is_some_and(|s| self.generic_types.contains(&s.name.name)),
                    _ => false,
                };
                let c = Ctx { func: ctx.func.clone(), generic: ctx.generic || generic };
                for m in &mut x.members {
                    out.extend(self.item(m, &c));
                }
            }
            ItemKind::Subscript(s) => {
                if let Some(b) = &mut s.getter {
                    out.extend(self.stmts(&mut b.stmts, ctx));
                }
                if let Some(a) = &mut s.setter {
                    out.extend(self.stmts(&mut a.body.stmts, ctx));
                }
            }
            ItemKind::Deinit(b) => out.extend(self.stmts(&mut b.stmts, ctx)),
            ItemKind::Stmt(s) => out.extend(self.stmt(s, ctx)),
            ItemKind::Protocol(_) | ItemKind::TypeAlias(_) | ItemKind::AssociatedType(_) | ItemKind::Import(_) => {}
        }
        out
    }

    /// A list of statements (a block, a `switch` case): hoists the types declared directly in
    /// it, after those of nested blocks, and renames them in its scope.
    fn stmts(&mut self, stmts: &mut Vec<Stmt>, ctx: &Ctx) -> Vec<Item> {
        let mut hoisted = vec![];
        for s in stmts.iter_mut() {
            hoisted.extend(self.stmt(s, ctx));
        }
        self.local_overloads(stmts);
        if !stmts.iter().any(|s| matches!(&s.kind, StmtKind::Item(it) if is_type_decl(it))) {
            return hoisted;
        }
        let mut here = vec![];
        let mut map = HashMap::default();
        let mut kept = Vec::with_capacity(stmts.len());
        for s in std::mem::take(stmts) {
            let StmtKind::Item(mut it) = s.kind else {
                kept.push(s);
                continue;
            };
            if !is_type_decl(&it) {
                kept.push(Stmt { kind: StmtKind::Item(it), span: s.span });
                continue;
            }
            let is_protocol = matches!(it.kind, ItemKind::Protocol(_));
            let name = decl_name(&mut it).expect("a type declaration").clone();
            if is_protocol {
                self.diags.push(Diagnostic::error(name.span, format!("protocol '{}' cannot be nested inside another declaration", name.name)));
                continue;
            }
            if ctx.generic {
                let f = ctx.func.as_deref().unwrap_or("closure");
                self.diags.push(
                    Diagnostic::error(name.span, format!("type '{}' cannot be nested in generic function '{f}'", name.name))
                        .with_note("declare the type at the top level"),
                );
                continue;
            }
            if self.counting {
                *self.counts.entry(name.name.clone()).or_default() += 1;
            }
            if self.counts.get(&name.name) == Some(&1) && !self.taken.contains(&name.name) {
                // the name is free: kept, and nothing to rename
                map.insert(name.name.clone(), name.name.clone());
            } else {
                self.next += 1;
                let mangled = format!("{}{SEP}{}", name.name, self.next);
                decl_name(&mut it).expect("a type declaration").name = mangled.clone();
                map.insert(name.name.clone(), mangled);
            }
            // a local type is visible in its scope only: never `public`
            it.vis = Visibility::Default;
            here.push(*it);
        }
        *stmts = kept;
        here.extend(hoisted);
        map.retain(|k, v| k != v);
        if !map.is_empty() {
            crate::file_private::rename_scoped(stmts, &mut here, &map);
        }
        here
    }

    /// Local functions of one block that share a base name and labels: Swift overloads them by
    /// parameter type, rustyswift does not (they would be one Rust name, #317).
    fn local_overloads(&mut self, stmts: &[Stmt]) {
        let mut seen: HashMap<(String, Vec<Option<String>>), Span> = HashMap::default();
        for s in stmts {
            let StmtKind::Item(it) = &s.kind else { continue };
            let ItemKind::Func(f) = &it.kind else { continue };
            let labels: Vec<Option<String>> = f.params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect();
            let shown = crate::overloads::signature(&f.name.name, &labels);
            if let Some(prev) = seen.insert((f.name.name.clone(), labels), f.name.span) {
                self.diags.push(
                    Diagnostic::error(f.name.span, format!("overloads of local function `{shown}` are not supported"))
                        .with_label(prev, format!("`{shown}` previously declared here"))
                        .with_note("rustyswift overloads by parameter type only top-level functions and members of types")
                        .with_note("give the local functions different names or argument labels"),
                );
            }
        }
    }

    fn stmt(&mut self, s: &mut Stmt, ctx: &Ctx) -> Vec<Item> {
        match &mut s.kind {
            StmtKind::Item(it) => self.item(it, ctx),
            StmtKind::Expr(e) | StmtKind::Throw(e) => self.expr(e, ctx),
            StmtKind::Return(e) => e.as_mut().map(|e| self.expr(e, ctx)).unwrap_or_default(),
            StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => vec![],
            StmtKind::Guard { conds, else_block } => {
                let mut out = self.conds(conds, ctx);
                out.extend(self.stmts(&mut else_block.stmts, ctx));
                out
            }
            StmtKind::While { conds, body, .. } => {
                let mut out = self.conds(conds, ctx);
                out.extend(self.stmts(&mut body.stmts, ctx));
                out
            }
            StmtKind::Repeat { body, cond, .. } => {
                let mut out = self.stmts(&mut body.stmts, ctx);
                out.extend(self.expr(cond, ctx));
                out
            }
            StmtKind::For { seq, where_clause, body, .. } => {
                let mut out = self.expr(seq, ctx);
                if let Some(w) = where_clause {
                    out.extend(self.expr(w, ctx));
                }
                out.extend(self.stmts(&mut body.stmts, ctx));
                out
            }
            StmtKind::Do { body, catches } => {
                let mut out = self.stmts(&mut body.stmts, ctx);
                for c in catches {
                    out.extend(self.stmts(&mut c.body.stmts, ctx));
                }
                out
            }
            StmtKind::Defer(b) => self.stmts(&mut b.stmts, ctx),
            StmtKind::Labeled(_, s) => self.stmt(s, ctx),
        }
    }

    fn conds(&mut self, cs: &mut [Condition], ctx: &Ctx) -> Vec<Item> {
        let mut out = vec![];
        for c in cs {
            match c {
                Condition::Expr(e) | Condition::Case { init: e, .. } => out.extend(self.expr(e, ctx)),
                Condition::OptionalBinding { init: Some(e), .. } => out.extend(self.expr(e, ctx)),
                Condition::OptionalBinding { .. } => {}
            }
        }
        out
    }

    fn exprs<'e>(&mut self, es: impl IntoIterator<Item = &'e mut Expr>, ctx: &Ctx) -> Vec<Item> {
        es.into_iter().flat_map(|e| self.expr(e, ctx)).collect()
    }

    fn expr(&mut self, e: &mut Expr, ctx: &Ctx) -> Vec<Item> {
        match &mut e.kind {
            ExprKind::Str(parts) => {
                let xs = parts.iter_mut().filter_map(|p| match p {
                    StrPart::Interp(x) => Some(x),
                    _ => None,
                });
                self.exprs(xs, ctx)
            }
            ExprKind::Member(b, _)
            | ExprKind::ForceUnwrap(b)
            | ExprKind::OptionalChain(b)
            | ExprKind::Unary(_, b)
            | ExprKind::InOut(b)
            | ExprKind::Try(_, b)
            | ExprKind::Await(b)
            | ExprKind::Ownership(_, b)
            | ExprKind::Paren(b)
            | ExprKind::Cast(b, _, _) => self.expr(b, ctx),
            ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => {
                let mut out = self.expr(c, ctx);
                out.extend(self.exprs(args.iter_mut().map(|a| &mut a.value), ctx));
                out
            }
            ExprKind::Tuple(args) => self.exprs(args.iter_mut().map(|a| &mut a.value), ctx),
            ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => self.exprs([&mut **a, &mut **b], ctx),
            ExprKind::Ternary(a, b, c) => self.exprs([&mut **a, &mut **b, &mut **c], ctx),
            ExprKind::Array(xs) => self.exprs(xs.iter_mut(), ctx),
            ExprKind::Dictionary(kvs) => self.exprs(kvs.iter_mut().flat_map(|(k, v)| [k, v]), ctx),
            ExprKind::Range(a, b, _) => self.exprs([a, b].into_iter().flatten().map(|x| &mut **x), ctx),
            ExprKind::Closure(c) => self.stmts(&mut c.body.stmts, ctx),
            ExprKind::If(i) => self.if_expr(i, ctx),
            ExprKind::Switch(s) => {
                let mut out = self.expr(&mut s.subject, ctx);
                for c in &mut s.cases {
                    for item in &mut c.items {
                        if let Some(w) = &mut item.where_clause {
                            out.extend(self.expr(w, ctx));
                        }
                    }
                    out.extend(self.stmts(&mut c.body, ctx));
                }
                out
            }
            _ => vec![],
        }
    }

    fn if_expr(&mut self, i: &mut IfExpr, ctx: &Ctx) -> Vec<Item> {
        let mut out = self.conds(&mut i.conds, ctx);
        out.extend(self.stmts(&mut i.then_block.stmts, ctx));
        match &mut i.else_branch {
            Some(ElseBranch::If(e)) => out.extend(self.expr(e, ctx)),
            Some(ElseBranch::Block(b)) => out.extend(self.stmts(&mut b.stmts, ctx)),
            None => {}
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::source_name;

    #[test]
    fn strips_the_local_suffix() {
        assert_eq!(source_name("Point__local__3"), "Point");
        assert_eq!(source_name("Shape__local__12__nested__Kind"), "Shape__nested__Kind");
        assert_eq!(source_name("Point"), "Point");
        assert_eq!(source_name("a__local__x"), "a__local__x");
    }
}
