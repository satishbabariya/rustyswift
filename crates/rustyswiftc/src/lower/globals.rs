//! Top-level `let`s that functions use (#68).
//!
//! Top-level code is the body of the synthesized `main`, so its `let`s are locals there. A
//! top-level `let` that a function, method or initializer names, and whose initializer is a
//! value built only from literals, operators, value-type initializers and other such `let`s, is
//! lowered to a function instead: `fn __g_limit() -> i64 { 10 }`. Every use, in `main` or
//! elsewhere, calls it. Like a `static let` (see DESIGN.md), it is evaluated on each access, which
//! is the same for such an initializer.

use crate::fx::{HashMap, HashSet};

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::ast::*;

use super::ty::TyPos;
use super::{FnCtx, Lcx};

/// The prefix of the thread-local static that holds a crate's global cells (#220):
/// `__tsG_<crate>`, so a library's (#241) and its client's do not collide.
pub const CELLS: &str = "__tsG_";

/// The program's `rustyswift_rt::task::local::Cell` (when it declares a task-local value).
pub const TASK_LOCALS: &str = "__TsTaskLocals";

/// Is `e` the marker base of a global cell (`__tsG_app` in `__tsG_app.x`)?
pub fn is_cell_marker(e: &Expr) -> bool {
    matches!(&e.kind, ExprKind::Ident(id, g) if g.is_empty() && id.name.starts_with(CELLS))
}

/// The cell field of `static var name` on `ty` (#241).
pub fn static_field(ty: &str, name: &str) -> String {
    format!("{ty}__static__{name}")
}

/// How a cell is named to the user: `count`, `Config.count` (a `static var`), without a
/// file-private suffix (#240).
pub fn cell_label(field: &str) -> String {
    let field = crate::file_private::source_name(field);
    match field.split_once("__static__") {
        Some((ty, name)) => format!("{}.{name}", crate::nested::qualified_name(crate::file_private::source_name(ty))),
        None => field.to_string(),
    }
}

/// A type as Swift source (for a library's interface, #241).
pub fn type_source(t: &Type) -> String {
    let list = |ts: &[Type], sep: &str| ts.iter().map(type_source).collect::<Vec<_>>().join(sep);
    match &t.kind {
        TypeKind::Path(segs) => segs
            .iter()
            .map(|s| if s.generic_args.is_empty() { s.name.name.clone() } else { format!("{}<{}>", s.name.name, list(&s.generic_args, ", ")) })
            .collect::<Vec<_>>()
            .join("."),
        TypeKind::SelfType => "Self".into(),
        TypeKind::Array(a) => format!("[{}]", type_source(a)),
        TypeKind::Dictionary(k, v) => format!("[{}: {}]", type_source(k), type_source(v)),
        TypeKind::Optional(a) => format!("{}?", type_source(a)),
        TypeKind::Tuple(ts, labels) => {
            let parts: Vec<String> =
                ts.iter().zip(labels.iter().chain(std::iter::repeat(&None))).map(|(t, l)| match l {
                    Some(l) => format!("{l}: {}", type_source(t)),
                    None => type_source(t),
                }).collect();
            format!("({})", parts.join(", "))
        }
        TypeKind::Function { params, effects, ret } => {
            let throws = match &effects.throws {
                Some(Some(e)) => format!(" throws({})", type_source(e)),
                Some(None) => " throws".into(),
                None => String::new(),
            };
            let actor = effects.global_actor.as_ref().map_or(String::new(), |a| format!("@{a} "));
            let sendable = if effects.sendable { "@Sendable " } else { "" };
            format!("{actor}{sendable}({}){}{throws} -> {}", list(params, ", "), if effects.is_async { " async" } else { "" }, type_source(ret))
        }
        TypeKind::Some(ts) => format!("some {}", list(ts, " & ")),
        TypeKind::Any(ts) => format!("any {}", list(ts, " & ")),
        TypeKind::Composition(ts) => list(ts, " & "),
        TypeKind::Suppressed(a) => format!("~{}", type_source(a)),
        TypeKind::Infer => "_".into(),
    }
}

/// One global cell to declare: a top-level variable, or a type's `static var` (#241).
pub struct CellSpec<'a> {
    /// the field of the cells struct (the name, or `Type__static__name`)
    pub field: String,
    pub span: rustyswift_syntax::Span,
    pub decl: &'a VarDecl,
    /// the type a `static var` belongs to (its initializer's `Self`)
    pub owner: Option<String>,
    /// visible to the clients of a library
    pub public: bool,
}

