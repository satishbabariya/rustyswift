//! Global actors (`docs/DESIGN.md`, "Concurrency" §3.1): `@MainActor` and the program's own
//! `@globalActor` types, on functions, types, extensions, members and closures, and `nonisolated`.
//!
//! Every task runs on the one thread, so isolation changes nothing at run time. What the lowering
//! adds is Swift's checking, with Swift's messages (as swiftc 6 reports them in either language
//! mode). From a context isolated to another actor, or to none:
//! - a synchronous call to an isolated function or method is an error in synchronous code, and needs
//!   `await` in asynchronous code;
//! - an isolated `var` (a global's, a class's, a static one) cannot be read without `await`, nor
//!   ever mutated.
//!
//! The context's isolation: a function's own attribute, else its type's (members of a type or of
//! its extensions), unless it is `nonisolated`; a closure's `@MainActor in`, else its context's
//! (`Task.detached` starts nonisolated, `MainActor.run`'s body is on the main actor); top-level
//! code is on the main actor when it awaits (SE-0343), else nonisolated.

use crate::fx::{HashMap, HashSet};
use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;

/// A function context's isolation (`FnCtx::isolation`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Isolation {
    /// a closure, a local function, a method without its own attribute: the context's
    #[default]
    Inherit,
    Nonisolated,
    Actor(String),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DeclKind {
    GlobalFunction,
    InstanceMethod,
    StaticMethod,
    GlobalVar,
    Property,
    StaticProperty,
    Initializer,
}

/// An isolated declaration: its actor, what it is, its Swift name for messages (`add(_:to:)`).
#[derive(Clone, Debug)]
pub struct Isolated {
    pub actor: String,
    pub kind: DeclKind,
    pub name: String,
    pub is_async: bool,
}

/// One of the functions, methods or initializers of a name (`Isolations::overloads`).
#[derive(Clone, Debug)]
pub struct Overload {
    pub labels: Vec<Option<String>>,
    pub params: Vec<Type>,
    /// its isolation, `None` when nonisolated
    pub iso: Option<Isolated>,
}

/// The program's global actors and isolated declarations.
#[derive(Default)]
pub struct Isolations {
    pub actors: HashSet<String>,
    pub funcs: HashMap<String, Isolated>,
    pub vars: HashMap<String, Isolated>,
    pub types: HashMap<String, String>,
    /// (type, member) → its isolation, `None` for a `nonisolated` member or a stored property
    /// of a value type (reachable from anywhere)
    pub members: HashMap<(String, String), Option<Isolated>>,
    /// (protocol, requirement) → the global actor a protocol's method requirement is isolated
    /// to (`@MainActor protocol P`, or the requirement's own attribute): region isolation's
    /// sends (`region.rs`)
    pub requirements: HashMap<(String, String), String>,
    /// (type, or "" for a global function; name, `init` for an initializer) → every declaration
    /// of that name, in order: overloads may differ in isolation
    pub overloads: HashMap<(String, String), Vec<Overload>>,
    /// the program writes a global-actor function type (`@MainActor () -> Void`)
    pub any_fn_type: bool,
}

/// `bump()`, `f` (one or more unlabeled parameters), `add(_:to:)`: a function's name as Swift's
/// isolation messages spell it.
fn func_name(f: &FuncDecl) -> String {
    let n = &f.name.name;
    if f.params.is_empty() {
        return format!("{n}()");
    }
    if f.params.iter().all(|p| p.label.is_none()) {
        return n.clone();
    }
    let labels: String = f.params.iter().map(|p| format!("{}:", p.label.as_ref().map_or("_", |l| l.name.as_str()))).collect();
    format!("{n}({labels})")
}

/// `init()`, `init(_:)`, `init(a:_:)`: an initializer's name as Swift's messages spell it (every
/// label written, unlike a function's).
pub(super) fn init_name<'a>(labels: impl Iterator<Item = Option<&'a str>>) -> String {
    let labels: String = labels.map(|l| format!("{}:", l.unwrap_or("_"))).collect();
    format!("init({labels})")
}

fn overload(f_params: &[Param], iso: Option<Isolated>) -> Overload {
    Overload { labels: crate::index::param_labels(f_params), params: f_params.iter().map(|p| p.ty.clone()).collect(), iso }
}

