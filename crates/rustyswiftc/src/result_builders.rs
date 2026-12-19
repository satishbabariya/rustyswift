//! Result builders (`@resultBuilder`, SE-0289 and SE-0348), as Swift applies them: a syntactic
//! rewrite of a body before type checking.
//!
//! A body the builder applies to — a closure passed for a parameter marked with the builder
//! (`func html(@HTMLBuilder _ content: () -> [Node])`, a trailing closure too), or the body of a
//! function or getter marked with it (`@HTMLBuilder var body: [Node] { … }`, also when the
//! protocol requirement it implements is marked) — becomes ordinary statements that call the
//! builder's static methods:
//!
//! ```swift
//! div {                                   div {
//!     "title"                                 let __rb0 = HTMLBuilder.buildExpression("title")
//!     if show { "a" }                         let __rb1
//!     for x in xs { x }                       if show {
//! }                                               let __rb2 = HTMLBuilder.buildExpression("a")
//!                                                 __rb1 = HTMLBuilder.buildOptional(HTMLBuilder.buildBlock(__rb2))
//!                                             } else { __rb1 = HTMLBuilder.buildOptional(nil) }
//!                                             var __rb3 = []
//!                                             for x in xs {
//!                                                 let __rb4 = HTMLBuilder.buildExpression(x)
//!                                                 __rb3.append(HTMLBuilder.buildBlock(__rb4))
//!                                             }
//!                                             let __rb5 = HTMLBuilder.buildArray(__rb3)
//!                                             return HTMLBuilder.buildBlock(__rb0, __rb1, __rb5)
//!                                         }
//! ```
//!
//! An `if`/`else if`/`else` chain and a `switch` inject each branch into a left-biased balanced
//! tree of `buildEither(first:)`/`buildEither(second:)`, as Swift does; a chain without a final
//! `else` is wrapped in `buildOptional`. `buildExpression` is applied to each expression when the
//! builder has one, `buildPartialBlock(first:)`/`buildPartialBlock(accumulated:next:)` combine a
//! non-empty block when the builder has both (else `buildBlock`), and `buildFinalResult` wraps the
//! outermost result. The variables holding the partial results have no declared type: Rust
//! infers them, as Swift's type checker does.
//!
//! Which closures are builder closures is resolved from the callee's declaration, by name and
//! argument labels (this pass runs before the index exists).

use crate::fx::{HashMap, HashSet};

use rustyswift_syntax::ast::*;
use rustyswift_syntax::{Diagnostic, Span};

use crate::module::Unit;

/// The attribute that declares a result builder type.
pub const RESULT_BUILDER_ATTR: &str = "resultBuilder";

struct BuilderInfo {
    /// the static methods: `buildBlock`, `buildEither(first:)`, … (base names and full names)
    methods: HashSet<String>,
    /// `struct`, `enum`, `class`
    kind: &'static str,
    /// its name's span
    span: Span,
    /// its generic parameters
    generics: Vec<String>,
    /// the parameter type of `buildArray(_:)`, when it names no generic parameter of the method
    array_ty: Option<Type>,
}

impl BuilderInfo {
    fn has(&self, m: &str) -> bool {
        self.methods.contains(m)
    }
    fn partial(&self) -> bool {
        self.has("buildPartialBlock(first:)") && self.has("buildPartialBlock(accumulated:next:)")
    }
}

#[derive(Clone)]
struct PInfo {
    label: Option<String>,
    defaulted: bool,
    variadic: bool,
    func: bool,
    builder: Option<Type>,
}

#[derive(Clone)]
struct Callable {
    params: Vec<PInfo>,
    /// the generic parameters in scope of the declaration (its own and its type's)
    generics: Vec<String>,
}

#[derive(Default)]
struct Tables {
    builders: HashMap<String, BuilderInfo>,
    /// free functions and methods by base name
    funcs: HashMap<String, Vec<Callable>>,
    /// initializers by type name
    inits: HashMap<String, Vec<Callable>>,
    /// protocol → its requirements marked with a builder (member name → builder)
    requirements: HashMap<String, Vec<(String, Type)>>,
    /// protocol → the protocols it refines
    refines: HashMap<String, Vec<String>>,
    /// type → the protocols its extensions add
    ext_conformances: HashMap<String, Vec<String>>,
    /// every declared type's name and kind (`struct`, …)
    types: HashMap<String, &'static str>,
}

fn last_name(t: &Type) -> Option<String> {
    match &t.kind {
        TypeKind::Path(segs) => segs.last().map(|s| s.name.name.clone()),
        _ => None,
    }
}

fn attr_type(a: &Attribute) -> Type {
    let segs = a
        .path
        .iter()
        .enumerate()
        .map(|(i, n)| PathSegment { name: n.clone(), generic_args: if i + 1 == a.path.len() { a.generic_args.clone() } else { vec![] } })
        .collect();
    Type { kind: TypeKind::Path(segs), span: a.span }
}

fn members_of(it: &Item) -> Option<&Vec<Item>> {
    match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => Some(&s.members),
        ItemKind::Enum(e) => Some(&e.members),
        ItemKind::Protocol(p) => Some(&p.members),
        ItemKind::Extension(x) => Some(&x.members),
        _ => None,
    }
}

fn type_generics(it: &Item) -> Vec<String> {
    match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => s.generics.params.iter().map(|p| p.name.name.clone()).collect(),
        ItemKind::Enum(e) => e.generics.params.iter().map(|p| p.name.name.clone()).collect(),
        _ => vec![],
    }
}

fn type_name(it: &Item) -> Option<String> {
    match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => Some(s.name.name.clone()),
        ItemKind::Enum(e) => Some(e.name.name.clone()),
        ItemKind::Protocol(p) => Some(p.name.name.clone()),
        ItemKind::Extension(x) => last_name(&x.ty),
        _ => None,
    }
}

