//! Implicit copies behind `--implicit-copies` (step 2 of
//! `docs/design/proposals/implicit-copies.md`). Off by default: without the flag nothing here runs.
//!
//! `liveness.rs` finds every move of a binding and whether the binding is used after it. The
//! lowering wraps a moved expression in `.clone()`, as for `copy x`, when:
//! - the binding is used later, or the function does not own it (`self.items` in a method, a
//!   captured variable inside a closure), and its type can be copied; or
//! - it is a class reference passed from a variable to a call, even at its last use: copying the
//!   `Rc` keeps the variable's object alive until its scope ends or it is reassigned, as Swift's
//!   lexical lifetimes do (a `weak` reference elsewhere observes that). A reference that is stored
//!   or returned at its last use moves: the object lives on either way.
//! - it is captured by a `move` closure (a task's, say) at its last use, and the end of its
//!   object's life can be observed (a class with a `deinit`, or any class in a program that has
//!   `weak` or `unowned` references, `lifetime_observable`): the variable keeps its own reference
//!   until its scope ends, as in Swift, instead of the closure taking it and dropping it when it
//!   finishes. Elsewhere the closure takes it, which changes nothing a program can see.
//!
//! A value whose type is known to be `Copyable` (a number, `Bool`, a `Copyable` struct) needs no
//! copy, and neither a `~Copyable` value nor a function value (an `impl Fn` cannot be cloned) is
//! copied: the move stays, and so does rustc's error if the value is used again. The exception
//! is a capture of a `move` closure (`capture_copy_stmts`): a captured function value is
//! copied there, so that tasks started in a loop each get one.

use rustyswift_syntax::ast::*;

use super::Lcx;
use super::tyenv::numeric_rust;
use crate::liveness::{self, MoveKind};