/// Does the file's top-level code await (and so run on the main actor)?
pub fn top_level_awaits(file: &File) -> bool {
    file.items.iter().any(|it| match &it.kind {
        ItemKind::Stmt(s) => !super::class::walk_stmt(s, &mut |e| !matches!(e.kind, ExprKind::Await(_))),
        // `let n = await compute()`
        ItemKind::Var(v) => v.init.as_ref().is_some_and(|e| !super::class::walk_expr(e, &mut |e| !matches!(e.kind, ExprKind::Await(_)))),
        _ => false,
    })
}

fn simple_name_span(p: &Pattern) -> Option<Span> {
    match &p.kind {
        PatternKind::Ident(id) => Some(id.span),
        PatternKind::Typed(inner, _) | PatternKind::Binding { inner, .. } => simple_name_span(inner),
        _ => None,
    }
}

/// `main actor-isolated`, `global actor 'DB'-isolated`
pub fn isolated_words(actor: &str) -> String {
    if actor == "MainActor" { "main actor-isolated".into() } else { format!("global actor '{actor}'-isolated") }
}

pub(super) fn kind_words(k: DeclKind) -> &'static str {
    match k {
        DeclKind::GlobalFunction => "global function",
        DeclKind::InstanceMethod => "instance method",
        DeclKind::StaticMethod => "static method",
        DeclKind::GlobalVar => "var",
        DeclKind::Property => "property",
        DeclKind::StaticProperty => "static property",
        DeclKind::Initializer => "initializer",
    }
}

/// The global actor an item's attributes name.
fn actor_attr(attrs: &[Attribute], actors: &HashSet<String>) -> Option<String> {
    attrs.iter().find(|a| a.path.len() == 1 && actors.contains(&a.name.name)).map(|a| a.name.name.clone())
}

/// The global actors and isolated declarations of the program and of the libraries it imports
/// (`extern_items`, their interfaces' declarations).
pub fn collect(file: &File, extern_items: &[Item], types_declared: &HashSet<String>) -> Isolations {
    let mut iso = Isolations::default();
    if !types_declared.contains("MainActor") {
        iso.actors.insert("MainActor".into());
    }
    iso.any_fn_type = file.actor_fn_types;
    let items: Vec<&Item> = file.items.iter().chain(extern_items).collect();
    for it in items.iter().copied() {
        if let ItemKind::Class(d) | ItemKind::Struct(d) = &it.kind
            && it.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == "globalActor")
        {
            iso.actors.insert(d.name.name.clone());
        }
    }
    if iso.actors.is_empty() {
        return iso;
    }
    let mut type_members: Vec<(String, Option<String>, bool, &[Item])> = vec![];
    for it in items.iter().copied() {
        let attr = actor_attr(&it.attrs, &iso.actors);
        match &it.kind {
            ItemKind::Func(f) => {
                let v = attr.map(|a| Isolated { actor: a, kind: DeclKind::GlobalFunction, name: func_name(f), is_async: f.effects.is_async });
                iso.overloads.entry((String::new(), f.name.name.clone())).or_default().push(overload(&f.params, v.clone()));
                // (overloads: the first isolated one, for a use that is not a call)
                if let Some(v) = v {
                    iso.funcs.entry(f.name.name.clone()).or_insert(v);
                }
            }
            ItemKind::Var(v) if !v.is_let => {
                if let Some(a) = attr {
                    for n in super::expr::bound_names(&v.pattern) {
                        iso.vars.insert(n.clone(), Isolated { actor: a.clone(), kind: DeclKind::GlobalVar, name: n, is_async: false });
                    }
                }
            }
            ItemKind::Struct(d) | ItemKind::Class(d) => {
                // a global actor's own members are isolated to the actor instance (an `actor`)
                if !iso.actors.contains(&d.name.name) || d.name.name == "MainActor" {
                    if let Some(a) = &attr {
                        iso.types.insert(d.name.name.clone(), a.clone());
                    }
                    type_members.push((d.name.name.clone(), attr.clone(), matches!(it.kind, ItemKind::Struct(_)), &d.members));
                }
            }
            ItemKind::Enum(e) => {
                if let Some(a) = &attr {
                    iso.types.insert(e.name.name.clone(), a.clone());
                }
                type_members.push((e.name.name.clone(), attr.clone(), true, &e.members));
            }
            ItemKind::Extension(x) => {
                if let Some(name) = crate::index::type_head_name(&x.ty) {
                    type_members.push((name, attr.clone(), false, &x.members));
                }
            }
            ItemKind::Protocol(p) => {
                for m in &p.members {
                    if let ItemKind::Func(f) = &m.kind
                        && !m.mods.is_nonisolated
                        && let Some(a) = actor_attr(&m.attrs, &iso.actors).or_else(|| attr.clone())
                    {
                        iso.requirements.entry((p.name.name.clone(), f.name.name.clone())).or_insert(a);
                    }
                }
            }
            _ => {}
        }
    }
    // an extension's members take the type's isolation, or the extension's own
    let type_iso = iso.types.clone();
    let value_types: HashSet<String> = items
        .iter()
        .filter_map(|it| match &it.kind {
            ItemKind::Struct(d) => Some(d.name.name.clone()),
            ItemKind::Enum(e) => Some(e.name.name.clone()),
            _ => None,
        })
        .collect();
    for (owner, attr, _, members) in type_members {
        let outer = attr.or_else(|| type_iso.get(&owner).cloned());
        for m in members {
            let own = actor_attr(&m.attrs, &iso.actors);
            let actor = if m.mods.is_nonisolated { None } else { own.clone().or_else(|| outer.clone()) };
            match &m.kind {
                ItemKind::Func(f) => {
                    let kind = if m.mods.is_static { DeclKind::StaticMethod } else { DeclKind::InstanceMethod };
                    let v = actor.map(|actor| Isolated { actor, kind, name: func_name(f), is_async: f.effects.is_async });
                    iso.overloads.entry((owner.clone(), f.name.name.clone())).or_default().push(overload(&f.params, v.clone()));
                    iso.members.entry((owner.clone(), f.name.name.clone())).or_insert(v);
                }
                ItemKind::Init(i) => {
                    let name = init_name(i.params.iter().map(|p| p.label.as_ref().map(|l| l.name.as_str())));
                    let v = actor.map(|actor| Isolated { actor, kind: DeclKind::Initializer, name, is_async: i.effects.is_async });
                    iso.overloads.entry((owner.clone(), "init".into())).or_default().push(overload(&i.params, v));
                }
                ItemKind::Var(v) => {
                    let kind = if m.mods.is_static { DeclKind::StaticProperty } else { DeclKind::Property };
                    // a `let`, and a value type's stored property (a copy), are reachable from
                    // anywhere in the module, as in Swift
                    let free = v.is_let || (!m.mods.is_static && v.getter.is_none() && value_types.contains(&owner));
                    for n in super::expr::bound_names(&v.pattern) {
                        let i = actor.clone().filter(|_| !free).map(|actor| Isolated { actor, kind, name: n.clone(), is_async: false });
                        iso.members.entry((owner.clone(), n)).or_insert(i);
                    }
                }
                _ => {}
            }
        }
    }
    iso
}

