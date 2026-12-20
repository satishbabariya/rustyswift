//! Existentials of protocols with associated types: `any Container`, `any Container<Int>`
//! (`docs/design/decisions/assoc-existentials.md`).
//!
//! Rust's `dyn Container` needs every associated type fixed, so `any P` is a box of a companion
//! trait the compiler writes from `P`'s trait once every body is lowered
//! (`pat_existential_items`):
//!
//! - `__TsDyn_P` (`any P`): each instance requirement as `__ts_dyn_m`, with the associated
//!   types erased as Swift erases them, to `Any` (`Box<dyn SwiftAny>`) or to the existential of
//!   their one protocol bound (`any Q`), and `Self` to `any P`. A blanket impl for every
//!   `__T: P + Clone` converts: a result is erased (`P::__ts_erase_A`, which a conformance
//!   overrides to box a printable value as one), an argument of an associated type or `Self`
//!   is downcast back to the value's own type.
//! - `__TsDynC_P<__A0, …>` (`any P<Int>`): the same, with the primary associated types kept as
//!   the trait's parameters (`impl<__T: P> __TsDynC_P<<__T as P>::Item> for __T`).
//! - `impl P for Box<dyn __TsDyn_P>` (and for `Box<dyn __TsDynC_P<__A0>>`): an existential
//!   conforms to its protocol, with its associated types erased (or the primary ones fixed), so
//!   a member called on it reaches the value, and it opens where a generic `T: P` or `some P`
//!   parameter takes it (SE-0352).
//!
//! The Swift side (`tyenv.rs`) gives a member of `any P` its type with the same erasure
//! (`pat_assoc_map`). A member Swift does not allow on `any P` (one taking an associated type
//! or `Self`) is Swift's error (`pat_member_error`). Casts (`dyn_cast.rs`) box a value as
//! `any P` from the conformance tables like any protocol's, and `as? any P<Int>` downcasts the
//! value's own typed box (`__ts_dyn_typed`). An `any P` of a protocol without associated types
//! passed for a generic parameter is opened through `impl P for Box<dyn P>`
//! (`opened_existential_impls`).

use rustc_ast as r;
use rustc_ast_pretty::pprust;
use thin_vec::ThinVec;

use rustyswift_syntax::Span;
use rustyswift_syntax::ast::*;

use super::Lcx;
use crate::fx::HashMap;

/// A protocol with associated types and its existential.
#[derive(Clone, Debug, Default)]
pub struct PatExist {
    /// the associated types, in declaration order
    pub assoc: Vec<String>,
    /// the primary associated types (`protocol Container<Item>`)
    pub primary: Vec<String>,
    /// each associated type's erasure in `any P`: `Any` or `any Q`
    pub erased: HashMap<String, Type>,
    /// why `any P` is not supported
    pub unsupported: Option<String>,
    /// a protocol of this module whose companion this crate writes
    pub emit: bool,
    /// members that a value of `any P` cannot call (name → why)
    pub uncallable: HashMap<String, String>,
}

/// How a type of a requirement's signature mentions `Self` (Rust source of the lowered trait).
#[derive(Clone, Debug, PartialEq)]
enum Shape {
    Plain,
    Assoc(String),
    SelfT,
    Opt(Box<Shape>),
    Vec(Box<Shape>),
    Result(Box<Shape>, String),
    Unsupported,
}

fn classify(t: &str, assoc: &[String], proto: &str) -> Shape {
    let t = t.trim();
    let mentions = t.split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "Self");
    if !mentions {
        return Shape::Plain;
    }
    if t == "Self" {
        return Shape::SelfT;
    }
    for a in assoc {
        if t == format!("Self::{a}") || t == format!("<Self as {proto}>::{a}") {
            return Shape::Assoc(a.clone());
        }
    }
    let inner = |pre: &str| t.strip_prefix(pre).and_then(|r| r.strip_suffix('>'));
    if let Some(i) = inner("::std::option::Option<") {
        return match classify(i, assoc, proto) {
            Shape::Unsupported | Shape::Plain => Shape::Unsupported,
            s => Shape::Opt(Box::new(s)),
        };
    }
    if let Some(i) = inner("::std::vec::Vec<") {
        return match classify(i, assoc, proto) {
            s @ (Shape::Assoc(_) | Shape::SelfT) => Shape::Vec(Box::new(s)),
            _ => Shape::Unsupported,
        };
    }
    if let Some(i) = inner("::std::result::Result<")
        && let Some((ok, err)) = i.rsplit_once(", ")
        && classify(err, assoc, proto) == Shape::Plain
    {
        return match classify(ok, assoc, proto) {
            Shape::Unsupported | Shape::Plain => Shape::Unsupported,
            s => Shape::Result(Box::new(s), err.to_string()),
        };
    }
    Shape::Unsupported
}

/// How an associated type appears in a companion trait.
#[derive(Clone, Debug)]
enum Er {
    /// erased: the erased Rust type
    Erased(String),
    /// a primary associated type of `any P<…>`: the trait's parameter `__A{i}`
    Typed(usize),
}

/// A requirement as the companion trait has it.
struct Member {
    name: String,
    mutable: bool,
    params: Vec<(String, String, Shape)>,
    ret: Option<(String, Shape)>,
}