fn callable(params: &[Param], generics: &Generics, outer: &[String]) -> Callable {
    let mut g: Vec<String> = outer.to_vec();
    g.extend(generics.params.iter().map(|p| p.name.name.clone()));
    let params = params
        .iter()
        .map(|p| PInfo {
            label: p.label.as_ref().map(|l| l.name.clone()),
            defaulted: p.default.is_some(),
            variadic: p.variadic,
            func: is_fn_type(&p.ty),
            builder: p.builder.clone(),
        })
        .collect();
    Callable { params, generics: g }
}

fn is_fn_type(t: &Type) -> bool {
    match &t.kind {
        TypeKind::Function { .. } => true,
        TypeKind::Optional(t) => is_fn_type(t),
        _ => false,
    }
}

fn method_key(f: &FuncDecl) -> String {
    let labels: String = f.params.iter().map(|p| format!("{}:", p.label.as_ref().map_or("_", |l| l.name.as_str()))).collect();
    format!("{}({labels})", f.name.name)
}

impl Tables {
    fn collect(&mut self, items: &[Item], outer: &[String]) {
        for it in items {
            match &it.kind {
                ItemKind::Func(f) => {
                    self.funcs.entry(f.name.name.clone()).or_default().push(callable(&f.params, &f.generics, outer));
                }
                ItemKind::Protocol(p) => {
                    self.refines.insert(p.name.name.clone(), p.inherits.iter().filter_map(last_name).collect());
                }
                ItemKind::Extension(x) => {
                    if let Some(n) = last_name(&x.ty) {
                        self.ext_conformances.entry(n).or_default().extend(x.inherits.iter().filter_map(last_name));
                    }
                }
                _ => {}
            }
            match &it.kind {
                ItemKind::Struct(s) => _ = self.types.insert(s.name.name.clone(), "struct"),
                ItemKind::Class(s) => _ = self.types.insert(s.name.name.clone(), "class"),
                ItemKind::Enum(e) => _ = self.types.insert(e.name.name.clone(), "enum"),
                ItemKind::Protocol(p) => _ = self.types.insert(p.name.name.clone(), "protocol"),
                _ => {}
            }
            let Some(members) = members_of(it) else { continue };
            let mut g = outer.to_vec();
            g.extend(type_generics(it));
            let owner = type_name(it);
            if it.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == RESULT_BUILDER_ATTR)
                && let Some(n) = &owner
            {
                let mut methods = HashSet::default();
                let mut array_ty = None;
                for m in members {
                    if let ItemKind::Func(f) = &m.kind
                        && m.mods.is_static
                    {
                        methods.insert(f.name.name.clone());
                        methods.insert(method_key(f));
                        if f.name.name == "buildArray"
                            && let [p] = f.params.as_slice()
                            && !mentions(&p.ty, &f.generics.params.iter().map(|g| g.name.name.clone()).collect::<Vec<_>>())
                        {
                            array_ty = Some(p.ty.clone());
                        }
                    }
                }
                let (kind, span) = match &it.kind {
                    ItemKind::Enum(e) => ("enum", e.name.span),
                    ItemKind::Class(c) => ("class", c.name.span),
                    ItemKind::Struct(s) => ("struct", s.name.span),
                    _ => ("extension", it.span),
                };
                self.builders.insert(n.clone(), BuilderInfo { methods, kind, span, generics: type_generics(it), array_ty });
            }
            for m in members {
                match &m.kind {
                    ItemKind::Init(i) => {
                        if let Some(n) = &owner {
                            self.inits.entry(n.clone()).or_default().push(callable(&i.params, &i.generics, &g));
                        }
                    }
                    ItemKind::Func(f) => {
                        self.funcs.entry(f.name.name.clone()).or_default().push(callable(&f.params, &f.generics, &g));
                    }
                    _ => {}
                }
                if let ItemKind::Protocol(p) = &it.kind
                    && let Some(b) = m.attrs.iter().find(|a| a.path.len() == 1 && a.name.name != RESULT_BUILDER_ATTR && a.name.name.starts_with(char::is_uppercase))
                    && let Some(name) = member_name(m)
                {
                    self.requirements.entry(p.name.name.clone()).or_default().push((name, attr_type(b)));
                }
            }
            if !matches!(it.kind, ItemKind::Protocol(_)) {
                self.collect(members, &g);
            }
        }
    }

    /// The builder requirements a type conforming to `protos` implements.
    fn inherited(&self, protos: &[String]) -> Vec<(String, Type)> {
        let mut seen: Vec<String> = vec![];
        let mut todo: Vec<String> = protos.to_vec();
        let mut out = vec![];
        while let Some(p) = todo.pop() {
            if seen.contains(&p) {
                continue;
            }
            seen.push(p.clone());
            if let Some(rs) = self.requirements.get(&p) {
                out.extend(rs.iter().cloned());
            }
            if let Some(parents) = self.refines.get(&p) {
                todo.extend(parents.iter().cloned());
            }
        }
        out
    }
}

fn member_name(m: &Item) -> Option<String> {
    match &m.kind {
        ItemKind::Func(f) => Some(f.name.name.clone()),
        ItemKind::Var(v) => match &v.pattern.kind {
            PatternKind::Ident(id) => Some(id.name.clone()),
            PatternKind::Typed(p, _) => match &p.kind {
                PatternKind::Ident(id) => Some(id.name.clone()),
                _ => None,
            },
            _ => None,
        },
        _ => None,
    }
}

/// Apply the result builders of every unit (and check the libraries' builder declarations).
pub fn desugar(units: &mut [Unit], externals: &mut [Unit]) -> Vec<Diagnostic> {
    let mut t = Tables::default();
    for u in units.iter().chain(externals.iter()) {
        t.collect(&u.file.items, &[]);
    }
    let mut diags = vec![];
    // a builder needs a way to combine a block
    for u in units.iter() {
        check_builders(&u.file.items, &t, &mut diags);
    }
    let mut rw = Rewriter { t: &t, counter: 0, diags: &mut diags, inherited: vec![], spans: HashSet::default() };
    for u in units.iter_mut() {
        for it in &mut u.file.items {
            rw.item(it);
        }
    }
    // a library's builder attributes on its declarations: only their signatures are read
    for u in externals.iter_mut() {
        strip_builder_attrs(&mut u.file.items, &t);
    }
    diags
}