impl Lcx<'_> {
    /// Run the liveness analysis over the whole file (`lower_file`).
    pub fn collect_moves(&mut self, file: &File) {
        let a = liveness::analyze(file, &self.inferred_params, !self.with_core);
        self.moves = a.moves.into_iter().map(|m| (m.span, m)).collect();
        self.capture_copies = a.capture_copies;
        self.borrowed_fors = a.borrowed_fors;
        self.capture_origins = a.capture_origins;
        self.for_origins = a.for_origins;
        self.last_copies = a.last_copies;
        self.last_captures = a.last_captures;
        self.last_receivers = a.last_receivers;
        self.capture_moves = a.capture_moves;
        // (a word search of the source: `weak` and `unowned` are only contextual keywords, so a
        // name spelled so only makes more copies)
        let source_map = self.sess.source_map();
        self.weak_refs_used = file.items.iter().any(|i| {
            i.span.lo >= i.span.hi
                || source_map
                    .span_to_snippet(self.sp(i.span))
                    .map_or(true, |t| t.split(|c: char| !(c.is_alphanumeric() || c == '_')).any(|w| w == "weak" || w == "unowned"))
        });
        for item in &file.items {
            let (name, inherits) = match &item.kind {
                ItemKind::Struct(d) => (&d.name.name, &d.inherits),
                ItemKind::Enum(d) => (&d.name.name, &d.inherits),
                _ => continue,
            };
            if inherits.iter().any(|t| matches!(&t.kind, TypeKind::Suppressed(_))) {
                self.noncopyable.insert(name.clone());
            }
        }
    }

    /// How `for … in seq` iterates `seq` (C1 in the proposal), when the liveness analysis found
    /// it used again or not owned, and the body does not change it: by a borrow (`Some(Borrow)`),
    /// or by a copy (`Some(Copy)`) when its elements are of a generic type, which a borrow would
    /// make `&T`. A generic collection and a range are not consumed by a loop anyway, and a
    /// computed property is a new value: those iterate as written (`None`).
    pub fn for_seq(&mut self, seq: &Expr) -> Option<OwnershipOp> {
        if !self.implicit_copies
            || !self.borrowed_fors.contains(&seq.span)
            || !self.borrowable_place(seq)
            || self.is_generic_collection(seq)
            || self.type_of(seq).is_some_and(|t| matches!(&self.norm_cow(&t).kind, TypeKind::Path(s) if s.len() == 1 && matches!(s[0].name.name.as_str(), "Range" | "ClosedRange")))
        {
            return None;
        }
        if self.elem_type(seq).is_some_and(|t| super::expr::type_is_generic(&self.norm_cow(&t), self)) {
            // (a copy of an inferred borrow: the parameter is owned)
            if let Some(&o) = self.for_origins.get(&seq.span) {
                self.param_copies.insert(o);
            }
            if let Some(text) = path_text(seq) {
                self.note_implicit_copy(seq.span, &text, Some(seq.span), format!("the loop iterates a copy of `{text}`: it is used again, and a borrow of its elements of a generic type would be a reference"));
            }
            return Some(OwnershipOp::Copy);
        }
        Some(OwnershipOp::Borrow)
    }

    /// Whether the moved expression `e` (an identifier, `self`, `$0` or a member path) is copied.
    /// `fn_expected`: it is passed where a function is expected.
    pub fn implicit_copy(&mut self, e: &Expr, fn_expected: bool) -> bool {
        let Some(m) = self.moves.get(&e.span) else { return false };
        // `self` in an `extension Sequence` is already a copy (#372)
        if matches!(e.kind, ExprKind::SelfValue) && self.sequence_self {
            return false;
        }
        let (kind, field, arg) = (m.kind, m.field, m.arg);
        // a function value that is not a stored closure (`Rc<dyn Fn>`) is an `impl Fn`, which
        // cannot be cloned
        if fn_expected && !field {
            return false;
        }
        let is_var = matches!(e.kind, ExprKind::Ident(..) | ExprKind::Dollar(..));
        // a computed property (or a protocol's) returns a new value: reading it moves nothing
        if field && !self.stored_property(e) {
            return false;
        }
        // (a function value of unknown type held as a Rust closure, `let f = then(a, b)`: an
        // `impl Fn` cannot be cloned, and the calls that take one borrow it)
        let Some(t) = self.type_of(e) else { return kind != MoveKind::Last && !self.impl_fn_value(e) };
        let t = self.norm_ty(&t);
        if self.is_class_ref(&t) {
            // passed on at its last use, the reference may be the object's last strong one, and
            // the callee may drop it: the variable keeps its own until its scope ends
            return kind != MoveKind::Last || (is_var && arg);
        }
        // a closure in a stored property, or an `@escaping` parameter the body copies, is a
        // shared `Rc<dyn Fn>`; another closure parameter, a local or a protocol's property is an
        // `impl Fn`
        if matches!(t.kind, TypeKind::Function { .. }) {
            let shared = matches!(&e.kind, ExprKind::Ident(id, _) if self.fns.last().is_some_and(|f| f.shared_fns.contains(&id.name)));
            return (field || shared) && kind != MoveKind::Last;
        }
        kind != MoveKind::Last && self.copyable_by_clone(&t)
    }

    /// Whether the end of a value of type `t`'s life can be observed: it holds a reference to a
    /// class object with a `deinit`, or, in a program that has `weak` or `unowned` references,
    /// to any class object.
    pub fn lifetime_observable(&self, t: &Type, depth: usize) -> bool {
        if depth > 8 {
            return false;
        }
        let t = self.norm_ty(t);
        match &t.kind {
            TypeKind::Optional(i) | TypeKind::Array(i) => self.lifetime_observable(i, depth + 1),
            TypeKind::Dictionary(k, v) => self.lifetime_observable(k, depth + 1) || self.lifetime_observable(v, depth + 1),
            TypeKind::Tuple(ts, _) => ts.iter().any(|t| self.lifetime_observable(t, depth + 1)),
            _ if self.is_class_existential(&t) => self.weak_refs_used || self.ix.classes.values().any(|c| c.has_deinit),
            _ => {
                if let Some(c) = self.class_of_type(&t) {
                    return self.weak_refs_used || self.ix.classes.get(&c).is_some_and(|i| i.has_deinit);
                }
                let Some(name) = crate::index::type_head_name(&t) else { return false };
                // a struct that stores one
                self.ix.structs.get(&name).is_some_and(|s| s.fields.iter().any(|(_, ft)| ft.as_ref().is_some_and(|ft| self.lifetime_observable(ft, depth + 1))))
            }
        }
    }

    /// `let x = x.clone();` before a `move` closure, for each capture used after the closure is
    /// created (`class.rs`, `closure_captures`). Captures in the capture list are copied already.
    /// A capture at its last use is copied too when its object's lifetime can be observed
    /// (`lifetime_observable`): the variable keeps its reference until its scope ends, as in
    /// Swift, instead of the closure (a task, say) taking it and dropping it when it finishes.
    /// The third element says the copy is one of those (the closure is `x`'s last use).
    pub fn capture_copy_stmts(&mut self, c: &Closure) -> Vec<(String, Expr, bool)> {
        let mut out: Vec<(String, Expr, bool)> = self.capture_copies_used_later(c).into_iter().map(|(n, e)| (n, e, false)).collect();
        for n in self.capture_moves.get(&c.body.span).cloned().unwrap_or_default() {
            // (a `weak` / `unowned` local holds no strong reference)
            if self.fns.last().is_some_and(|f| f.ref_captures.contains_key(&n)) {
                continue;
            }
            if out.iter().any(|(m, ..)| *m == n) || n == "self" || n.starts_with('$') || self.global_cell(&n).is_some() || self.boxed_var(&n).is_some() || c.captures.iter().any(|cap| cap.name.name == n) {
                continue;
            }
            let id = Expr { kind: ExprKind::Ident(Ident { name: n.clone(), span: c.body.span }, vec![]), span: c.body.span };
            if self.type_of_uncached(&id).is_some_and(|t| self.lifetime_observable(&t, 0)) {
                out.push((n, id, true));
            }
        }
        out
    }

    /// The captures of `capture_copy_stmts` that are used after the closure is created, or not
    /// owned here.
    fn capture_copies_used_later(&mut self, c: &Closure) -> Vec<(String, Expr)> {
        let names = self.capture_copies.get(&c.body.span).cloned().unwrap_or_default();
        if names.is_empty() {
            return vec![];
        }
        let names: Vec<String> = names.into_iter().filter(|n| self.global_cell(n).is_none() && self.boxed_var(n).is_none()).collect();
        let precopied = self.capture_precopied.clone();
        let async_let = self.async_let_closure;
        names
            .into_iter()
            // a global cell is not captured: the closure reads it where it lives
            .filter(|n| n != "self" && !n.starts_with('$') && !c.captures.iter().any(|cap| &cap.name.name == n) && !(async_let && precopied.contains(n)))
            .filter_map(|n| {
                let id = Expr { kind: ExprKind::Ident(Ident { name: n.clone(), span: c.body.span }, vec![]), span: c.body.span };
                // (uncached: every `id` here has the closure body's span, the type cache's key)
                let copy = match self.type_of_uncached(&id).map(|t| self.norm_ty(&t)) {
                    // a closure value: a handle (`Rc`/`Arc<dyn Fn>`) or a closure the lowering
                    // left unboxed, which is `Clone` when what it captures is; without a copy
                    // the closure (a task's, say, made in a loop) moves it, and a later use is
                    // "use of moved value"
                    // (unless the closure gets one already)
                    Some(t) if matches!(t.kind, TypeKind::Function { .. }) => !precopied.contains(&n),
                    Some(t) => self.is_class_ref(&t) || self.copyable_by_clone(&t),
                    None => true,
                };
                if copy
                    && let Some(&(_, o)) = self.capture_origins.get(&c.body.span).and_then(|os| os.iter().find(|(m, _)| *m == n))
                {
                    // an inferred borrow captured by an escaping closure: the parameter is owned
                    self.param_copies.insert(o);
                }
                copy.then_some((n, id))
            })
            .collect()
    }

    /// `x.p` or `p` (for `self.p`) is a stored property of a struct or class of this crate.
    fn stored_property(&self, e: &Expr) -> bool {
        let (owner, name) = match &e.kind {
            ExprKind::Member(base, name) => {
                // a tuple's element (`r.job`, `p.0`)
                if base_is_tuple(self, base) {
                    return true;
                }
                let owner = match &base.kind {
                    ExprKind::SelfValue => self.self_type_name(),
                    _ => self.type_of(base).and_then(|t| crate::index::type_head_name(&self.norm_cow(&t))),
                };
                (owner, &name.name)
            }
            ExprKind::Ident(id, _) => (self.self_type_name(), &id.name),
            _ => return false,
        };
        let Some(owner) = owner else { return false };
        self.ix.structs.get(&owner).is_some_and(|s| s.fields.iter().any(|(f, _)| f == name))
            || self.ix.classes.get(&owner).is_some_and(|c| c.props.iter().any(|p| &p.name == name))
    }

    /// Whether `for … in seq` can borrow `seq` in place: a local or parameter, or a stored
    /// property (not a computed one, whose value is new).
    pub(super) fn borrowable_place(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Ident(id, _) => self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) || self.stored_property(e),
            ExprKind::Member(b, _) => self.stored_property(e) && (matches!(b.kind, ExprKind::SelfValue) || self.borrowable_place(b)),
            _ => false,
        }
    }

    /// Whether `b` moves `name` where it is used again (an `@escaping` parameter that is then
    /// held as a shared closure, so the move can be a copy).
    pub fn implicitly_copied_in(&self, b: &Block, name: &str) -> bool {
        if !self.implicit_copies {
            return false;
        }
        let mut found = false;
        super::class::walk_block(b, &mut |e| {
            if let ExprKind::Ident(id, _) = &e.kind
                && id.name == name
                && self.moves.get(&e.span).is_some_and(|m| m.kind != MoveKind::Last)
            {
                found = true;
            }
            !found
        });
        found
    }

    /// A type whose values `clone()` copies, and that is not `Copy` already.
    pub(super) fn copyable_by_clone(&self, t: &Type) -> bool {
        match &t.kind {
            TypeKind::Function { .. } | TypeKind::Suppressed(_) => false,
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = segs[0].name.name.as_str();
                // (`Error` alone is `any Error`, a shared `SwiftError`, also cloned)
                // (an enum without payloads is `Copyable` automatically)
                let plain_enum = self.ix.enums.get(n).is_some_and(|cs| !cs.is_empty() && cs.iter().all(|(_, c)| c.payload.is_none()));
                !(plain_enum || numeric_rust(n).is_some() || n == "Bool" || n == "Character" || self.noncopyable.contains(n) || self.ix.conformances.get(n).is_some_and(|ps| ps.iter().any(|p| p == "Copyable")))
            }
            TypeKind::Tuple(ts, _) => ts.iter().any(|t| self.copyable_by_clone(t)) && !ts.iter().any(|t| matches!(t.kind, TypeKind::Function { .. })),
            _ => true,
        }
    }
}