impl<'a> Lcx<'a> {
    /// The protocols with associated types, and whether (and how) `any P` exists for each.
    pub fn compute_pat_existentials(&mut self, file: &File) {
        let mut protos: Vec<(ProtocolDecl, bool, bool)> = vec![];
        for (items, local) in [(&file.items, true), (&self.extern_items, false)] {
            for it in items.iter() {
                if let ItemKind::Protocol(p) = &it.kind
                    && p.members.iter().any(|m| matches!(m.kind, ItemKind::AssociatedType(_)))
                {
                    protos.push((p.clone(), local, it.vis == Visibility::Public));
                }
            }
        }
        if protos.is_empty() {
            return;
        }
        let dump = format!("{:?}", file.items);
        let pat_names: Vec<String> = protos.iter().map(|(p, ..)| p.name.name.clone()).collect();
        let mut out: HashMap<String, PatExist> = HashMap::default();
        for (p, local, public) in &protos {
            let n = &p.name.name;
            let mut info = PatExist { primary: p.primary.iter().map(|i| i.name.clone()).collect(), ..Default::default() };
            let mut why: Option<String> = None;
            if self.ix.class_protocols.contains(n) {
                why = Some(format!("protocol '{n}' is class-constrained"));
            }
            if !p.where_clause.is_empty() {
                why.get_or_insert(format!("protocol '{n}' has a 'where' clause"));
            }
            if let Some(t) = p.inherits.iter().filter_map(crate::index::type_head_name).find(|t| !matches!(t.as_str(), "Sendable" | "Copyable" | "Escapable")) {
                why.get_or_insert(format!("protocol '{n}' refines '{t}'"));
            }
            for m in &p.members {
                match &m.kind {
                    ItemKind::AssociatedType(a) => {
                        let an = a.name.name.clone();
                        let bounds: Vec<String> =
                            a.bounds.iter().filter_map(crate::index::type_head_name).filter(|b| !matches!(b.as_str(), "Sendable" | "Copyable" | "Escapable")).collect();
                        let er = match bounds.as_slice() {
                            [] => Some(crate::index::named_type("Any")),
                            [q] if (self.clone_protos.contains(q) && !self.ix.class_protocols.contains(q)) || (pat_names.contains(q) && q != n) => {
                                Some(Type { kind: TypeKind::Any(vec![crate::index::named_type(q)]), span: Span::DUMMY })
                            }
                            _ => None,
                        };
                        match er {
                            Some(t) => {
                                info.erased.insert(an.clone(), t);
                            }
                            None => {
                                why.get_or_insert(format!("its associated type '{an}' requires '{}'", bounds.join(" & ")));
                            }
                        }
                        info.assoc.push(an);
                    }
                    ItemKind::Func(f) if !f.generics.params.is_empty() => {
                        why.get_or_insert(format!("its requirement '{}' is generic", f.name.name));
                    }
                    ItemKind::Func(f) if f.effects.is_async => {
                        why.get_or_insert(format!("its requirement '{}' is 'async'", f.name.name));
                    }
                    ItemKind::Subscript(_) => {
                        why.get_or_insert("it has a subscript requirement".to_string());
                    }
                    _ => {}
                }
            }
            info.unsupported = why;
            let head = format!("Type {{ kind: Path([PathSegment {{ name: Ident {{ name: {n:?}, ");
            let used = ["Any([", "ty: Some(", "ret: Some(", "Array(", "Optional("].iter().any(|pre| dump.contains(&format!("{pre}{head}")));
            info.emit = *local && info.unsupported.is_none() && (used || (*public && super::globals::makes_library(self.sess)));
            out.insert(n.clone(), info);
        }
        // (an associated type erased to `any Q` of a protocol with associated types: `Q`'s
        // companion too)
        let qs: Vec<String> = out
            .values()
            .filter(|i| i.emit)
            .flat_map(|i| i.erased.values().filter_map(|t| match &t.kind {
                TypeKind::Any(ps) => crate::index::type_head_name(&ps[0]),
                _ => None,
            }))
            .collect();
        for q in qs {
            if let Some(i) = out.get_mut(&q)
                && i.unsupported.is_none()
                && protos.iter().any(|(p, local, _)| p.name.name == q && *local)
            {
                i.emit = true;
            }
        }
        self.pat_exist = out;
    }

