//! `Sendable` classes: stage 1 of `docs/design/proposals/multithreaded-concurrency.md` (§3, §8)
//! and `docs/design/classes.md` §17.
//!
//! A `final class C: Sendable` whose stored properties are all `let`s of Sendable types is
//! `Arc<C>`, built with `::rustyswift_rt::alloc_sendable`, so it is `Send + Sync` when its
//! properties are. Any other class keeps `Rc`. `T: Sendable` is `T: SwiftSendable`
//! (`rustyswift_rt::sendable`), an auto trait that actors implement too (`actor_sendable_impl`).
//! The checks here are Swift's own:
//! - "non-final class 'C' cannot conform to the 'Sendable' protocol";
//! - "stored property 'x' of 'Sendable'-conforming class 'C' is mutable";
//! - "stored property 'x' of 'Sendable'-conforming class 'C' has non-Sendable type 'K'" (or
//!   "contains non-Sendable type 'K'" when `K` is inside the property's type: `[K]`, `K?`).
//!
//! What is Sendable follows Swift: the standard value types and collections of Sendable
//! elements, a struct or enum that declares `Sendable` or whose stored values are all Sendable
//! (Swift infers it for a non-`public` type; this check infers it for every type, as Rust's
//! auto traits do), a Sendable class, an actor, a `@Sendable` function type, a generic
//! parameter constrained to `Sendable`, and `any P` where `P` refines `Sendable`. A type this
//! check does not know (a Rust type) counts as Sendable: rustc checks it where it matters.

use rustyswift_syntax::ast::*;
use crate::fx::HashSet;
use rustc_ast as r;


use super::Lcx;
use crate::index::{Index, PropKind, type_head_name};

/// Is a function type with these effects lowered as a `@Sendable` closure (stage 2): `Fn +
/// SwiftSendable`, stored as an `Arc`? Only a synchronous one, for now. An `async` one is lowered
/// as any async closure (`Rc<dyn Fn(A) -> AsyncFnFuture<R>>`, `impl AsyncFnMut`) until the
/// threaded runtime (stage 3) gives it the proposal's `Send` futures (`SendAsyncFnFuture`): its
/// futures await the runtime's (`Task.sleep`, task handles, actor calls), which are not `Send`
/// yet (conformance program 215).
pub fn is_send_fn(effects: &Effects) -> bool {
    effects.sendable && !effects.is_async
}

/// Does class `n` conform to `Sendable` (directly, in an extension, or through a protocol that
/// refines it)?
pub fn conforms_sendable(ix: &Index, n: &str) -> bool {
    !ix.protocols.contains_key("Sendable") && ix.owners_for(n).iter().skip(1).any(|p| p == "Sendable")
}

/// The classes that lower to `Arc<C>`: not an actor, without a superclass or subclasses,
/// conforming to `Sendable`, and either final with only `let` stored properties (and
/// `nonisolated(unsafe) var`s), or `@unchecked Sendable` with `let`s and `var`s (stage 6 of
/// docs/design/proposals/multithreaded-concurrency.md). Their `var`s are `SyncField`s. A class
/// that conforms but breaks a rule is reported by [`Lcx::check_sendable_class`] and keeps `Rc`.
pub fn sendable_classes(ix: &Index) -> HashSet<String> {
    ix.classes
        .iter()
        .filter(|(n, info)| {
            !info.is_actor
                && !ix.hierarchy.superclass.contains_key(*n)
                && !ix.hierarchy.subclasses.contains_key(*n)
                && conforms_sendable(ix, n)
                && if info.unchecked_sendable {
                    info.props.iter().all(|p| matches!(p.kind, PropKind::Let | PropKind::Var))
                } else {
                    info.is_final && info.props.iter().all(|p| p.kind == PropKind::Let || (p.kind == PropKind::Var && info.unsafe_props.contains(&p.name)))
                }
        })
        .map(|(n, _)| n.clone())
        .collect()
}

/// Why a type is not Sendable: the offending type as Swift writes it, whether it is nested in
/// the checked type, and Swift's note.
struct NonSendable {
    ty: String,
    nested: bool,
    note: String,
}