fn check_builders(items: &[Item], t: &Tables, diags: &mut Vec<Diagnostic>) {
    for it in items {
        if let Some(members) = members_of(it) {
            if let Some(n) = type_name(it)
                && it.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == RESULT_BUILDER_ATTR)
                && let Some(b) = t.builders.get(&n)
                && !b.has("buildBlock")
                && !b.partial()
            {
                diags.push(Diagnostic::error(
                    b.span,
                    "result builder must provide at least one static 'buildBlock' method, or both 'buildPartialBlock(first:)' and 'buildPartialBlock(accumulated:next:)'",
                ));
            }
            check_builders(members, t, diags);
        }
    }
}

fn strip_builder_attrs(items: &mut [Item], t: &Tables) {
    for it in items {
        it.attrs.retain(|a| !(a.path.len() == 1 && t.builders.contains_key(&a.name.name)));
        match &mut it.kind {
            ItemKind::Struct(s) | ItemKind::Class(s) => strip_builder_attrs(&mut s.members, t),
            ItemKind::Enum(e) => strip_builder_attrs(&mut e.members, t),
            ItemKind::Protocol(p) => strip_builder_attrs(&mut p.members, t),
            ItemKind::Extension(x) => strip_builder_attrs(&mut x.members, t),
            _ => {}
        }
    }
}

struct Rewriter<'a> {
    t: &'a Tables,
    counter: u32,
    diags: &'a mut Vec<Diagnostic>,
    /// the builder requirements the members of the type being walked implement
    inherited: Vec<Vec<(String, Type)>>,
    /// the offsets of the empty spans given to the names this pass made
    spans: HashSet<u32>,
}

/// A builder applied to one body.
struct Applied<'a> {
    ty: Type,
    name: String,
    info: &'a BuilderInfo,
}

/// A reason a body cannot be transformed (reported once per body).
struct Unsupported(Box<Diagnostic>);

fn mk(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

fn ident(n: &str, span: Span) -> Expr {
    mk(ExprKind::Ident(Ident { name: n.into(), span }, vec![]), span)
}

fn stmt_expr(e: Expr) -> Stmt {
    let span = e.span;
    Stmt { kind: StmtKind::Expr(e), span }
}

fn let_stmt(name: &str, is_let: bool, init: Option<Expr>, span: Span) -> Stmt {
    let v = VarDecl {
        is_let,
        pattern: Pattern { kind: PatternKind::Ident(Ident { name: name.into(), span }), span },
        ty: None,
        init,
        getter: None,
        setter: None,
        will_set: None,
        did_set: None,
        settable: false,
    };
    let item = Item { attrs: vec![], vis: Visibility::Default, mods: Modifiers::default(), kind: ItemKind::Var(v), span };
    Stmt { kind: StmtKind::Item(Box::new(item)), span }
}

fn assign(name: &str, at: Span, value: Expr) -> Stmt {
    let span = value.span;
    stmt_expr(mk(ExprKind::Assign(AssignOp::Assign, Box::new(ident(name, at)), Box::new(value)), span))
}

/// The path of payload `i` of `n` in Swift's left-biased balanced tree of `buildEither`s, from the
/// outermost call: `true` is `second:`.
fn either_path(mut i: usize, mut n: usize) -> Vec<bool> {
    let mut path = vec![];
    while n > 1 {
        let mut left = 1;
        while left * 2 < n {
            left *= 2;
        }
        if i < left {
            path.push(false);
            n = left;
        } else {
            path.push(true);
            i -= left;
            n -= left;
        }
    }
    path
}

/// Does the body (not counting nested closures and declarations) contain a `return`?
fn has_return(stmts: &[Stmt]) -> bool {
    stmts.iter().any(|s| match &s.kind {
        StmtKind::Return(_) => true,
        StmtKind::Expr(e) => expr_has_return(e),
        StmtKind::Guard { else_block, .. } => has_return(&else_block.stmts),
        StmtKind::While { body, .. } | StmtKind::Repeat { body, .. } | StmtKind::For { body, .. } | StmtKind::Defer(body) => has_return(&body.stmts),
        StmtKind::Do { body, catches } => has_return(&body.stmts) || catches.iter().any(|c| has_return(&c.body.stmts)),
        StmtKind::Labeled(_, s) => has_return(std::slice::from_ref(s)),
        _ => false,
    })
}

fn expr_has_return(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::If(i) => {
            has_return(&i.then_block.stmts)
                || match &i.else_branch {
                    Some(ElseBranch::If(e)) => expr_has_return(e),
                    Some(ElseBranch::Block(b)) => has_return(&b.stmts),
                    None => false,
                }
        }
        ExprKind::Switch(s) => s.cases.iter().any(|c| has_return(&c.body)),
        _ => false,
    }
}

impl<'a> Rewriter<'a> {
    /// An empty span at or after `at` that no other name this pass made has: the liveness
    /// analysis and the lowering tell uses apart by their spans.
    fn syn(&mut self, at: Span) -> Span {
        let mut lo = at.lo;
        while !self.spans.insert(lo) {
            lo += 1;
        }
        Span::new(lo, lo)
    }

    fn fresh(&mut self) -> String {
        let n = format!("__rb{}", self.counter);
        self.counter += 1;
        n
    }

    /// The builder an attribute list names, if any (removed from the list).
    fn take_builder_attr(&mut self, attrs: &mut Vec<Attribute>) -> Option<Type> {
        let i = attrs.iter().position(|a| a.path.len() == 1 && self.t.builders.contains_key(&a.name.name))?;
        Some(attr_type(&attrs.remove(i)))
    }

