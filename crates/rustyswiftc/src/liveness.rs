//! Liveness of local bindings: which moves of a value are followed by another use of it.
//!
//! Step 1 of [implicit copies](../../../docs/design/proposals/implicit-copies.md) (section 4).
//! The analysis finds every place where a binding is **moved** (passed by value, bound, returned,
//! stored, looped over) and classifies the move:
//! - [`MoveKind::UsedLater`]: the binding is used again on some path after the move, or in a
//!   later iteration of a loop. Under implicit copies this move becomes a copy.
//! - [`MoveKind::NotOwned`]: the binding is not owned by the function (`self` in a non-consuming
//!   method, an `inout` parameter, a variable captured by a closure, the element of a
//!   `for … in borrow` loop). A move out of it is a copy wherever it is.
//! - [`MoveKind::Last`]: the last use. The value moves.
//!
//! Explicitly `borrowing` and `consuming` parameters, a `consuming` method's `self`, and
//! `consume x` are never copied implicitly, as in Swift (SE-0377). Their moves are not reported.
//!
//! The analysis works on the syntax tree alone. It does not know types, so it also reports moves
//! of `Copyable` values (an `Int` argument), and it treats an operand of an arithmetic operator,
//! an argument, and a member read in a moving position as moves. The lowering filters those with
//! the type information it has. It does not change the generated code: `rustyswiftc
//! --emit-implicit-copies` prints the copies it would insert.
//!
//! It also finds the `for` loops that can borrow their sequence (C1 in the proposal):
//! [`Analysis::borrowed_fors`], decided by a first run of both passes, which a second run then
//! treats as `for x in borrow xs`.
//!
//! It runs in two passes:
//! 1. [`Resolver`]: a forward walk that resolves each identifier use to a binding, records which
//!    bindings each closure and local function captures, and which bindings a `defer` or a local
//!    function reads (they stay live for the whole function).
//! 2. [`Analyzer`]: per function body, closure body and the top-level code, a backward walk over
//!    the structured control flow with a set of live bindings. Loops iterate to a fixed point.
//!    `break`, `continue`, `return`, `throw`, `guard … else`, `switch` and `fallthrough`, and
//!    `do`/`catch` each take the live set of their target.

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

type VarId = u32;
type Live = HashSet<VarId>;

/// How a move of a binding is classified; see the module documentation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MoveKind {
    Last,
    UsedLater,
    NotOwned,
}

/// One move of a binding (or of a member path rooted at one: `order.items`).
#[derive(Clone, Debug)]
pub struct MoveSite {
    /// the moved expression: the identifier, or the whole member path
    pub span: Span,
    pub kind: MoveKind,
    /// a property (`a.b`, or `items` for `self.items`) rather than a whole binding
    pub field: bool,
    /// an argument of a call (the callee may drop it), rather than a stored or returned value
    pub arg: bool,
    /// the moved value is (part of) a parameter whose borrow is being inferred (C2): the
    /// parameter's name span
    pub origin: Option<Span>,
}

/// The result of [`analyze`].
#[derive(Default)]
pub struct Analysis {
    /// every move, in source order
    pub moves: Vec<MoveSite>,
    /// per closure (its body's span): the captured bindings that are used after the closure is
    /// created, or that the enclosing function does not own. A closure that owns its captures
    /// (`move`) must get copies of them.
    pub capture_copies: HashMap<Span, Vec<String>>,
    /// per closure (its body's span): the owned bindings of the enclosing function that it
    /// captures at their last use, which a `move` closure takes. The lowering copies those whose
    /// object's lifetime can be observed (`copies.rs`, `capture_copy_stmts`), so that the
    /// binding keeps its object until its scope ends, as Swift's lexical lifetimes do.
    pub capture_moves: HashMap<Span, Vec<String>>,
    /// the sequences of `for` loops that borrow (C1 in the proposal): the sequence is used again
    /// after the loop, or is not owned, and the loop body does not change it. The loop iterates
    /// it as `for x in borrow xs`, and its element is a borrow. Also the subjects of `switch`es
    /// over an owned variable that is used again after them and that no arm changes: the
    /// `switch` matches it in place, and its bindings are borrows.
    pub borrowed_fors: HashSet<Span>,
    /// per closure (its body's span): the captures of [`Analysis::capture_copies`] that are (part
    /// of) a parameter whose borrow is being inferred, with that parameter's name span
    pub capture_origins: HashMap<Span, Vec<(String, Span)>>,
    /// the borrowed `for` sequences ([`Analysis::borrowed_fors`]) rooted at a parameter whose
    /// borrow is being inferred: sequence span → the parameter's name span
    pub for_origins: HashMap<Span, Span>,
    /// `copy x` expressions (their spans) of an owned local `x` that is not used after them:
    /// moving `x` would do (the `unneeded-copy` lint)
    pub last_copies: HashSet<Span>,
    /// capture-list entries `[x]` (the name's span) of an owned local `x` that is not used after
    /// the closure is created: the closure can take `x` itself instead of a copy (#443)
    pub last_captures: HashSet<Span>,
    /// receivers `x` of `x.map { … }`/`x.flatMap { … }` (the name's span) of an owned local that
    /// is not used after the call: an `Optional`'s `map`, which consumes it, can take `x` itself
    /// instead of a copy
    pub last_receivers: HashSet<Span>,
}

impl MoveSite {
    /// Under implicit copies, this move becomes a copy.
    pub fn needs_copy(&self) -> bool {
        self.kind != MoveKind::Last
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    /// a `let`/`var`, an owned parameter, a pattern binding
    Owned,
    /// `self` in a non-consuming method, an `inout` parameter, a `for … in borrow` element
    Borrowed,
    /// `borrowing`/`consuming` parameters and `consuming` `self`: never copied implicitly
    Explicit,
}

struct Var {
    name: String,
    owner: Owner,
    /// the function context (body or closure) that declares it
    ctx: u32,
    /// a top-level variable that a function reads: a global, not a local of `main`
    global: bool,
    /// a `let`/`var`, a parameter or `self`: a place of its own (a pattern binding may be a
    /// reference into the matched value)
    simple: bool,
    /// a parameter whose borrow is being inferred, or a binding that borrows from one: the
    /// parameter's name span
    origin: Option<Span>,
    /// a parameter whose type is one of its function's generic parameters (`_ s: S`): `for x in
    /// borrow s` over it takes `s` (docs/design/proposals/stdlib-in-rustyswift.md §5.2)
    generic_param: bool,
}

/// The result of pass 1.
#[derive(Default)]
struct Resolved {
    vars: Vec<Var>,
    /// identifier expression (its `Ident` span) or `self` expression span → binding
    uses: HashMap<Span, VarId>,
    /// binding identifier span → binding
    defs: HashMap<Span, VarId>,
    /// a property named without `self.` (`items` for `self.items`): its span (a key of `uses`,
    /// which maps it to `self`)
    implicit_self: HashSet<Span>,
    /// `if let x` / `guard let x` (no initializer): the binding identifier span → the outer `x`
    shorthand: HashMap<Span, VarId>,
    /// a closure expression's or local function's span → the outer bindings its body uses
    captures: HashMap<Span, HashSet<VarId>>,
    /// per context: bindings read by a `defer` or captured by a local function. They are live
    /// for the whole context.
    pinned: HashMap<u32, HashSet<VarId>>,
    /// see [`Analysis::for_origins`]
    for_origins: HashMap<Span, Span>,
    /// the places that change a binding: an assignment to it (or into it: `a.b[i] = …`), `&x`,
    /// a mutating method call on it. Their spans, per binding.
    mutated: HashMap<VarId, Vec<Span>>,
    /// closures (expression spans) passed to `std.thread.spawn`, and their contexts: such a
    /// closure owns its captures and runs once, so it can give them away (#443)
    once_closures: HashSet<Span>,
    once_ctx: HashSet<u32>,
    /// `for x in self` in the standard library's extensions of `Sequence` and the collection
    /// protocols: the loop reads the elements by value (`SwiftElements::ts_elems(self)`), so each
    /// `x` is owned and the loop never borrows (#470). A program's loops are left as they were.
    owned_elem_fors: HashSet<Span>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FrameKind {
    /// the top-level statements
    Main,
    /// a top-level function, method, initializer or accessor
    Func,
    /// a closure or a local function
    Closure,
}

struct Frame {
    ctx: u32,
    kind: FrameKind,
    /// closure expression or local function span (the `captures` key)
    key: Option<Span>,
    /// index of the frame's first scope in `Resolver::scopes`
    scope_base: usize,
    /// a closure's `$0`, `$1`, …
    dollars: HashMap<u32, VarId>,
}

/// Pass 1: resolve names.
struct Resolver<'a> {
    r: Resolved,
    scopes: Vec<HashMap<String, VarId>>,
    frames: Vec<Frame>,
    next_ctx: u32,
    /// inside a `defer` body of the current context
    in_defer: u32,
    /// a function context per body, in the order pass 2 analyzes them
    bodies: Vec<Body<'a>>,
    /// per type name: its properties (stored and computed, from its declaration and extensions)
    props: HashMap<String, HashSet<String>>,
    /// the type whose members are being resolved
    cur_type: Option<String>,
    /// the names of the mutating methods: the program's own, and the standard library's
    mutating: HashSet<String>,
    /// `for` sequences that borrow (see [`Analysis::borrowed_fors`])
    borrowed_fors: &'a HashSet<Span>,
    /// the parameters (name spans) whose borrow is being inferred
    inferred: &'a HashSet<Span>,
    /// the generic parameters of the function whose parameters are being defined
    generic_names: Vec<String>,
    /// the origin of the bindings being defined (see [`Var::origin`])
    cur_origin: Option<Span>,
    /// the protocols the file declares (an extension of one is not Swift's)
    protocols: HashSet<String>,
    /// the file is the standard library (see [`Resolved::owned_elem_fors`])
    core: bool,
    /// the members of the standard library's extension of `Sequence` or a collection protocol
    /// are being resolved (see [`Resolved::owned_elem_fors`])
    seq_ext: bool,
}

/// One function context for pass 2.
struct Body<'a> {
    ctx: u32,
    stmts: BodyStmts<'a>,
    /// a single-expression body returns its value (`{ x }`, `var name: String { first }`)
    implicit_return: bool,
}