fn base_is_tuple(l: &Lcx<'_>, base: &Expr) -> bool {
    l.type_of(base).is_some_and(|t| matches!(l.norm_cow(&t).kind, TypeKind::Tuple(..)))
}

// ───────────────────────────────────────────── inferred `borrowing` parameters (C2)

impl Lcx<'_> {
    /// The parameters (name spans) that may be inferred `borrowing` (C2 in the proposal): an
    /// owned parameter of a function or of a struct's or enum's method, whose type is copied by
    /// `clone()` (a `String`, an array, a dictionary, a `Set`, the program's own struct or enum).
    /// Left owned, as declared:
    /// - initializers (they store their arguments), subscripts and accessors;
    /// - members of classes, actors and protocols, and methods named like a protocol requirement
    ///   (a witness's signature is the protocol's);
    /// - `public` and `open` functions (a library's interface keeps its declared conventions);
    /// - `async` functions, operators, and functions used as values (`xs.map(f)`);
    /// - parameters with a default value, variadic ones, and other types (numbers and `Copyable`
    ///   types gain nothing; class references, functions, optionals, tuples and generic types
    ///   are not inferred).
    pub fn param_candidates(&self, file: &File) -> crate::fx::HashSet<rustyswift_syntax::Span> {
        let mut reqs = crate::fx::HashSet::default();
        let mut classes = crate::fx::HashSet::default();
        for item in file.items.iter().chain(self.extern_items.iter()) {
            match &item.kind {
                ItemKind::Protocol(p) => {
                    classes.insert(p.name.name.clone());
                    for m in &p.members {
                        if let ItemKind::Func(f) = &m.kind {
                            reqs.insert(f.name.name.clone());
                        }
                    }
                }
                ItemKind::Class(d) => {
                    classes.insert(d.name.name.clone());
                }
                _ => {}
            }
        }
        // the core's protocols' requirements too: a program's `Day: Strideable` witnesses
        // `distance(to:)`, which takes `Self` by value (#481)
        for p in self.ix.core.iter().flat_map(|c| c.protocols.values()) {
            reqs.extend(p.methods.iter().filter(|k| p.is_witness(k)).map(|k| k.split("__").next().unwrap_or(k).to_string()));
        }
        let mut values = crate::fx::HashSet::default();
        fn_values(file, &mut values);
        let mut out = crate::fx::HashSet::default();
        for item in &file.items {
            let members: Vec<&Item> = match &item.kind {
                ItemKind::Func(_) => vec![item],
                ItemKind::Struct(d) => d.members.iter().collect(),
                ItemKind::Enum(d) => d.members.iter().collect(),
                ItemKind::Extension(d) => match crate::index::type_head_name(&d.ty) {
                    Some(n) if !classes.contains(&n) && !self.ix.classes.contains_key(&n) => d.members.iter().collect(),
                    _ => continue,
                },
                _ => continue,
            };
            for m in members {
                let ItemKind::Func(f) = &m.kind else { continue };
                let name = &f.name.name;
                // (a `case .circle(var r)` over a borrow cannot bind a mutable copy in Rust)
                if f.body.as_ref().is_none_or(binds_var_in_case)
                    || f.effects.is_async
                    || m.vis == Visibility::Public
                    || m.mods.subclassing_mod("open").is_some()
                    || !name.starts_with(|c: char| c.is_alphabetic() || c == '_')
                    || reqs.contains(name)
                    || values.contains(name)
                    // (a collection's witnesses, which the runtime's `Collection` impl calls
                    // with owned indices, `stream.rs`)
                    || matches!(name.as_str(), "index" | "replaceSubrange")
                {
                    continue;
                }
                for p in &f.params {
                    if let Some(n) = &p.name
                        && p.mode == ParamMode::Owned
                        && p.default.is_none()
                        && !p.variadic
                        && self.inferable_type(&p.ty, &f.generics)
                    {
                        out.insert(n.span);
                    }
                }
            }
        }
        out
    }

    fn inferable_type(&self, t: &Type, generics: &Generics) -> bool {
        match &t.kind {
            TypeKind::Array(e) => !matches!(e.kind, TypeKind::Function { .. }),
            TypeKind::Dictionary(..) => true,
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = segs[0].name.name.as_str();
                if generics.params.iter().any(|g| g.name.name == n) {
                    return false;
                }
                match n {
                    "String" | "Set" | "Array" | "Dictionary" => true,
                    _ => {
                        (self.ix.structs.contains_key(n) || self.ix.enums.contains_key(n))
                            && !self.ix.classes.contains_key(n)
                            && self.copyable_by_clone(t)
                    }
                }
            }
            _ => false,
        }
    }
}