    /// `any P` of a protocol with associated types (`ps` = `[P]` or `[P<Int>]`): its
    /// companion's box, or a Swift-style error.
    pub fn pat_any_ty(&mut self, t: &Type, ps: &[Type], sp: rustc_span::Span) -> Option<Box<r::Ty>> {
        let names: Vec<String> = ps.iter().filter_map(crate::index::type_head_name).collect();
        let pi = names.iter().position(|n| self.pat_exist.contains_key(n))?;
        let n = names[pi].clone();
        let info = self.pat_exist[&n].clone();
        if ps.len() > 1 {
            self.err(t.span, format!("'any' of a composition with protocol '{n}', which has associated types, is not supported in rustyswift"));
            return Some(self.rb.ty_infer(sp));
        }
        if let Some(why) = &info.unsupported {
            // (every associated type fixed, `any Store<String, Int>`: `dyn Store<Key = …>`,
            // as before)
            let fixed = match &ps[0].kind {
                TypeKind::Path(segs) => segs.last().map_or(0, |s| s.generic_args.len()),
                _ => 0,
            };
            if fixed > 0 && fixed == info.primary.len() && info.assoc.iter().all(|a| info.primary.contains(a)) {
                return None;
            }
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(t.span, format!("'any {n}' is not supported in rustyswift: {why}"))
                    .with_note(format!("use a generic parameter or `some {n}` instead")),
            );
            return Some(self.rb.ty_infer(sp));
        }
        let args = match &ps[0].kind {
            TypeKind::Path(segs) => segs.last().map(|s| s.generic_args.clone()).unwrap_or_default(),
            _ => vec![],
        };
        if args.is_empty() {
            let dynt = self.rb.ty_dyn(thin_vec::thin_vec![self.rb.trait_bound(self.rb.path(&[&format!("__TsDyn_{n}")], sp), false)], sp);
            return Some(self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec::thin_vec![dynt], sp));
        }
        if args.len() != info.primary.len() {
            self.err(t.span, format!("protocol type '{n}' specialized with {} arguments, but it has {} primary associated types", args.len(), info.primary.len()));
            return Some(self.rb.ty_infer(sp));
        }
        let rargs: ThinVec<Box<r::Ty>> = args.iter().map(|a| self.ty(a, super::ty::TyPos::Other)).collect();
        let mut path = self.rb.path(&[], sp);
        path.segments.push(self.rb.segment(&format!("__TsDynC_{n}"), sp, Some(rargs)));
        let dynt = self.rb.ty_dyn(thin_vec::thin_vec![self.rb.trait_bound(path, false)], sp);
        Some(self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec::thin_vec![dynt], sp))
    }

    /// The protocol with associated types of an `any P` or `any P<…>` type, and its type
    /// arguments.
    pub fn pat_of(&self, t: &Type) -> Option<(String, Vec<Type>)> {
        let TypeKind::Any(ps) = &t.kind else { return None };
        let [p] = ps.as_slice() else { return None };
        let TypeKind::Path(segs) = &p.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        self.pat_exist.get(&seg.name.name).filter(|i| i.unsupported.is_none())?;
        Some((seg.name.name.clone(), seg.generic_args.clone()))
    }

    /// An `any P` (`P` without associated types) passed for a generic parameter bound by `P`
    /// (`T: P`, `some P`): Swift opens it (SE-0352), and rustyswift passes the box, which
    /// conforms through its object (`opened_existential_impls`).
    pub fn note_opened_existential(&mut self, value: &Expr, pty: &Type) {
        let Some(vt) = self.type_of(value).map(|t| self.norm_ty(&t)) else { return };
        let TypeKind::Any(ps) = &vt.kind else { return };
        let [pt] = ps.as_slice() else { return };
        let Some(p) = crate::index::type_head_name(pt) else { return };
        if self.pat_exist.contains_key(&p) || !self.ix.protocols.contains_key(&p) || self.ix.class_protocols.contains(&p) {
            return;
        }
        let bound = match &pty.kind {
            TypeKind::Some(qs) => qs.iter().filter_map(crate::index::type_head_name).any(|q| q == p),
            TypeKind::Path(segs) if let [seg] = segs.as_slice() && seg.generic_args.is_empty() => {
                self.callee_bounds.iter().any(|(n, b)| *n == seg.name.name && b.iter().any(|q| *q == p))
            }
            _ => false,
        };
        if bound && !self.opened_protos.iter().any(|(q, _)| *q == p) {
            self.opened_protos.push((p, value.span));
        }
    }

    /// `impl P for Box<dyn P>` for each protocol whose `any P` is opened for a generic
    /// parameter: each requirement forwards to the object. A protocol rustyswift cannot do this
    /// for (a requirement with `Self`, a static one, an initializer, another module's) is an
    /// error at the first such argument.
    pub fn opened_existential_impls(&mut self, items: &mut ThinVec<Box<r::Item>>, sp: rustc_span::Span) {
        for (p, at) in std::mem::take(&mut self.opened_protos) {
            if self.erased_protos.contains(&p) {
                continue;
            }
            let why = if self.ix.external.contains(&p) {
                Some(format!("protocol '{p}' is declared in another module"))
            } else if !self.erasable_protos.contains(&p) || !self.clone_protos.contains(&p) {
                Some(format!("protocol '{p}' has a requirement that uses 'Self', a static requirement, an initializer, a generic or closure member, or primary associated types"))
            } else {
                None
            };
            if let Some(why) = why {
                self.diags.push(
                    rustyswift_syntax::Diagnostic::error(at, format!("passing a value of type 'any {p}' for a generic parameter is not supported in rustyswift"))
                        .with_note(format!("{why}, so rustyswift cannot open the existential; pass a value of a concrete type, or make the parameter 'any {p}'")),
                );
                continue;
            }
            let mut reqs: Vec<Box<r::Fn>> = vec![];
            for it in items.iter() {
                if let r::ItemKind::Trait(t) = &it.kind
                    && t.ident.name.as_str() == p
                {
                    for ai in &t.items {
                        if let r::AssocItemKind::Fn(f) = &ai.kind
                            && f.generics.params.is_empty()
                            && !f.generics.where_clause.predicates.iter().any(|w| matches!(&w.kind, r::WherePredicateKind::BoundPredicate(b) if pprust::where_bound_predicate_to_string(b).contains("Sized")))
                            && f.sig.decl.inputs.first().is_some_and(|q| q.is_self())
                        {
                            let mut f = f.clone();
                            f.body = None;
                            reqs.push(f);
                        }
                    }
                }
            }
            items.extend(self.erased_protocol_impl(&p, &reqs, sp));
        }
    }

    /// `c.push(x)` on an `any Container`, whose parameter is of an erased associated type or
    /// `Self`: Swift's error. A result rustyswift cannot erase is an error too. `true`: reported.
    pub fn pat_member_error(&mut self, base: &Expr, name: &Ident, args: &[Arg]) -> bool {
        let Some(bt) = self.type_of(base) else { return false };
        let bt = self.norm_ty(&bt);
        let Some((pn, targs)) = self.pat_of(&bt) else { return false };
        let info = self.pat_exist[&pn].clone();
        let Some(f) = self.method_on(&pn, &name.name, args) else { return false };
        if f.is_static {
            return false;
        }
        let fixed: Vec<String> = info.primary.iter().take(targs.len()).cloned().collect();
        let erased: Vec<String> = info.assoc.iter().filter(|a| !fixed.contains(*a)).cloned().collect();
        let written = super::globals::type_source(&bt);
        let bad_param = f.param_types.iter().any(|t| super::mentions_self(t) || names_in(t, &erased));
        if bad_param {
            self.diags.push(rustyswift_syntax::Diagnostic::error(
                name.span,
                format!("member '{}' cannot be used on value of type '{written}'; consider using a generic constraint instead", name.name),
            ));
            return true;
        }
        if let Some(r) = &f.ret
            && (super::mentions_self(r) || names_in(r, &erased))
            && !erasable_result(r, &erased)
        {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(name.span, format!("member '{}' of '{written}' is not supported in rustyswift: its result mentions an associated type rustyswift cannot erase here", name.name))
                    .with_note("an associated type (or `Self`) is erased in a result that is the type itself, an Optional or an Array of it; call the member through a generic constraint instead"),
            );
            return true;
        }
        false
    }

    /// The types of `any P`'s associated types, as a member's type sees them: erased, or the
    /// primary ones `any P<Int>` fixes.
    pub fn pat_assoc_map(&self, o: &Type) -> Option<HashMap<String, Type>> {
        let (n, args) = self.pat_of(o)?;
        let info = &self.pat_exist[&n];
        let mut map: HashMap<String, Type> = info.erased.clone();
        for (a, t) in info.primary.iter().zip(args.iter()) {
            map.insert(a.clone(), t.clone());
        }
        Some(map)
    }

    /// The companion traits of the existentials of protocols with associated types, after every
    /// body is lowered.
    pub fn pat_existential_items(&mut self, items: &mut ThinVec<Box<r::Item>>, sp: rustc_span::Span) {
        let mut names: Vec<String> = self.pat_exist.iter().filter(|(_, i)| i.emit).map(|(n, _)| n.clone()).collect();
        if names.is_empty() {
            return;
        }
        names.sort();
        let mut src = String::new();
        let mut erase_overrides: Vec<(String, Vec<(String, String)>)> = vec![];
        let mut to_any_overrides: Vec<(String, String)> = vec![];
        for n in &names {
            let info = self.pat_exist[n].clone();
            let Some(trait_item) = items.iter().find(|it| matches!(&it.kind, r::ItemKind::Trait(t) if t.ident.name.as_str() == n)) else { continue };
            let pub_ = if matches!(trait_item.vis.kind, r::VisibilityKind::Public) { "pub " } else { "" };
            let r::ItemKind::Trait(tr) = &trait_item.kind else { continue };
            // the associated types' bounds (Rust)
            let mut abounds: HashMap<String, String> = HashMap::default();
            for ai in &tr.items {
                if let r::AssocItemKind::Type(ta) = &ai.kind {
                    abounds.insert(ta.ident.name.to_string(), pprust::bounds_to_string(&ta.bounds));
                }
            }
            let erased_rust: HashMap<String, String> = info
                .erased
                .iter()
                .map(|(a, t)| (a.clone(), pprust::ty_to_string(&self.ty(t, super::ty::TyPos::Other))))
                .collect();
            // the members
            let mut members: Vec<Member> = vec![];
            let mut statics: Vec<String> = vec![];
            let mut uncallable: HashMap<String, String> = HashMap::default();
            for ai in &tr.items {
                let r::AssocItemKind::Fn(f) = &ai.kind else { continue };
                let name = f.ident.name.to_string();
                if name.starts_with("__ts_") {
                    continue;
                }
                let Some(slf) = f.sig.decl.inputs.first().and_then(|q| q.to_self()) else {
                    statics.push(name);
                    continue;
                };
                let mutable = match slf.node {
                    r::SelfKind::Region(_, m) => m == r::Mutability::Mut,
                    _ => {
                        uncallable.insert(name, "it consumes its value".into());
                        continue;
                    }
                };
                if !f.generics.params.is_empty() || f.sig.header.coroutine_marker.is_some() {
                    uncallable.insert(name, "it is generic or 'async'".into());
                    continue;
                }
                let mut params = vec![];
                let mut ok = true;
                for q in f.sig.decl.inputs.iter().skip(1) {
                    let r::PatKind::Ident(_, id, _) = &q.pat.kind else {
                        ok = false;
                        break;
                    };
                    let ts = pprust::ty_to_string(&q.ty);
                    let shape = classify(&ts, &info.assoc, n);
                    if !matches!(shape, Shape::Plain | Shape::Assoc(_) | Shape::SelfT) || ts.contains("impl ") {
                        ok = false;
                        break;
                    }
                    params.push((id.name.to_string(), ts, shape));
                }
                let ret = match &f.sig.decl.output {
                    r::FnRetTy::Default(_) => None,
                    r::FnRetTy::Ty(t) => {
                        let ts = pprust::ty_to_string(t);
                        let shape = classify(&ts, &info.assoc, n);
                        if shape == Shape::Unsupported || ts.contains("impl ") {
                            ok = false;
                        }
                        Some((ts, shape))
                    }
                };
                if !ok {
                    uncallable.insert(name, "rustyswift cannot erase its signature".into());
                    continue;
                }
                members.push(Member { name, mutable, params, ret });
            }
            if let Some(i) = self.pat_exist.get_mut(n) {
                i.uncallable = uncallable.clone();
            }
            let assoc = &info.assoc;
            let anames: Vec<String> = info.primary.clone();
            // one companion (`typed`: `__TsDynC_P<…>`)
            for typed in [false, true] {
                if typed && anames.is_empty() {
                    continue;
                }
                let er: HashMap<String, Er> = assoc
                    .iter()
                    .map(|a| match anames.iter().position(|x| x == a) {
                        Some(i) if typed => (a.clone(), Er::Typed(i)),
                        _ => (a.clone(), Er::Erased(erased_rust.get(a).cloned().unwrap_or_default())),
                    })
                    .collect();
                let gparams: Vec<String> = (0..anames.len()).map(|i| format!("__A{i}")).collect();
                let tname = if typed { format!("__TsDynC_{n}") } else { format!("__TsDyn_{n}") };
                let tdecl = if typed {
                    let ps: Vec<String> = anames.iter().enumerate().map(|(i, a)| format!("__A{i}: {}", abounds.get(a).cloned().unwrap_or_else(|| "'static".into()))).collect();
                    format!("{tname}<{}>", ps.join(", "))
                } else {
                    tname.clone()
                };
                let tuse = if typed { format!("{tname}<{}>", gparams.join(", ")) } else { tname.clone() };
                let tuse_impl = if typed { format!("{tname}<{}>", anames.iter().map(|a| format!("<__T as {n}>::{a}")).collect::<Vec<_>>().join(", ")) } else { tname.clone() };
                // a type of the signature (in the trait, or in its blanket impl)
                let sty = |s: &Shape, orig: &str, imp: bool, param: bool| -> String {
                    fn go(s: &Shape, orig: &str, er: &HashMap<String, Er>, n: &str, imp: bool, param: bool, me: &str) -> String {
                        match s {
                            Shape::Plain => orig.to_string(),
                            Shape::Assoc(a) => match &er[a] {
                                Er::Erased(t) => t.clone(),
                                Er::Typed(i) if imp => format!("<__T as {n}>::{a}"),
                                Er::Typed(i) => format!("__A{i}"),
                            },
                            Shape::SelfT if param => "&dyn ::std::any::Any".to_string(),
                            Shape::SelfT => format!("::std::boxed::Box<dyn {me}>"),
                            Shape::Opt(x) => format!("::std::option::Option<{}>", go(x, "", er, n, imp, param, me)),
                            Shape::Vec(x) => format!("::std::vec::Vec<{}>", go(x, "", er, n, imp, param, me)),
                            Shape::Result(x, e) => format!("::std::result::Result<{}, {e}>", go(x, "", er, n, imp, param, me)),
                            Shape::Unsupported => "()".to_string(),
                        }
                    }
                    go(s, orig, &er, n, imp, param, if imp { &tuse_impl } else { &tuse })
                };
                // a result converted from the requirement's (blanket impl)
                fn conv(s: &Shape, v: &str, er: &HashMap<String, Er>, n: &str, me: &str) -> String {
                    match s {
                        Shape::Plain | Shape::Unsupported => v.to_string(),
                        Shape::Assoc(a) => match &er[a] {
                            Er::Erased(_) => format!("<__T as {n}>::__ts_erase_{a}({v})"),
                            Er::Typed(_) => v.to_string(),
                        },
                        Shape::SelfT => format!("(::std::boxed::Box::new({v}) as ::std::boxed::Box<dyn {me}>)"),
                        Shape::Opt(x) | Shape::Result(x, _) => format!("{v}.map(|__x| {})", conv(x, "__x", er, n, me)),
                        Shape::Vec(x) => format!("{v}.into_iter().map(|__x| {}).collect::<::std::vec::Vec<_>>()", conv(x, "__x", er, n, me)),
                    }
                }
                let mut tr_items = format!(
                    "fn __ts_dyn_clone(&self) -> ::std::boxed::Box<dyn {tuse}>; fn __ts_dyn_as_any(&self) -> &dyn ::std::any::Any; fn __ts_dyn_to_any(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny>; "
                );
                let mut im_items = format!(
                    "fn __ts_dyn_clone(&self) -> ::std::boxed::Box<dyn {tuse_impl}> {{ ::std::boxed::Box::new(::std::clone::Clone::clone(self)) }} \
                     fn __ts_dyn_as_any(&self) -> &dyn ::std::any::Any {{ self }} \
                     fn __ts_dyn_to_any(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny> {{ <__T as {n}>::__ts_to_any_value(self) }} "
                );
                if typed {
                    tr_items.push_str(&format!("fn __ts_dyn_erase(&self) -> ::std::boxed::Box<dyn __TsDyn_{n}>; "));
                    im_items.push_str(&format!("fn __ts_dyn_erase(&self) -> ::std::boxed::Box<dyn __TsDyn_{n}> {{ ::std::boxed::Box::new(::std::clone::Clone::clone(self)) }} "));
                } else if !anames.is_empty() {
                    // (`as? any P<Int>`: the value as an `any P<…>` of its own types, to downcast)
                    let own = format!("__TsDynC_{n}<{}>", anames.iter().map(|a| format!("<__T as {n}>::{a}")).collect::<Vec<_>>().join(", "));
                    tr_items.push_str("fn __ts_dyn_typed(&self) -> ::std::boxed::Box<dyn ::std::any::Any>; ");
                    im_items.push_str(&format!(
                        "fn __ts_dyn_typed(&self) -> ::std::boxed::Box<dyn ::std::any::Any> {{ <__T as {n}>::__ts_typed_value(self).unwrap_or_else(|| ::std::boxed::Box::new(::std::boxed::Box::new(::std::clone::Clone::clone(self)) as ::std::boxed::Box<dyn {own}>)) }} "
                    ));
                }
                if self.conformance_glue {
                    tr_items.push_str("fn __ts_dyn_conf(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>>; ");
                    im_items.push_str(&format!("fn __ts_dyn_conf(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> {{ <__T as {n}>::__ts_conforms(self, __p) }} "));
                }
                let mut box_items = String::new();
                for m in &members {
                    let recv = if m.mutable { "&mut self" } else { "&self" };
                    let tparams: Vec<String> = m.params.iter().map(|(p, t, s)| format!("{p}: {}", sty(s, t, false, true))).collect();
                    let iparams: Vec<String> = m.params.iter().map(|(p, t, s)| format!("{p}: {}", sty(s, t, true, true))).collect();
                    let tret = m.ret.as_ref().map(|(t, s)| format!(" -> {}", sty(s, t, false, false))).unwrap_or_default();
                    let iret = m.ret.as_ref().map(|(t, s)| format!(" -> {}", sty(s, t, true, false))).unwrap_or_default();
                    let args: Vec<String> = m
                        .params
                        .iter()
                        .map(|(p, _, s)| match s {
                            Shape::Assoc(a) if matches!(er[a], Er::Erased(_)) => format!(
                                "::std::clone::Clone::clone({p}.__ts_dyn_any().downcast_ref::<<__T as {n}>::{a}>().expect(\"an argument of another type for '{a}' of an opened 'any {n}'\"))"
                            ),
                            Shape::SelfT => format!("::std::clone::Clone::clone({p}.downcast_ref::<__T>().expect(\"a value of another type for 'Self' of an opened 'any {n}'\"))"),
                            _ => p.clone(),
                        })
                        .collect();
                    let call = format!("<__T as {n}>::{}(self{}{})", m.name, if args.is_empty() { "" } else { ", " }, args.join(", "));
                    let body = match &m.ret {
                        Some((_, s)) => conv(s, &call, &er, n, &tuse_impl),
                        None => call,
                    };
                    tr_items.push_str(&format!("fn __ts_dyn_{}({recv}{}{}){tret}; ", m.name, if tparams.is_empty() { "" } else { ", " }, tparams.join(", ")));
                    im_items.push_str(&format!("fn __ts_dyn_{}({recv}{}{}){iret} {{ {body} }} ", m.name, if iparams.is_empty() { "" } else { ", " }, iparams.join(", ")));
                    let _ = &mut box_items;
                }
                // (an inherent method of the object, as for any other `any P`: a trait method would
                // be found ambiguously on the box, which implements both traits)
                let conforms_inh = if self.conformance_glue {
                    format!("#[doc(hidden)] #[allow(dead_code)] {pub_}fn __ts_dyn_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> {{ self.__ts_dyn_conf(__p) }}")
                } else {
                    String::new()
                };
                let bounds = if typed {
                    format!("<{}>", anames.iter().enumerate().map(|(i, a)| format!("__A{i}: {}", abounds.get(a).cloned().unwrap_or_else(|| "'static".into()))).collect::<Vec<_>>().join(", "))
                } else {
                    String::new()
                };
                src.push_str(&format!(
                    "#[doc(hidden)] #[allow(non_camel_case_types, dead_code, non_snake_case)] {pub_}trait {tdecl} {{ {tr_items} }}\n\
                     impl<__T: {n} + ::std::clone::Clone + 'static> {tuse_impl} for __T {{ {im_items} }}\n\
                     impl{bounds} ::std::clone::Clone for ::std::boxed::Box<dyn {tuse}> {{ fn clone(&self) -> Self {{ (**self).__ts_dyn_clone() }} }}\n\
                     impl{bounds} dyn {tuse} {{ #[doc(hidden)] #[allow(dead_code)] {pub_}fn __ts_dyn_any(&self) -> &dyn ::std::any::Any {{ self.__ts_dyn_as_any() }} {conforms_inh} }}\n"
                ));
            }
            // (each associated type's erasure, a hidden member of `P`, which each conformance
            // overrides with one that boxes a printable value as one)
            let mut erasers = vec![];
            for a in assoc {
                let Some(t) = erased_rust.get(a) else { continue };
                let default = if t.contains("SwiftAny") { "::rustyswift_rt::ts_any(__v)".to_string() } else { format!("(::std::boxed::Box::new(__v) as {t})") };
                erasers.push((a.clone(), t.clone(), default));
            }
            erase_overrides.push((n.clone(), erasers.iter().filter(|(_, t, _)| t.contains("SwiftAny")).map(|(a, t, _)| (a.clone(), t.clone())).collect()));
            let mut hidden = String::new();
            for (a, t, d) in &erasers {
                hidden.push_str(&format!("#[doc(hidden)] fn __ts_erase_{a}(__v: Self::{a}) -> {t} where Self: Sized {{ {d} }} "));
            }
            let conforms = if self.conformance_glue { format!("::std::option::Option::Some(|__x: &Self, __p: &str| <Self as {n}>::__ts_conforms(__x, __p))") } else { "::std::option::Option::None".to_string() };
            let to_any = format!(
                "#[doc(hidden)] fn __ts_to_any_value(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny> where Self: Sized + ::std::clone::Clone + 'static {{ #[allow(unused_imports)] use ::rustyswift_rt::{{AnyBoxDescribed as _, AnyBoxPlain as _}}; (&&::rustyswift_rt::AnyBoxer(::std::clone::Clone::clone(self), {conforms})).ts_any_box() }} "
            );
            hidden.push_str(&to_any);
            // (an `any P` boxed again, as a generic value: its own value's typed copy)
            if !anames.is_empty() {
                hidden.push_str("#[doc(hidden)] fn __ts_typed_value(&self) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> where Self: Sized { ::std::option::Option::None } ");
            }
            to_any_overrides.push((n.clone(), to_any));
            if self.conformance_glue && !tr.items.iter().any(|i| i.kind.ident().is_some_and(|x| x.name.as_str() == "__ts_conforms")) {
                hidden.push_str("#[doc(hidden)] fn __ts_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> where Self: 'static { ::std::option::Option::None } ");
            }
            let extra = parse_trait_items(self, &hidden, sp);
            // `impl P for Box<dyn __TsDyn_P>` (and `Box<dyn __TsDynC_P<…>>`)
            for typed in [false, true] {
                if typed && anames.is_empty() {
                    continue;
                }
                let gparams: Vec<String> = (0..anames.len()).map(|i| format!("__A{i}")).collect();
                let (head, target) = if typed {
                    let ps: Vec<String> = anames.iter().enumerate().map(|(i, a)| format!("__A{i}: {}", abounds.get(a).cloned().unwrap_or_else(|| "'static".into()))).collect();
                    (format!("impl<{}>", ps.join(", ")), format!("::std::boxed::Box<dyn __TsDynC_{n}<{}>>", gparams.join(", ")))
                } else {
                    ("impl".to_string(), format!("::std::boxed::Box<dyn __TsDyn_{n}>"))
                };
                let mut body = String::new();
                for a in assoc {
                    let t = match anames.iter().position(|x| x == a) {
                        Some(i) if typed => format!("__A{i}"),
                        _ => erased_rust.get(a).cloned().unwrap_or_default(),
                    };
                    body.push_str(&format!("type {a} = {t}; "));
                    if !(typed && anames.contains(a)) && erased_rust.contains_key(a) {
                        body.push_str(&format!("fn __ts_erase_{a}(__v: Self::{a}) -> {t} {{ __v }} "));
                    }
                }
                body.push_str("fn __ts_to_any_value(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny> { (**self).__ts_dyn_to_any() } ");
                if !anames.is_empty() {
                    body.push_str(if typed {
                        "fn __ts_typed_value(&self) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> { ::std::option::Option::Some(::std::boxed::Box::new(::std::clone::Clone::clone(self))) } "
                    } else {
                        "fn __ts_typed_value(&self) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> { ::std::option::Option::Some((**self).__ts_dyn_typed()) } "
                    });
                }
                if self.conformance_glue {
                    body.push_str("fn __ts_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> { (**self).__ts_dyn_conf(__p) } ");
                }
                src.push_str(&format!("#[allow(non_snake_case)] {head} {n} for {target} {{ {body} }}\n"));
            }
            // add the hidden members to the trait, and the forwarding members to the box impls
            let fns: Vec<Box<r::Fn>> = tr
                .items
                .iter()
                .filter_map(|i| match &i.kind {
                    r::AssocItemKind::Fn(f) if !f.ident.name.as_str().starts_with("__ts_") => Some(f.clone()),
                    _ => None,
                })
                .collect();
            let members_by: HashMap<String, &Member> = members.iter().map(|m| (m.name.clone(), m)).collect();
            let mut forwards: Vec<Box<r::AssocItem>> = vec![];
            for f in fns {
                let name = f.ident.name.to_string();
                let mut g = f.clone();
                let fsp = g.sig.span;
                let body = if let Some(m) = members_by.get(&name) {
                    let args: Vec<String> = m.params.iter().map(|(p, _, s)| if *s == Shape::SelfT { format!("(*{p}).__ts_dyn_as_any()") } else { p.clone() }).collect();
                    format!("(**self).__ts_dyn_{name}({})", args.join(", "))
                } else if f.body.is_some() && statics.contains(&name) {
                    continue;
                } else {
                    format!("::std::unreachable!(\"rustyswift: '{name}' of an opened 'any {n}'\")")
                };
                let Some(e) = parse_expr_src(self, &body, sp) else { continue };
                g.body = Some(self.rb.block_of_expr(e));
                let _ = fsp;
                forwards.push(self.rb.assoc(r::AssocItemKind::Fn(g), false, sp));
            }
            for it in items.iter_mut() {
                if let r::ItemKind::Trait(t) = &mut it.kind
                    && t.ident.name.as_str() == n
                {
                    t.items.extend(extra.clone());
                }
            }
            let parsed = crate::tokens::parse_items(&self.sess.psess, &std::mem::take(&mut src), sp);
            if parsed.is_empty() {
                self.err(Span::DUMMY, format!("internal error: could not build 'any {n}'"));
            }
            for mut it in parsed {
                if let r::ItemKind::Impl(im) = &mut it.kind
                    && im.of_trait.as_ref().is_some_and(|t| t.trait_ref.path.segments.last().is_some_and(|s| s.ident.name.as_str() == n))
                {
                    im.items.extend(forwards.iter().cloned());
                }
                items.push(it);
            }
        }
        // each conformance's erasure of a printable associated type
        for (n, erasers) in erase_overrides {
            let mut s = to_any_overrides.iter().find(|(m, _)| *m == n).map(|(_, t)| t.clone()).unwrap_or_default();
            for (a, t) in &erasers {
                s.push_str(&format!(
                    "#[doc(hidden)] fn __ts_erase_{a}(__v: Self::{a}) -> {t} {{ #[allow(unused_imports)] use ::rustyswift_rt::{{AnyBoxDescribed as _, AnyBoxPlain as _}}; (&&::rustyswift_rt::AnyBoxer(__v, ::std::option::Option::None)).ts_any_box() }} "
                ));
            }
            let over = parse_trait_items(self, &s, sp);
            for it in items.iter_mut() {
                let r::ItemKind::Impl(im) = &mut it.kind else { continue };
                let Some(tr) = &im.of_trait else { continue };
                if !tr.trait_ref.path.segments.last().is_some_and(|s| s.ident.name.as_str() == n) {
                    continue;
                }
                let r::TyKind::Path(None, p) = &im.self_ty.kind else { continue };
                if p.segments.iter().any(|s| s.ident.name.as_str() == "Box") {
                    continue;
                }
                im.items.extend(over.iter().cloned());
            }
        }
    }
}