    fn applied(&self, ty: &Type) -> Option<Applied<'a>> {
        let name = last_name(ty)?;
        let t: &'a Tables = self.t;
        let info = t.builders.get(&name)?;
        Some(Applied { ty: ty.clone(), name, info })
    }

    fn check_param_builders(&mut self, params: &[Param]) {
        for p in params {
            if let Some(b) = &p.builder
                && last_name(b).is_none_or(|n| !self.t.builders.contains_key(&n))
            {
                let shown = last_name(b).unwrap_or_default();
                let d = match self.t.types.get(&shown) {
                    Some(kind) => Diagnostic::error(b.span, format!("{kind} '{shown}' cannot be used as an attribute")),
                    None => Diagnostic::error(b.span, format!("unknown attribute '{shown}'")),
                };
                self.diags.push(d.with_note("an attribute before a parameter's name names a result builder (a type marked `@resultBuilder`)"));
            }
        }
    }

    fn item(&mut self, it: &mut Item) {
        let explicit = self.take_builder_attr(&mut it.attrs);
        // a member implementing a protocol requirement marked with a builder inherits it
        let inherited = || -> Option<Type> {
            let name = member_name(it)?;
            self.inherited.last()?.iter().find(|(n, _)| *n == name).map(|(_, t)| t.clone())
        };
        let builder = explicit.clone().or_else(inherited);
        match &mut it.kind {
            ItemKind::Func(f) => {
                self.check_param_builders(&f.params);
                for p in &mut f.params {
                    if let Some(d) = &mut p.default {
                        self.expr(d);
                    }
                }
                if let Some(b) = &mut f.body {
                    self.block(b);
                    if let Some(bt) = &builder {
                        self.apply_to_body(bt, b, explicit.is_some(), true);
                    }
                }
            }
            ItemKind::Init(f) => {
                self.check_param_builders(&f.params);
                if let Some(b) = &mut f.body {
                    self.block(b);
                }
            }
            ItemKind::Subscript(s) => {
                if let Some(b) = &mut s.getter {
                    self.block(b);
                }
                if let Some(a) = &mut s.setter {
                    self.block(&mut a.body);
                }
            }
            ItemKind::Var(v) => {
                if let Some(e) = &mut v.init {
                    self.expr(e);
                }
                if let Some(b) = &mut v.getter {
                    self.block(b);
                    if let Some(bt) = &builder {
                        self.apply_to_body(bt, b, explicit.is_some(), true);
                    }
                }
                for a in [&mut v.setter, &mut v.will_set, &mut v.did_set].into_iter().flatten() {
                    self.block(&mut a.body);
                }
            }
            ItemKind::Struct(_) | ItemKind::Class(_) | ItemKind::Enum(_) | ItemKind::Extension(_) => {
                let mut protos: Vec<String> = match &it.kind {
                    ItemKind::Struct(s) | ItemKind::Class(s) => s.inherits.iter().filter_map(last_name).collect(),
                    ItemKind::Enum(e) => e.inherits.iter().filter_map(last_name).collect(),
                    ItemKind::Extension(x) => x.inherits.iter().filter_map(last_name).collect(),
                    _ => vec![],
                };
                if let Some(n) = type_name(it) {
                    protos.extend(self.t.ext_conformances.get(&n).into_iter().flatten().cloned());
                }
                let inh = self.t.inherited(&protos);
                self.inherited.push(inh);
                match &mut it.kind {
                    ItemKind::Struct(s) | ItemKind::Class(s) => s.members.iter_mut().for_each(|m| self.item(m)),
                    ItemKind::Enum(e) => {
                        for c in &mut e.cases {
                            if let Some(v) = &mut c.raw_value {
                                self.expr(v);
                            }
                        }
                        e.members.iter_mut().for_each(|m| self.item(m));
                    }
                    ItemKind::Extension(x) => x.members.iter_mut().for_each(|m| self.item(m)),
                    _ => {}
                }
                self.inherited.pop();
            }
            ItemKind::Protocol(p) => {
                self.inherited.push(vec![]);
                for m in &mut p.members {
                    self.item(m);
                }
                self.inherited.pop();
            }
            ItemKind::Stmt(s) => self.stmt(s),
            ItemKind::Deinit(b) => self.block(b),
            ItemKind::Import(_) | ItemKind::TypeAlias(_) | ItemKind::AssociatedType(_) => {}
        }
    }

    fn block(&mut self, b: &mut Block) {
        for s in &mut b.stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, s: &mut Stmt) {
        match &mut s.kind {
            StmtKind::Item(it) => self.item(it),
            StmtKind::Expr(e) | StmtKind::Throw(e) => self.expr(e),
            StmtKind::Return(e) => {
                if let Some(e) = e {
                    self.expr(e);
                }
            }
            StmtKind::Break(_) | StmtKind::Continue(_) | StmtKind::Fallthrough => {}
            StmtKind::Guard { conds, else_block } => {
                self.conds(conds);
                self.block(else_block);
            }
            StmtKind::While { conds, body, .. } => {
                self.conds(conds);
                self.block(body);
            }
            StmtKind::Repeat { body, cond, .. } => {
                self.block(body);
                self.expr(cond);
            }
            StmtKind::For { seq, where_clause, body, .. } => {
                self.expr(seq);
                if let Some(w) = where_clause {
                    self.expr(w);
                }
                self.block(body);
            }
            StmtKind::Do { body, catches } => {
                self.block(body);
                for c in catches {
                    if let Some(w) = &mut c.where_clause {
                        self.expr(w);
                    }
                    self.block(&mut c.body);
                }
            }
            StmtKind::Defer(b) => self.block(b),
            StmtKind::Labeled(_, s) => self.stmt(s),
        }
    }

    fn conds(&mut self, cs: &mut [Condition]) {
        for c in cs {
            match c {
                Condition::Expr(e) => self.expr(e),
                Condition::OptionalBinding { init, .. } => {
                    if let Some(e) = init {
                        self.expr(e);
                    }
                }
                Condition::Case { init, .. } => self.expr(init),
            }
        }
    }

    fn expr(&mut self, e: &mut Expr) {
        match &mut e.kind {
            ExprKind::Call(callee, args) => {
                self.expr(callee);
                for a in args.iter_mut() {
                    self.expr(&mut a.value);
                }
                self.builder_args(callee, args);
            }
            ExprKind::Member(b, _) | ExprKind::Specialize(b, _) => self.expr(b),
            ExprKind::Subscript(b, args) => {
                self.expr(b);
                for a in args {
                    self.expr(&mut a.value);
                }
            }
            ExprKind::ForceUnwrap(x)
            | ExprKind::OptionalChain(x)
            | ExprKind::Unary(_, x)
            | ExprKind::Cast(x, _, _)
            | ExprKind::InOut(x)
            | ExprKind::Try(_, x)
            | ExprKind::Await(x)
            | ExprKind::Ownership(_, x)
            | ExprKind::Paren(x) => self.expr(x),
            ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => {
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
                    self.expr(&mut a.value);
                }
            }
            ExprKind::Array(xs) => xs.iter_mut().for_each(|x| self.expr(x)),
            ExprKind::Dictionary(kv) => {
                for (k, v) in kv {
                    self.expr(k);
                    self.expr(v);
                }
            }
            ExprKind::Closure(c) => self.block(&mut c.body),
            ExprKind::If(i) => self.if_expr(i),
            ExprKind::Switch(s) => {
                self.expr(&mut s.subject);
                for c in &mut s.cases {
                    for it in &mut c.items {
                        if let Some(w) = &mut it.where_clause {
                            self.expr(w);
                        }
                    }
                    for st in &mut c.body {
                        self.stmt(st);
                    }
                }
            }
            ExprKind::Range(a, b, _) => {
                if let Some(a) = a {
                    self.expr(a);
                }
                if let Some(b) = b {
                    self.expr(b);
                }
            }
            ExprKind::Str(parts) => {
                for p in parts {
                    if let StrPart::Interp(x) = p {
                        self.expr(x);
                    }
                }
            }
            _ => {}
        }
    }

    fn if_expr(&mut self, i: &mut IfExpr) {
        self.conds(&mut i.conds);
        self.block(&mut i.then_block);
        match &mut i.else_branch {
            Some(ElseBranch::If(e)) => self.expr(e),
            Some(ElseBranch::Block(b)) => self.block(b),
            None => {}
        }
    }

    /// The callee's declarations a call may resolve to.
    fn candidates(&self, callee: &Expr) -> Vec<Callable> {
        let mut out = vec![];
        match &callee.kind {
            ExprKind::Ident(id, _) => {
                out.extend(self.t.funcs.get(&id.name).into_iter().flatten().cloned());
                out.extend(self.t.inits.get(&id.name).into_iter().flatten().cloned());
            }
            ExprKind::Member(base, name) => {
                if name.name == "init" {
                    if let ExprKind::Ident(t, _) = &base.kind {
                        out.extend(self.t.inits.get(&t.name).into_iter().flatten().cloned());
                    }
                } else {
                    out.extend(self.t.funcs.get(&name.name).into_iter().flatten().cloned());
                }
            }
            ExprKind::ImplicitMember(name) => out.extend(self.t.funcs.get(&name.name).into_iter().flatten().cloned()),
            ExprKind::Specialize(base, _) => return self.candidates(base),
            _ => {}
        }
        out
    }

    /// Closure arguments for builder parameters get the builder's transform.
    fn builder_args(&mut self, callee: &Expr, args: &mut [Arg]) {
        if self.t.builders.is_empty() || !args.iter().any(|a| matches!(a.value.kind, ExprKind::Closure(_))) {
            return;
        }
        let cands = self.candidates(callee);
        if cands.iter().all(|c| c.params.iter().all(|p| p.builder.is_none())) {
            return;
        }
        // for each argument: the builder its parameter has, in every matching declaration
        // (`None`: no declaration matched yet; `Some(None)`: no builder, or they disagree)
        type Picked = Option<Option<(Type, Vec<String>)>>;
        let mut picked: Vec<Picked> = vec![None; args.len()];
        for c in &cands {
            let Some(map) = match_args(&c.params, args) else { continue };
            for (ai, pi) in map.into_iter().enumerate() {
                let b = c.params[pi].builder.clone().map(|b| (b, c.generics.clone()));
                picked[ai] = match &picked[ai] {
                    None => Some(b),
                    Some(prev) if prev.as_ref().map(|p| format!("{:?}", p.0.kind)) == b.as_ref().map(|p| format!("{:?}", p.0.kind)) => Some(prev.clone()),
                    // the declarations disagree: no transform
                    Some(_) => Some(None),
                };
            }
        }
        for (a, p) in args.iter_mut().zip(picked) {
            let Some(Some((bt, generics))) = p else { continue };
            let ExprKind::Closure(c) = &mut a.value.kind else { continue };
            // `@ArrayBuilder<T>` with the callee's own `T`: the arguments are inferred
            let bt = drop_generic_args(bt, &generics);
            let span = c.body.span;
            let mut body = std::mem::replace(&mut c.body, Block { stmts: vec![], span });
            self.apply_to_body(&bt, &mut body, false, false);
            c.body = body;
        }
    }

    /// Transform a body for builder `bt` (unless an explicit `return` disables it: with a
    /// warning when the declaration is marked explicitly, as in Swift).
    fn apply_to_body(&mut self, bt: &Type, body: &mut Block, explicit: bool, is_decl: bool) {
        let Some(ap) = self.applied(bt) else { return };
        if has_return(&body.stmts) {
            if explicit && is_decl {
                let sp = first_return(&body.stmts).unwrap_or(body.span);
                self.diags.push(
                    Diagnostic::warning(sp, format!("application of result builder '{}' disabled by explicit 'return' statement", ap.name))
                        .with_note("remove 'return' statements to apply the result builder"),
                );
            }
            return;
        }
        let stmts = std::mem::take(&mut body.stmts);
        match self.stmts(&ap, &stmts) {
            Ok((mut out, comps)) => {
                let end = body.span.shrink_to_hi();
                let mut result = self.combine(&ap, comps, end);
                if ap.info.has("buildFinalResult") {
                    result = self.call(&ap, "buildFinalResult", vec![(None, result)], end);
                }
                out.push(Stmt { kind: StmtKind::Return(Some(result)), span: end });
                body.stmts = out;
            }
            Err(Unsupported(d)) => {
                self.diags.push(*d);
                body.stmts = stmts;
            }
        }
    }

    fn builder_expr(&self, ap: &Applied, span: Span) -> Expr {
        let TypeKind::Path(segs) = &ap.ty.kind else { return ident(&ap.name, span) };
        let mut e: Option<Expr> = None;
        for (i, s) in segs.iter().enumerate() {
            let id = Ident { name: s.name.name.clone(), span };
            let last = i + 1 == segs.len();
            e = Some(match e {
                None => mk(ExprKind::Ident(id, s.generic_args.clone()), span),
                Some(b) => {
                    let m = mk(ExprKind::Member(Box::new(b), id), span);
                    if last && !s.generic_args.is_empty() { mk(ExprKind::Specialize(Box::new(m), s.generic_args.clone()), span) } else { m }
                }
            });
        }
        e.unwrap_or_else(|| ident(&ap.name, span))
    }

    /// `B.method(label: arg, …)`
    fn call(&self, ap: &Applied, method: &str, args: Vec<(Option<&str>, Expr)>, span: Span) -> Expr {
        let callee = mk(ExprKind::Member(Box::new(self.builder_expr(ap, span.shrink_to_lo())), Ident { name: method.into(), span: span.shrink_to_lo() }), span.shrink_to_lo());
        let args = args
            .into_iter()
            .map(|(l, value)| Arg { label: l.map(|l| Ident { name: l.into(), span: value.span.shrink_to_lo() }), span: value.span, value })
            .collect();
        mk(ExprKind::Call(Box::new(callee), args), span)
    }

    /// The block's partial results combined: `buildPartialBlock`, or `buildBlock`.
    fn combine(&self, ap: &Applied, comps: Vec<Expr>, span: Span) -> Expr {
        if !comps.is_empty() && ap.info.partial() {
            let mut it = comps.into_iter();
            let first = it.next().unwrap();
            let mut acc = self.call(ap, "buildPartialBlock", vec![(Some("first"), first)], span);
            for c in it {
                acc = self.call(ap, "buildPartialBlock", vec![(Some("accumulated"), acc), (Some("next"), c)], span);
            }
            return acc;
        }
        self.call(ap, "buildBlock", comps.into_iter().map(|c| (None, c)).collect(), span)
    }

    /// Swift's error for a statement the builder cannot transform, with the methods that would
    /// add support for it (`add 'buildOptional(_:)' to the result builder 'B' to add support for …`).
    fn control_flow(&self, ap: &Applied, span: Span, add: Option<(&str, &str)>) -> Unsupported {
        let mut d = Diagnostic::error(span, format!("closure containing control flow statement cannot be used with result builder '{}'", ap.name));
        if let Some((methods, what)) = add {
            d = d.with_note(format!("add {methods} to the result builder '{}' to add support for {what}", ap.name));
        }
        Unsupported(Box::new(self.declared_here(ap, d)))
    }

    fn declared_here(&self, ap: &Applied, d: Diagnostic) -> Diagnostic {
        d.with_label(ap.info.span, format!("{} '{}' declared here", ap.info.kind, ap.name))
    }

    /// A block's statements, transformed: the statements and the partial results' variables.
    fn stmts(&mut self, ap: &Applied, stmts: &[Stmt]) -> Result<(Vec<Stmt>, Vec<Expr>), Unsupported> {
        let mut out = vec![];
        let mut comps = vec![];
        for s in stmts {
            let sp = s.span;
            match &s.kind {
                StmtKind::Item(it) => match &it.kind {
                    ItemKind::Var(v) if v.getter.is_none() && v.setter.is_none() => out.push(s.clone()),
                    _ => {
                        let d = Diagnostic::error(sp, format!("closure containing a declaration cannot be used with result builder '{}'", ap.name));
                        return Err(Unsupported(Box::new(self.declared_here(ap, d))));
                    }
                },
                StmtKind::Throw(_) => out.push(s.clone()),
                StmtKind::Expr(e) => match &e.kind {
                    ExprKind::If(i) => {
                        let v = self.if_chain(ap, i, sp, &mut out)?;
                        comps.push(v);
                    }
                    ExprKind::Switch(sw) => {
                        let v = self.switch(ap, sw, sp, &mut out)?;
                        comps.push(v);
                    }
                    _ => {
                        let v = self.fresh();
                        let value = self.expression(ap, e.clone());
                        out.push(let_stmt(&v, true, Some(value), self.syn(sp)));
                        comps.push(ident(&v, self.syn(sp)));
                    }
                },
                StmtKind::For { label: None, is_case, is_await, pattern, seq, where_clause, body } => {
                    if !ap.info.has("buildArray") {
                        return Err(self.control_flow(ap, sp, Some(("'buildArray(_:)'", "'for'..'in' loops"))));
                    }
                    let arr = self.fresh();
                    let at = self.syn(sp);
                    let mut decl = let_stmt(&arr, false, Some(mk(ExprKind::Array(vec![]), sp.shrink_to_lo())), at);
                    // `var __rb3: [[Node]] = []`: the type `buildArray` takes, when it is known
                    if let StmtKind::Item(it) = &mut decl.kind
                        && let ItemKind::Var(v) = &mut it.kind
                    {
                        v.ty = self.array_type(ap);
                    }
                    out.push(decl);
                    let (mut inner, ic) = self.stmts(ap, &body.stmts)?;
                    let end = body.span.shrink_to_hi();
                    let blk = self.combine(ap, ic, end);
                    let append = mk(ExprKind::Member(Box::new(ident(&arr, self.syn(end))), Ident { name: "append".into(), span: end }), end);
                    inner.push(stmt_expr(mk(ExprKind::Call(Box::new(append), vec![Arg { label: None, span: end, value: blk }]), end)));
                    out.push(Stmt {
                        kind: StmtKind::For {
                            label: None,
                            is_case: *is_case,
                            is_await: *is_await,
                            pattern: pattern.clone(),
                            seq: seq.clone(),
                            where_clause: where_clause.clone(),
                            body: Block { stmts: inner, span: body.span },
                        },
                        span: sp,
                    });
                    let v = self.fresh();
                    let arg = ident(&arr, self.syn(end));
                    let value = self.call(ap, "buildArray", vec![(None, arg)], end);
                    out.push(let_stmt(&v, true, Some(value), self.syn(end)));
                    comps.push(ident(&v, self.syn(sp)));
                }
                StmtKind::Do { body, catches } if catches.is_empty() => {
                    let v = self.fresh();
                    out.push(let_stmt(&v, true, None, self.syn(sp)));
                    let (mut inner, ic) = self.stmts(ap, &body.stmts)?;
                    let end = body.span.shrink_to_hi();
                    let at = self.syn(end);
                    inner.push(assign(&v, at, self.combine(ap, ic, end)));
                    out.push(Stmt { kind: StmtKind::Do { body: Block { stmts: inner, span: body.span }, catches: vec![] }, span: sp });
                    comps.push(ident(&v, self.syn(sp)));
                }
                _ => return Err(self.control_flow(ap, sp, None)),
            }
        }
        Ok((out, comps))
    }

    /// The type of `buildArray`'s parameter, with the builder's generic arguments put in.
    fn array_type(&self, ap: &Applied) -> Option<Type> {
        let t = ap.info.array_ty.as_ref()?;
        let args = match &ap.ty.kind {
            TypeKind::Path(segs) => segs.last().map(|s| s.generic_args.clone()).unwrap_or_default(),
            _ => vec![],
        };
        if args.len() != ap.info.generics.len() {
            return (!mentions(t, &ap.info.generics)).then(|| t.clone());
        }
        let map: HashMap<String, Type> = ap.info.generics.iter().cloned().zip(args).collect();
        Some(subst(t, &map))
    }

    /// `B.buildExpression(e)` (or `e`); `try`/`await` stay outermost.
    fn expression(&self, ap: &Applied, e: Expr) -> Expr {
        if !ap.info.has("buildExpression") {
            return e;
        }
        match e.kind {
            ExprKind::Try(k, inner) => {
                let span = e.span;
                mk(ExprKind::Try(k, Box::new(self.expression(ap, *inner))), span)
            }
            ExprKind::Await(inner) => {
                let span = e.span;
                mk(ExprKind::Await(Box::new(self.expression(ap, *inner))), span)
            }
            _ => {
                let span = e.span;
                self.call(ap, "buildExpression", vec![(None, e)], span)
            }
        }
    }

    /// Wrap a branch's block in its path of `buildEither`s (and `buildOptional`).
    fn inject(&self, ap: &Applied, mut e: Expr, i: usize, n: usize, optional: bool, span: Span) -> Expr {
        for second in either_path(i, n).into_iter().rev() {
            e = self.call(ap, "buildEither", vec![(Some(if second { "second" } else { "first" }), e)], span);
        }
        if optional {
            e = self.call(ap, "buildOptional", vec![(None, e)], span);
        }
        e
    }

    fn if_chain(&mut self, ap: &Applied, i: &IfExpr, sp: Span, out: &mut Vec<Stmt>) -> Result<Expr, Unsupported> {
        // the chain's branches and its final `else`
        let mut branches: Vec<&IfExpr> = vec![i];
        let mut last_else = None;
        let mut cur = i;
        loop {
            match &cur.else_branch {
                Some(ElseBranch::If(e)) => match &e.kind {
                    ExprKind::If(next) => {
                        branches.push(next);
                        cur = next;
                    }
                    _ => break,
                },
                Some(ElseBranch::Block(b)) => {
                    last_else = Some(b);
                    break;
                }
                None => break,
            }
        }
        let optional = last_else.is_none();
        let n = branches.len() + usize::from(!optional);
        if optional && !ap.info.has("buildOptional") {
            return Err(self.control_flow(ap, sp, Some(("'buildOptional(_:)'", "'if' statements without an 'else'"))));
        }
        if n > 1 && !(ap.info.has("buildEither(first:)") && ap.info.has("buildEither(second:)")) {
            return Err(self.control_flow(ap, sp, Some(("'buildEither(first:)' and 'buildEither(second:)'", "'if'-'else' and 'switch'"))));
        }
        let v = self.fresh();
        out.push(let_stmt(&v, true, None, self.syn(sp)));
        let mut blocks: Vec<Block> = vec![];
        for (k, b) in branches.iter().map(|b| &b.then_block).chain(last_else).enumerate() {
            let (mut inner, ic) = self.stmts(ap, &b.stmts)?;
            let end = b.span.shrink_to_hi();
            let value = self.combine(ap, ic, end);
            let at = self.syn(end);
            inner.push(assign(&v, at, self.inject(ap, value, k, n, optional, end)));
            blocks.push(Block { stmts: inner, span: b.span });
        }
        let mut else_branch = if optional {
            let span = sp.shrink_to_hi();
            let none = self.call(ap, "buildOptional", vec![(None, mk(ExprKind::Nil, span))], span);
            let at = self.syn(span);
            Some(ElseBranch::Block(Block { stmts: vec![assign(&v, at, none)], span }))
        } else {
            blocks.pop().map(ElseBranch::Block)
        };
        let mut chain = None;
        for (b, blk) in branches.iter().zip(blocks).rev() {
            let e = IfExpr { conds: b.conds.clone(), then_block: blk, else_branch: else_branch.take() };
            let ex = mk(ExprKind::If(Box::new(e)), b.then_block.span);
            else_branch = Some(ElseBranch::If(Box::new(ex.clone())));
            chain = Some(ex);
        }
        let mut chain = chain.expect("an if has a branch");
        chain.span = sp;
        out.push(stmt_expr(chain));
        Ok(ident(&v, self.syn(sp)))
    }

    fn switch(&mut self, ap: &Applied, s: &SwitchExpr, sp: Span, out: &mut Vec<Stmt>) -> Result<Expr, Unsupported> {
        let n = s.cases.len();
        if n > 1 && !(ap.info.has("buildEither(first:)") && ap.info.has("buildEither(second:)")) {
            return Err(self.control_flow(ap, sp, Some(("'buildEither(first:)' and 'buildEither(second:)'", "'if'-'else' and 'switch'"))));
        }
        let v = self.fresh();
        out.push(let_stmt(&v, true, None, self.syn(sp)));
        let mut cases = vec![];
        for (k, c) in s.cases.iter().enumerate() {
            let (mut inner, ic) = self.stmts(ap, &c.body)?;
            let end = c.body.last().map_or(c.span, |s| s.span).shrink_to_hi();
            let value = self.combine(ap, ic, end);
            let at = self.syn(end);
            inner.push(assign(&v, at, self.inject(ap, value, k, n, false, end)));
            cases.push(SwitchCase { items: c.items.clone(), body: inner, span: c.span });
        }
        out.push(stmt_expr(mk(ExprKind::Switch(Box::new(SwitchExpr { subject: s.subject.clone(), cases })), sp)));
        Ok(ident(&v, self.syn(sp)))
    }
}