/// Whether `b` has a `switch` arm or `if case` that binds with `var`.
fn binds_var_in_case(b: &Block) -> bool {
    fn var_pat(p: &Pattern) -> bool {
        match &p.kind {
            PatternKind::Binding { is_let, inner } => !is_let || var_pat(inner),
            PatternKind::Tuple(ps) => ps.iter().any(var_pat),
            PatternKind::EnumCase { payload, .. } => payload.iter().flatten().any(|a| var_pat(&a.pattern)),
            PatternKind::OptionalSome(p) | PatternKind::Typed(p, _) | PatternKind::Cast(p, _) => var_pat(p),
            _ => false,
        }
    }
    let mut found = false;
    super::class::walk_block(b, &mut |e| {
        match &e.kind {
            ExprKind::Switch(s) => found |= s.cases.iter().any(|c| c.items.iter().any(|i| var_pat(&i.pattern))),
            ExprKind::If(i) => found |= i.conds.iter().any(|c| matches!(c, Condition::Case { pattern, .. } if var_pat(pattern))),
            _ => {}
        }
        !found
    });
    found
}

/// The functions named where they are not called: used as values (`xs.map(f)`, `let g = f`).
fn fn_values(file: &File, out: &mut crate::fx::HashSet<String>) {
    let mut callees = crate::fx::HashSet::default();
    let mut named: Vec<(rustyswift_syntax::Span, String)> = vec![];
    let mut visit = |e: &Expr| {
        match &e.kind {
            ExprKind::Call(c, _) => {
                callees.insert(c.span);
            }
            ExprKind::Ident(id, _) => named.push((e.span, id.name.clone())),
            ExprKind::Member(_, id) => named.push((e.span, id.name.clone())),
            _ => {}
        }
        true
    };
    fn items(its: &[Item], f: &mut dyn FnMut(&Expr) -> bool) {
        for it in its {
            match &it.kind {
                ItemKind::Func(d) => {
                    if let Some(b) = &d.body {
                        super::class::walk_block(b, f);
                    }
                    for p in &d.params {
                        if let Some(e) = &p.default {
                            super::class::walk_expr(e, f);
                        }
                    }
                }
                ItemKind::Init(d) => {
                    if let Some(b) = &d.body {
                        super::class::walk_block(b, f);
                    }
                }
                ItemKind::Var(v) => {
                    if let Some(e) = &v.init {
                        super::class::walk_expr(e, f);
                    }
                    for b in [&v.getter].into_iter().flatten() {
                        super::class::walk_block(b, f);
                    }
                    for a in [&v.setter, &v.will_set, &v.did_set].into_iter().flatten() {
                        super::class::walk_block(&a.body, f);
                    }
                }
                ItemKind::Subscript(s) => {
                    for b in [&s.getter].into_iter().flatten() {
                        super::class::walk_block(b, f);
                    }
                    if let Some(a) = &s.setter {
                        super::class::walk_block(&a.body, f);
                    }
                }
                ItemKind::Struct(d) | ItemKind::Class(d) => items(&d.members, f),
                ItemKind::Enum(d) => items(&d.members, f),
                ItemKind::Extension(d) => items(&d.members, f),
                ItemKind::Protocol(d) => items(&d.members, f),
                ItemKind::Stmt(s) => {
                    super::class::walk_stmt(s, f);
                }
                ItemKind::Deinit(b) => {
                    super::class::walk_block(b, f);
                }
                _ => {}
            }
        }
    }
    items(&file.items, &mut visit);
    out.extend(named.into_iter().filter(|(sp, _)| !callees.contains(sp)).map(|(_, n)| n));
}