enum BodyStmts<'a> {
    Block(&'a Block),
    /// the top-level code: statements and top-level `let`/`var`s, in order
    Main(Vec<&'a Item>),
}

impl<'a> Resolver<'a> {
    fn new(borrowed_fors: &'a HashSet<Span>, inferred: &'a HashSet<Span>) -> Self {
        let mutating = MUTATING.iter().map(|s| s.to_string()).collect();
        Resolver {
            r: Resolved::default(),
            scopes: vec![],
            frames: vec![],
            next_ctx: 0,
            in_defer: 0,
            bodies: vec![],
            props: HashMap::default(),
            cur_type: None,
            mutating,
            borrowed_fors,
            inferred,
            generic_names: vec![],
            cur_origin: None,
            protocols: HashSet::default(),
            core: false,
            seq_ext: false,
        }
    }

    /// The origin of the place `e` is rooted at, when the bindings matched from it are borrows.
    fn place_origin(&self, e: &Expr) -> Option<Span> {
        let e = match &e.kind {
            ExprKind::Ownership(OwnershipOp::Borrow, b) => b,
            _ => e,
        };
        self.place_root(e).and_then(|v| self.r.vars[v as usize].origin)
    }

    /// The bindings of a `switch` arm. A tuple subject (`switch (self.state, input)`) is matched
    /// element by element, each by reference when it is a place the function does not own (other
    /// than `self` itself).
    fn subject_defs(&mut self, p: &'a Pattern, binding: bool, owner: Owner, subject: &Expr) {
        let subject = strip_parens(subject);
        match (&p.kind, &subject.kind) {
            (PatternKind::Tuple(ps), ExprKind::Tuple(es)) if ps.len() == es.len() => {
                for (p, e) in ps.iter().zip(es) {
                    let o = if is_borrow(&e.value) || (self.not_owned_place(&e.value) && !is_self(&e.value)) { Owner::Borrowed } else { owner };
                    self.subject_defs(p, binding, o, &e.value);
                }
            }
            (PatternKind::Binding { inner, .. }, ExprKind::Tuple(_)) if matches!(inner.kind, PatternKind::Tuple(_)) => self.subject_defs(inner, true, owner, subject),
            _ => self.borrowed_defs(p, binding, owner, subject),
        }
    }

    /// `pattern_defs` with the bindings borrowing from `subject` when `owner` is `Borrowed`
    fn borrowed_defs(&mut self, p: &'a Pattern, binding: bool, owner: Owner, subject: &Expr) {
        let outer = self.cur_origin;
        if owner == Owner::Borrowed {
            self.cur_origin = self.place_origin(subject);
        }
        self.pattern_defs(p, binding, owner);
        self.cur_origin = outer;
    }

    /// The binding a place is rooted at (`a`, `a.b[i]`, `self.items`, `items`), once resolved.
    fn place_root(&self, e: &Expr) -> Option<VarId> {
        match &e.kind {
            ExprKind::Ident(id, _) => self.r.uses.get(&id.span).copied(),
            ExprKind::SelfValue => self.r.uses.get(&e.span).copied(),
            ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Paren(b) => self.place_root(b),
            _ => None,
        }
    }

    fn mutates(&mut self, place: &Expr, span: Span) {
        if let Some(v) = self.place_root(place) {
            self.r.mutated.entry(v).or_default().push(span);
        }
    }

    fn ctx(&self) -> u32 {
        self.frames.last().map_or(0, |f| f.ctx)
    }

    fn define(&mut self, name: &Ident, owner: Owner) -> VarId {
        let id = self.r.vars.len() as VarId;
        self.r.vars.push(Var { name: name.name.clone(), owner, ctx: self.ctx(), global: false, simple: false, origin: self.cur_origin, generic_param: false });
        self.r.defs.insert(name.span, id);
        if let Some(s) = self.scopes.last_mut() {
            s.insert(name.name.clone(), id);
        }
        id
    }

    fn define_self(&mut self, owner: Owner, span: Span) -> VarId {
        let v = self.define(&Ident { name: "self".into(), span }, owner);
        self.r.vars[v as usize].simple = true;
        v
    }

    /// A parameter, or the names a `let`/`var` declares: places of their own.
    fn define_simple(&mut self, p: &'a Pattern, owner: Owner) {
        self.pattern_defs(p, true, owner);
        let mut names = HashSet::default();
        pattern_idents(p, &mut names);
        for sp in names {
            if let Some(&v) = self.r.defs.get(&sp) {
                self.r.vars[v as usize].simple = true;
            }
        }
    }

    fn lookup(&mut self, name: &str) -> Option<VarId> {
        let (i, id) = self.scopes.iter().enumerate().rev().find_map(|(i, s)| s.get(name).map(|id| (i, *id)))?;
        // every frame opened after the binding's scope captures it
        let mut global = false;
        for f in self.frames.iter().rev() {
            if f.scope_base <= i {
                break;
            }
            match f.kind {
                FrameKind::Closure => {
                    if let Some(k) = f.key {
                        self.r.captures.entry(k).or_default().insert(id);
                    }
                }
                FrameKind::Func => global = true,
                FrameKind::Main => {}
            }
        }
        if global {
            self.r.vars[id as usize].global = true;
        }
        if self.in_defer > 0 {
            let ctx = self.ctx();
            self.r.pinned.entry(ctx).or_default().insert(id);
        }
        Some(id)
    }

    /// An identifier expression: a binding, or a property of `self` named without `self.`
    /// (a property shadows a top-level variable, as in Swift; a local shadows the property).
    fn resolve_ident(&mut self, id: &Ident) {
        let found = self.scopes.iter().enumerate().rev().find_map(|(i, s)| s.get(&id.name).map(|_| i));
        let func_base = self.frames.iter().rev().find(|f| f.kind == FrameKind::Func).map(|f| f.scope_base);
        let outside = match (found, func_base) {
            (None, _) => true,
            (Some(i), Some(b)) => i < b,
            (Some(_), None) => false,
        };
        let is_prop = self.cur_type.as_ref().and_then(|t| self.props.get(t)).is_some_and(|p| p.contains(&id.name));
        if outside
            && is_prop
            && let Some(sv) = self.lookup("self")
        {
            self.r.uses.insert(id.span, sv);
            self.r.implicit_self.insert(id.span);
        } else if let Some(v) = self.lookup(&id.name) {
            self.r.uses.insert(id.span, v);
        }
    }

    /// Whether `e` is a place the current context does not own (`self.kind`, a captured
    /// variable): matching it binds borrows, as the lowering matches `&self` in place.
    fn not_owned_place(&self, e: &Expr) -> bool {
        let v = match &e.kind {
            ExprKind::Ident(id, _) => self.r.uses.get(&id.span),
            ExprKind::SelfValue => self.r.uses.get(&e.span),
            ExprKind::Member(b, _) | ExprKind::Paren(b) => return self.not_owned_place(b),
            _ => None,
        };
        v.is_some_and(|&v| {
            let var = &self.r.vars[v as usize];
            !var.global && (var.owner != Owner::Owned || var.ctx != self.ctx())
        })
    }

    /// `$0` in the innermost closure: a binding owned by it, made on first use
    fn dollar(&mut self, n: u32, span: Span) {
        let ctx = self.ctx();
        let Some(f) = self.frames.last_mut() else { return };
        if f.kind != FrameKind::Closure {
            return;
        }
        let id = match f.dollars.get(&n) {
            Some(&id) => id,
            None => {
                let id = self.r.vars.len() as VarId;
                self.r.vars.push(Var { name: format!("${n}"), owner: Owner::Owned, ctx, global: false, simple: false, origin: None, generic_param: false });
                f.dollars.insert(n, id);
                id
            }
        };
        self.r.uses.insert(span, id);
    }

    fn push_scope(&mut self) {
        self.scopes.push(HashMap::default());
    }

    fn pop_scope(&mut self) {
        self.scopes.pop();
    }

    fn open(&mut self, kind: FrameKind, key: Option<Span>) -> u32 {
        let ctx = self.next_ctx;
        self.next_ctx += 1;
        self.frames.push(Frame { ctx, kind, key, scope_base: self.scopes.len(), dollars: HashMap::default() });
        self.push_scope();
        ctx
    }

    fn close(&mut self) {
        self.pop_scope();
        self.frames.pop();
    }

    // ── items

    fn file(&mut self, file: &'a File) {
        self.protocols = file.items.iter().filter_map(|i| match &i.kind {
            ItemKind::Protocol(d) => Some(d.name.name.clone()),
            _ => None,
        }).collect();
        // the top-level variables first, so that a function declared before one sees it (and
        // marks it global)
        for item in &file.items {
            let (name, members) = match &item.kind {
                ItemKind::Struct(d) | ItemKind::Class(d) => (d.name.name.clone(), &d.members),
                ItemKind::Enum(d) => (d.name.name.clone(), &d.members),
                ItemKind::Protocol(d) => (d.name.name.clone(), &d.members),
                ItemKind::Extension(d) => match type_name(&d.ty) {
                    Some(n) => (n, &d.members),
                    None => continue,
                },
                _ => continue,
            };
            let props = self.props.entry(name).or_default();
            for m in members {
                if let ItemKind::Var(v) = &m.kind
                    && !m.mods.is_static
                {
                    pattern_names(&v.pattern, props);
                }
                if let ItemKind::Func(f) = &m.kind
                    && m.mods.is_mutating
                {
                    self.mutating.insert(f.name.name.clone());
                }
            }
        }
        let main = self.open(FrameKind::Main, None);
        let mut main_items = vec![];
        for item in &file.items {
            match &item.kind {
                ItemKind::Var(v) if v.getter.is_none() => {
                    self.define_simple(&v.pattern, Owner::Owned);
                    main_items.push(item);
                }
                ItemKind::Stmt(_) => main_items.push(item),
                _ => {}
            }
        }
        for item in &file.items {
            self.member(item, false);
        }
        // the top-level code, in order (its scopes are flat: the variables are already defined)
        for &item in &main_items {
            match &item.kind {
                ItemKind::Var(v) => {
                    if let Some(e) = &v.init {
                        self.expr(e);
                    }
                }
                ItemKind::Stmt(s) => self.stmt(s),
                _ => {}
            }
        }
        self.bodies.push(Body { ctx: main, stmts: BodyStmts::Main(main_items), implicit_return: false });
        self.close();
    }

    /// A member of a type, extension or the file. `self_owner` is `None` at the top level.
    fn member(&mut self, item: &'a Item, in_type: bool) {
        let self_owner = |mods: &Modifiers| {
            if !in_type || mods.is_static {
                None
            } else if mods.is_consuming {
                Some(Owner::Explicit)
            } else {
                Some(Owner::Borrowed)
            }
        };
        match &item.kind {
            ItemKind::Func(f) => {
                if let Some(body) = &f.body {
                    self.generic_names = f.generics.params.iter().map(|g| g.name.name.clone()).collect();
                    self.func_body(&f.params, self_owner(&item.mods), body, f.ret.is_some(), item.span);
                    self.generic_names.clear();
                }
            }
            ItemKind::Init(i) => {
                if let Some(body) = &i.body {
                    // `self` in an initializer is being built: not tracked
                    self.func_body(&i.params, None, body, false, item.span);
                }
            }
            ItemKind::Var(v) if !in_type => self.accessors(v),
            ItemKind::Var(v) => {
                if let Some(e) = &v.init {
                    // a stored property's default value: its own little context
                    self.open(FrameKind::Func, None);
                    self.expr(e);
                    self.close();
                }
                if let Some(g) = &v.getter {
                    self.func_body(&[], self_owner(&item.mods), g, true, item.span);
                }
                for acc in [&v.setter, &v.will_set, &v.did_set].into_iter().flatten() {
                    self.accessor(acc, self_owner(&item.mods), "newValue");
                }
            }
            ItemKind::Subscript(s) => {
                if let Some(g) = &s.getter {
                    self.func_body(&s.params, self_owner(&item.mods), g, true, item.span);
                }
                if let Some(acc) = &s.setter {
                    self.accessor_with(acc, self_owner(&item.mods), "newValue", &s.params);
                }
            }
            ItemKind::Struct(d) | ItemKind::Class(d) => {
                let outer = self.cur_type.replace(d.name.name.clone());
                for m in &d.members {
                    self.member(m, true);
                }
                self.cur_type = outer;
            }
            ItemKind::Enum(d) => {
                let outer = self.cur_type.replace(d.name.name.clone());
                for m in &d.members {
                    self.member(m, true);
                }
                self.cur_type = outer;
            }
            ItemKind::Protocol(d) => {
                let outer = self.cur_type.replace(d.name.name.clone());
                for m in &d.members {
                    self.member(m, true);
                }
                self.cur_type = outer;
            }
            ItemKind::Extension(d) => {
                let outer = std::mem::replace(&mut self.cur_type, type_name(&d.ty));
                let seq = self.core && self.cur_type.as_deref().is_some_and(|n| SEQUENCE_PROTOCOLS.contains(&n) && !self.protocols.contains(n));
                let outer_seq = std::mem::replace(&mut self.seq_ext, seq);
                for m in &d.members {
                    self.member(m, true);
                }
                self.seq_ext = outer_seq;
                self.cur_type = outer;
            }
            ItemKind::Deinit(b) => self.func_body(&[], Some(Owner::Borrowed), b, false, item.span),
            _ => {}
        }
    }

    fn accessors(&mut self, v: &'a VarDecl) {
        if let Some(g) = &v.getter {
            self.func_body(&[], None, g, true, g.span);
        }
        for acc in [&v.setter, &v.will_set, &v.did_set].into_iter().flatten() {
            self.accessor(acc, None, "newValue");
        }
    }

    fn accessor(&mut self, acc: &'a Accessor, self_owner: Option<Owner>, default: &str) {
        self.accessor_with(acc, self_owner, default, &[]);
    }

    /// An accessor whose function also takes `ps` (a subscript's setter: its index parameters).
    fn accessor_with(&mut self, acc: &'a Accessor, self_owner: Option<Owner>, default: &str, ps: &'a [Param]) {
        let ctx = self.open(FrameKind::Func, None);
        if let Some(o) = self_owner {
            self.define_self(o, acc.span);
        }
        for p in ps {
            if let Some(n) = &p.name {
                let v = self.define(n, param_owner(p.mode));
                let generic = matches!(&p.ty.kind, TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && self.generic_names.contains(&segs[0].name.name));
                let var = &mut self.r.vars[v as usize];
                var.simple = true;
                var.generic_param = generic;
            }
        }
        let name = acc.param.clone().unwrap_or(Ident { name: default.into(), span: acc.span });
        self.define(&name, Owner::Owned);
        self.block_inner(&acc.body);
        self.bodies.push(Body { ctx, stmts: BodyStmts::Block(&acc.body), implicit_return: false });
        self.close();
    }

    fn func_body(&mut self, ps: &'a [Param], self_owner: Option<Owner>, body: &'a Block, returns: bool, span: Span) {
        let ctx = self.open(FrameKind::Func, None);
        if let Some(o) = self_owner {
            self.define_self(o, span);
        }
        for p in ps {
            if let Some(d) = &p.default {
                self.expr(d);
            }
            if let Some(n) = &p.name {
                let inferred = p.mode == ParamMode::Borrowing && self.inferred.contains(&n.span);
                let v = self.define(n, if inferred { Owner::Borrowed } else { param_owner(p.mode) });
                let generic = matches!(&p.ty.kind, TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && self.generic_names.contains(&segs[0].name.name));
                let var = &mut self.r.vars[v as usize];
                var.simple = true;
                var.generic_param = generic;
                if inferred {
                    var.origin = Some(n.span);
                }
            }
        }
        self.block_inner(body);
        self.bodies.push(Body { ctx, stmts: BodyStmts::Block(body), implicit_return: returns });
        self.close();
    }

    // ── statements

    fn block(&mut self, b: &'a Block) {
        self.push_scope();
        self.block_inner(b);
        self.pop_scope();
    }

    fn block_inner(&mut self, b: &'a Block) {
        for s in &b.stmts {
            self.stmt(s);
        }
    }

    fn stmts(&mut self, ss: &'a [Stmt]) {
        self.push_scope();
        for s in ss {
            self.stmt(s);
        }
        self.pop_scope();
    }

    fn stmt(&mut self, s: &'a Stmt) {
        match &s.kind {
            StmtKind::Item(item) => match &item.kind {
                ItemKind::Var(v) => {
                    if let Some(e) = &v.init {
                        self.expr(e);
                    }
                    if v.getter.is_some() || v.setter.is_some() {
                        self.accessors(v);
                    }
                    self.define_simple(&v.pattern, Owner::Owned);
                }
                ItemKind::Func(f) => {
                    // a local function: callable before its declaration, so its name is not a
                    // binding; its captures stay live for the whole enclosing context
                    if let Some(body) = &f.body {
                        let outer = self.ctx();
                        let key = item.span;
                        let ctx = self.open(FrameKind::Closure, Some(key));
                                        for p in &f.params {
                            if let Some(n) = &p.name {
                                self.define(n, param_owner(p.mode));
                            }
                        }
                        self.block_inner(body);
                        self.bodies.push(Body { ctx, stmts: BodyStmts::Block(body), implicit_return: f.ret.is_some() });
                        self.close();
                        let caps = self.r.captures.get(&key).cloned().unwrap_or_default();
                        self.r.pinned.entry(outer).or_default().extend(caps);
                    }
                }
                _ => {}
            },
            StmtKind::Expr(e) | StmtKind::Throw(e) => self.expr(e),
            StmtKind::Return(e) => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => {}
            StmtKind::Guard { conds, else_block } => {
                // the bindings are visible after the guard: in the enclosing scope
                self.push_scope();
                for c in conds {
                    self.cond(c);
                }
                let bound = self.scopes.pop().unwrap_or_default();
                self.block(else_block);
                if let Some(s) = self.scopes.last_mut() {
                    s.extend(bound);
                }
            }
            StmtKind::While { conds, body, .. } => {
                self.push_scope();
                for c in conds {
                    self.cond(c);
                }
                self.block(body);
                self.pop_scope();
            }
            StmtKind::Repeat { body, cond, .. } => {
                self.block(body);
                self.expr(cond);
            }
            StmtKind::For { pattern, seq, where_clause, body, .. } => {
                self.expr(seq);
                self.push_scope();
                if self.seq_ext && matches!(seq.kind, ExprKind::SelfValue) {
                    self.r.owned_elem_fors.insert(seq.span);
                }
                let owner = if is_borrow(seq) || self.borrowed_fors.contains(&seq.span) { Owner::Borrowed } else { Owner::Owned };
                if self.borrowed_fors.contains(&seq.span)
                    && let Some(o) = self.place_origin(seq)
                {
                    self.r.for_origins.insert(seq.span, o);
                }
                self.borrowed_defs(pattern, true, owner, seq);
                if let Some(w) = where_clause {
                    self.expr(w);
                }
                self.block(body);
                self.pop_scope();
            }
            StmtKind::Do { body, catches } => {
                self.block(body);
                for c in catches {
                    self.push_scope();
                    if c.patterns.is_empty() {
                        self.define(&Ident { name: "error".into(), span: c.span }, Owner::Owned);
                    }
                    for p in &c.patterns {
                        self.pattern_defs(p, false, Owner::Owned);
                    }
                    if let Some(w) = &c.where_clause {
                        self.expr(w);
                    }
                    self.block(&c.body);
                    self.pop_scope();
                }
            }
            StmtKind::Defer(b) => {
                self.in_defer += 1;
                self.block(b);
                self.in_defer -= 1;
            }
            StmtKind::Labeled(_, s) => self.stmt(s),
        }
    }

    fn cond(&mut self, c: &'a Condition) {
        match c {
            Condition::Expr(e) => self.expr(e),
            Condition::OptionalBinding { pattern, init, .. } => {
                match init {
                    Some(e) => self.expr(e),
                    None => {
                        if let PatternKind::Ident(id) = &inner_pattern(pattern).kind
                            && let Some(v) = self.lookup(&id.name)
                        {
                            self.r.shorthand.insert(id.span, v);
                        }
                    }
                }
                self.pattern_defs(pattern, true, Owner::Owned);
            }
            Condition::Case { pattern, init, .. } => {
                self.expr(init);
                let owner = if is_borrow(init) || self.not_owned_place(init) { Owner::Borrowed } else { Owner::Owned };
                self.borrowed_defs(pattern, false, owner, init);
            }
        }
    }

    /// Define the bindings of `p` (`binding`: a bare identifier binds, as under `let`).
    fn pattern_defs(&mut self, p: &'a Pattern, binding: bool, owner: Owner) {
        match &p.kind {
            PatternKind::Ident(id) => {
                if binding {
                    self.define(id, owner);
                } else if let Some(v) = self.lookup(&id.name) {
                    self.r.uses.insert(id.span, v);
                }
            }
            PatternKind::Binding { inner, .. } => self.pattern_defs(inner, true, owner),
            PatternKind::Tuple(ps) => {
                for p in ps {
                    self.pattern_defs(p, binding, owner);
                }
            }
            PatternKind::EnumCase { payload, .. } => {
                for a in payload.iter().flatten() {
                    self.pattern_defs(&a.pattern, binding, owner);
                }
            }
            PatternKind::OptionalSome(p) | PatternKind::Typed(p, _) | PatternKind::Cast(p, _) => self.pattern_defs(p, binding, owner),
            PatternKind::Literal(e) => self.expr(e),
            PatternKind::Range { lo, hi, .. } => {
                for e in [lo, hi].into_iter().flatten() {
                    self.expr(e);
                }
            }
            PatternKind::Wildcard | PatternKind::Is(_) => {}
        }
    }

    // ── expressions

    fn expr(&mut self, e: &'a Expr) {
        match &e.kind {
            ExprKind::Ident(id, _) => self.resolve_ident(id),
            ExprKind::Dollar(n, _) => self.dollar(*n, e.span),
            ExprKind::SelfValue => {
                if let Some(v) = self.lookup("self") {
                    self.r.uses.insert(e.span, v);
                }
            }
            ExprKind::InOut(b) => {
                self.expr(b);
                self.mutates(b, e.span);
            }
            ExprKind::Member(b, _)
            | ExprKind::Specialize(b, _)
            | ExprKind::ForceUnwrap(b)
            | ExprKind::OptionalChain(b)
            | ExprKind::Unary(_, b)
            | ExprKind::Cast(b, _, _)
            | ExprKind::Try(_, b)
            | ExprKind::Await(b)
            | ExprKind::Ownership(_, b)
            | ExprKind::Paren(b) => self.expr(b),
            ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => {
                self.expr(c);
                if matches!(e.kind, ExprKind::Call(..)) && is_thread_spawn(c) {
                    self.r.once_closures.extend(args.iter().filter(|a| matches!(a.value.kind, ExprKind::Closure(_))).map(|a| a.value.span));
                }
                for a in args {
                    self.expr(&a.value);
                }
                if matches!(e.kind, ExprKind::Call(..)) {
                    match &c.kind {
                        ExprKind::Member(base, m) if self.mutating.contains(&m.name) => self.mutates(base, e.span),
                        // a mutating method of `self` called without `self.`
                        ExprKind::Ident(id, _) if self.mutating.contains(&id.name) && !self.r.uses.contains_key(&id.span) => {
                            if let Some(&v) = self.scopes.iter().rev().find_map(|s| s.get("self")) {
                                self.r.mutated.entry(v).or_default().push(e.span);
                            }
                        }
                        _ => {}
                    }
                }
            }
            ExprKind::Assign(_, a, b) => {
                self.expr(a);
                self.expr(b);
                self.mutates(a, e.span);
            }
            ExprKind::Binary(_, a, b) => {
                self.expr(a);
                self.expr(b);
            }
            ExprKind::Ternary(a, b, c) => {
                self.expr(a);
                self.expr(b);
                self.expr(c);
            }
            ExprKind::Tuple(args) => {
                for a in args {
                    self.expr(&a.value);
                }
            }
            ExprKind::Array(es) => {
                for e in es {
                    self.expr(e);
                }
            }
            ExprKind::Dictionary(kvs) => {
                for (k, v) in kvs {
                    self.expr(k);
                    self.expr(v);
                }
            }
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Interp(e) = p {
                        self.expr(e);
                    }
                }
            }
            ExprKind::Range(lo, hi, _) => {
                for e in [lo, hi].into_iter().flatten() {
                    self.expr(e);
                }
            }
            ExprKind::Closure(c) => {
                let ctx = self.open(FrameKind::Closure, Some(e.span));
                if self.r.once_closures.contains(&e.span) {
                    self.r.once_ctx.insert(ctx);
                }
                // `[x]` reads `x` when the closure is created
                for cap in &c.captures {
                    if let Some(v) = self.lookup(&cap.name.name) {
                        self.r.uses.insert(cap.name.span, v);
                    }
                }
                        for p in c.params.iter().flatten() {
                    if let Some(n) = &p.name {
                        self.define(n, param_owner(p.mode));
                    }
                }
                self.block_inner(&c.body);
                self.bodies.push(Body { ctx, stmts: BodyStmts::Block(&c.body), implicit_return: true });
                self.close();
            }
            ExprKind::If(i) => self.if_expr(i),
            ExprKind::Switch(s) => {
                self.expr(&s.subject);
                // (a subject the first run found used again is matched in place: `borrowed_fors`)
                let owner = if is_borrow(&s.subject) || self.not_owned_place(&s.subject) || self.borrowed_fors.contains(&s.subject.span) { Owner::Borrowed } else { Owner::Owned };
                for case in &s.cases {
                    self.push_scope();
                    for item in &case.items {
                        self.subject_defs(&item.pattern, false, owner, &s.subject);
                        if let Some(w) = &item.where_clause {
                            self.expr(w);
                        }
                    }
                    self.stmts(&case.body);
                    self.pop_scope();
                }
            }
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Char(_)
            | ExprKind::Bool(_)
            | ExprKind::Nil
            | ExprKind::Super
            | ExprKind::SelfType
            | ExprKind::Discard
            | ExprKind::ImplicitMember(_)
            | ExprKind::OperatorRef(_)
            | ExprKind::Macro(_)
            | ExprKind::CasePattern(_)
            | ExprKind::Error => {}
        }
    }

    fn if_expr(&mut self, i: &'a IfExpr) {
        self.push_scope();
        for c in &i.conds {
            self.cond(c);
        }
        self.block(&i.then_block);
        self.pop_scope();
        match &i.else_branch {
            Some(ElseBranch::If(e)) => self.expr(e),
            Some(ElseBranch::Block(b)) => self.block(b),
            None => {}
        }
    }
}