fn first_return(stmts: &[Stmt]) -> Option<Span> {
    for s in stmts {
        match &s.kind {
            StmtKind::Return(_) => return Some(s.span),
            _ if has_return(std::slice::from_ref(s)) => {
                let inner = match &s.kind {
                    StmtKind::Expr(Expr { kind: ExprKind::If(i), .. }) => first_return(&i.then_block.stmts),
                    StmtKind::For { body, .. } | StmtKind::While { body, .. } | StmtKind::Repeat { body, .. } => first_return(&body.stmts),
                    _ => None,
                };
                return Some(inner.unwrap_or(s.span));
            }
            _ => {}
        }
    }
    None
}

/// Match a call's arguments to parameters by label: the parameter index of each argument. An
/// unlabeled closure (a trailing closure) may stand for a labeled function parameter; parameters
/// with a default and variadic ones may be left out.
fn match_args(params: &[PInfo], args: &[Arg]) -> Option<Vec<usize>> {
    let mut map = Vec::with_capacity(args.len());
    let mut pi = 0;
    let mut used = vec![false; params.len()];
    for a in args {
        let label = a.label.as_ref().map(|l| l.name.as_str());
        loop {
            let p = params.get(pi)?;
            let closure = matches!(a.value.kind, ExprKind::Closure(_));
            // (SE-0286's forward scan: a trailing closure skips a function parameter with a
            // default when a later function parameter needs an argument)
            let skip = p.defaulted && params[pi + 1..].iter().any(|q| q.func && !q.defaulted && !q.variadic);
            if p.label.as_deref() == label || (label.is_none() && closure && p.func && !skip) {
                map.push(pi);
                used[pi] = true;
                if !p.variadic {
                    pi += 1;
                }
                break;
            }
            if p.defaulted || p.variadic {
                pi += 1;
                continue;
            }
            return None;
        }
    }
    for (i, p) in params.iter().enumerate() {
        if !used[i] && !p.defaulted && !p.variadic {
            return None;
        }
    }
    Some(map)
}