/// `file` with the parameters in `params` (name spans) declared `borrowing`.
pub fn with_borrowing_params(file: &File, params: &crate::fx::HashSet<rustyswift_syntax::Span>) -> File {
    fn items(its: &mut [Item], params: &crate::fx::HashSet<rustyswift_syntax::Span>) {
        for it in its {
            match &mut it.kind {
                ItemKind::Func(f) => {
                    for p in &mut f.params {
                        if p.name.as_ref().is_some_and(|n| params.contains(&n.span)) {
                            p.mode = ParamMode::Borrowing;
                        }
                    }
                }
                ItemKind::Struct(d) => items(&mut d.members, params),
                ItemKind::Enum(d) => items(&mut d.members, params),
                ItemKind::Extension(d) => items(&mut d.members, params),
                _ => {}
            }
        }
    }
    let mut f = file.clone();
    items(&mut f.items, params);
    f
}

// ───────────────────────────────────────────── the `implicit-copy` lint

impl Lcx<'_> {
    /// The `implicit-copy` lint for a moved expression the lowering copies (`expr_with`).
    pub fn note_moved_copy(&mut self, e: &Expr) {
        if self.copy_lint.is_none() {
            return;
        }
        let Some(text) = path_text(e) else { return };
        let why = match self.moves.get(&e.span).map(|m| m.kind) {
            Some(MoveKind::NotOwned) => format!("`{text}` is not owned here (a property of `self`, a borrowed value, a captured variable), so it is copied"),
            Some(MoveKind::Last) => format!("`{text}` is a class reference: the variable keeps its own reference until its scope ends"),
            _ => format!("`{text}` is used again later, so it is copied here"),
        };
        self.note_implicit_copy(e.span, &text, Some(e.span), why);
    }

    /// Report an inserted copy when the `implicit-copy` lint is on (`-W implicit-copy`).
    /// `fix`: the span of the expression that `copy` can be written in front of.
    pub fn note_implicit_copy(&mut self, span: rustyswift_syntax::Span, text: &str, fix: Option<rustyswift_syntax::Span>, why: String) {
        let Some(level) = self.copy_lint else { return };
        // (an expression the lowering visits twice is reported once)
        if self.diags.iter().any(|d| d.span == span && d.message.starts_with("implicit copy of")) {
            return;
        }
        let mut d = rustyswift_syntax::Diagnostic::error(span, format!("implicit copy of `{text}`")).with_label(span, why);
        d.level = level;
        if let Some(f) = fix {
            d = d.with_suggestion(f, format!("copy {text}"), "write the copy explicitly");
        }
        if !self.copy_lint_noted {
            self.copy_lint_noted = true;
            d = d.with_note("the `implicit-copy` lint is on (`-W implicit-copy` or `-D implicit-copy`); `--no-implicit-copies` makes moves explicit instead");
        }
        self.diags.push(d);
    }
}