/// `Foo`, `Foo<T>` → `Foo`
fn type_name(t: &Type) -> Option<String> {
    match &t.kind {
        TypeKind::Path(segs) => segs.last().map(|s| s.name.name.clone()),
        _ => None,
    }
}

/// The identifier spans a `let`/`var` pattern declares.
fn pattern_idents(p: &Pattern, out: &mut HashSet<Span>) {
    match &p.kind {
        PatternKind::Ident(id) => {
            out.insert(id.span);
        }
        PatternKind::Binding { inner, .. } | PatternKind::Typed(inner, _) => pattern_idents(inner, out),
        PatternKind::Tuple(ps) => {
            for p in ps {
                pattern_idents(p, out);
            }
        }
        _ => {}
    }
}

fn pattern_names(p: &Pattern, out: &mut HashSet<String>) {
    match &p.kind {
        PatternKind::Ident(id) => {
            out.insert(id.name.clone());
        }
        PatternKind::Binding { inner, .. } | PatternKind::Typed(inner, _) => pattern_names(inner, out),
        PatternKind::Tuple(ps) => {
            for p in ps {
                pattern_names(p, out);
            }
        }
        _ => {}
    }
}

fn param_owner(mode: ParamMode) -> Owner {
    match mode {
        ParamMode::Owned => Owner::Owned,
        ParamMode::Inout => Owner::Borrowed,
        ParamMode::Borrowing | ParamMode::Consuming => Owner::Explicit,
    }
}