/// `ArrayBuilder<T>` where `T` is a generic parameter of the callee: `ArrayBuilder` (Rust infers
/// the arguments from the builder's methods).
fn drop_generic_args(mut t: Type, generics: &[String]) -> Type {
    if let TypeKind::Path(segs) = &mut t.kind {
        for s in segs {
            if s.generic_args.iter().any(|a| mentions(a, generics)) {
                s.generic_args.clear();
            }
        }
    }
    t
}

/// Does the type name one of `names`?
fn mentions(t: &Type, names: &[String]) -> bool {
    let dump = format!("{:?}", t.kind);
    names.iter().any(|n| dump.contains(&format!("name: \"{n}\"")))
}

fn subst(t: &Type, map: &HashMap<String, Type>) -> Type {
    let s = |t: &Type| Box::new(subst(t, map));
    let kind = match &t.kind {
        TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && map.contains_key(&segs[0].name.name) => return map[&segs[0].name.name].clone(),
        TypeKind::Path(segs) => TypeKind::Path(segs.iter().map(|g| PathSegment { name: g.name.clone(), generic_args: g.generic_args.iter().map(|a| subst(a, map)).collect() }).collect()),
        TypeKind::Array(e) => TypeKind::Array(s(e)),
        TypeKind::Optional(e) => TypeKind::Optional(s(e)),
        TypeKind::Dictionary(k, v) => TypeKind::Dictionary(s(k), s(v)),
        TypeKind::Tuple(es, ls) => TypeKind::Tuple(es.iter().map(|e| subst(e, map)).collect(), ls.clone()),
        TypeKind::Function { params, effects, ret } => TypeKind::Function { params: params.iter().map(|e| subst(e, map)).collect(), effects: effects.clone(), ret: s(ret) },
        k => k.clone(),
    };
    Type { kind, span: t.span }
}