/// The items of a trait written as source (`trait X { … }`).
fn parse_trait_items(cx: &Lcx<'_>, body: &str, sp: rustc_span::Span) -> Vec<Box<r::AssocItem>> {
    match crate::tokens::parse_items(&cx.sess.psess, &format!("trait __X {{ {body} }}"), sp).pop().map(|i| i.kind) {
        Some(r::ItemKind::Trait(t)) => t.items.into_iter().collect(),
        _ => vec![],
    }
}

/// A compiler-written Rust expression.
fn parse_expr_src(cx: &Lcx<'_>, src: &str, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
    let item = crate::tokens::parse_items(&cx.sess.psess, &format!("fn __ts_glue() {{ {src} }}"), sp).pop()?;
    let r::ItemKind::Fn(f) = item.kind else { return None };
    let stmt = f.body?.stmts.pop()?;
    match stmt.kind {
        r::StmtKind::Expr(e) => Some(e),
        _ => None,
    }
}

/// A result type with `Self` or an associated type in a position `any P` erases it in: the type
/// itself, an Optional or an Array of one.
fn erasable_result(t: &Type, erased: &[String]) -> bool {
    match &t.kind {
        TypeKind::SelfType => true,
        TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && erased.contains(&segs[0].name.name) => true,
        TypeKind::Path(segs) if segs.len() == 2 && segs[0].name.name == "Self" && erased.contains(&segs[1].name.name) => true,
        TypeKind::Optional(x) | TypeKind::Array(x) => erasable_result(x, erased) || (!super::mentions_self(x) && !names_in(x, erased)),
        _ => !super::mentions_self(t) && !names_in(t, erased),
    }
}

/// Does `t` name one of `names` (anywhere, an `any`/`some` included)?
fn names_in(t: &Type, names: &[String]) -> bool {
    match &t.kind {
        TypeKind::Path(segs) => segs.iter().any(|s| names.contains(&s.name.name) || s.generic_args.iter().any(|a| names_in(a, names))),
        TypeKind::Array(e) | TypeKind::Optional(e) | TypeKind::Suppressed(e) => names_in(e, names),
        TypeKind::Dictionary(k, v) => names_in(k, names) || names_in(v, names),
        TypeKind::Tuple(ts, _) | TypeKind::Some(ts) | TypeKind::Any(ts) | TypeKind::Composition(ts) => ts.iter().any(|t| names_in(t, names)),
        TypeKind::Function { params, ret, .. } => params.iter().any(|t| names_in(t, names)) || names_in(ret, names),
        _ => false,
    }
}