fn strip_parens(e: &Expr) -> &Expr {
    match &e.kind {
        ExprKind::Paren(b) => strip_parens(b),
        _ => e,
    }
}

/// `self` itself (possibly in parentheses): a tuple subject holds it by value, so a not-owned
/// `self` in one is copied (`switch (self, event)` in a `mutating` method that assigns `self`)
fn is_self(e: &Expr) -> bool {
    matches!(strip_parens(e).kind, ExprKind::SelfValue)
}

/// `borrow x` (possibly in parentheses)
fn is_borrow(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ownership(OwnershipOp::Borrow, _) => true,
        ExprKind::Paren(b) => is_borrow(b),
        _ => false,
    }
}

/// `let x` → `x`, `x?` → `x`
fn inner_pattern(p: &Pattern) -> &Pattern {
    match &p.kind {
        PatternKind::Binding { inner, .. } | PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) => inner_pattern(inner),
        _ => p,
    }
}

/// Whether `p` binds a name (a `case let x` arm moves the matched value).
fn binds(p: &Pattern, binding: bool) -> bool {
    match &p.kind {
        PatternKind::Ident(_) => binding,
        PatternKind::Binding { inner, .. } => binds(inner, true),
        PatternKind::Tuple(ps) => ps.iter().any(|p| binds(p, binding)),
        PatternKind::EnumCase { payload, .. } => payload.iter().flatten().any(|a| binds(&a.pattern, binding)),
        PatternKind::OptionalSome(p) | PatternKind::Typed(p, _) | PatternKind::Cast(p, _) => binds(p, binding),
        _ => false,
    }
}

/// Whether `p` binds a `var` (which a borrowed match cannot give).
fn binds_var(p: &Pattern) -> bool {
    match &p.kind {
        PatternKind::Binding { is_let, inner } => !is_let || binds_var(inner),
        PatternKind::Tuple(ps) => ps.iter().any(binds_var),
        PatternKind::EnumCase { payload, .. } => payload.iter().flatten().any(|a| binds_var(&a.pattern)),
        PatternKind::OptionalSome(p) | PatternKind::Typed(p, _) | PatternKind::Cast(p, _) => binds_var(p),
        _ => false,
    }
}

/// Whether `p` contains an `as`/`is` pattern.
fn casts(p: &Pattern) -> bool {
    match &p.kind {
        PatternKind::Is(_) | PatternKind::Cast(..) => true,
        PatternKind::Binding { inner, .. } | PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) => casts(inner),
        PatternKind::Tuple(ps) => ps.iter().any(casts),
        PatternKind::EnumCase { payload, .. } => payload.iter().flatten().any(|a| casts(&a.pattern)),
        _ => false,
    }
}

/// Where an expression's value goes.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Use {
    /// it is read in place (an operand of `==`, an interpolation)
    Read,
    /// it is the base of a member access, method call or subscript: read in place, and `x!`
    /// there unwraps by reference
    Base,
    /// it is moved (a by-value argument, a binding, a returned or stored value)
    Move,
}

/// A `break`/`continue` target.
struct Target {
    label: Option<String>,
    /// a loop (`continue` goes to `head`) rather than a `switch`, `if` or `do`
    is_loop: bool,
    exit: Live,
    head: Live,
}

/// Pass 2: per context, a backward walk with the set of live bindings.
struct Analyzer<'a> {
    r: &'a Resolved,
    ctx: u32,
    sites: &'a mut HashMap<Span, MoveSite>,
    capture_copies: &'a mut HashMap<Span, Vec<String>>,
    capture_moves: &'a mut HashMap<Span, Vec<String>>,
    capture_origins: &'a mut HashMap<Span, Vec<(String, Span)>>,
    /// the member paths moved so far (`MoveSite::field`)
    member_spans: HashSet<Span>,
    /// the call arguments seen so far (`MoveSite::arg`)
    arg_spans: HashSet<Span>,
    targets: Vec<Target>,
    /// bindings live everywhere in the current region: a `defer`'s and local functions' reads
    /// (whole context), a `catch` body's (its `do` body)
    pinned: Vec<Live>,
    /// the live set at the start of the next `case` body, for `fallthrough`
    fallthrough: Live,
    /// see [`Analysis::borrowed_fors`]
    borrowed_fors: &'a HashSet<Span>,
    /// `for` loops whose body does not change the sequence: (sequence span, its move site)
    for_candidates: &'a mut Vec<(Span, Span)>,
    /// `copy x` of an owned local (the `copy` expression's span): whether `x` is used after it
    copy_sites: &'a mut HashMap<Span, bool>,
    /// capture-list entries of an owned local (the name's span): whether it is used afterwards
    capture_sites: &'a mut HashMap<Span, bool>,
    /// `map`/`flatMap` receivers of an owned local (the name's span): whether it is used afterwards
    receiver_sites: &'a mut HashMap<Span, bool>,
}

