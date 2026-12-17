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
//!
//! A value whose type is known to be `Copyable` (a number, `Bool`, a `Copyable` struct) needs no
//! copy, and neither a `~Copyable` value nor a function value (an `impl Fn` cannot be cloned) is
//! copied: the move stays, and so does rustc's error if the value is used again.

use tswift_syntax::ast::*;

use super::Lcx;
use super::tyenv::numeric_rust;
use crate::liveness::{self, MoveKind};

impl Lcx<'_> {
    /// Run the liveness analysis over the whole file (`lower_file`).
    pub fn collect_moves(&mut self, file: &File) {
        let a = liveness::analyze(file);
        self.moves = a.moves.into_iter().map(|m| (m.span, m)).collect();
        self.capture_copies = a.capture_copies;
        self.borrowed_fors = a.borrowed_fors;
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

    /// Whether `for … in seq` borrows `seq` (C1 in the proposal): the liveness analysis found it
    /// used again or not owned, and the body does not change it. A generic collection and a
    /// range are not consumed by a loop anyway, and a property of a class is read as a copy.
    pub fn borrows_for(&self, seq: &Expr) -> bool {
        self.implicit_copies
            && self.borrowed_fors.contains(&seq.span)
            && self.borrowable_place(seq)
            && !self.is_generic_collection(seq)
            && !self.type_of(seq).is_some_and(|t| matches!(&self.norm_ty(&t).kind, TypeKind::Path(s) if s.len() == 1 && matches!(s[0].name.name.as_str(), "Range" | "ClosedRange")))
    }

    /// Whether the moved expression `e` (an identifier, `self`, `$0` or a member path) is copied.
    /// `fn_expected`: it is passed where a function is expected.
    pub fn implicit_copy(&mut self, e: &Expr, fn_expected: bool) -> bool {
        let Some(m) = self.moves.get(&e.span) else { return false };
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
        let Some(t) = self.type_of(e) else { return kind != MoveKind::Last };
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

    /// `let x = x.clone();` before a `move` closure, for each capture used after the closure is
    /// created (`class.rs`, `closure_captures`). Captures in the capture list are copied already.
    pub fn capture_copy_stmts(&mut self, c: &Closure) -> Vec<(String, Expr)> {
        let Some(names) = self.capture_copies.get(&c.body.span).cloned() else { return vec![] };
        names
            .into_iter()
            .filter(|n| n != "self" && !n.starts_with('$') && !c.captures.iter().any(|cap| &cap.name.name == n))
            .filter_map(|n| {
                let id = Expr { kind: ExprKind::Ident(Ident { name: n.clone(), span: c.body.span }, vec![]), span: c.body.span };
                let copy = match self.type_of(&id).map(|t| self.norm_ty(&t)) {
                    Some(t) => self.is_class_ref(&t) || self.copyable_by_clone(&t),
                    None => true,
                };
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
                    _ => self.type_of(base).and_then(|t| crate::index::type_head_name(&self.norm_ty(&t))),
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
    fn borrowable_place(&self, e: &Expr) -> bool {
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
    fn copyable_by_clone(&self, t: &Type) -> bool {
        match &t.kind {
            TypeKind::Function { .. } | TypeKind::Suppressed(_) => false,
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = segs[0].name.name.as_str();
                !(numeric_rust(n).is_some() || n == "Bool" || self.noncopyable.contains(n) || self.ix.conformances.get(n).is_some_and(|ps| ps.iter().any(|p| p == "Copyable")))
            }
            TypeKind::Tuple(ts, _) => ts.iter().any(|t| self.copyable_by_clone(t)) && !ts.iter().any(|t| matches!(t.kind, TypeKind::Function { .. })),
            _ => true,
        }
    }
}

fn base_is_tuple(l: &Lcx<'_>, base: &Expr) -> bool {
    l.type_of(base).is_some_and(|t| matches!(l.norm_ty(&t).kind, TypeKind::Tuple(..)))
}