impl<'a> Lcx<'a> {
    /// `impl SwiftSendable for A {}` for actor `A`: Swift's actors are Sendable, but here an
    /// actor is still an `Rc` of storage holding a `SelfRef` (which is not `SwiftSendable`) until
    /// the threaded runtime (stage 4). Emitted for a public actor and in a program that mentions
    /// `Sendable`, so other programs lower as before.
    ///
    /// Also for an `@unchecked Sendable` class lowered to `Arc` (stage 6): Swift takes the
    /// programmer's word that it is Sendable, whatever it stores.
    pub fn actor_sendable_impl(&mut self, name: &str, public: bool, g: &r::Generics, self_ty: Box<r::Ty>, sp: rustc_span::Span) -> Option<Box<r::Item>> {
        let unchecked = self.is_unchecked_sendable(name);
        if !unchecked && (!self.ix.classes.get(name).is_some_and(|c| c.is_actor) || !(public || self.mentions_sendable())) {
            return None;
        }
        let path = self.rb.global_path(&["rustyswift_rt", "SwiftSendable"], sp);
        Some(self.rb.impl_(g.clone(), Some(path), self_ty, thin_vec::ThinVec::new(), sp))
    }

    /// Does a source file of this module mention `Sendable` (a constraint, a conformance,
    /// `@Sendable`)?
    fn mentions_sendable(&mut self) -> bool {
        *self.mentions_sendable.get_or_insert_with(|| self.sess.source_map().files().iter().any(|f| f.src.as_ref().is_some_and(|s| s.contains("Sendable"))))
    }