impl Analyzer<'_> {
    fn var(&self, v: VarId) -> &Var {
        &self.r.vars[v as usize]
    }

    fn tracked(&self, v: VarId) -> bool {
        !self.var(v).global
    }

    fn is_live(&self, v: VarId, live: &Live) -> bool {
        live.contains(&v) || self.pinned.iter().any(|p| p.contains(&v))
    }

    /// The bindings `async let`'s initializer `e` reads that are live after it (`live`), as
    /// [`Analysis::capture_copies`] of the child's closure (keyed by `e`'s span, the body the
    /// lowering gives that closure, `task.rs`).
    fn async_let_copies(&mut self, e: &Expr, live: &Live) {
        let mut used: Vec<(Span, VarId)> = self.r.uses.iter().filter(|(sp, _)| sp.lo >= e.span.lo && sp.hi <= e.span.hi).map(|(sp, v)| (*sp, *v)).collect();
        used.sort_by_key(|(sp, _)| sp.lo);
        let mut names: Vec<String> = vec![];
        for (_, v) in used {
            let var = self.var(v);
            if self.tracked(v) && var.owner != Owner::Explicit && var.ctx == self.ctx && self.is_live(v, live) && !names.contains(&var.name) {
                names.push(var.name.clone());
            }
        }
        if !names.is_empty() {
            names.sort();
            self.capture_copies.insert(e.span, names);
        }
    }

    fn record(&mut self, span: Span, kind: MoveKind, origin: Option<Span>) {
        let field = self.r.implicit_self.contains(&span) || self.member_spans.contains(&span);
        let arg = self.arg_spans.contains(&span);
        let site = self.sites.entry(span).or_insert(MoveSite { span, kind, field, arg, origin });
        site.kind = site.kind.max(kind);
    }

    /// A move of binding `v` (or a member path rooted at it), at `span`.
    fn moved(&mut self, v: VarId, span: Span, live: &mut Live) {
        if !self.tracked(v) {
            return;
        }
        let var = self.var(v);
        let kind = if var.ctx != self.ctx {
            if self.r.once_ctx.contains(&self.ctx) && var.owner == Owner::Owned {
                // captured by a `thread.spawn` closure, which owns its copy and runs once: its
                // last use there moves it (`for n in rx`, #443)
                Some(if self.is_live(v, live) { MoveKind::UsedLater } else { MoveKind::Last })
            } else {
                // captured: the closure cannot give its copy away
                (var.owner != Owner::Explicit).then_some(MoveKind::NotOwned)
            }
        } else {
            match var.owner {
                Owner::Explicit => None,
                Owner::Borrowed => Some(MoveKind::NotOwned),
                Owner::Owned if self.is_live(v, live) => Some(MoveKind::UsedLater),
                Owner::Owned => Some(MoveKind::Last),
            }
        };
        if let Some(k) = kind {
            let origin = self.var(v).origin;
            self.record(span, k, origin);
        }
        live.insert(v);
    }

    fn read(&self, v: VarId, live: &mut Live) {
        live.insert(v);
    }

    fn defs(&self, p: &Pattern, live: &mut Live) {
        match &p.kind {
            PatternKind::Ident(id) => {
                if let Some(v) = self.r.defs.get(&id.span) {
                    live.remove(v);
                }
            }
            PatternKind::Binding { inner, .. } | PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) | PatternKind::Cast(inner, _) => self.defs(inner, live),
            PatternKind::Tuple(ps) => {
                for p in ps {
                    self.defs(p, live);
                }
            }
            PatternKind::EnumCase { payload, .. } => {
                for a in payload.iter().flatten() {
                    self.defs(&a.pattern, live);
                }
            }
            _ => {}
        }
    }

    /// The expressions a pattern reads (literals, ranges, a bare name compared against).
    fn pattern_reads(&mut self, p: &Pattern, live: Live) -> Live {
        match &p.kind {
            PatternKind::Ident(id) => {
                let mut live = live;
                if let Some(&v) = self.r.uses.get(&id.span) {
                    self.read(v, &mut live);
                }
                live
            }
            PatternKind::Literal(e) => self.expr(e, Use::Read, live),
            PatternKind::Range { lo, hi, .. } => {
                let mut live = live;
                for e in [hi, lo].into_iter().flatten() {
                    live = self.expr(e, Use::Read, live);
                }
                live
            }
            PatternKind::Binding { inner, .. } | PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) | PatternKind::Cast(inner, _) => self.pattern_reads(inner, live),
            PatternKind::Tuple(ps) => ps.iter().rev().fold(live, |l, p| self.pattern_reads(p, l)),
            PatternKind::EnumCase { payload, .. } => payload.iter().flatten().rev().fold(live, |l, a| self.pattern_reads(&a.pattern, l)),
            PatternKind::Wildcard | PatternKind::Is(_) => live,
        }
    }

    // ── statements (each takes the live set after it and returns the one before it)

    fn block(&mut self, b: &Block, out: Live) -> Live {
        self.stmts(&b.stmts, Use::Read, out)
    }

    /// `tail`: where the value of a trailing expression statement goes (an `if` or `switch`
    /// used as a value, a single-expression body)
    fn stmts(&mut self, ss: &[Stmt], tail: Use, out: Live) -> Live {
        let mut live = out;
        for (i, s) in ss.iter().enumerate().rev() {
            let last = i + 1 == ss.len();
            live = match &s.kind {
                StmtKind::Expr(e) if last => self.expr(e, tail, live),
                _ => self.stmt(s, None, live),
            };
        }
        live
    }

    fn stmt(&mut self, s: &Stmt, label: Option<&Ident>, out: Live) -> Live {
        match &s.kind {
            StmtKind::Item(item) => match &item.kind {
                ItemKind::Var(v) => {
                    let mut live = out;
                    self.defs(&v.pattern, &mut live);
                    // `async let x = e`: a child task (a `move` closure) evaluates `e`, so it
                    // needs a copy of what it reads that is used afterwards, as a closure does
                    if item.mods.is_async
                        && let Some(e) = &v.init
                    {
                        self.async_let_copies(e, &live);
                    }
                    match &v.init {
                        Some(e) => self.expr(e, Use::Move, live),
                        None => live,
                    }
                }
                _ => out,
            },
            StmtKind::Expr(e) => self.expr(e, Use::Read, out),
            StmtKind::Return(e) => match e {
                Some(e) => self.expr(e, Use::Move, Live::default()),
                None => Live::default(),
            },
            StmtKind::Throw(e) => self.expr(e, Use::Move, Live::default()),
            StmtKind::Break(l) => self.target(l.as_ref(), false).map(|t| t.exit.clone()).unwrap_or_default(),
            StmtKind::Continue(l) => self.target(l.as_ref(), true).map(|t| t.head.clone()).unwrap_or_default(),
            StmtKind::Fallthrough => self.fallthrough.clone(),
            StmtKind::Guard { conds, else_block } => {
                let else_in = self.block(else_block, Live::default());
                self.conds(conds, out, &else_in)
            }
            StmtKind::While { conds, body, .. } => {
                let mut head = out.clone();
                loop {
                    self.targets.push(Target { label: label.map(|l| l.name.clone()), is_loop: true, exit: out.clone(), head: head.clone() });
                    let body_in = self.block(body, head.clone());
                    self.targets.pop();
                    let new = &self.conds(conds, body_in, &out) | &head;
                    if new == head {
                        return head;
                    }
                    head = new;
                }
            }
            StmtKind::Repeat { body, cond, .. } => {
                let mut head = Live::default();
                loop {
                    let after_body = self.expr(cond, Use::Read, &head | &out);
                    self.targets.push(Target { label: label.map(|l| l.name.clone()), is_loop: true, exit: out.clone(), head: after_body.clone() });
                    let body_in = self.block(body, after_body);
                    self.targets.pop();
                    let new = &body_in | &head;
                    if new == head {
                        return head;
                    }
                    head = new;
                }
            }
            StmtKind::For { pattern, seq, where_clause, body, .. } => {
                let mut head = out.clone();
                loop {
                    self.targets.push(Target { label: label.map(|l| l.name.clone()), is_loop: true, exit: out.clone(), head: head.clone() });
                    let body_in = self.block(body, head.clone());
                    self.targets.pop();
                    let mut l = match where_clause {
                        Some(w) => self.expr(w, Use::Read, &body_in | &head),
                        None => body_in,
                    };
                    self.defs(pattern, &mut l);
                    let new = &l | &head;
                    if new == head {
                        break;
                    }
                    head = new;
                }
                let borrowed = self.borrowed_fors.contains(&seq.span);
                if !borrowed
                    && !is_borrow(seq)
                    && !self.r.owned_elem_fors.contains(&seq.span)
                    && let Some(v) = self.path_root(seq)
                    && self.tracked(v)
                    // (a closure's captured value: an async closure's future cannot borrow from
                    // the closure, so it iterates a copy)
                    && self.var(v).ctx == self.ctx
                    && self.var(v).simple
                    && !self.r.mutated.get(&v).is_some_and(|ms| ms.iter().any(|m| within(*m, body.span)))
                {
                    let site = match &seq.kind {
                        ExprKind::Ident(id, _) => id.span,
                        _ => seq.span,
                    };
                    self.for_candidates.push((seq.span, site));
                }
                // `for x in borrow s` over a generic sequence parameter takes `s` (`SeqOf::ts_items`)
                if let ExprKind::Ownership(OwnershipOp::Borrow, inner) = &seq.kind
                    && matches!(inner.kind, ExprKind::Ident(..))
                    && self.path_root(inner).is_some_and(|v| self.var(v).generic_param)
                {
                    return self.expr(inner, Use::Move, head);
                }
                let u = if borrowed || is_borrow(seq) || matches!(seq.kind, ExprKind::Binary(BinOp::RangeHalfOpen | BinOp::RangeClosed, ..)) { Use::Read } else { Use::Move };
                self.expr(seq, u, head)
            }
            StmtKind::Do { body, catches } => {
                let mut catch_in = Live::default();
                for c in catches.iter().rev() {
                    let mut l = self.block(&c.body, out.clone());
                    if let Some(w) = &c.where_clause {
                        l = self.expr(w, Use::Read, l);
                    }
                    for p in &c.patterns {
                        self.defs(p, &mut l);
                    }
                    if c.patterns.is_empty()
                        && let Some(v) = self.r.defs.get(&c.span)
                    {
                        // the implicit `error`
                        l.remove(v);
                    }
                    catch_in.extend(l);
                }
                self.pinned.push(catch_in.clone());
                self.targets.push(Target { label: label.map(|l| l.name.clone()), is_loop: false, exit: out.clone(), head: Live::default() });
                let body_in = self.block(body, out);
                self.targets.pop();
                self.pinned.pop();
                &body_in | &catch_in
            }
            // the bindings a `defer` reads are pinned for the whole context
            StmtKind::Defer(_) => out,
            StmtKind::Labeled(l, s) => match &s.kind {
                StmtKind::While { .. } | StmtKind::Repeat { .. } | StmtKind::For { .. } | StmtKind::Do { .. } => self.stmt(s, Some(l), out),
                _ => {
                    self.targets.push(Target { label: Some(l.name.clone()), is_loop: false, exit: out.clone(), head: Live::default() });
                    let live = self.stmt(s, None, out);
                    self.targets.pop();
                    live
                }
            },
        }
    }

    fn target(&self, label: Option<&Ident>, cont: bool) -> Option<&Target> {
        self.targets.iter().rev().find(|t| match label {
            Some(l) => t.label.as_deref() == Some(l.name.as_str()),
            None => t.is_loop || (!cont && t.label.is_none()),
        })
    }

    /// The conditions of an `if`, `guard` or `while`, evaluated in order: each one that fails
    /// goes to `fail` (the `else` branch, or the loop exit); `then` is live after the last.
    fn conds(&mut self, conds: &[Condition], then: Live, fail: &Live) -> Live {
        let mut live = then;
        for c in conds.iter().rev() {
            live = &live | fail;
            live = match c {
                Condition::Expr(e) => self.expr(e, Use::Read, live),
                Condition::OptionalBinding { pattern, init, .. } => {
                    self.defs(pattern, &mut live);
                    match init {
                        Some(e) => self.expr(e, Use::Move, live),
                        None => {
                            if let PatternKind::Ident(id) = &inner_pattern(pattern).kind
                                && let Some(&v) = self.r.shorthand.get(&id.span)
                            {
                                self.moved(v, id.span, &mut live);
                            }
                            live
                        }
                    }
                }
                Condition::Case { pattern, init, .. } => {
                    self.defs(pattern, &mut live);
                    live = self.pattern_reads(pattern, live);
                    let u = if binds(pattern, false) && !self.not_owned_place(init) { Use::Move } else { Use::Read };
                    self.expr(init, u, live)
                }
            };
        }
        live
    }

    // ── expressions (backward: the operands evaluated last are visited first)

    fn expr(&mut self, e: &Expr, u: Use, out: Live) -> Live {
        let mut live = out;
        match &e.kind {
            ExprKind::Specialize(..) => live,
            ExprKind::Ident(id, _) => {
                if let Some(&v) = self.r.uses.get(&id.span) {
                    match u {
                        Use::Move => self.moved(v, id.span, &mut live),
                        _ => self.read(v, &mut live),
                    }
                }
                live
            }
            ExprKind::SelfValue | ExprKind::Dollar(..) => {
                if let Some(&v) = self.r.uses.get(&e.span) {
                    match u {
                        Use::Move => self.moved(v, e.span, &mut live),
                        _ => self.read(v, &mut live),
                    }
                }
                live
            }
            ExprKind::Member(base, _) => {
                if u == Use::Move
                    && let Some(v) = self.path_root(base)
                {
                    // moving a stored property moves part of the binding
                    self.member_spans.insert(e.span);
                    self.moved(v, e.span, &mut live);
                    live
                } else {
                    self.expr(base, Use::Base, live)
                }
            }
            ExprKind::Call(callee, args) => {
                let arg_use = if is_print(callee) { Use::Read } else { Use::Move };
                // the receiver of a method call is borrowed (`&self`/`&mut self`) while the
                // arguments are evaluated: `base = base.combine(base)` copies the argument
                let receiver = match &callee.kind {
                    ExprKind::Member(base, _) => self.path_root(base),
                    _ => None,
                };
                // (`x.map { … }` at `x`'s last use: `Analysis::last_receivers`)
                if let ExprKind::Member(base, m) = &callee.kind
                    && matches!(m.name.as_str(), "map" | "flatMap")
                    && let ExprKind::Ident(id, _) = &strip_parens(base).kind
                    && let Some(&v) = self.r.uses.get(&id.span)
                    && self.tracked(v)
                    && self.var(v).ctx == self.ctx
                    && self.var(v).owner == Owner::Owned
                {
                    let used_later = self.is_live(v, &live);
                    *self.receiver_sites.entry(id.span).or_insert(false) |= used_later;
                }
                if let Some(v) = receiver {
                    live.insert(v);
                }
                for a in args.iter().rev() {
                    self.arg_spans.insert(arg_span(&a.value));
                    live = self.expr(&a.value, arg_use, live);
                }
                match &callee.kind {
                    ExprKind::Member(base, _) => self.expr(base, Use::Base, live),
                    _ => self.expr(callee, Use::Base, live),
                }
            }
            ExprKind::Subscript(base, args) => {
                // an element read is a copy already (`ts_get`); a key is moved
                // (`dict[key]`), and an index is an `Int`
                if let Some(v) = self.path_root(base) {
                    live.insert(v);
                }
                for a in args.iter().rev() {
                    live = self.expr(&a.value, Use::Move, live);
                }
                self.expr(base, Use::Base, live)
            }
            ExprKind::Binary(op, a, b) => {
                let u = match op {
                    BinOp::Eq
                    | BinOp::Ne
                    | BinOp::Lt
                    | BinOp::Le
                    | BinOp::Gt
                    | BinOp::Ge
                    | BinOp::And
                    | BinOp::Or
                    | BinOp::Identical
                    | BinOp::NotIdentical
                    | BinOp::PatternMatch => Use::Read,
                    // a range owns its bounds (`lo...hi` of `String`s, a `BTreeMap` range scan, #427)
                    _ => Use::Move,
                };
                live = self.expr(b, u, live);
                self.expr(a, u, live)
            }
            ExprKind::Assign(op, lhs, rhs) => {
                if *op == AssignOp::Assign {
                    self.assigned(lhs, &mut live);
                } else {
                    live = self.expr(lhs, Use::Base, live);
                }
                live = self.expr(rhs, Use::Move, live);
                if *op == AssignOp::Assign {
                    // the place's base and indices (`a.b[i] = …`) are read
                    live = self.place_reads(lhs, live);
                }
                live
            }
            ExprKind::Ternary(c, a, b) => {
                let la = self.expr(a, u, live.clone());
                let lb = self.expr(b, u, live);
                self.expr(c, Use::Read, &la | &lb)
            }
            ExprKind::Cast(b, ..) | ExprKind::Unary(_, b) | ExprKind::Try(_, b) | ExprKind::Await(b) | ExprKind::Paren(b) => self.expr(b, u, live),
            // `x!` as a value is `x.unwrap()`, which moves `x`; as a base, `x.as_ref().unwrap()`
            ExprKind::ForceUnwrap(b) => self.expr(b, if u == Use::Base { Use::Base } else { Use::Move }, live),
            ExprKind::OptionalChain(b) | ExprKind::InOut(b) => self.expr(b, Use::Base, live),
            ExprKind::Ownership(op, b) => match op {
                OwnershipOp::Consume => {
                    // an explicit move: never copied
                    if let ExprKind::Ident(id, _) = &b.kind
                        && let Some(&v) = self.r.uses.get(&id.span)
                    {
                        live.insert(v);
                        live
                    } else {
                        self.expr(b, Use::Read, live)
                    }
                }
                OwnershipOp::Copy => {
                    // a copy of an owned local at its last use copies nothing the program needs
                    if let ExprKind::Ident(id, _) = &strip_parens(b).kind
                        && let Some(&v) = self.r.uses.get(&id.span)
                        && self.tracked(v)
                        && self.var(v).ctx == self.ctx
                        && self.var(v).owner == Owner::Owned
                    {
                        let used_later = self.is_live(v, &live);
                        *self.copy_sites.entry(e.span).or_insert(false) |= used_later;
                    }
                    self.expr(b, Use::Read, live)
                }
                OwnershipOp::Borrow => self.expr(b, Use::Read, live),
            },
            ExprKind::Tuple(args) => {
                for a in args.iter().rev() {
                    live = self.expr(&a.value, Use::Move, live);
                }
                live
            }
            ExprKind::Array(es) => {
                for e in es.iter().rev() {
                    live = self.expr(e, Use::Move, live);
                }
                live
            }
            ExprKind::Dictionary(kvs) => {
                for (k, v) in kvs.iter().rev() {
                    live = self.expr(v, Use::Move, live);
                    live = self.expr(k, Use::Move, live);
                }
                live
            }
            ExprKind::Str(parts) => {
                for p in parts.iter().rev() {
                    if let StrPart::Interp(e) = p {
                        live = self.expr(e, Use::Read, live);
                    }
                }
                live
            }
            ExprKind::Range(lo, hi, _) => {
                for e in [hi, lo].into_iter().flatten() {
                    live = self.expr(e, Use::Move, live);
                }
                live
            }
            ExprKind::Closure(c) => {
                // `[x]` of an owned local that is not used after the closure is created (#443)
                for cap in &c.captures {
                    if let Some(&v) = self.r.uses.get(&cap.name.span)
                        && cap.ownership.is_none()
                        && self.tracked(v)
                        && self.var(v).ctx == self.ctx
                        && self.var(v).owner == Owner::Owned
                    {
                        let used_later = self.is_live(v, &live);
                        *self.capture_sites.entry(cap.name.span).or_insert(false) |= used_later;
                    }
                }
                // creating the closure reads what it captures (`[x]` included); a `move` closure
                // needs a copy of a capture that is used afterwards
                if let Some(caps) = self.r.captures.get(&e.span) {
                    let mut copies: Vec<String> = caps
                        .iter()
                        .filter(|&&v| self.tracked(v))
                        .filter(|&&v| {
                            let var = self.var(v);
                            var.owner != Owner::Explicit && (var.ctx != self.ctx || var.owner == Owner::Borrowed || self.is_live(v, &live))
                        })
                        .map(|&v| self.var(v).name.clone())
                        .collect();
                    let origins: Vec<(String, Span)> = caps.iter().filter_map(|&v| self.var(v).origin.map(|o| (self.var(v).name.clone(), o))).collect();
                    if !origins.is_empty() {
                        let entry = self.capture_origins.entry(c.body.span).or_default();
                        for o in origins {
                            if !entry.contains(&o) {
                                entry.push(o);
                            }
                        }
                    }
                    let mut moved: Vec<String> = caps
                        .iter()
                        .filter(|&&v| self.tracked(v))
                        .filter(|&&v| {
                            let var = self.var(v);
                            var.owner == Owner::Owned && var.ctx == self.ctx && !self.is_live(v, &live)
                        })
                        .map(|&v| self.var(v).name.clone())
                        .collect();
                    if !moved.is_empty() {
                        let entry = self.capture_moves.entry(c.body.span).or_default();
                        moved.retain(|n| !entry.contains(n));
                        entry.extend(moved);
                        entry.sort();
                    }
                    if !copies.is_empty() {
                        let entry = self.capture_copies.entry(c.body.span).or_default();
                        copies.retain(|n| !entry.contains(n));
                        entry.extend(copies);
                        entry.sort();
                    }
                    live.extend(caps.iter().copied().filter(|v| self.tracked(*v)));
                }
                for cap in &c.captures {
                    if let Some(&v) = self.r.uses.get(&cap.name.span) {
                        live.insert(v);
                    }
                }
                live
            }
            ExprKind::If(i) => self.if_expr(i, u, live),
            ExprKind::Switch(s) => {
                let mut all = Live::default();
                let mut next = Live::default();
                let mut any_binds = false;
                for case in s.cases.iter().rev() {
                    self.fallthrough = next.clone();
                    self.targets.push(Target { label: None, is_loop: false, exit: live.clone(), head: Live::default() });
                    let body_in = self.stmts(&case.body, u, live.clone());
                    self.targets.pop();
                    let mut case_in = Live::default();
                    for item in &case.items {
                        let mut l = body_in.clone();
                        if let Some(w) = &item.where_clause {
                            l = self.expr(w, Use::Read, l);
                        }
                        self.defs(&item.pattern, &mut l);
                        l = self.pattern_reads(&item.pattern, l);
                        // a `case let b as Box` arm casts the (class) value, which copies it
                        any_binds |= binds(&item.pattern, false) && !casts(&item.pattern);
                        case_in.extend(l);
                    }
                    if case.items.is_empty() {
                        case_in = body_in;
                    }
                    next = case_in.clone();
                    all.extend(case_in);
                }
                // matching a place the function does not own binds borrows (each one is copied
                // where it is moved), so the subject is not copied as a whole
                let in_place = self.borrowed_fors.contains(&s.subject.span);
                let su = if any_binds && !in_place && !self.not_owned_place(&s.subject) { Use::Move } else { Use::Read };
                // an owned variable that is used again after the `switch` is matched in place, as
                // a `for` loop borrows its sequence: its bindings borrow, and each one is copied
                // where it is moved, instead of the whole value being copied. Not when an arm
                // changes it (a borrow would be alive), and not a captured variable.
                if su == Use::Move
                    && let ExprKind::Ident(id, _) = &s.subject.kind
                    && let Some(v) = self.path_root(&s.subject)
                    && self.tracked(v)
                    && self.var(v).ctx == self.ctx
                    && self.var(v).simple
                    && !self.r.mutated.get(&v).is_some_and(|ms| ms.iter().any(|m| within(*m, e.span)))
                    && !s.cases.iter().any(|c| c.items.iter().any(|i| binds_var(&i.pattern) || casts(&i.pattern)))
                {
                    self.for_candidates.push((s.subject.span, id.span));
                }
                match &strip_parens(&s.subject).kind {
                    // a tuple of places is matched element by element
                    ExprKind::Tuple(es) if su == Use::Move => {
                        let mut live = all;
                        for e in es.iter().rev() {
                            let u = if self.not_owned_place(&e.value) && !is_self(&e.value) { Use::Read } else { Use::Move };
                            live = self.expr(&e.value, u, live);
                        }
                        live
                    }
                    _ => self.expr(&s.subject, su, all),
                }
            }
            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Char(_)
            | ExprKind::Bool(_)
            | ExprKind::Nil
            | ExprKind::Super
            | ExprKind::SelfType
            | ExprKind::Discard
            | ExprKind::ImplicitMember(_)
            | ExprKind::OperatorRef(_)
            | ExprKind::Macro(_)
            | ExprKind::CasePattern(_)
            | ExprKind::Error => live,
        }
    }

    fn if_expr(&mut self, i: &IfExpr, u: Use, out: Live) -> Live {
        let then_in = self.stmts(&i.then_block.stmts, u, out.clone());
        let else_in = match &i.else_branch {
            Some(ElseBranch::If(e)) => self.expr(e, u, out),
            Some(ElseBranch::Block(b)) => self.stmts(&b.stmts, u, out),
            None => out,
        };
        self.conds(&i.conds, then_in, &else_in)
    }

    /// See [`Resolver::not_owned_place`].
    fn not_owned_place(&self, e: &Expr) -> bool {
        self.path_root(e).is_some_and(|v| {
            let var = self.var(v);
            !var.global && (var.owner != Owner::Owned || var.ctx != self.ctx)
        })
    }

    /// The binding a member path is rooted at: `a`, `a.b.c`, `self.items`
    fn path_root(&self, e: &Expr) -> Option<VarId> {
        match &e.kind {
            ExprKind::Ident(id, _) => self.r.uses.get(&id.span).copied(),
            ExprKind::SelfValue => self.r.uses.get(&e.span).copied(),
            ExprKind::Member(b, _) | ExprKind::Paren(b) => self.path_root(b),
            _ => None,
        }
    }

    /// `x = …` ends the old value of `x` (it is dead before the assignment); `(a, b) = …` too
    fn assigned(&self, lhs: &Expr, live: &mut Live) {
        match &lhs.kind {
            ExprKind::Ident(id, _) => {
                if let Some(v) = self.r.uses.get(&id.span)
                    && !self.r.implicit_self.contains(&id.span)
                {
                    live.remove(v);
                }
            }
            ExprKind::Tuple(args) => {
                for a in args {
                    self.assigned(&a.value, live);
                }
            }
            ExprKind::Paren(b) => self.assigned(b, live),
            _ => {}
        }
    }

    /// What storing into `lhs` reads: the base of `a.b = …` or `a[i] = …`, and the indices
    fn place_reads(&mut self, lhs: &Expr, live: Live) -> Live {
        match &lhs.kind {
            ExprKind::Ident(..) | ExprKind::Discard => live,
            ExprKind::Tuple(args) => args.iter().rev().fold(live, |l, a| self.place_reads(&a.value, l)),
            ExprKind::Paren(b) => self.place_reads(b, live),
            _ => self.expr(lhs, Use::Base, live),
        }
    }
}