// ───────────────────────────────────────────── the `unneeded-copy` lint

impl Lcx<'_> {
    /// Report an explicit `copy x` (at `span`) that copies nothing the program needs, when the
    /// `unneeded-copy` lint is on (`-W unneeded-copy`); the fix writes `x` (at `inner`).
    pub fn note_unneeded_copy(&mut self, span: rustyswift_syntax::Span, inner: &Expr, why: String) {
        let Some(level) = self.unneeded_lint else { return };
        let text = path_text(inner).unwrap_or_else(|| "the value".into());
        if self.diags.iter().any(|d| d.span == span && d.message.starts_with("unneeded copy of")) {
            return;
        }
        let mut d = rustyswift_syntax::Diagnostic::error(span, format!("unneeded copy of `{text}`")).with_label(span, why);
        d.level = level;
        if path_text(inner).is_some() {
            d = d.with_suggestion(span, text.clone(), "remove `copy`");
        }
        if !self.unneeded_lint_noted {
            self.unneeded_lint_noted = true;
            d = d.with_note("the `unneeded-copy` lint is on (`-W unneeded-copy` or `-D unneeded-copy`)");
        }
        self.diags.push(d);
    }
}

/// The source form of a copied place: `x`, `self`, `$0`, `a.b.c`
fn path_text(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Ident(id, _) => Some(id.name.clone()),
        ExprKind::SelfValue => Some("self".into()),
        ExprKind::Dollar(n, _) => Some(format!("${n}")),
        ExprKind::Member(b, n) => Some(format!("{}.{}", path_text(b)?, n.name)),
        ExprKind::Paren(b) => path_text(b),
        _ => None,
    }
}