    /// `SwiftSendable`, the extra bound of a `@Sendable` closure (stage 2), and in threaded mode
    /// `Send + Sync` too: there a Sendable value can cross threads (stage 4).
    pub fn swift_sendable_bounds(&mut self, sp: rustc_span::Span) -> Vec<r::GenericBound> {
        let mut out = vec![self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "SwiftSendable"], sp), false)];
        out.extend(self.thread_safe_bounds(sp));
        out
    }

    /// Threaded mode: `Send + Sync`, which a Sendable value has there (stage 4 of
    /// docs/design/proposals/multithreaded-concurrency.md). Nothing otherwise.
    pub fn thread_safe_bounds(&mut self, sp: rustc_span::Span) -> Vec<r::GenericBound> {
        if self.threads.is_none() {
            return vec![];
        }
        ["Send", "Sync"].iter().map(|t| self.rb.trait_bound(self.rb.global_path(&["core", "marker", t], sp), false)).collect()
    }

    /// Is parameter `n` of a `@Sendable` function type?
    pub fn sendable_fn_param(&self, params: &[Param], n: &str) -> bool {
        params
            .iter()
            .filter(|p| p.name.as_ref().is_some_and(|id| id.name == n))
            .any(|p| matches!(self.norm_ty(&p.ty).kind, TypeKind::Function { effects, .. } if is_send_fn(&effects)))
    }

    /// Is class `n` lowered to `Arc<C>` (a valid `Sendable` class)?
    pub fn is_sendable_class(&self, n: &str) -> bool {
        self.sendable_classes.contains(n)
    }

    /// Is class `n` an `@unchecked Sendable` class lowered to `Arc<C>`?
    pub fn is_unchecked_sendable(&self, n: &str) -> bool {
        self.sendable_classes.contains(n) && self.ix.classes.get(n).is_some_and(|c| c.unchecked_sendable && !c.is_actor)
    }

    /// Swift's errors for a class that conforms to `Sendable` (actors are Sendable already).
    pub fn check_sendable_class(&mut self, s: &StructDecl) {
        let name = &s.name.name;
        let Some(info) = self.ix.classes.get(name).cloned() else { return };
        if info.is_actor || !conforms_sendable(self.ix, name) {
            return;
        }
        if info.unchecked_sendable {
            self.check_unchecked_sendable_class(s, &info);
            return;
        }
        // a subclass of an `@unchecked Sendable` class (reported there)
        let mut sup = self.ix.hierarchy.superclass.get(name);
        while let Some(c) = sup {
            if self.ix.classes.get(c).is_some_and(|i| i.unchecked_sendable) {
                return;
            }
            sup = self.ix.hierarchy.superclass.get(c);
        }
        if let Some(sup) = self.ix.hierarchy.superclass.get(name).filter(|sup| !conforms_sendable(self.ix, sup)) {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(s.name.span, format!("class '{name}' cannot conform to the 'Sendable' protocol"))
                    .with_note(format!("inherits from non-Sendable class '{sup}'"))
                    .with_note("a 'Sendable' class cannot inherit from a non-Sendable class"),
            );
            return;
        }
        if !info.is_final {
            self.err(s.name.span, format!("non-final class '{name}' cannot conform to the 'Sendable' protocol"));
            return;
        }
        // a final subclass of a (non-final, so reported) `Sendable` class: the hierarchy's `Rc`
        if self.ix.hierarchy.superclass.contains_key(name) {
            return;
        }
        let sendable_params: HashSet<String> = s
            .generics
            .params
            .iter()
            .filter(|p| p.bounds.iter().any(|b| self.is_sendable_protocol_type(b)))
            .map(|p| p.name.name.clone())
            .chain(s.generics.where_clause.iter().filter_map(|r| match r {
                Requirement::Conforms(t, ps) if ps.iter().any(|b| self.is_sendable_protocol_type(b)) => type_head_name(t),
                _ => None,
            }))
            .collect();
        let generic_word = if s.generics.params.is_empty() { "class" } else { "generic class" };
        for p in &info.props {
            match p.kind {
                PropKind::Let | PropKind::UnownedLet => {}
                PropKind::Var if info.unsafe_props.contains(&p.name) => {}
                PropKind::Var | PropKind::Weak | PropKind::UnownedVar => {
                    // (a `lazy var` is stored as `__lazy·x`, `crate::lazy_props`)
                    let shown = p.name.strip_prefix(crate::lazy_props::STORAGE_PREFIX).unwrap_or(&p.name);
                    self.err(prop_span(s, shown, p.span), format!("stored property '{shown}' of 'Sendable'-conforming {generic_word} '{name}' is mutable"));
                    continue;
                }
            }
            let Some(t) = p.ty.clone() else { continue };
            let own: Vec<String> = s.generics.params.iter().map(|g| g.name.name.clone()).collect();
            if let Some(ns) = self.non_sendable(&t, &own, &sendable_params, &mut vec![]) {
                let how = if ns.nested { "contains" } else { "has" };
                self.err_with_note(prop_span(s, &p.name, p.span), format!("stored property '{}' of 'Sendable'-conforming {generic_word} '{name}' {how} non-Sendable type '{}'", p.name, ns.ty), ns.note);
            }
        }
    }

    /// `class C: @unchecked Sendable` (stage 6): Swift checks nothing. Here it is an `Arc` whose
    /// `var`s are `SyncField`s, which trap on an overlapping access instead of racing. What
    /// cannot be lowered that way is reported: a class hierarchy (its objects are `Rc`s),
    /// `weak` and `unowned` properties, and with `--threads`, a stored property whose type is
    /// not Sendable (an `Rc` cannot cross threads).
    fn check_unchecked_sendable_class(&mut self, s: &StructDecl, info: &crate::index::ClassInfo) {
        let name = &s.name.name;
        if self.ix.hierarchy.superclass.contains_key(name) || self.ix.hierarchy.subclasses.contains_key(name) {
            self.err_with_note(
                s.name.span,
                format!("'@unchecked Sendable' class '{name}' with a superclass or subclasses is not supported yet"),
                "only a class without a superclass or subclasses can be shared between tasks",
            );
            return;
        }
        let own: Vec<String> = s.generics.params.iter().map(|g| g.name.name.clone()).collect();
        for p in &info.props {
            match p.kind {
                PropKind::Let | PropKind::Var => {}
                PropKind::Weak | PropKind::UnownedLet | PropKind::UnownedVar => {
                    let what = if p.kind == PropKind::Weak { "a 'weak'" } else { "an 'unowned'" };
                    self.err(prop_span(s, &p.name, p.span), format!("{what} stored property of '@unchecked Sendable' class '{name}' is not supported yet"));
                    continue;
                }
            }
            if self.threads.is_none() {
                continue;
            }
            // (its storage is a `OnceCell`)
            if let Some(shown) = p.name.strip_prefix(crate::lazy_props::STORAGE_PREFIX) {
                self.err(prop_span(s, shown, p.span), format!("a 'lazy' stored property of '@unchecked Sendable' class '{name}' is not supported with `--threads` yet"));
                continue;
            }
            let Some(t) = p.ty.clone() else { continue };
            if let Some(ns) = self.non_sendable(&t, &own, &own.iter().cloned().collect(), &mut vec![]) {
                let shown = &p.name;
                self.err_with_note(
                    prop_span(s, shown, p.span),
                    format!("stored property '{shown}' of '@unchecked Sendable' class '{name}' has non-Sendable type '{}', which cannot be shared between threads", ns.ty),
                    "with `--threads`, RustySwift shares the object between threads; store a Sendable value, or make the class an actor",
                );
            }
        }
    }

    /// A `@Sendable` `async` closure (a closure for a `@Sendable () async -> T`): what it
    /// captures must be Sendable, as Swift checks ("capture of 'log' with non-Sendable type
    /// 'Log' in a '@Sendable' closure"). A synchronous one is `Fn + SwiftSendable`, so rustc
    /// checks it (and the diagnostics say it in these words); an async one is still lowered as
    /// any async closure (`is_send_fn`), so the check is made here.
    pub fn check_sendable_async_captures(&mut self, c: &Closure) {
        let Some(outer) = self.fns.last() else { return };
        let mut own: Vec<String> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
        super::task::declared_names(&c.body, &mut own);
        let mut used: Vec<(String, rustyswift_syntax::Span)> = vec![];
        super::class::walk_block(&c.body, &mut |e| {
            if let ExprKind::Ident(id, g) = &e.kind
                && g.is_empty()
                && !own.contains(&id.name)
                && outer.locals.contains(&id.name)
                && !used.iter().any(|(n, _)| *n == id.name)
            {
                used.push((id.name.clone(), id.span));
            }
            true
        });
        for (name, span) in used {
            let Some(t) = self.var_type(&name) else { continue };
            if let Some(ns) = self.non_sendable(&t, &[], &HashSet::default(), &mut vec![]) {
                self.err_with_note(span, format!("capture of '{name}' with non-Sendable type '{}' in a '@Sendable' closure", super::globals::type_source(&t)), ns.note);
            }
        }
    }

    /// Is `t` known not to be Sendable (`region.rs`)?
    /// (A generic parameter in scope is Sendable only when it is constrained to be.)
    pub(super) fn non_sendable_type(&self, t: &Type) -> bool {
        let params: Vec<String> = self.generic_names.iter().flatten().cloned().collect();
        let sendable: HashSet<String> = params
            .iter()
            .filter(|p| self.generic_protocols(p).iter().any(|b| self.is_sendable_protocol(b) || b == "Actor"))
            .cloned()
            .collect();
        self.non_sendable(t, &params, &sendable, &mut vec![]).is_some()
    }

    /// Swift 6 (and `-strict-concurrency=complete`, as warnings): a task group's child type
    /// must be Sendable. Swift reports "type 'R' does not conform to the 'Sendable' protocol" at
    /// `withTaskGroup` (and, for a concrete type, at its body), each use of the group
    /// (`addTask`, `next()`, `isEmpty`, …), and twice at a `for await` over it (conformance program 214).
    /// Returns whether it reported.
    pub(super) fn check_group_child(&mut self, t: &Type, at: &[rustyswift_syntax::Span], body: Option<rustyswift_syntax::Span>) -> bool {
        if self.region_mode == super::region::RegionMode::Off {
            return false;
        }
        let params: Vec<String> = self.generic_names.iter().flatten().cloned().collect();
        let sendable: HashSet<String> = params
            .iter()
            .filter(|p| self.generic_protocols(p).iter().any(|b| self.is_sendable_protocol(b) || b == "Actor"))
            .cloned()
            .collect();
        let Some(ns) = self.non_sendable(t, &params, &sendable, &mut vec![]) else { return false };
        // a generic parameter's note is at its declaration
        let param_at = params.contains(&ns.ty).then(|| {
            let mut ds: Vec<_> = self.generic_decls.iter().collect();
            ds.sort_by_key(|(d, _)| std::cmp::Reverse(**d));
            ds.into_iter().find_map(|(_, g)| g.params.iter().find(|p| p.name.name == ns.ty).map(|p| p.name.span))
        });
        let warn = self.region_mode == super::region::RegionMode::Warn;
        let msg = format!("type '{}' does not conform to the 'Sendable' protocol", ns.ty);
        let mut spans = at.to_vec();
        if param_at.is_none()
            && let Some(b) = body
        {
            spans.insert(1.min(spans.len()), b);
        }
        for sp in spans {
            let d = if warn {
                rustyswift_syntax::Diagnostic::warning(sp, format!("{msg}; this is an error in the Swift 6 language mode"))
            } else {
                rustyswift_syntax::Diagnostic::error(sp, msg.clone())
            };
            // a class's note is at its name, when it was lowered already
            let class_at = || {
                let n = ns.note.strip_prefix("class '")?.split('\'').next()?;
                self.lowered_classes.iter().find(|(c, _, _)| c == n).map(|(_, sp, _)| *sp)
            };
            self.diags.push(match param_at.flatten().or_else(class_at) {
                Some(p) => d.with_label(p, ns.note.clone()),
                None => d.with_note(ns.note.clone()),
            });
        }
        true
    }

    /// Which references of classes conform to protocol `p` (not class-constrained) through a
    /// forwarding impl: (`Rc<__T>`, `Arc<__T>`). `Arc` when a `Sendable` class of this module
    /// conforms, and always for a protocol refining `Sendable`. (So a client's `Sendable` class
    /// conforms to a library's public protocol through `T: P` only when that protocol refines
    /// `Sendable`.) `Rc<__T>` meets such a protocol's `SwiftSendable` supertrait when `__T`
    /// does: an actor.
    pub fn class_forwarder_references(&self, p: &str) -> (bool, bool) {
        if self.is_sendable_protocol(p) {
            // (threaded mode: such a protocol requires `Send + Sync`, which no `Rc` has)
            return (self.threads.is_none(), true);
        }
        let arc = self.sendable_classes.iter().any(|c| self.ix.owners_for(c).iter().any(|o| o == p));
        (true, arc)
    }

    /// `Sendable`, or a program protocol refining it.
    fn is_sendable_protocol_type(&self, t: &Type) -> bool {
        match &t.kind {
            TypeKind::Composition(ts) => ts.iter().any(|t| self.is_sendable_protocol_type(t)),
            _ => type_head_name(t).is_some_and(|n| self.is_sendable_protocol(&n)),
        }
    }

    fn is_sendable_protocol(&self, n: &str) -> bool {
        match self.ix.protocols.contains_key(n) {
            true => self.ix.owners_for(n).iter().skip(1).any(|p| p == "Sendable") && !self.ix.protocols.contains_key("Sendable"),
            // `Error` refines `Sendable` in Swift
            false => matches!(n, "Sendable" | "Error"),
        }
    }

    /// The part of `t` that is not Sendable, if any. `params` are the generic parameters in
    /// scope, `sendable` those constrained to `Sendable`; `seen` breaks cycles of value types.
    fn non_sendable(&self, t: &Type, params: &[String], sendable: &HashSet<String>, seen: &mut Vec<String>) -> Option<NonSendable> {
        let t = self.norm_cow(t).into_owned();
        let nested = |mut ns: NonSendable| {
            ns.nested = true;
            ns
        };
        match &t.kind {
            TypeKind::Array(e) | TypeKind::Optional(e) => self.non_sendable(e, params, sendable, seen).map(nested),
            TypeKind::Dictionary(k, v) => self.non_sendable(k, params, sendable, seen).or_else(|| self.non_sendable(v, params, sendable, seen)).map(nested),
            TypeKind::Tuple(ts, _) => ts.iter().find_map(|e| self.non_sendable(e, params, sendable, seen)).map(nested),
            TypeKind::Function { effects, .. } if !effects.sendable => Some(NonSendable {
                ty: super::globals::type_source(&t),
                nested: false,
                note: "a function type must be marked '@Sendable' to conform to 'Sendable'".into(),
            }),
            // an async `@Sendable` closure is still an `Rc` (`is_send_fn`)
            TypeKind::Function { effects, .. } if effects.is_async => Some(NonSendable {
                ty: super::globals::type_source(&t),
                nested: false,
                note: "rustyswift does not support 'async' '@Sendable' function types in 'Sendable' classes yet".into(),
            }),
            TypeKind::Function { .. } => None,
            TypeKind::Any(ps) | TypeKind::Composition(ps) => {
                if ps.iter().any(|p| self.is_sendable_protocol_type(p)) {
                    return None;
                }
                let first = ps.iter().find_map(type_head_name);
                let note = match first.as_deref() {
                    Some("AnyObject") | None => "a type must conform to 'Sendable' to be shared between concurrency domains".to_string(),
                    Some(p) => format!("protocol '{p}' does not conform to the 'Sendable' protocol"),
                };
                let text = if ps.is_empty() { "Any".to_string() } else { super::globals::type_source(&t) };
                Some(NonSendable { ty: text, nested: false, note })
            }
            TypeKind::Path(segs) => {
                let n = type_head_name(&t)?;
                let last = segs.last()?;
                if segs.len() == 1 && params.contains(&n) {
                    return (!sendable.contains(&n)).then(|| NonSendable {
                        ty: n.clone(),
                        nested: false,
                        note: format!("consider making generic parameter '{n}' conform to the 'Sendable' protocol"),
                    });
                }
                if segs.len() == 1 && matches!(n.as_str(), "Any" | "AnyObject") && !self.ix.types.contains(&n) && !self.ix.protocols.contains_key(&n) {
                    return Some(NonSendable { ty: n.clone(), nested: false, note: "a type must conform to 'Sendable' to be shared between concurrency domains".into() });
                }
                let arg = last.generic_args.iter().find_map(|a| self.non_sendable(a, params, sendable, seen)).map(nested);
                if let Some(info) = self.ix.classes.get(&n) {
                    if info.is_actor || conforms_sendable(self.ix, &n) {
                        return arg;
                    }
                    return Some(NonSendable { ty: super::globals::type_source(&t), nested: false, note: format!("class '{n}' does not conform to the 'Sendable' protocol") });
                }
                if self.ix.protocols.contains_key(&n) {
                    return (!self.is_sendable_protocol(&n)).then(|| NonSendable {
                        ty: format!("any {n}"),
                        nested: false,
                        note: format!("protocol '{n}' does not conform to the 'Sendable' protocol"),
                    });
                }
                let kind = if self.ix.structs.contains_key(&n) {
                    "struct"
                } else if self.ix.enums.contains_key(&n) {
                    "enum"
                } else {
                    // a standard type (its elements are checked) or a type this check does not know
                    return arg;
                };
                if arg.is_some() {
                    return arg;
                }
                if conforms_sendable(self.ix, &n) || seen.contains(&n) {
                    return None;
                }
                seen.push(n.clone());
                let inner = self.value_type_non_sendable(&n, seen);
                seen.pop();
                inner.map(|_| NonSendable {
                    ty: super::globals::type_source(&t),
                    nested: false,
                    note: format!("consider making {kind} '{n}' conform to the 'Sendable' protocol"),
                })
            }
            _ => None,
        }
    }

    /// A struct's stored values or an enum's payloads that are not Sendable (its own generic
    /// parameters count as Sendable: the arguments were checked).
    fn value_type_non_sendable(&self, n: &str, seen: &mut Vec<String>) -> Option<NonSendable> {
        if let Some(s) = self.ix.structs.get(n) {
            let own: HashSet<String> = s.generic_params.iter().cloned().collect();
            let ps: Vec<String> = s.generic_params.clone();
            return s.fields.iter().filter_map(|(_, t)| t.as_ref()).find_map(|t| self.non_sendable(t, &ps, &own, seen));
        }
        let cases = self.ix.enums.get(n)?;
        cases.iter().flat_map(|(_, c)| c.payload_types.iter().flatten()).find_map(|t| self.non_sendable(t, &[], &HashSet::default(), seen))
    }
}

/// The span of stored property `name`'s name in the class's own members (Swift points at the
/// name), else `fallback`.
fn prop_span(s: &StructDecl, name: &str, fallback: rustyswift_syntax::Span) -> rustyswift_syntax::Span {
    fn find(p: &Pattern, name: &str) -> Option<rustyswift_syntax::Span> {
        match &p.kind {
            PatternKind::Ident(id) if id.name == name => Some(id.span),
            PatternKind::Typed(inner, _) => find(inner, name),
            PatternKind::Tuple(ps) => ps.iter().find_map(|p| find(p, name)),
            _ => None,
        }
    }
    s.members.iter().find_map(|m| if let ItemKind::Var(v) = &m.kind { find(&v.pattern, name) } else { None }).unwrap_or(fallback)
}