/// The expression an argument moves: `x` in `x`, `(x)`, `try x`, `await x`
fn arg_span(e: &Expr) -> Span {
    match &e.kind {
        ExprKind::Paren(b) | ExprKind::Try(_, b) | ExprKind::Await(b) | ExprKind::ForceUnwrap(b) => arg_span(b),
        ExprKind::Ident(id, _) => id.span,
        _ => e.span,
    }
}

/// `std.thread.spawn` / `thread.spawn` (after `import std.thread`)
fn is_thread_spawn(callee: &Expr) -> bool {
    match &callee.kind {
        ExprKind::Member(b, m) if m.name == "spawn" => match &b.kind {
            ExprKind::Ident(t, _) => t.name == "thread",
            ExprKind::Member(s, t) => t.name == "thread" && matches!(&s.kind, ExprKind::Ident(n, _) if n.name == "std"),
            _ => false,
        },
        _ => false,
    }
}

/// `print(…)` and `debugPrint(…)` read their arguments
fn is_print(callee: &Expr) -> bool {
    matches!(&callee.kind, ExprKind::Ident(id, _) if id.name == "print" || id.name == "debugPrint")
}

/// Swift's protocols whose extensions iterate `self` by value (`for x in self`).
const SEQUENCE_PROTOCOLS: &[&str] =
    &["Sequence", "Collection", "BidirectionalCollection", "RandomAccessCollection", "MutableCollection", "RangeReplaceableCollection"];