/// Does this compilation produce a library (so public globals are exported)?
pub fn makes_library(sess: &rustc_session::Session) -> bool {
    sess.opts.crate_types.iter().any(|t| matches!(format!("{t:?}").as_str(), "Rlib" | "Dylib" | "Lib"))
}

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
        // a library's public globals are cells whether or not its own functions use them (#241)
        let exported = makes_library(self.sess);
        let mut public: HashSet<String> = HashSet::default();
        for item in &file.items {
            if let ItemKind::Var(v) = &item.kind
                && v.getter.is_none()
                && v.init.is_some()
                && let Some(id) = simple_binding(&v.pattern)
            {
                cands.push((id, v));
                if exported && item.vis == Visibility::Public {
                    public.insert(id.name.clone());
                }
            }
        }
        let statics = self.static_cell_specs(file);
        self.reject_global_task_locals(file);
        self.register_extern_cells();
        if cands.is_empty() {
            out.extend(self.global_cells_items(statics, file));
            return out;
        }
        // names a declaration (function, type, extension) uses without binding them itself
        // (a parameter, a local, a pattern) and that are no type's members: found in a debug
        // dump of its AST
        // (a type's own member of that name shadows the global in the type's declaration and
        // extensions, #220)
        // (a declaration whose source text names no candidate can't use one: dumping every
        // declaration's AST was most of this pass's cost in a large module)
        // (as the source spells them: a file's private global is renamed `limit__file1`)
        // (its words are looked up, so the scan is linear in the source whatever the number of
        // globals)
        // (a wrapped global's storage `_x` is used where the source says `x` or `$x`: `wrappers.rs`)
        let cand_texts: HashSet<&str> = cands
            .iter()
            .map(|(id, _)| crate::file_private::source_name(&id.name))
            .flat_map(|n| [Some(n), n.strip_prefix('_')])
            .flatten()
            .collect();
        // (a name with other characters is searched for as is)
        let odd_cands: Vec<&str> = cand_texts.iter().copied().filter(|c| !c.chars().all(is_word_char)).collect();
        let source_map = self.sess.source_map();
        let may_mention = |i: &&rustyswift_syntax::ast::Item| {
            if i.span.lo >= i.span.hi {
                return true;
            }
            match source_map.span_to_snippet(self.sp(i.span)) {
                Ok(text) => {
                    text.split(|c: char| !is_word_char(c)).any(|w| cand_texts.contains(w)) || odd_cands.iter().any(|c| text.contains(c))
                }
                Err(_) => true,
            }
        };
        let dumps: Vec<(Option<&str>, String)> = file
            .items
            .iter()
            .filter(|i| !matches!(i.kind, ItemKind::Stmt(_) | ItemKind::Var(_)))
            .filter(may_mention)
            .map(|i| {
                let ty = match &i.kind {
                    ItemKind::Struct(d) | ItemKind::Class(d) => Some(d.name.name.as_str()),
                    ItemKind::Enum(d) => Some(d.name.name.as_str()),
                    ItemKind::Protocol(d) => Some(d.name.name.as_str()),
                    ItemKind::Extension(d) => match &d.ty.kind {
                        TypeKind::Path(segs) => segs.last().map(|s| s.name.name.as_str()),
                        _ => None,
                    },
                    _ => None,
                };
                (ty, format!("{i:?}"))
            })
            .collect();
        let shadows = |ty: Option<&str>, n: &str| match ty {
            Some(t) => self.ix.owners_for(t).iter().any(|o| self.ix.type_members.get(o).is_some_and(|m| m.contains_key(n))),
            None => false,
        };
        // (a declaration that also binds the name uses the global if a use comes first:
        // `count += 1; if let count = …`, but not `func at(_ c: Int) { … c … }`)
        // (each dump is searched only for the names it mentions as identifiers: searching every
        // dump for every candidate was quadratic in the module)
        let mentioned: Vec<HashSet<&str>> = dumps.iter().map(|(_, d)| dump_idents(d)).collect();
        let used = |n: &str| {
            let e = escaped(n);
            dumps.iter().zip(&mentioned).any(|((ty, d), m)| m.contains(e.as_str()) && !shadows(*ty, n) && used_before_bound(d, n))
        };
        let cand_names: HashSet<&str> = cands.iter().map(|(id, _)| id.name.as_str()).collect();
        // the wanted set: used by a declaration, plus what their initializers need
        let mut wanted: HashSet<String> = cands.iter().filter(|(id, _)| used(&id.name) || public.contains(&id.name)).map(|(id, _)| id.name.clone()).collect();
        let vars: HashSet<&str> = cands.iter().filter(|(_, v)| !v.is_let).map(|(id, _)| id.name.as_str()).collect();
        wanted.extend(self.stored_closure_uses(file, &vars));
        wanted.extend(early_uses(file, &cand_names));
        if wanted.is_empty() {
            out.extend(self.global_cells_items(statics, file));
            return out;
        }
        let mut deps: HashMap<String, Vec<String>> = HashMap::default();
        let mut pure: HashSet<String> = HashSet::default();
        for (id, v) in &cands {
            let mut names = vec![];
            if v.is_let && !public.contains(&id.name) && self.pure_init(v.init.as_ref().expect("init"), &mut names) && names.iter().all(|n| cand_names.contains(n.as_str())) {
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
        let used_by_decls = wanted.clone();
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
        // every other top-level variable a declaration uses is a global cell (#220)
        let mut cells: Vec<CellSpec> = cands
            .iter()
            .filter(|(id, _)| used_by_decls.contains(&id.name) && !self.globals.contains_key(&id.name))
            .map(|(id, v)| CellSpec { field: id.name.clone(), span: id.span, decl: v, owner: None, public: public.contains(&id.name) })
            .collect();
        cells.extend(statics);
        out.extend(self.global_cells_items(cells, file));
        out
    }

    /// The top-level `var`s that a stored closure in top-level code names (`button.onTap = {
    /// taps += 1 }`): a closure assigned to a variable or property, put in an array, or passed
    /// to an `@escaping` parameter of a function or initializer of this module. Like Swift's
    /// globals, they outlive the top-level code and are shared with the closure, so they are
    /// global cells, not locals of `main` the closure would have to borrow. (Not for an async
    /// closure.)
    fn stored_closure_uses(&self, file: &File, vars: &HashSet<&str>) -> HashSet<String> {
        let mut out = HashSet::default();
        if vars.is_empty() {
            return out;
        }
        let escaping = |f: &crate::index::FuncInfo| f.params.iter().any(|p| p.escaping && !matches!(&p.ty.kind, TypeKind::Function { effects, .. } if effects.is_async));
        let takes_escaping = |callee: &Expr| -> bool {
            match &callee.kind {
                ExprKind::Ident(id, _) => {
                    self.ix.funcs_by_base.get(&id.name).is_some_and(|fs| fs.iter().any(escaping))
                        || self.ix.inits.get(&id.name).is_some_and(|fs| fs.iter().any(escaping))
                        // the standard library's types that keep their closure
                        || matches!(id.name.as_str(), "AnyIterator" | "AnySequence") && !self.ix.types.contains(&id.name)
                }
                ExprKind::Member(_, m) => self.ix.methods_by_base.get(&m.name).is_some_and(|fs| fs.iter().any(|(_, f)| escaping(f))),
                _ => false,
            }
        };
        let mut visit = |e: &Expr| {
            let mut scan = |x: &Expr| {
                // (an async closure may run concurrently with itself, on another thread: it
                // still cannot change what it captures, as a `@Sendable` closure cannot)
                let is_async = |c: &Closure| {
                    c.effects.is_async
                        || !super::class::walk_block(&c.body, &mut |e| !matches!(e.kind, ExprKind::Await(_)))
                };
                if let ExprKind::Closure(c) = &x.kind
                    && !is_async(c)
                {
                    super::class::walk_expr(x, &mut |e| {
                        if let ExprKind::Ident(id, g) = &e.kind
                            && g.is_empty()
                            && vars.contains(id.name.as_str())
                        {
                            out.insert(id.name.clone());
                        }
                        true
                    });
                }
            };
            match &e.kind {
                ExprKind::Assign(_, _, rhs) => scan(rhs),
                ExprKind::Array(es) => es.iter().for_each(&mut scan),
                ExprKind::Call(callee, args) if takes_escaping(callee) => args.iter().for_each(|a| scan(&a.value)),
                _ => {}
            }
            true
        };
        for item in &file.items {
            match &item.kind {
                ItemKind::Stmt(st) => {
                    super::class::walk_stmt(st, &mut visit);
                }
                ItemKind::Var(v) => {
                    if let Some(init) = &v.init {
                        super::class::walk_expr(init, &mut visit);
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The thread-local globals of a module (#220): `struct __TsGlobals { x: Global<T>, … }`
    /// and `#[thread_local] static __tsG_<crate>: __TsGlobals`, with an initializer function
    /// `__gi_x()` for each lazy one (declared outside `main.swift`, in a library, or a
    /// `static var`). A library's public globals are `pub` fields of a `pub` static (#241).
    fn global_cells_items(&mut self, cells: Vec<CellSpec>, file: &File) -> ThinVec<Box<r::Item>> {
        let mut out = ThinVec::new();
        if cells.is_empty() {
            return out;
        }
        let types = &self.sess.opts.crate_types;
        let wants_bin = types.is_empty() || types.iter().any(|t| format!("{t:?}") == "Executable");
        // (a variable's initializer is top-level code too: `var n = initial()` runs in order)
        let has_top_code = file.items.iter().any(|i| match &i.kind {
            ItemKind::Stmt(_) => true,
            ItemKind::Var(v) => v.init.is_some() && !i.mods.is_static,
            _ => false,
        });
        let mut fields = String::new();
        let mut inits = String::new();
        let mut sp0 = None;
        // first the cells (their types are needed by the lazy initializers' bodies)
        let mut typed = vec![];
        let mut seen: HashMap<String, rustyswift_syntax::Span> = HashMap::default();
        // the top-level code's own variables before a cell, for its initializer's type
        // (`let a = [1, 2]; let b = a.count` with only `b` used in a function)
        let cell_fields: HashSet<String> = cells.iter().map(|c| c.field.clone()).collect();
        let mut top = FnCtx { top_level: true, ..FnCtx::default() };
        let mut next_item = 0;
        for c in cells {
            let v = c.decl;
            let shown = cell_label(&c.field);
            // two files' internal `var x` (`private` ones were renamed per file, #240)
            if let Some(prev) = seen.insert(c.field.clone(), c.span) {
                self.diags.push(
                    rustyswift_syntax::Diagnostic::error(c.span, format!("invalid redeclaration of `{shown}`"))
                        .with_label(prev, format!("`{shown}` previously declared here")),
                );
                continue;
            }
            let annot = v.ty.as_ref().or(match &v.pattern.kind {
                PatternKind::Typed(_, t) => Some(t),
                _ => None,
            });
            let ty = if c.owner.is_none() && annot.is_none() {
                // (advanced in source order: each variable's type, bound in `top`)
                self.fns.push(std::mem::take(&mut top));
                while let Some(item) = file.items.get(next_item).filter(|i| i.span.lo < c.span.lo) {
                    next_item += 1;
                    let ItemKind::Var(tv) = &item.kind else { continue };
                    let Some(id) = simple_binding(&tv.pattern) else { continue };
                    if item.mods.is_static || cell_fields.contains(&id.name) {
                        continue;
                    }
                    let t = tv.ty.clone().or_else(|| match &tv.pattern.kind {
                        PatternKind::Typed(_, t) => Some(t.clone()),
                        _ => None,
                    });
                    let t = t.or_else(|| tv.init.as_ref().and_then(|e| self.type_of(e)));
                    self.bind_var(&id.name, t);
                }
                let ty = self.type_of(v.init.as_ref().expect("init"));
                top = self.fns.pop().unwrap_or_default();
                ty
            } else {
                self.fns.push(FnCtx { top_level: c.owner.is_none(), is_static: c.owner.is_some(), ..FnCtx::default() });
                if let Some(o) = &c.owner {
                    self.self_types.push(o.clone());
                }
                let ty = annot.cloned().or_else(|| self.type_of(v.init.as_ref().expect("init")));
                if c.owner.is_some() {
                    self.self_types.pop();
                }
                self.fns.pop();
                ty
            };
            let Some(ty) = ty.filter(|t| !matches!(t.kind, TypeKind::Infer)) else {
                let what = if c.owner.is_some() { "static property" } else { "global variable" };
                let name = crate::file_private::source_name(simple_binding(&v.pattern).map_or("", |i| i.name.as_str())).to_string();
                self.err_with_note(
                    c.span,
                    format!("cannot infer the type of {what} `{shown}`"),
                    format!("add a type annotation: `{}{} {name}: <Type> = …`", if c.owner.is_some() { "static " } else { "" }, if v.is_let { "let" } else { "var" }),
                );
                continue;
            };
            let in_main = match self.main_file {
                Some((lo, hi)) => c.span.lo >= lo && c.span.hi <= hi,
                None => true,
            };
            let eager = c.owner.is_none() && !c.public && wants_bin && has_top_code && in_main;
            // every cell has the storage of a `var` property; `let`-ness only forbids writes
            if v.is_let {
                self.global_lets.insert(c.field.clone());
            }
            self.global_cells.insert(
                c.field.clone(),
                crate::index::ClassProp {
                    name: c.field.clone(),
                    kind: crate::index::PropKind::Var,
                    ty: Some(ty.clone()),
                    default: if eager { None } else { v.init.clone() },
                    span: c.span,
                },
            );
            self.cell_base.remove(&c.field);
            if c.public && c.owner.is_none() {
                self.public_globals.push(format!("public {} {}: {}", if v.is_let { "let" } else { "var" }, c.field, type_source(&ty)));
            }
            typed.push((c, ty, eager));
        }
        let own = self.cells_static();
        let any_public = typed.iter().any(|(c, _, _)| c.public);
        for (c, ty, eager) in typed {
            let sp = self.sp(c.span);
            sp0.get_or_insert(sp);
            let rty = self.ty(&ty, TyPos::Other);
            let tys = rustc_ast_pretty::pprust::ty_to_string(&rty);
            let vis = if c.public { "pub" } else { "pub(crate)" };
            // raw identifiers: a global can have a Rust keyword's name (`var gen`)
            fields.push_str(&format!("{vis} r#{}: ::rustyswift_rt::Global<{tys}>, ", c.field));
            if eager {
                inits.push_str(&format!("r#{}: ::rustyswift_rt::Global::new(), ", c.field));
            } else {
                let f = format!("__gi_{}", c.field);
                // threaded mode: a constant (`Global::lazy_let`, the same as `lazy` since stage 4)
                let ctor = if self.threads.is_some() && c.decl.is_let { "lazy_let" } else { "lazy" };
                inits.push_str(&format!("r#{}: ::rustyswift_rt::Global::{ctor}({f}), ", c.field));
                self.fns.push(FnCtx { top_level: c.owner.is_none(), is_static: c.owner.is_some(), ..FnCtx::default() });
                if let Some(o) = &c.owner {
                    self.self_types.push(o.clone());
                }
                let body = self.expr_expect(c.decl.init.as_ref().expect("init"), Some(&ty));
                if c.owner.is_some() {
                    self.self_types.pop();
                }
                self.fns.pop();
                let block = self.rb.block(thin_vec![self.rb.tail(body)], sp);
                let rty = self.ty(&ty, TyPos::Return);
                let generics = self.rb.generics(ThinVec::new(), ThinVec::new(), sp);
                let func = self.rb.fn_(self.rb.ident(&f, sp), generics, ThinVec::new(), Some(rty), Some(block), false, sp);
                out.push(self.rb.item(r::ItemKind::Fn(func), r::AttrVec::new(), false, sp));
            }
        }
        let Some(sp) = sp0 else { return out };
        let vis = if any_public { "pub" } else { "pub(crate)" };
        // the bindings of the task-local values in effect, and `__TsTaskLocals` to reach them
        // (`rustyswift_rt::task::local`), only in a program that declares one
        let mut locals_cell = String::new();
        // threaded mode (`--threads N`): the cells are one plain `static`, shared by every worker
        // (`rustyswift_rt::global`, docs/design/proposals/multithreaded-concurrency.md stage 4);
        // the task-local bindings stay per thread, in a thread-local of their own
        let threaded = self.threads.is_some();
        let mut extra = 0;
        if !self.task_locals.is_empty() {
            const L: &str = "::std::cell::RefCell<::rustyswift_rt::task::local::TaskLocals>";
            const EMPTY: &str = "::std::cell::RefCell::new(::rustyswift_rt::task::local::TaskLocals::EMPTY)";
            let cell = if threaded {
                extra = 1;
                let tl = format!("__tsL_{}", self.module_name());
                locals_cell.push_str(&format!("#[doc(hidden)] #[thread_local] pub(crate) static {tl}: {L} = {EMPTY};\n"));
                tl
            } else {
                fields.push_str(&format!("pub(crate) __task_locals: {L}, "));
                inits.push_str(&format!("__task_locals: {EMPTY}, "));
                format!("{own}.__task_locals")
            };
            locals_cell.push_str(&format!(
                "#[doc(hidden)] #[derive(Clone, Copy)] pub(crate) struct {TASK_LOCALS};\n\
                 impl ::rustyswift_rt::task::local::Cell for {TASK_LOCALS} {{ #[inline] fn with<R>(self, f: impl FnOnce(&{L}) -> R) -> R {{ f(&{cell}) }} }}\n"
            ));
        }
        let tl = if threaded { "" } else { "#[thread_local] " };
        let src = format!(
            "#[doc(hidden)] {vis} struct __TsGlobals {{ {fields} }}\n\
             #[doc(hidden)] {tl}{vis} static {own}: __TsGlobals = __TsGlobals {{ {inits} }};\n{locals_cell}"
        );
        let items = crate::tokens::parse_items(&self.sess.psess, &src, sp);
        if items.len() != extra + if locals_cell.is_empty() { 2 } else { 4 } {
            self.err(file.span, "internal error: could not build the storage of the global variables");
        }
        self.own_cells = true;
        out.extend(items);
        out
    }

    /// `__tsG_<crate>`: this crate's static of global cells.
    pub fn cells_static(&self) -> String {
        format!("{CELLS}{}", self.module_name())
    }

    /// Is `name`, here, a global cell (not shadowed by a local or parameter)?
    /// Is `id` written `Lib.name` for a global of library `Lib`?
    pub fn qualified_extern_cell(&self, id: &Ident) -> bool {
        self.qualifier.get(&id.span.lo).is_some_and(|q| self.extern_cell_types.contains_key(&(q.clone(), id.name.clone())))
    }

    /// Is global `name` (written at `id`, maybe as `Lib.name`) a `let`?
    pub fn global_is_let(&self, id: &Ident) -> bool {
        if let Some(q) = self.qualifier.get(&id.span.lo)
            && self.extern_cell_types.contains_key(&(q.clone(), id.name.clone()))
        {
            return self.extern_lets.contains(&(q.clone(), id.name.clone()));
        }
        if self.global_lets.contains(&id.name) {
            return true;
        }
        // an unqualified library global: the library whose cell the name reaches
        let krate = self.cell_base.get(&id.name).and_then(|b| b.strip_prefix(CELLS));
        krate.is_some_and(|k| self.extern_lets.contains(&(k.to_string(), id.name.clone())))
    }

    pub fn global_cell(&self, name: &str) -> Option<&crate::index::ClassProp> {
        let p = self.global_cells.get(name)?;
        // a member of the enclosing type (`self.name`) shadows a global too
        (self.fns.iter().all(|f| !f.locals.contains(name) && !f.deref_names.contains(name)) && self.implicit_member(name).is_none()).then_some(p)
    }

    /// A global cell named as the marker member `__tsG.name`, so the class-property lowering
    /// (reads, `modify`, `inout`, mutating calls) applies unchanged.
    pub fn cell_member(&self, id: &Ident) -> Expr {
        // a library's public global lives in the library's static (#241)
        // (`Lib.name`: that library's, whichever library declared the name last)
        let base_name = match self.qualifier.get(&id.span.lo) {
            Some(q) if self.extern_cell_types.contains_key(&(q.clone(), id.name.clone())) => format!("{CELLS}{q}"),
            _ => self.cell_base.get(&id.name).cloned().unwrap_or_else(|| self.cells_static()),
        };
        let base = Expr { kind: ExprKind::Ident(Ident { name: base_name, span: id.span.shrink_to_lo() }, vec![]), span: id.span.shrink_to_lo() };
        Expr { kind: ExprKind::Member(Box::new(base), id.clone()), span: id.span }
    }

    /// The declaration of a global cell in top-level code: `__tsG.x.init("x", v)`; `None` when
    /// `v` declares no eager cell.
    pub fn global_cell_decl(&mut self, v: &VarDecl) -> Option<Box<r::Expr>> {
        let id = simple_binding(&v.pattern)?;
        let p = self.global_cells.get(&id.name)?.clone();
        if p.default.is_some() {
            // a lazy global: its initializer function runs on first use
            return Some(self.rb.unit(self.sp(id.span)));
        }
        let sp = self.sp(id.span);
        let val = self.expr_expect(v.init.as_ref()?, p.ty.as_ref());
        // top-level code's bindings are not scoped (`for e in …` earlier in `main`): after its
        // initializer the name is the global
        if let Some(f) = self.fns.last_mut() {
            f.locals.remove(&id.name);
            f.deref_names.remove(&id.name);
        }
        let recv = self.rb.expr_ident(&self.cells_static(), sp);
        let f = self.rb.field(recv, &id.name, sp, sp);
        let label = self.rb.str_lit(crate::file_private::source_name(&id.name), sp);
        Some(self.rb.method(f, "init", sp, thin_vec![label, val], sp))
    }

    /// The `static var`s of the module's types: lazy global cells (#241). Generic types cannot
    /// have them, as in Swift.
    fn static_cell_specs<'f>(&mut self, file: &'f File) -> Vec<CellSpec<'f>> {
        let exported = makes_library(self.sess);
        let mut out = vec![];
        for item in &file.items {
            let (owner, generic, members, type_public) = match &item.kind {
                ItemKind::Struct(s) | ItemKind::Class(s) => (s.name.name.clone(), !s.generics.params.is_empty(), &s.members, item.vis == Visibility::Public),
                ItemKind::Enum(e) => (e.name.name.clone(), !e.generics.params.is_empty(), &e.members, item.vis == Visibility::Public),
                ItemKind::Extension(x) => match &x.ty.kind {
                    TypeKind::Path(segs) if segs.len() == 1 => {
                        let n = segs[0].name.name.clone();
                        let decl = file.items.iter().find_map(|i| match &i.kind {
                            ItemKind::Struct(s) | ItemKind::Class(s) if s.name.name == n => Some((!s.generics.params.is_empty(), i.vis == Visibility::Public)),
                            ItemKind::Enum(e) if e.name.name == n => Some((!e.generics.params.is_empty(), i.vis == Visibility::Public)),
                            _ => None,
                        });
                        let (generic, public) = decl.unwrap_or((false, false));
                        (n, generic, &x.members, public)
                    }
                    _ => continue,
                },
                _ => continue,
            };
            for m in members {
                let ItemKind::Var(v) = &m.kind else { continue };
                let task_local = super::task_local::is_task_local(m);
                if task_local && (!m.mods.is_static || v.is_let || v.getter.is_some()) {
                    self.task_local_misuse(m);
                }
                if !m.mods.is_static || (v.is_let && !self.static_let_object(v)) || v.getter.is_some() {
                    continue;
                }
                let Some(id) = simple_binding(&v.pattern) else { continue };
                if generic {
                    self.err(id.span, "static stored properties not supported in generic types");
                    continue;
                }
                if v.init.is_none() {
                    self.err(id.span, "a static property needs an initial value");
                    continue;
                }
                let field = static_field(&owner, &id.name);
                self.static_cells.insert((owner.clone(), id.name.clone()), field.clone());
                if task_local {
                    match v.ty.as_ref().or(match &v.pattern.kind {
                        PatternKind::Typed(_, t) => Some(t),
                        _ => None,
                    }) {
                        Some(t) => {
                            self.task_locals.insert(field.clone(), t.clone());
                        }
                        None => self.err(id.span, "a task-local value needs a type annotation: `@TaskLocal static var name: Type = …`"),
                    }
                    // a client of the library would not know it as a task-local
                    if exported && type_public && m.vis == Visibility::Public {
                        self.err_with_note(
                            id.span,
                            "a public '@TaskLocal' of a library is not supported yet",
                            "its clients would read only its default value; make it internal, and give the library public functions that read it and bind it",
                        );
                    }
                }
                out.push(CellSpec { field, span: id.span, decl: v, owner: Some(owner.clone()), public: exported && type_public && m.vis == Visibility::Public });
            }
        }
        out
    }

    /// A `static let` that makes an object: `static let shared = Ledger()`, where `Ledger` is a
    /// class or an actor of the module. It is a lazy global cell, like a `static var`, so that
    /// every access reaches the one instance (a global actor's `shared`, a singleton).
    pub fn static_let_object(&self, v: &VarDecl) -> bool {
        v.is_let
            && v.getter.is_none()
            && matches!(v.init.as_ref().map(|e| &e.kind), Some(ExprKind::Call(c, _)) if matches!(&c.kind, ExprKind::Ident(t, g) if g.is_empty() && self.ix.classes.get(&t.name).is_some_and(|k| k.generic_params.is_empty())))
    }

    /// The public globals and `static var`s of the imported rustyswift libraries (#241): cells in
    /// the library's static `__tsG_<lib>`, reached through the `use ::Lib::*` import.
    fn register_extern_cells(&mut self) {
        let items = std::mem::take(&mut self.extern_items);
        let crates = std::mem::take(&mut self.extern_crates);
        for (i, item) in items.iter().enumerate() {
            let Some(krate) = crates.get(i).cloned() else { continue };
            let base = format!("{CELLS}{krate}");
            let add = |this: &mut Self, field: String, v: &VarDecl, owner: Option<&str>| {
                let annot = v.ty.as_ref().or(match &v.pattern.kind {
                    PatternKind::Typed(_, t) => Some(t),
                    _ => None,
                });
                if let Some(o) = owner {
                    this.self_types.push(o.to_string());
                }
                this.fns.push(FnCtx { is_static: owner.is_some(), ..FnCtx::default() });
                let ty = annot.cloned().or_else(|| v.init.as_ref().and_then(|e| this.type_of(e)));
                this.fns.pop();
                if owner.is_some() {
                    this.self_types.pop();
                }
                let span = simple_binding(&v.pattern).map_or(v.pattern.span, |i| i.span);
                // (a static whose type the interface does not show is left out: an error here would
                // stop clients that never use it)
                let Some(ty) = ty else { return };
                // (by library: two libraries may export a `var` and a `let` of one name)
                if v.is_let {
                    this.extern_lets.insert((krate.clone(), field.clone()));
                }
                if owner.is_none() {
                    this.extern_cell_types.insert((krate.clone(), field.clone()), ty.clone());
                }
                this.cell_base.insert(field.clone(), base.clone());
                this.global_cells.insert(field.clone(), crate::index::ClassProp { name: field, kind: crate::index::PropKind::Var, ty: Some(ty), default: None, span });
            };
            // the statics of a public type: in its declaration, or in an extension of it (the
            // interface only holds extensions of public types)
            let statics_of: Option<(&str, &Vec<Item>)> = match &item.kind {
                ItemKind::Struct(s) | ItemKind::Class(s) if s.generics.params.is_empty() && item.vis == Visibility::Public => Some((&s.name.name, &s.members)),
                ItemKind::Enum(e) if e.generics.params.is_empty() && item.vis == Visibility::Public => Some((&e.name.name, &e.members)),
                ItemKind::Extension(x) => match &x.ty.kind {
                    TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() => Some((&segs[0].name.name, &x.members)),
                    _ => None,
                },
                _ => None,
            };
            if item.vis != Visibility::Public && statics_of.is_none() {
                continue;
            }
            match (&item.kind, statics_of) {
                (ItemKind::Var(v), _) if v.getter.is_none() => {
                    if let Some(id) = simple_binding(&v.pattern) {
                        add(self, id.name.clone(), v, None);
                    }
                }
                (_, Some((tname, members))) => {
                    let tname = tname.to_string();
                    for m in members {
                        if let ItemKind::Var(v) = &m.kind
                            && m.mods.is_static
                            && (!v.is_let || self.static_let_object(v))
                            && v.getter.is_none()
                            && m.vis == Visibility::Public
                            && let Some(id) = simple_binding(&v.pattern)
                        {
                            let field = static_field(&tname, &id.name);
                            self.static_cells.insert((tname.clone(), id.name.clone()), field.clone());
                            add(self, field, v, Some(&tname));
                        }
                    }
                }
                _ => {}
            }
        }
        self.extern_items = items;
        self.extern_crates = crates;
    }

    /// `Type.name` / `Self.name` / an implicit `name` in `Type`'s members, when it is a
    /// `static var` cell: its field (#241).
    pub fn static_cell(&self, ty: &str, name: &str) -> Option<String> {
        self.static_cells.get(&(ty.to_string(), name.to_string())).cloned()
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
    pub fn capturing_nested_func(&self, f: &FuncDecl, span: rustyswift_syntax::Span) -> Option<Item> {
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
        // (a call of a lifted function passes its captures: `lifted.rs`)
        let captures = fcx.locals.iter().chain(fcx.deref_names.iter()).any(|l| !params.contains(l.as_str()) && uses(l))
            || self.fns.iter().flat_map(|f| f.lifted_fns.iter()).any(|(n, l)| (!l.caps.is_empty() || l.with_self) && uses(n));
        if !captures {
            return None;
        }
        let cparams = f
            .params
            .iter()
            .map(|p| ClosureParam { name: p.name.clone(), mode: p.mode, ty: Some(p.ty.clone()), span: p.ty.span })
            .collect();
        let closure = Closure { key_path: None, global_actor: None, sendable: false, captures: vec![], params: Some(cparams), effects: f.effects.clone(), ret: f.ret.clone(), body: body.clone() };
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
            settable: false,
        };
        Some(Item { attrs: vec![], vis: Visibility::Default, mods: Modifiers::default(), kind: ItemKind::Var(v), span })
    }
}

/// In the debug dump of an AST, does `n` occur as an expression (`Ident(Ident { name: "n", span:
/// Span { … } }, [])`), and is it bound (a pattern `Ident(Ident { … })`, or a parameter or closure
/// parameter `name: Some(Ident { name: "n", … })`)?
/// Does `n` occur as an expression in the dump before any binding of `n` (see [`ident_uses`])?
/// `n` as a debug dump spells it (between the quotes).
fn escaped(n: &str) -> String {
    let q = format!("{n:?}");
    q[1..q.len() - 1].to_string()
}

fn is_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The top-level variables (`cands`) that top-level code uses before their declaration:
/// Swift accepts it, as they are globals. They are lowered as the variables functions use are:
/// a `let` with a constant initializer is a function of its value, any other a global cell,
/// whose read before the declaration has run stops the program (Swift reads uninitialized
/// memory).
fn early_uses(file: &File, cands: &HashSet<&str>) -> HashSet<String> {
    let mut out = HashSet::default();
    // the top-level code so far: its dumps and the identifiers each mentions
    let mut before: Vec<(String, HashSet<String>)> = vec![];
    for item in &file.items {
        if !matches!(item.kind, ItemKind::Stmt(_) | ItemKind::Var(_)) {
            continue;
        }
        if let ItemKind::Var(v) = &item.kind
            && let Some(id) = simple_binding(&v.pattern)
            && cands.contains(id.name.as_str())
            && before.iter().any(|(d, m)| m.contains(&escaped(&id.name)) && used_before_bound(d, &id.name))
        {
            out.insert(id.name.clone());
        }
        let d = format!("{item:?}");
        let m = dump_idents(&d).into_iter().map(str::to_string).collect();
        before.push((d, m));
    }
    out
}

/// The names a debug dump mentions as identifiers (`Ident(Ident { name: "x", …`).
fn dump_idents(dump: &str) -> HashSet<&str> {
    const KEY: &str = "Ident(Ident { name: \"";
    let mut out = HashSet::default();
    let mut rest = dump;
    while let Some(i) = rest.find(KEY) {
        rest = &rest[i + KEY.len()..];
        if let Some(j) = rest.find('"') {
            out.insert(&rest[..j]);
        }
    }
    out
}

fn used_before_bound(dump: &str, n: &str) -> bool {
    let key = format!("Ident(Ident {{ name: {n:?}, span: Span {{");
    let param = format!("name: Some(Ident {{ name: {n:?},");
    let first_param = dump.find(&param).unwrap_or(usize::MAX);
    let mut at = 0;
    while let Some(i) = dump[at..].find(&key) {
        let pos = at + i;
        if pos > first_param {
            return false;
        }
        let rest = &dump[pos + key.len()..];
        if let Some(j) = rest.find("} }") {
            match rest[j + 3..].chars().next() {
                Some(',') => return true,
                Some(')') => return false,
                _ => {}
            }
        }
        at = pos + key.len();
    }
    false
}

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