impl Lcx<'_> {
    /// The isolation of the code being lowered: `None` when nonisolated.
    pub fn context_isolation(&self) -> Option<String> {
        for f in self.fns.iter().rev() {
            match &f.isolation {
                Isolation::Actor(a) => return Some(a.clone()),
                Isolation::Nonisolated => return None,
                Isolation::Inherit => {}
            }
        }
        self.self_types.last().and_then(|t| self.isolations.types.get(t)).cloned()
    }

    /// A function's or method's own isolation (`func`): its attribute, `nonisolated`, or its
    /// type's.
    pub fn decl_isolation(&self, it: &Item, method: bool) -> Isolation {
        if self.isolations.actors.is_empty() {
            return Isolation::Inherit;
        }
        if let Some(a) = actor_attr(&it.attrs, &self.isolations.actors) {
            return Isolation::Actor(a);
        }
        if it.mods.is_nonisolated {
            return Isolation::Nonisolated;
        }
        if method {
            // (its type's or its extension's, as collected)
            let name = match &it.kind {
                ItemKind::Func(f) => f.name.name.clone(),
                _ => return Isolation::Inherit,
            };
            return match self.self_types.last().and_then(|t| self.isolations.members.get(&(t.clone(), name))) {
                Some(Some(i)) => Isolation::Actor(i.actor.clone()),
                Some(None) => Isolation::Nonisolated,
                None => match self.self_types.last().and_then(|t| self.isolations.types.get(t)) {
                    Some(a) => Isolation::Actor(a.clone()),
                    None => Isolation::Nonisolated,
                },
            };
        }
        Isolation::Inherit
    }

    /// A closure's isolation: `@MainActor in`, else the pending hint (`Task.detached`,
    /// `MainActor.run`), else its context's.
    pub fn closure_isolation(&mut self, c: &Closure) -> Isolation {
        let hint = std::mem::take(&mut self.closure_isolation_hint);
        if let Some(a) = &c.global_actor {
            if self.isolations.actors.contains(&a.name) {
                return Isolation::Actor(a.name.clone());
            }
            self.err(a.span, format!("unknown attribute '{}'", a.name));
        }
        hint
    }

    /// Is a `@G` attribute a global actor's (handled here, not passed to rustc)?
    pub fn is_global_actor_attr(&self, a: &Attribute) -> bool {
        a.path.len() == 1 && self.isolations.actors.contains(&a.name.name)
    }

    /// `@globalActor` types: each must provide `static let shared`. Global variables of the main
    /// file with top-level code cannot have a global actor.
    pub fn check_global_actor_decls(&mut self, file: &File) {
        for it in &file.items {
            if let ItemKind::Class(d) | ItemKind::Struct(d) = &it.kind
                && it.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == "globalActor")
                && !d.members.iter().any(|m| m.mods.is_static && matches!(&m.kind, ItemKind::Var(v) if super::expr::bound_names(&v.pattern).iter().any(|n| n == "shared")))
            {
                self.err_with_note(d.name.span, format!("type '{}' does not conform to protocol 'GlobalActor'", d.name.name), format!("a global actor declares its instance: `static let shared = {}()`", d.name.name));
            }
        }
        if !top_level_awaits(file) {
            return;
        }
        for it in &file.items {
            if let ItemKind::Var(v) = &it.kind
                && self.in_main_file(it.span)
                && let Some(a) = it.attrs.iter().find(|a| self.is_global_actor_attr(a))
            {
                let span = simple_name_span(&v.pattern).unwrap_or(a.span);
                self.err(span, "top-level code variables cannot have a global actor");
            }
        }
    }

    /// Threaded mode: Swift 6's rule for mutable global state. A `static var`, and a global
    /// `var` outside the main file (whose top-level variables are the main actor's), must be
    /// isolated to a global actor (or `nonisolated(unsafe)`, or a task-local): "static property
    /// 'level' is not concurrency-safe because it is nonisolated global shared mutable state".
    /// (Without `--threads` every task runs on the main thread, and Swift 5 mode accepts these.)
    pub fn check_global_concurrency_safety(&mut self, file: &File) {
        if self.threads.is_none() {
            return;
        }
        let mut bad: Vec<(Span, String, String)> = vec![];
        let stored_var = |m: &Item| matches!(&m.kind, ItemKind::Var(v) if !v.is_let && v.getter.is_none() && v.init.is_some());
        for it in &file.items {
            match &it.kind {
                ItemKind::Var(v) if stored_var(it) && !self.in_main_file(it.span) && actor_attr(&it.attrs, &self.isolations.actors).is_none() && !it.mods.nonisolated_unsafe => {
                    for n in super::expr::bound_names(&v.pattern) {
                        bad.push((simple_name_span(&v.pattern).unwrap_or(it.span), "var".into(), n));
                    }
                }
                ItemKind::Struct(d) | ItemKind::Class(d) => self.unsafe_statics(&d.name.name, &d.members, &mut bad),
                ItemKind::Enum(e) => self.unsafe_statics(&e.name.name, &e.members, &mut bad),
                ItemKind::Extension(x) => {
                    if let Some(n) = crate::index::type_head_name(&x.ty) {
                        self.unsafe_statics(&n, &x.members, &mut bad);
                    }
                }
                _ => {}
            }
        }
        for (span, what, name) in bad {
            let kind = if what == "var" { "var" } else { "static property" };
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(span, format!("{kind} '{name}' is not concurrency-safe because it is nonisolated global shared mutable state"))
                    .with_note(format!("convert '{name}' to a 'let' constant to make 'Sendable' shared state immutable"))
                    .with_note(format!("add '@MainActor' to make {kind} '{name}' part of global actor 'MainActor'"))
                    .with_note("disable concurrency-safety checks if accesses are protected by an external synchronization mechanism: `nonisolated(unsafe)`"),
            );
        }
    }

    /// Swift's "'nonisolated' cannot be applied to mutable stored properties": a stored `var`
    /// marked `nonisolated` (not `nonisolated(unsafe)`) at the top level, as a `static var`, in
    /// an actor or a type isolated to a global actor. (An instance `var` of another struct or
    /// class may be `nonisolated`; locals are checked where they are lowered, `stmt.rs`.)
    pub fn check_nonisolated_vars(&mut self, file: &File) {
        let mut bad: Vec<Span> = vec![];
        let isolated_type = |this: &Self, it: &Item, name: &str| {
            this.ix.classes.get(name).is_some_and(|c| c.is_actor) || actor_attr(&it.attrs, &this.isolations.actors).is_some() || this.isolations.types.contains_key(name)
        };
        for it in &file.items {
            if nonisolated_stored_var(it) {
                bad.push(it.span);
            }
            let (members, isolated) = match &it.kind {
                ItemKind::Struct(d) | ItemKind::Class(d) => (&d.members, isolated_type(self, it, &d.name.name)),
                ItemKind::Enum(e) => (&e.members, isolated_type(self, it, &e.name.name)),
                ItemKind::Extension(x) => (&x.members, crate::index::type_head_name(&x.ty).is_some_and(|n| isolated_type(self, it, &n))),
                _ => continue,
            };
            bad.extend(members.iter().filter(|m| nonisolated_stored_var(m) && (m.mods.is_static || isolated)).map(|m| m.span));
        }
        for span in bad {
            self.nonisolated_var_error(span);
        }
    }

    pub fn nonisolated_var_error(&mut self, span: Span) {
        self.err_with_note(
            span,
            "'nonisolated' cannot be applied to mutable stored properties",
            "convert it to a 'let' constant or consider declaring it 'nonisolated(unsafe)' if manually managing concurrency safety",
        );
    }

    /// The `static var`s of `owner` among `members` that no global actor isolates.
    fn unsafe_statics(&self, owner: &str, members: &[Item], bad: &mut Vec<(Span, String, String)>) {
        for m in members {
            let ItemKind::Var(v) = &m.kind else { continue };
            if !m.mods.is_static || v.is_let || v.getter.is_some() || v.init.is_none() || m.mods.nonisolated_unsafe || super::task_local::is_task_local(m) {
                continue;
            }
            for n in super::expr::bound_names(&v.pattern) {
                let isolated = matches!(self.isolations.members.get(&(owner.to_string(), n.clone())), Some(Some(_)))
                    || actor_attr(&m.attrs, &self.isolations.actors).is_some()
                    || self.isolations.types.contains_key(owner);
                if !isolated {
                    bad.push((simple_name_span(&v.pattern).unwrap_or(m.span), "static".into(), n));
                }
            }
        }
    }

    fn in_main_file(&self, s: Span) -> bool {
        match self.main_file {
            Some((lo, hi)) => s.lo >= lo && s.hi <= hi,
            None => true,
        }
    }

    /// The isolated declaration `e` reaches, with whether it is a call's callee: a global function
    /// or variable, a member through a value or a type, or a member of `self` named alone.
    pub(super) fn isolated_target(&self, e: &Expr) -> Option<Isolated> {
        let member = |t: &str, n: &str| self.isolations.members.get(&(t.to_string(), n.to_string())).cloned().flatten();
        match &e.kind {
            ExprKind::Ident(id, _) => {
                // (a variable of top-level code is a local of its function, and still the global)
                let global_var = self.isolations.vars.contains_key(&id.name);
                let shadowed = self.fns.iter().any(|f| !(f.top_level && global_var) && (f.locals.contains(&id.name) || f.deref_names.contains(&id.name)));
                if shadowed {
                    return None;
                }
                if self.implicit_member_of(id).is_some() {
                    let t = self.self_types.last()?;
                    return member(t, &id.name);
                }
                self.isolations.funcs.get(&id.name).or_else(|| self.isolations.vars.get(&id.name)).cloned()
            }
            ExprKind::Member(b, n) => {
                // `View.make()`, `View.count`: a type named as a value
                if let ExprKind::Ident(t, _) = &b.kind
                    && self.ix.types.contains(&t.name)
                    && !self.fns.iter().any(|f| f.locals.contains(&t.name))
                {
                    return member(&t.name, &n.name).filter(|i| matches!(i.kind, DeclKind::StaticMethod | DeclKind::StaticProperty));
                }
                let t = if matches!(b.kind, ExprKind::SelfValue) { self.self_types.last().cloned()? } else { crate::index::type_head_name(&self.norm_cow(&self.type_of(b)?))? };
                member(&t, &n.name)
            }
            _ => None,
        }
    }

    /// The declaration a call `c(args)` names, as (type, or "" for a global function; name, `init`
    /// for an initializer).
    fn callee_decl(&self, c: &Expr) -> Option<(String, String)> {
        let local = |n: &str| self.fns.iter().any(|f| f.locals.contains(n) || f.deref_names.contains(n));
        match &c.kind {
            ExprKind::Ident(id, _) => {
                if local(&id.name) {
                    return None;
                }
                if self.ix.types.contains(&id.name) {
                    return Some((id.name.clone(), "init".into()));
                }
                if self.implicit_member_of(id).is_some() {
                    return Some((self.self_types.last()?.clone(), id.name.clone()));
                }
                Some((String::new(), id.name.clone()))
            }
            ExprKind::Member(b, n) => {
                if let ExprKind::Ident(t, _) = &b.kind
                    && self.ix.types.contains(&t.name)
                    && !local(&t.name)
                {
                    return Some((t.name.clone(), n.name.clone()));
                }
                let t = if matches!(b.kind, ExprKind::SelfValue) { self.self_types.last().cloned()? } else { crate::index::type_head_name(&self.norm_cow(&self.type_of(b)?))? };
                Some((t, n.name.clone()))
            }
            _ => None,
        }
    }

    /// The isolation of what the call `c(args)` calls when that is an initializer, or one of
    /// several functions or methods of a name: the one whose labels, and then argument types,
    /// match (`Some(None)`: a nonisolated one). `None` leaves the call to `isolated_target`.
    pub(super) fn isolated_call(&self, c: &Expr, args: &[Arg]) -> Option<Option<Isolated>> {
        let (owner, base) = self.callee_decl(c)?;
        let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        let Some(cands) = self.isolations.overloads.get(&(owner.clone(), base.clone())) else {
            // the implicit initializer of an isolated type (`View()`, a memberwise one)
            if base != "init" {
                return None;
            }
            let actor = self.isolations.types.get(&owner)?;
            let name = init_name(labels.iter().map(|l| l.as_deref()));
            return Some(Some(Isolated { actor: actor.clone(), kind: DeclKind::Initializer, name, is_async: false }));
        };
        if cands.len() == 1 && base != "init" {
            return None;
        }
        let by_label: Vec<&Overload> = cands.iter().filter(|o| o.labels == labels).collect();
        let pool: Vec<&Overload> = if by_label.is_empty() { cands.iter().collect() } else { by_label };
        let typed = |o: &&Overload| {
            o.params.len() == args.len()
                && args.iter().zip(&o.params).all(|(a, p)| match self.type_of(&a.value) {
                    Some(t) => super::globals::type_source(&self.norm_cow(&t)) == super::globals::type_source(&self.norm_cow(p)),
                    None => true,
                })
        };
        let pick = if pool.len() > 1 { pool.iter().find(|o| typed(o)).or(pool.first()) } else { pool.first() };
        Some(pick?.iso.clone())
    }

    /// A call of a value of a global-actor function type (`let f: @MainActor () -> Int`): its
    /// actor and how Swift names it (`let 'f'`, `parameter 'p'`, `function`).
    fn isolated_fn_value(&self, c: &Expr) -> Option<(String, String)> {
        let t = self.type_of(c)?;
        let TypeKind::Function { effects, .. } = &self.norm_cow(&t).kind else { return None };
        if effects.is_async {
            return None;
        }
        let actor = effects.global_actor.clone().filter(|a| self.isolations.actors.contains(a))?;
        let what = match &c.kind {
            ExprKind::Ident(id, _) if self.fns.last().is_some_and(|f| f.fn_params.contains(&id.name) || f.shared_fns.contains(&id.name)) => format!("parameter '{}'", id.name),
            ExprKind::Ident(id, _) if self.global_cell(&id.name).is_some() && self.global_is_let(id) => format!("let '{}'", id.name),
            _ => "function".to_string(),
        };
        Some((actor, what))
    }

    fn report_isolation_once(&mut self, span: Span) -> bool {
        self.actor_reported.insert((span.lo, span.hi))
    }

    /// Threaded mode (`--threads N`): does `e` reach code isolated to a global actor from outside
    /// it, with `await`, in asynchronous code (a call, a call of an isolated closure, a property
    /// access)? Then the global actor and whether the code is an `async` function. Errors are
    /// `check_global_isolation`'s.
    pub fn global_actor_hop(&self, e: &Expr) -> Option<(String, bool)> {
        if self.isolations.funcs.is_empty() && self.isolations.vars.is_empty() && self.isolations.members.is_empty() && self.isolations.types.is_empty() && !self.isolations.any_fn_type {
            return None;
        }
        let f = self.fns.last()?;
        let in_async = if f.top_level { f.isolation != Isolation::Nonisolated } else { f.is_async };
        if !in_async || f.await_depth == 0 {
            return None;
        }
        let here = self.context_isolation();
        let actor = match &e.kind {
            ExprKind::Call(c, args) => match self.isolated_call(c, args) {
                Some(t) => t.map(|t| (t.actor, t.is_async)),
                None => self
                    .isolated_target(c)
                    .filter(|t| matches!(t.kind, DeclKind::GlobalFunction | DeclKind::InstanceMethod | DeclKind::StaticMethod))
                    .map(|t| (t.actor, t.is_async))
                    .or_else(|| self.isolated_fn_value(c).map(|(a, _)| (a, false))),
            },
            ExprKind::Ident(..) | ExprKind::Member(..) => {
                self.isolated_target(e).filter(|t| matches!(t.kind, DeclKind::GlobalVar | DeclKind::Property | DeclKind::StaticProperty)).map(|t| (t.actor, false))
            }
            _ => None,
        };
        actor.filter(|(a, _)| here.as_deref() != Some(a.as_str()))
    }

    /// Threaded mode: `v` reaches code isolated to global actor `actor` (`global_actor_hop`).
    /// - `MainActor`: `{ let __ts_main = ::rustyswift_rt::task::hop_main().await; v }`, so `v` runs
    ///   on the main thread.
    /// - Another global actor, synchronous code: `{ let __ts_g = enter(global_actor("G")).await;
    ///   v }`, so `v` runs holding that actor's turn (stage 4). An `async` function isolated to
    ///   it takes the turn itself (`isolate_async_body`): `v` is unchanged.
    pub fn on_global_actor(&mut self, actor: &str, is_async: bool, v: Box<rustc_ast::Expr>, sp: rustc_span::Span) -> Box<rustc_ast::Expr> {
        if actor == "MainActor" {
            return self.on_main_thread(v, sp);
        }
        if is_async {
            return v;
        }
        let q = self.rb.call_global(&["rustyswift_rt", "task", "global_actor"], thin_vec::thin_vec![self.rb.str_lit(actor, sp)], sp);
        let enter = self.rb.call_global(&["rustyswift_rt", "task", "enter"], thin_vec::thin_vec![q], sp);
        let enter = self.rb.await_(enter, sp);
        let guard = self.rb.local(self.rb.pat_ident("__ts_g", false, sp), None, Some(enter), None, sp);
        let block = self.rb.block(thin_vec::thin_vec![guard, self.rb.tail(v)], sp);
        self.rb.block_expr(block, None)
    }

    /// `{ let __ts_main = ::rustyswift_rt::task::hop_main().await; v }`: `v` runs on the main
    /// thread (`global_actor_hop`).
    pub fn on_main_thread(&mut self, v: Box<rustc_ast::Expr>, sp: rustc_span::Span) -> Box<rustc_ast::Expr> {
        let hop = self.rb.call_global(&["rustyswift_rt", "task", "hop_main"], thin_vec::ThinVec::new(), sp);
        let hop = self.rb.await_(hop, sp);
        let guard = self.rb.local(self.rb.pat_ident("__ts_main", false, sp), None, Some(hop), None, sp);
        let block = self.rb.block(thin_vec::thin_vec![guard, self.rb.tail(v)], sp);
        self.rb.block_expr(block, None)
    }

    /// Swift's global-actor isolation rules for the expression about to be lowered.
    pub fn check_global_isolation(&mut self, e: &Expr) {
        if self.isolations.funcs.is_empty() && self.isolations.vars.is_empty() && self.isolations.members.is_empty() && self.isolations.types.is_empty() && !self.isolations.any_fn_type {
            return;
        }
        // (top-level code is asynchronous when it awaits, and then on the main actor)
        let (in_async, awaited) = self.fns.last().map_or((false, false), |f| (if f.top_level { f.isolation != Isolation::Nonisolated } else { f.is_async }, f.await_depth > 0));
        let here = self.context_isolation();
        let from = |here: &Option<String>| match here.as_deref() {
            None => "a nonisolated context".to_string(),
            Some("MainActor") => "the main actor".to_string(),
            Some(a) => format!("global actor '{a}'"),
        };
        let sync_ctx = |here: &Option<String>| match here.as_deref() {
            None => "nonisolated".to_string(),
            Some(a) => isolated_words(a),
        };
        match &e.kind {
            ExprKind::Assign(_, l, _) | ExprKind::InOut(l) => {
                // the place's root: `v.title`, `View.count`, `counter`, `v.items[0]`
                let mut cur: &Expr = l;
                loop {
                    if let Some(t) = self.isolated_target(cur).filter(|t| matches!(t.kind, DeclKind::GlobalVar | DeclKind::Property | DeclKind::StaticProperty))
                        && here.as_deref() != Some(t.actor.as_str())
                    {
                        if self.report_isolation_once(cur.span) {
                            let span = match &cur.kind {
                                ExprKind::Member(_, n) => n.span,
                                _ => cur.span,
                            };
                            self.err(span, format!("{} {} '{}' can not be mutated from {}", isolated_words(&t.actor), kind_words(t.kind), t.name, from(&here)));
                        }
                        // (the read of the same place is not reported again)
                        self.report_isolation_once(cur.span);
                        return;
                    }
                    match &cur.kind {
                        ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::Paren(b) | ExprKind::OptionalChain(b) => cur = b,
                        _ => return,
                    }
                }
            }
            ExprKind::Call(c, args) => {
                let t = match self.isolated_call(c, args) {
                    Some(t) => t,
                    None => self.isolated_target(c).filter(|t| matches!(t.kind, DeclKind::GlobalFunction | DeclKind::InstanceMethod | DeclKind::StaticMethod)),
                };
                let Some(t) = t else {
                    // a value of a global-actor function type
                    let Some((actor, what)) = self.isolated_fn_value(c) else { return };
                    self.report_isolation_once(c.span);
                    if here.as_deref() == Some(actor.as_str()) || !self.report_isolation_once(e.span) {
                        return;
                    }
                    let span = match &c.kind {
                        ExprKind::Member(_, n) => n.span,
                        _ => c.span,
                    };
                    if !in_async {
                        self.err(span, format!("call to {} {what} in a synchronous {} context", isolated_words(&actor), sync_ctx(&here)));
                    } else if !awaited {
                        self.diags.push(
                            rustyswift_syntax::Diagnostic::error(span, "expression is 'async' but is not marked with 'await'")
                                .with_note(format!("a call to a {} function from outside of the actor is asynchronous: write `await` before it", isolated_words(&actor))),
                        );
                    }
                    return;
                };
                // (an `async` function is awaited anyway; the property a call reads is not the callee)
                self.report_isolation_once(c.span);
                if t.is_async || here.as_deref() == Some(t.actor.as_str()) || !self.report_isolation_once(e.span) {
                    return;
                }
                let span = match &c.kind {
                    ExprKind::Member(_, n) => n.span,
                    _ => c.span,
                };
                if !in_async {
                    self.err(span, format!("call to {} {} '{}' in a synchronous {} context", isolated_words(&t.actor), kind_words(t.kind), t.name, sync_ctx(&here)));
                } else if !awaited {
                    self.diags.push(
                        rustyswift_syntax::Diagnostic::error(span, format!("{} {} '{}' cannot be called from outside of the actor", isolated_words(&t.actor), kind_words(t.kind), t.name))
                            .with_note("the call is asynchronous from here: write `await` before it"),
                    );
                }
            }
            ExprKind::Ident(..) | ExprKind::Member(..) => {
                let Some(t) = self.isolated_target(e).filter(|t| matches!(t.kind, DeclKind::GlobalVar | DeclKind::Property | DeclKind::StaticProperty)) else { return };
                if here.as_deref() == Some(t.actor.as_str()) || !self.report_isolation_once(e.span) {
                    return;
                }
                let span = match &e.kind {
                    ExprKind::Member(_, n) => n.span,
                    _ => e.span,
                };
                if !in_async {
                    self.err(span, format!("{} {} '{}' can not be referenced from {}", isolated_words(&t.actor), kind_words(t.kind), t.name, from(&here)));
                } else if !awaited {
                    self.diags.push(
                        rustyswift_syntax::Diagnostic::error(span, format!("{} {} '{}' cannot be accessed from outside of the actor", isolated_words(&t.actor), kind_words(t.kind), t.name))
                            .with_note("the access is asynchronous from here: write `await` before it"),
                    );
                }
            }
            _ => {}
        }
    }
}

/// `nonisolated var x = …` (a stored `var`, without `(unsafe)`).
pub fn nonisolated_stored_var(it: &Item) -> bool {
    it.mods.is_nonisolated && !it.mods.nonisolated_unsafe && matches!(&it.kind, ItemKind::Var(v) if !v.is_let && v.getter.is_none() && v.setter.is_none())
}