/// Every move in `file`, and the captures closures must copy. See the module documentation.
///
/// A `for` loop borrows its sequence when the sequence is used again (or not owned) and the body
/// does not change it ([`Analysis::borrowed_fors`]). That is decided by a first run; the second
/// run treats those loops as `for x in borrow xs`, which makes their elements borrows. Borrowing
/// rather than moving the sequence only adds a use of it, so the decision does not change.
///
/// `inferred`: the parameters (name spans) whose borrow is being inferred (C2). They are declared
/// `borrowing` in `file`, and are analyzed as borrowed but not explicit: a move of one (or of a
/// part of it, or of a binding that borrows from it) is a copy, with [`MoveSite::origin`] set.
///
/// `core`: `file` is the standard library (`stdlib/`), see [`Resolved::owned_elem_fors`].
pub fn analyze(file: &File, inferred: &HashSet<Span>, core: bool) -> Analysis {
    let (first, candidates) = run(file, &HashSet::default(), inferred, core);
    let sites: HashMap<Span, MoveKind> = first.moves.iter().map(|m| (m.span, m.kind)).collect();
    let borrowed: HashSet<Span> = candidates.into_iter().filter(|(_, site)| sites.get(site).is_some_and(|k| *k != MoveKind::Last)).map(|(seq, _)| seq).collect();
    if borrowed.is_empty() {
        return first;
    }
    let (mut a, _) = run(file, &borrowed, inferred, core);
    a.borrowed_fors = borrowed;
    a
}

fn run(file: &File, borrowed_fors: &HashSet<Span>, inferred: &HashSet<Span>, core: bool) -> (Analysis, Vec<(Span, Span)>) {
    let mut res = Resolver::new(borrowed_fors, inferred);
    res.core = core;
    res.file(file);
    let Resolver { mut r, bodies, .. } = res;
    let for_origins = std::mem::take(&mut r.for_origins);
    let mut sites = HashMap::default();
    let mut capture_copies = HashMap::default();
    let mut capture_moves = HashMap::default();
    let mut capture_origins = HashMap::default();
    let mut for_candidates = vec![];
    let mut copy_sites = HashMap::default();
    let mut capture_sites = HashMap::default();
    let mut receiver_sites = HashMap::default();
    for b in &bodies {
        let mut an = Analyzer {
            r: &r,
            ctx: b.ctx,
            sites: &mut sites,
            capture_copies: &mut capture_copies,
            capture_moves: &mut capture_moves,
            capture_origins: &mut capture_origins,
            member_spans: HashSet::default(),
            arg_spans: HashSet::default(),
            targets: vec![],
            pinned: vec![],
            fallthrough: Live::default(),
            borrowed_fors,
            for_candidates: &mut for_candidates,
            copy_sites: &mut copy_sites,
            capture_sites: &mut capture_sites,
            receiver_sites: &mut receiver_sites,
        };
        if let Some(p) = r.pinned.get(&b.ctx) {
            an.pinned.push(p.clone());
        }
        match &b.stmts {
            BodyStmts::Block(blk) => {
                let single = b.implicit_return && blk.stmts.len() == 1;
                an.stmts(&blk.stmts, if single { Use::Move } else { Use::Read }, Live::default());
            }
            BodyStmts::Main(items) => {
                let mut live = Live::default();
                for &item in items.iter().rev() {
                    live = match &item.kind {
                        ItemKind::Var(v) => {
                            an.defs(&v.pattern, &mut live);
                            // (top-level `async let`, as in `stmt`)
                            if item.mods.is_async
                                && let Some(e) = &v.init
                            {
                                an.async_let_copies(e, &live);
                            }
                            match &v.init {
                                Some(e) => an.expr(e, Use::Move, live),
                                None => live,
                            }
                        }
                        ItemKind::Stmt(s) => an.stmt(s, None, live),
                        _ => live,
                    };
                }
            }
        }
    }
    let mut moves: Vec<MoveSite> = sites.into_values().collect();
    moves.sort_by_key(|s| (s.span.lo, s.span.hi));
    let last_copies = copy_sites.into_iter().filter(|(_, later)| !later).map(|(sp, _)| sp).collect();
    let last_captures = capture_sites.into_iter().filter(|(_, later)| !later).map(|(sp, _)| sp).collect();
    let last_receivers = receiver_sites.into_iter().filter(|(_, later)| !later).map(|(sp, _)| sp).collect();
    (Analysis { moves, capture_copies, capture_moves, borrowed_fors: HashSet::default(), capture_origins, for_origins, last_copies, last_captures, last_receivers }, for_candidates)
}

/// Whether span `a` lies within `b`.
fn within(a: Span, b: Span) -> bool {
    b.lo <= a.lo && a.hi <= b.hi
}

/// The standard library's mutating methods, by name: a `for` loop whose body calls one on its
/// sequence does not borrow it.
const MUTATING: &[&str] = &[
    "append", "insert", "remove", "removeAll", "removeFirst", "removeLast", "removeSubrange", "removeValue", "popFirst", "popLast", "sort", "reverse", "shuffle", "swapAt",
    "updateValue", "merge", "formUnion", "formIntersection", "formSymmetricDifference", "subtract", "replaceSubrange", "reserveCapacity", "partition", "next", "toggle", "negate",
];

#[cfg(test)]
mod tests {
    use super::*;

    /// The copies implicit copies would insert in `src`: `line:text` (`!` marks "not owned").
    /// A `for` loop that borrows its sequence is `line:borrow xs`.
    fn copies(src: &str) -> Vec<String> {
        let (file, diags) = rustyswift_syntax::parse_file(src);
        assert!(diags.is_empty(), "{diags:?}");
        let a = analyze(&file, &HashSet::default(), false);
        let at = |sp: Span| (src[..sp.lo as usize].matches('\n').count() + 1, &src[sp.lo as usize..sp.hi as usize]);
        let mut out: Vec<(u32, String)> = a
            .moves
            .into_iter()
            .filter(|s| s.needs_copy())
            .map(|s| {
                let (line, text) = at(s.span);
                (s.span.lo, format!("{line}:{text}{}", if s.kind == MoveKind::NotOwned { "!" } else { "" }))
            })
            .collect();
        out.extend(a.borrowed_fors.iter().map(|&sp| {
            let (line, text) = at(sp);
            (sp.lo, format!("{line}:borrow {text}"))
        }));
        out.sort();
        out.into_iter().map(|(_, s)| s).collect()
    }

    #[test]
    fn a_move_before_a_later_use_is_a_copy() {
        let src = "func f(_ a: [Int]) {\n    let b = a\n    print(a, b)\n    let c = b\n    take(c)\n}\n";
        assert_eq!(copies(src), ["2:a"]);
    }

    #[test]
    fn a_reassignment_ends_the_old_value() {
        let src = "func f() {\n    var s = \"a\"\n    take(s)\n    s = \"b\"\n    take(s)\n}\n";
        assert_eq!(copies(src), Vec::<String>::new());
    }

    #[test]
    fn a_move_in_a_loop_is_a_copy_when_the_next_iteration_uses_it() {
        let src = "func f(_ xs: [String]) {\n    for _ in 0..<3 {\n        take(xs)\n    }\n}\n";
        assert_eq!(copies(src), ["3:xs"]);
        let src = "func f(_ xs: [String]) {\n    var ys = xs\n    while ys.count > 0 {\n        take(ys)\n        ys = []\n    }\n}\n";
        assert_eq!(copies(src), Vec::<String>::new());
    }

    #[test]
    fn a_for_loop_consumes_its_sequence_unless_it_borrows_it() {
        let src = "func f(_ xs: [String]) {\n    for x in xs { take(x) }\n    for x in borrow xs { take(x) }\n    print(xs)\n}\n";
        assert_eq!(copies(src), ["2:borrow xs", "2:x!", "3:x!"]);
        // the last use: the loop consumes the sequence, and owns its elements
        let src = "func f(_ xs: [String]) {\n    print(xs)\n    for x in xs { take(x) }\n}\n";
        assert_eq!(copies(src), Vec::<String>::new());
    }

    #[test]
    fn moves_of_an_inferred_borrow_name_their_parameter() {
        // `p` is declared `borrowing` by the inference: its moves, and those of the bindings
        // that borrow from it, are copies that name it
        let src = "func f(_ p: borrowing Node) -> Node {\n    switch p {\n    case .leaf(let s):\n        print(s)\n    case .pair(let a, _):\n        return a\n    }\n    return p\n}\n";
        let (file, diags) = rustyswift_syntax::parse_file(src);
        assert!(diags.is_empty(), "{diags:?}");
        let ItemKind::Func(f) = &file.items[0].kind else { panic!() };
        let p = f.params[0].name.as_ref().unwrap().span;
        let a = analyze(&file, &HashSet::from_iter([p]), false);
        let moved: Vec<(&str, bool)> = a.moves.iter().map(|m| (&src[m.span.lo as usize..m.span.hi as usize], m.origin == Some(p))).collect();
        assert_eq!(moved, [("a", true), ("p", true)]);
        // declared `borrowing`, it is explicit: never copied itself, and nothing names it
        let a = analyze(&file, &HashSet::default(), false);
        assert!(a.moves.iter().all(|m| m.origin.is_none() && &src[m.span.lo as usize..m.span.hi as usize] != "p"));
    }

    #[test]
    fn a_loop_that_changes_its_sequence_iterates_a_copy() {
        let src = "func f() {\n    var xs = [\"a\"]\n    for x in xs { xs.append(x) }\n    print(xs)\n}\n";
        assert_eq!(copies(src), ["3:xs"]);
        let src = "struct S {\n    var items: [String]\n    mutating func add(_ s: String) {}\n    mutating func f() {\n        for x in items { add(x) }\n    }\n    func g() {\n        for x in items { print(x) }\n    }\n}\n";
        assert_eq!(copies(src), ["5:items!", "8:borrow items"]);
    }

    #[test]
    fn branches_and_early_exits() {
        let src = "func f(_ s: String, _ c: Bool) -> String {\n    if c {\n        return s\n    }\n    take(s)\n    return s\n}\n";
        assert_eq!(copies(src), ["5:s"]);
        let src = "func f(_ o: String?) {\n    guard let v = o else { return }\n    take(v)\n    print(o)\n}\n";
        assert_eq!(copies(src), ["2:o"]);
        let src = "func f(_ o: String?) {\n    if let o { take(o) }\n    print(o)\n}\n";
        assert_eq!(copies(src), ["2:o"]);
    }

    #[test]
    fn explicit_ownership_is_never_copied() {
        let src = "func f(_ a: borrowing String, _ b: consuming String, _ c: String) {\n    take(a)\n    take(b)\n    take(consume c)\n    print(a, b, c)\n}\n";
        assert_eq!(copies(src), Vec::<String>::new());
    }

    #[test]
    fn a_property_of_self_is_not_owned() {
        let src = "struct S {\n    var name: String\n    func f() -> String {\n        take(name)\n        return self.name\n    }\n    consuming func g() -> String { name }\n}\n";
        assert_eq!(copies(src), ["4:name!", "5:self.name!"]);
    }

    #[test]
    fn a_local_shadows_a_property() {
        let src = "struct S {\n    var name: String\n    func f(_ name: String) {\n        take(name)\n    }\n}\n";
        assert_eq!(copies(src), Vec::<String>::new());
    }

    #[test]
    fn a_closure_reads_its_captures_and_cannot_give_them_away() {
        let src = "func f(_ s: String) {\n    let g = { take(s) }\n    take(s)\n    g()\n}\n";
        assert_eq!(copies(src), ["2:s!"]);
        let src = "func f(_ xs: [String]) {\n    let ys = xs.map { $0 + $0 }\n    print(ys)\n}\n";
        assert_eq!(copies(src), ["2:$0"]);
    }

    #[test]
    fn a_receiver_is_borrowed_during_its_arguments() {
        let src = "func f(_ a: V) -> V {\n    var b = a\n    b = b.combine(b)\n    return b\n}\n";
        assert_eq!(copies(src), ["3:b"]);
    }

    #[test]
    fn a_member_path_moves_part_of_its_root() {
        let src = "func f(_ p: P) {\n    take(p.name)\n    take(p.name)\n}\n";
        assert_eq!(copies(src), ["2:p.name"]);
    }

    #[test]
    fn a_switch_moves_its_subject_only_when_an_arm_binds() {
        // (a `var` binding: the subject is copied as a whole, not matched in place)
        let src = "func f(_ e: E) {\n    switch e {\n    case .a(var x): take(x)\n    default: break\n    }\n    switch e {\n    case .b: break\n    default: break\n    }\n    print(e)\n}\n";
        assert_eq!(copies(src), ["2:e"]);
    }

    #[test]
    fn a_switch_over_a_variable_used_again_matches_it_in_place() {
        // the bindings borrow; a moved one is copied (not the whole subject)
        let src = "func f(_ e: E) {\n    switch e {\n    case .a(let x): take(x)\n    default: break\n    }\n    print(e)\n}\n";
        assert_eq!(copies(src), ["2:borrow e", "3:x!"]);
    }

    #[test]
    fn a_defer_keeps_what_it_reads_alive() {
        let src = "func f(_ s: String) {\n    defer { print(s) }\n    take(s)\n}\n";
        assert_eq!(copies(src), ["3:s"]);
    }

    #[test]
    fn a_catch_body_reads_what_the_do_body_moves() {
        let src = "func f(_ s: String) {\n    do {\n        try g(s)\n    } catch {\n        print(s)\n    }\n}\n";
        assert_eq!(copies(src), ["3:s"]);
    }

    #[test]
    fn top_level_code_and_globals() {
        // `g` is read by a function: a global, not tracked
        let src = "let g = \"x\"\nfunc f() { print(g) }\ntake(g)\ntake(g)\nlet a = \"y\"\ntake(a)\ntake(a)\n";
        assert_eq!(copies(src), ["6:a"]);
    }

    #[test]
    fn a_closure_copies_the_captures_used_after_it() {
        let src = "func f(_ s: String, _ t: String) {\n    let g = { take(s); take(t) }\n    print(s)\n    g()\n}\n";
        let (file, _) = rustyswift_syntax::parse_file(src);
        let caps: Vec<Vec<String>> = analyze(&file, &HashSet::default(), false).capture_copies.into_values().collect();
        assert_eq!(caps, [vec!["s".to_string()]]);
    }

    #[test]
    fn arguments_and_properties_are_marked() {
        let src = "struct S {\n    var name: String\n    func f(_ a: String) {\n        take(name)\n        let b = a\n        print(b)\n    }\n}\n";
        let (file, _) = rustyswift_syntax::parse_file(src);
        let moves = analyze(&file, &HashSet::default(), false).moves;
        let at = |text: &str| moves.iter().find(|m| &src[m.span.lo as usize..m.span.hi as usize] == text).map(|m| (m.field, m.arg));
        assert_eq!(at("name"), Some((true, true)));
        assert_eq!(at("a"), Some((false, false)));
    }

    #[test]
    fn a_force_unwrap_moves_unless_it_is_a_base() {
        let src = "func f(_ o: String?) {\n    print(o!.count)\n    print(o!)\n    print(o)\n}\n";
        assert_eq!(copies(src), ["3:o"]);
    }
}
