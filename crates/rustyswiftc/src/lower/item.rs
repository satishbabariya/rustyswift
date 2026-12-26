//! Items: functions, structs, enums, protocols, extensions, conformances.

use crate::fx::{HashMap, HashSet};

use rustc_ast as r;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::ast::*;

use super::ty::{TyPos, builtin_protocol, builtin_type};
use super::{FnCtx, InitCtx, Lcx};
use crate::index::{mangle, param_labels, type_head_name};

/// What kind of callable is being lowered.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FnKind {
    Free,
    /// method in an impl (`self_kind` from modifiers)
    Method,
    /// requirement or default method inside a trait
    TraitItem,
}

pub fn is_void(t: Option<&Type>) -> bool {
    match t.map(|t| &t.kind) {
        None => true,
        Some(TypeKind::Tuple(ts, _)) => ts.is_empty(),
        Some(TypeKind::Path(segs)) => segs.len() == 1 && segs[0].name.name == "Void",
        _ => false,
    }
}

/// Built-in protocols that map to derives/impls instead of crate traits.
/// std types without a size (`Path`, `OsStr`): a `borrowing` parameter of one is used as its
/// reference (#427).
const UNSIZED_STD_TYPES: &[&str] = &["Path", "OsStr", "CStr", "str"];

const KNOWN_PROTOCOLS: &[&str] = &[
    "Equatable",
    "Hashable",
    "Comparable",
    "Copyable",
    "CustomStringConvertible",
    "CustomDebugStringConvertible",
    "Error",
    "CaseIterable",
    "Sendable",
    "Codable",
    "Encodable",
    "Decodable",
    "Identifiable",
    "OptionSet",
    // conformances checked by shape: `for await` calls `makeAsyncIterator()` and `next()`
    "AsyncSequence",
    "AsyncIteratorProtocol",
    // a `mutating func next() -> UInt64`, forwarded to by `impl rustyswift_rt::RandomNumberGenerator`
    "RandomNumberGenerator",
    // `startIndex`/`endIndex`/`index(after:)`/`subscript`, forwarded to by `impl rustyswift_rt::Collection` (#330)
    "Collection",
    "BidirectionalCollection",
    "RandomAccessCollection",
    "MutableCollection",
    "RangeReplaceableCollection",
    // `makeIterator()` / `next()`, forwarded to by `impl IntoIterator` / `impl Iterator`
    "Sequence",
    "IteratorProtocol",
];

use crate::index::RAW_TYPES;

impl<'a> Lcx<'a> {
    pub fn lower_items(&mut self, items: Vec<&Item>) -> ThinVec<Box<r::Item>> {
        // group extensions by the type they extend
        let mut ext_by_type: HashMap<String, Vec<&Item>> = HashMap::default();
        for it in &items {
            if let ItemKind::Extension(x) = &it.kind
                && let Some(n) = type_head_name(&x.ty)
                && matches!(x.ty.kind, TypeKind::Path(_))
                && self.ix.is_local_type(&n)
                && !self.is_core_numeric_decl(&n)
            {
                ext_by_type.entry(n).or_default().push(it);
            }
        }
        // requirements without a default (`proto_plain_reqs`)
        for it in &items {
            if let ItemKind::Protocol(p) = &it.kind {
                let defaults: HashSet<String> = ext_by_type
                    .get(&p.name.name)
                    .into_iter()
                    .flatten()
                    .filter_map(|x| match &x.kind {
                        ItemKind::Extension(x) if x.where_clause.is_empty() => Some(x.members.iter().filter_map(member_key).collect::<Vec<_>>()),
                        _ => None,
                    })
                    .flatten()
                    .collect();
                let reqs: Vec<Item> = p.members.iter().filter(|m| member_key(m).is_some_and(|k| !defaults.contains(&k))).cloned().collect();
                self.proto_plain_reqs.insert(p.name.name.clone(), reqs);
            }
        }
        self.builtin_witness_aliases(&items);
        // members of a refined protocol's extension that shadow a parent protocol's member (#121)
        for it in &items {
            if let ItemKind::Protocol(p) = &it.kind {
                for x in ext_by_type.get(&p.name.name).into_iter().flatten() {
                    let ItemKind::Extension(x) = &x.kind else { continue };
                    if !x.where_clause.is_empty() {
                        continue;
                    }
                    for m in &x.members {
                        if let Some(a) = member_key(m).and_then(|k| self.ix.shadowed_by_ext(&p.name.name, &k)) {
                            self.shadow_exts.entry(a).or_default().push((p.name.name.clone(), m.clone()));
                        }
                    }
                }
            }
        }
        // in the core, an extension member of a numeric protocol it declares that implements a
        // requirement (`extension Strideable { static func _step(…) }`) is the requirement's
        // default, so a program's conforming type has it too; the other members extend the
        // standard protocol (`foreign_extension`)
        let mut core_defaults: HashMap<String, Item> = HashMap::default();
        let mut core_exts: HashMap<*const Item, Item> = HashMap::default();
        for it in &items {
            if let ItemKind::Extension(x) = &it.kind
                && x.where_clause.is_empty()
                && let Some(n) = type_head_name(&x.ty)
                && self.is_core_numeric_decl(&n)
                && let Some(p) = self.ix.protocols.get(&n)
            {
                let (reqs, rest): (Vec<Item>, Vec<Item>) = x.members.iter().cloned().partition(|m| member_key(m).is_some_and(|k| p.is_witness(&k)));
                if reqs.is_empty() {
                    continue;
                }
                let with = |members: Vec<Item>| Item { kind: ItemKind::Extension(ExtensionDecl { members, ..x.clone() }), ..(*it).clone() };
                let d = core_defaults.entry(n).or_insert_with(|| with(vec![]));
                if let ItemKind::Extension(dx) = &mut d.kind {
                    dx.members.extend(reqs);
                }
                core_exts.insert(*it as *const Item, with(rest));
            }
        }
        let mut out = ThinVec::new();
        for it in items {
            match &it.kind {
                ItemKind::Import(path) => {
                    self.reject_rust_attrs(&it.attrs, "an `import`");
                    if matches!(path.first().map(|f| f.name.as_str()), Some("std" | "core" | "alloc")) {
                        out.extend(self.std_import(it, path));
                    } else {
                        out.extend(self.import(it, path));
                    }
                }
                ItemKind::Func(f) if is_operator_name(&f.name.name) => {
                    let mut assoc = ThinVec::new();
                    self.operator_fn(it, f, None, &mut assoc, &mut out);
                }
                ItemKind::Func(f) => {
                    if let Some(i) = self.free_fn(it, f) {
                        out.push(i);
                    }
                }
                ItemKind::Struct(s) => {
                    let exts = ext_by_type.remove(&s.name.name).unwrap_or_default();
                    out.extend(self.nominal(it, Nominal::Struct(s), exts));
                }
                ItemKind::Class(s) => {
                    self.reject_rust_attrs(&it.attrs, "a class");
                    for m in &s.members {
                        if matches!(m.kind, ItemKind::Var(_)) {
                            self.reject_rust_attrs(&m.attrs, "a property of a class");
                        }
                    }
                    let exts = ext_by_type.remove(&s.name.name).unwrap_or_default();
                    out.extend(self.class_item(it, s, exts));
                }
                ItemKind::Deinit(_) => self.err(it.span, "deinitializers may only be declared within a class"),
                ItemKind::Enum(e) => {
                    let exts = ext_by_type.remove(&e.name.name).unwrap_or_default();
                    out.extend(self.nominal(it, Nominal::Enum(e), exts));
                }
                ItemKind::Protocol(p) => {
                    self.reject_rust_attrs(&it.attrs, "a protocol");
                    let mut exts = ext_by_type.remove(&p.name.name).unwrap_or_default();
                    exts.extend(core_defaults.get(&p.name.name));
                    out.extend(self.protocol(it, p, exts));
                }
                ItemKind::Extension(x) => {
                    self.reject_rust_attrs(&it.attrs, "an extension");
                    let local = type_head_name(&x.ty)
                        .filter(|_| matches!(x.ty.kind, TypeKind::Path(_)))
                        .is_some_and(|n| self.ix.is_local_type(&n) && !self.is_core_numeric_decl(&n));
                    if !local {
                        match core_exts.get(&(it as *const Item)) {
                            Some(rest) if let ItemKind::Extension(rx) = &rest.kind => out.extend(self.foreign_extension(rest, rx)),
                            _ => out.extend(self.foreign_extension(it, x)),
                        }
                    }
                }
                ItemKind::TypeAlias(t) => {
                    self.reject_rust_attrs(&it.attrs, "a type alias");
                    let sp = self.sp(it.span);
                    let g = self.generics(&t.generics, vec![]);
                    let ty = self.ty(&t.ty, TyPos::Other);
                    let name = self.ident(&t.name);
                    out.push(self.rb.type_alias(name, g, ty, it.vis == Visibility::Public, sp));
                }
                ItemKind::Var(_) => self.reject_rust_attrs(&it.attrs, "a top-level variable"),
                ItemKind::Stmt(_) => {} // handled by lower_file (main)
                ItemKind::Init(_) => self.err(it.span, "`init` is only allowed inside a type"),
                ItemKind::Subscript(_) => self.err(it.span, "`subscript` is only allowed inside a type"),
                ItemKind::AssociatedType(_) => self.err(it.span, "`associatedtype` is only allowed inside a protocol"),
            }
        }
        out
    }

    // ───────────────────────────────────────────────── imports

    /// `import` of a Rust crate passed with `--extern`. Swift's `import Module` brings every public
    /// name of the module into scope; for a crate rustyswift does the same:
    ///
    /// | rustyswift                        | Rust                           |
    /// |-------------------------------|--------------------------------|
    /// | `import serde`                | `use ::serde::*;`              |
    /// | `import serde_json.to_string` | `use ::serde_json::to_string;` |
    ///
    /// so `@derive(Serialize)` finds serde's derive macro and `to_string(borrow p)` calls
    /// `serde_json::to_string`. Any other `import` (`import Foundation`) is accepted and ignored.
    /// The lowering itself uses absolute paths (`::std::result::Result`), so a glob that exports a
    /// `Result` or an `Error` cannot capture them.
    fn import(&mut self, it: &Item, path: &[Ident]) -> Option<Box<r::Item>> {
        let first = path.first()?;
        if first.name == "rustyswift_rt" || !self.is_extern_crate(&first.name) {
            return None;
        }
        let sp = self.sp(it.span);
        let segs: Vec<&str> = path.iter().map(|id| id.name.as_str()).collect();
        let mut item = if segs.len() == 1 {
            self.rb.use_glob(&segs, sp)
        } else {
            let mut segments = ThinVec::with_capacity(segs.len() + 1);
            segments.push(r::PathSegment::path_root(sp));
            segments.extend(path.iter().map(|id| r::PathSegment::from_ident(self.rb.ident(&id.name, self.sp(id.span)))));
            self.rb.use_simple(self.rb.path_from_segments(segments, sp), sp)
        };
        // a glob that only brings in a derive macro, or a trait used for its methods, may look
        // unused to rustc
        item.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_imports"], false, sp));
        Some(item)
    }

    /// `import std.collections` → `use ::std::collections::*;` and `import std.collections.BTreeMap`
    /// → `use ::std::collections::BTreeMap;` (#427). A path is a module, and imported with a glob,
    /// when it is `std.<one segment>` or in [`crate::index::STD_MODULES`]. A file with a glob also gets explicit
    /// `use`s of the runtime's core free functions (`max`, `swap`, …), so that they beat a std
    /// function of the same name (`std::cmp::max`): Swift core names win.
    fn std_import(&mut self, it: &Item, path: &[Ident]) -> Vec<Box<r::Item>> {
        let segs: Vec<&str> = path.iter().map(|id| id.name.as_str()).collect();
        if segs[0] == "alloc" {
            let rest = segs[1..].join(".");
            self.err(path[0].span, format!("`alloc` is re-exported by `std`: import `std.{}`", if rest.is_empty() { "collections" } else { &rest }));
            return vec![];
        }
        if segs.len() == 1 {
            self.err(it.span, format!("import a module of `{0}`, such as `import {0}.collections`", segs[0]));
            return vec![];
        }
        let sp = self.sp(it.span);
        let lo = sp.shrink_to_lo();
        let glob = segs.len() == 2 || crate::index::STD_MODULES.contains(&segs[1..].join(".").as_str());
        if !glob && CORE_FUNCTIONS.contains(&segs[segs.len() - 1]) {
            let name = segs[segs.len() - 1];
            self.err(path[path.len() - 1].span, format!("`{name}` is a Swift core name; call `{}` by its path instead", segs.join(".")));
            return vec![];
        }
        let mut out = vec![];
        let mut item = if glob {
            self.rb.use_glob(&segs, sp)
        } else {
            let mut segments = ThinVec::with_capacity(segs.len() + 1);
            segments.push(r::PathSegment::path_root(sp));
            segments.extend(path.iter().map(|id| r::PathSegment::from_ident(self.rb.ident(&id.name, self.sp(id.span)))));
            self.rb.use_simple(self.rb.path_from_segments(segments, sp), sp)
        };
        item.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_imports"], false, sp));
        out.push(item);
        let file = self.sess.source_map().lookup_source_file(sp.lo()).start_pos;
        if glob && self.std_pinned.insert(file) {
            for name in CORE_FUNCTIONS {
                if self.ix.funcs_by_base.contains_key(*name) || self.ix.types.contains(*name) {
                    continue;
                }
                let path: &[&str] = if self.with_core && CORE_LIBRARY_FUNCTIONS.contains(name) { &["rustyswift_core", name] } else { &["rustyswift_rt", "prelude", name] };
                let mut u = self.rb.use_simple(self.rb.global_path(path, lo), lo);
                u.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_imports"], false, lo));
                out.push(u);
            }
        }
        out
    }

    /// `init(_ e: std.io.Error)` on an error type: `impl From<std::io::Error> for AppError`, so
    /// that `try` (Rust's `?`) in a `throws(AppError)` function converts the error with that
    /// initializer (#427). Only an unlabeled, single-parameter, non-failable, non-throwing,
    /// non-generic initializer of a non-generic type, whose parameter is not the type itself;
    /// one impl per parameter type.
    fn error_from_inits(&mut self, name: &str, generics: &Generics, members: &[&Item], g: &r::Generics, self_ty: &r::Ty, sp: rustc_span::Span) -> Vec<Box<r::Item>> {
        let mut out = vec![];
        if !generics.params.is_empty() {
            return out;
        }
        let mut seen = HashSet::default();
        for m in members {
            let ItemKind::Init(i) = &m.kind else { continue };
            if i.failable || i.effects.throws.is_some() || i.effects.is_async || !i.generics.params.is_empty() || i.params.len() != 1 {
                continue;
            }
            let p = &i.params[0];
            if p.label.is_some() || p.variadic || !matches!(p.mode, ParamMode::Owned | ParamMode::Consuming) {
                continue;
            }
            if type_head_name(&p.ty).is_some_and(|h| h == name || h == "Self") {
                continue;
            }
            let ty = self.ty(&p.ty, TyPos::Other);
            if !seen.insert(rustc_ast_pretty::pprust::ty_to_string(&ty)) {
                continue;
            }
            let alias = format!("__ts_from_{name}_{}", seen.len());
            let asp = self.sp(m.span);
            out.push(self.rb.type_alias(self.rb.ident(&alias, asp), r::Generics::default(), ty, false, asp));
            let src = format!(
                "impl ::std::convert::From<{alias}> for __TsSelf {{ fn from(e: {alias}) -> Self {{ Self::{}(e) }} }}",
                crate::index::init_mangled(i)
            );
            out.extend(self.glue_impl(&src, g, self_ty, |_, _| {}, asp));
        }
        let _ = sp;
        out
    }

    /// Is `name` a crate given to the compiler with `--extern` (not the runtime, except to the
    /// standard library: `rustyswift_rt.errors.ts_try_stopped()`, #470)?
    pub fn is_extern_crate(&self, name: &str) -> bool {
        (name != "rustyswift_rt" || !self.with_core) && self.sess.opts.externs.get(name).is_some()
    }

    // ───────────────────────────────────────────────── functions

    fn free_fn(&mut self, it: &Item, f: &FuncDecl) -> Option<Box<r::Item>> {
        let sp = self.sp(it.span);
        let attrs = self.rust_attrs(&it.attrs);
        let func = self.func(it, f, FnKind::Free)?;
        Some(self.rb.item(r::ItemKind::Fn(func), attrs, it.vis == Visibility::Public, sp))
    }

    /// Lower a `func` declaration (free, method, or trait item).
    pub fn func(&mut self, it: &Item, f: &FuncDecl, kind: FnKind) -> Option<Box<r::Fn>> {
        let sp = self.sp(it.span);
        let name = mangle(&f.name.name, &param_labels(&f.params));
        let name = if kind == FnKind::Free { name } else { super::expr::rename_method(&name).to_string() };
        // a member of `extension Sequence` named like a Rust std method: `ts_sum` (#347)
        let name = match (kind, self.foreign_ext_depth) {
            (FnKind::Free, _) | (_, None) => name,
            (_, Some(d)) if d != self.self_types.len() => name,
            _ => if super::STD_METHOD_NAMES.contains(&name.as_str()) { format!("ts_{name}") } else { name },
        };
        // `extension String { func describe() }` beside `extension Collection { func describe() }`
        // (#358); a static member (`static var max`) is not an instance method's twin
        let name = match (kind, self.foreign_ext_depth) {
            (_, Some(d)) if kind != FnKind::Free && d == self.self_types.len() && !it.mods.is_static => {
                let mangled = mangle(&f.name.name, &param_labels(&f.params));
                super::shadowing_ext_name(self.ix, &self.foreign_ext_head, &f.name.name, &mangled)
                    // `extension Substring { var shout }` beside `extension StringProtocol { var shout }`
                    .or_else(|| super::text_ext_name(self.ix, &self.foreign_ext_text, &f.name.name, &mangled))
                    .unwrap_or(name)
            }
            _ => name,
        };
        // `extension Sequence { func describe() }` beside `extension Collection { func describe() }` (#372)
        let name = match (kind, self.foreign_ext_depth) {
            (_, Some(d))
                if kind != FnKind::Free
                    && d == self.self_types.len()
                    && self.foreign_ext_head == "Sequence"
                    && super::sequence_twin(self.ix, &f.name.name, &mangle(&f.name.name, &param_labels(&f.params)))
                    && !super::twin_probe(self.ix, &f.name.name, &mangle(&f.name.name, &param_labels(&f.params))) =>
            {
                format!("ts_seq_{name}")
            }
            _ => name,
        };
        let name_id = self.rb.ident(&name, self.sp(f.name.span));
        self.push_generics(&f.generics);
        // `S: Sequence where S.Element == X` → `S: ::rustyswift_rt::SequenceOf<X>`, which takes
        // `borrow xs` too (docs/design/proposals/stdlib-in-rustyswift.md §5.2)
        let seq_of = self.sequence_of_params(f);
        let mut generics = if seq_of.is_empty() {
            self.generics(&f.generics, vec![])
        } else {
            let mut g = f.generics.clone();
            for (n, _) in &seq_of {
                g.where_clause.retain(|r| !matches!(r, Requirement::SameType(a, _) if is_elem_path(a, n)));
                for p in g.params.iter_mut().filter(|p| p.name.name == *n) {
                    p.bounds.retain(|b| type_head_name(b).as_deref() != Some("Sequence"));
                }
            }
            let mut rg = self.generics(&g, vec![]);
            for (n, x) in &seq_of {
                let xt = self.ty(x, TyPos::Other);
                let mut path = self.rb.global_path(&["rustyswift_rt"], sp);
                // the standard library's `S: Sequence & ~Copyable`: a sequence it reads once, which
                // need not be copyable (a lazy sequence): `::rustyswift_rt::SequenceOnce<X>`
                let once = f.generics.params.iter().any(|p| p.name.name == *n && p.bounds.iter().any(suppresses_copyable));
                path.segments.push(self.rb.segment(if once { "SequenceOnce" } else { "SequenceOf" }, sp, Some(thin_vec![xt])));
                for gp in rg.params.iter_mut().filter(|gp| gp.ident.name.as_str() == n) {
                    gp.bounds.push(self.rb.trait_bound(path.clone(), false));
                }
            }
            self.seq_elem_subst.extend(seq_of.iter().cloned());
            rg
        };
        // a function's `S: Sequence` parameter is not `'static`: it may be a borrowed sequence
        // (`borrow xs`, `rustyswift_rt::ts_borrowed_seq`; docs/design/proposals/stdlib-in-rustyswift.md §5.2)
        if !self.ix.protocols.contains_key("Sequence") {
            let seq: Vec<String> = f.generics.params.iter().map(|p| p.name.name.clone()).filter(|n| self.generic_protocols(n).iter().any(|p| p == "Sequence")).collect();
            for gp in generics.params.iter_mut() {
                if seq.iter().any(|n| gp.ident.name.as_str() == n) {
                    gp.bounds.retain(|b| !matches!(b, r::GenericBound::Outlives(_)));
                }
            }
        }
        let mut params = ThinVec::new();
        if kind != FnKind::Free && !it.mods.is_static {
            params.push(self.receiver(it, sp));
        }
        let deref_names = self.lower_params(&f.params, &mut params);
        let ret = self.ret_type(f.ret.as_ref(), &f.effects, sp);
        let locals = f.params.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
        let vars = self.param_env(&f.params);
        // a function-typed parameter that a closure inside a returned closure calls
        // (`{ a in { b in f(a, b) } }`) is shared: each inner closure holds a copy (#163)
        // so is an `async` one that any closure calls: each task body that calls it
        // (`group.addTask { await transform(x) }`) holds a copy, and the calls may overlap
        let shared: Vec<(String, usize, bool)> = match &f.body {
            Some(b) => f
                .params
                .iter()
                .filter(|p| p.escaping && p.mode == ParamMode::Owned)
                .filter_map(|p| match self.norm_ty(&p.ty).kind {
                    TypeKind::Function { params, effects, .. } if params.len() <= 6 => Some((p.name.as_ref()?.name.clone(), params.len(), effects.is_async)),
                    _ => None,
                })
                // (and one the body copies, `let first = copy change`: a second reference to the
                // shared closure, as Swift closures are reference values, #396)
                .filter(|(n, _, is_async)| if *is_async { used_in_closure(b, n) || used_as_value(b, n) } else { used_in_nested_closure(b, n) || used_in_closure(b, n) || copied_in(b, n) || self.implicitly_copied_in(b, n) })
                .collect(),
            None => vec![],
        };
        // a shared async parameter is `impl AsyncFn`: the calls of a shared closure may overlap,
        // so it cannot mutate what it captured (as a `@Sendable` closure cannot)
        for (n, _, _) in shared.iter().filter(|s| s.2) {
            for p in params.iter_mut() {
                if let r::PatKind::Ident(_, id, _) = &p.pat.kind
                    && id.name.as_str() == n
                    && let r::TyKind::ImplTrait(_, bounds) = &mut p.ty.kind
                {
                    for b in bounds.iter_mut() {
                        if let r::GenericBound::Trait(poly) = b
                            && let Some(seg) = poly.trait_ref.path.segments.last_mut()
                            && seg.ident.name.as_str() == "AsyncFnMut"
                        {
                            seg.ident.name = rustc_span::Symbol::intern("AsyncFn");
                        }
                    }
                }
            }
        }
        // the shared closure is an `Rc<dyn Fn>`, which owns what it holds: the type parameters
        // are `'static`, as an `@escaping` closure's captures are
        let mut generics = generics;
        // a returned `Box<dyn FnMut>` (#218) owns what its closure captured, as does a shared one
        let box_fn_ret = f.ret.as_ref().is_some_and(|t| matches!(self.norm_cow(t).kind, TypeKind::Function { .. })) && f.body.as_ref().is_some_and(|b| count_returns(&b.stmts) > 1);
        if !shared.is_empty() || box_fn_ret {
            for gp in generics.params.iter_mut() {
                if let r::GenericParamKind::Type { .. } = gp.kind {
                    gp.bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, sp) }));
                }
            }
        }
        // own generic parameters without a `CustomStringConvertible` constraint: printing one
        // in the body adds a `SwiftDescription` bound (#216)
        // a method of a generic type in its inherent impl: the type's parameters too (#233)
        // (`description` too: the generated `Display` and `SwiftDescription` impls, which call
        // it, get its bounds, #397)
        let is_description = kind == FnKind::Method && matches!(f.name.name.as_str(), "description" | "debugDescription") && f.params.is_empty();
        let type_params = if kind == FnKind::Method {
            self.inherent_type_params.take()
        } else {
            None
        };
        let track = kind != FnKind::TraitItem && (!f.generics.params.is_empty() || type_params.is_some());
        if track {
            let mut own: HashMap<String, Vec<String>> = type_params.as_ref().map(|t| t.0.clone()).unwrap_or_default();
            for p in &f.generics.params {
                if !p.bounds.iter().any(|b| super::expr::path_key(b) == "CustomStringConvertible") {
                    own.insert(p.name.name.clone(), p.bounds.iter().map(super::expr::path_key).collect());
                }
            }
            for r in &f.generics.where_clause {
                if let Requirement::Conforms(t, ps) = r
                    && let Some(v) = own.get_mut(&super::expr::path_key(t))
                {
                    v.extend(ps.iter().map(super::expr::path_key));
                }
            }
            let mut pre = vec![];
            if kind == FnKind::Free
                && let Some(gs) = self.describe_params.get(&f.name.name)
            {
                for g in &f.generics.params {
                    if gs.contains(&g.name.name) && own.contains_key(&g.name.name) {
                        pre.push(Type { kind: TypeKind::Path(vec![PathSegment { name: g.name.clone(), generic_args: vec![] }]), span: g.name.span });
                    }
                }
            }
            // a method calling another one that prints the type's parameter (#233)
            if let Some((_, by_method)) = &type_params
                && let Some(gs) = by_method.get(&f.name.name)
            {
                for g in gs {
                    if own.contains_key(g) && !f.generics.params.iter().any(|p| &p.name.name == g) {
                        pre.push(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: g.clone(), span: f.name.span }, generic_args: vec![] }]), span: f.name.span });
                    }
                }
            }
            self.describe_needs.push((own, pre));
        }
        // a class's methods cannot carry bounds on the class's own parameters (the `Class` trait
        // impls call them): a value of one prints through `ts_describe_any`
        let in_class = kind == FnKind::Method && self.self_types.last().is_some_and(|c| self.is_class(c));
        let class_description = in_class && (is_description || !track);
        // nor can a generic method meeting a protocol's requirement (its impl must not be
        // stricter than the requirement)
        let generic_witness = kind == FnKind::Method && !f.generics.params.is_empty() && self.generic_witness(it);
        let saved_any = std::mem::replace(&mut self.describe_any, class_description || generic_witness);
        let isolation = self.decl_isolation(it, kind != FnKind::Free);
        // an actor's method (not `static`, not `nonisolated`) is isolated to it, and in threaded
        // mode holds its turn; a local function is as its context
        let actor_turn = match kind {
            FnKind::Method => Some(!it.mods.is_static && !it.mods.is_nonisolated && self.self_types.last().is_some_and(|c| self.actors.contains(c))),
            _ if self.fns.is_empty() => Some(false),
            _ => None,
        };
        // `c: isolated Counter`: the body holds `c`'s turn
        let isolated_param = self.isolated_param(&f.params);
        let body = f.body.as_ref().map(|b| {
            let new_turn = isolated_param.as_ref().is_some_and(|p| self.actor_turn_names.insert(p.clone()));
            self.fns.push(FnCtx {
                isolation: isolation.clone(),
                actor_turn,
                throws: f.effects.throws.is_some(),
                throws_ty: f.effects.throws.clone().flatten().map(|t| *t),
                ret: f.ret.clone(),
                deref_names,
                locals,
                vars,
                is_static: it.mods.is_static,
                self_ref: kind != FnKind::Free && !it.mods.is_static && !it.mods.is_consuming,
                mutating_self: kind != FnKind::Free && it.mods.is_mutating,
                fn_params: f
                    .params
                    .iter()
                    .filter(|p| matches!(self.norm_cow(&p.ty).kind, TypeKind::Function { .. }))
                    .filter_map(|p| p.name.as_ref().map(|n| n.name.clone()))
                    .filter(|n| !shared.iter().any(|(s, _, _)| s == n))
                    .collect(),
                borrow_params: borrow_param_names(&f.params),
                box_fn_ret,
                is_async: f.effects.is_async,
                async_key: f.effects.is_async.then(|| {
                    let owner = if kind == FnKind::Free { String::new() } else { self.self_types.last().cloned().unwrap_or_default() };
                    (owner, crate::index::mangle(&f.name.name, &crate::index::param_labels(&f.params)))
                }),
                shared_async_fns: shared.iter().filter(|s| s.2).map(|s| s.0.clone()).collect(),
                shared_fns: shared.iter().map(|s| s.0.clone()).collect(),
                fn_key: Some((
                    if kind == FnKind::Free { String::new() } else { self.self_types.last().cloned().unwrap_or_default() },
                    crate::index::mangle(&f.name.name, &crate::index::param_labels(&f.params)),
                )),
                ..Default::default()
            });
            // a lifted function's boxes (`lifted.rs`): its parameter is the box itself
            for p in &f.params {
                if let (Some(n), Some(t)) = (&p.name, super::boxes::box_param_inner(&p.ty)) {
                    let t = self.norm_ty(t);
                    let fcx = self.fcx();
                    fcx.vars.insert(n.name.clone(), t.clone());
                    fcx.boxed_vars.insert(n.name.clone(), Some(t));
                }
            }
            let mut body = self.fn_body(b, f.ret.as_ref(), f.effects.throws.is_some());
            self.fns.pop();
            if new_turn && let Some(p) = &isolated_param {
                self.actor_turn_names.remove(p);
            }
            // the standard library's `borrowing` parameters (`impl Borrow<T>`, `lower_params`)
            // are read as `&T`: `let x: &T = ::core::borrow::Borrow::borrow(&x);`
            if self.core_sequence_self {
                for p in f.params.iter().filter(|p| p.mode == ParamMode::Borrowing) {
                    let Some(pn) = &p.name else { continue };
                    let bsp = body.span;
                    let t = self.ty(&p.ty, TyPos::Param);
                    let t = self.rb.ty_ref(false, t, bsp);
                    let arg = self.rb.addr_of(false, self.rb.expr_ident(&pn.name, bsp), bsp);
                    let v = self.rb.call_global(&["core", "borrow", "Borrow", "borrow"], thin_vec![arg], bsp);
                    body.stmts.insert(0, self.rb.local(self.rb.pat_ident(&pn.name, false, bsp), Some(t), Some(v), None, bsp));
                }
            }
            // a `SequenceOf<X>` parameter is seen as a sequence of `X`s:
            // `let xs = ::rustyswift_rt::SeqOf::<_, X>::new(xs);`
            for (n, x) in &seq_of {
                for p in f.params.iter().filter(|p| matches!(&p.ty.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == *n)) {
                    let Some(pn) = &p.name else { continue };
                    let bsp = body.span;
                    let xt = self.ty(x, TyPos::Other);
                    let mut path = self.rb.global_path(&["rustyswift_rt"], bsp);
                    path.segments.push(self.rb.segment("SeqOf", bsp, Some(thin_vec![self.rb.ty_infer(bsp), xt])));
                    path.segments.push(self.rb.segment("new", bsp, None));
                    let v = self.rb.call(self.rb.expr_path(path), thin_vec![self.rb.expr_ident(&pn.name, bsp)], bsp);
                    body.stmts.insert(0, self.rb.local(self.rb.pat_ident(&pn.name, false, bsp), None, Some(v), None, bsp));
                }
            }
            for (i, (n, arity, is_async)) in shared.iter().enumerate() {
                let bsp = body.span;
                // a synchronous `@Sendable` one is shared as an `Arc` (`ts_send_fn<N>`)
                let send = if self.sendable_fn_param(&f.params, n) { "send" } else { "shared" };
                let helper = if *is_async { format!("ts_{send}_async_fn{arity}") } else { format!("ts_{send}_fn{arity}") };
                let v = self.rb.call_global(&["rustyswift_rt", &helper], thin_vec![self.rb.expr_ident(n, bsp)], bsp);
                body.stmts.insert(i, self.rb.local(self.rb.pat_ident(n, false, bsp), None, Some(v), None, bsp));
            }
            // threaded mode: an actor-isolated `async` body runs on its actor's queue
            if f.effects.is_async && kind != FnKind::TraitItem {
                body = self.isolate_async_body(it, kind == FnKind::Method, &isolation, isolated_param.as_deref(), body);
            }
            body
        });
        self.describe_any = saved_any;
        if track && let Some((_, needs)) = self.describe_needs.pop() {
            let printable: Vec<String> = f
                .generics
                .where_clause
                .iter()
                .filter_map(|r| match r {
                    Requirement::Conforms(t, ps) if ps.iter().any(|p| super::expr::path_key(p) == "CustomStringConvertible") => Some(super::expr::path_key(t)),
                    _ => None,
                })
                .collect();
            for t in needs.into_iter().filter(|t| !printable.contains(&super::expr::path_key(t))) {
                if is_description && !self.description_bounds.iter().any(|d| super::expr::path_key(d) == super::expr::path_key(&t)) {
                    self.description_bounds.push(t.clone());
                }
                let tsp = self.sp(t.span);
                let ty = self.ty(&t, TyPos::Other);
                let path = self.rb.global_path(&["rustyswift_rt", "SwiftDescription"], tsp);
                let b = self.rb.trait_bound(path, false);
                generics.where_clause.predicates.push(self.rb.where_bound(ty, thin_vec![b], tsp));
                generics.where_clause.has_where_token = true;
            }
        }
        if kind == FnKind::Method && type_params.is_some() {
            self.inherent_type_params = type_params;
        }
        let keep = self.seq_elem_subst.len() - seq_of.len();
        self.seq_elem_subst.truncate(keep);
        self.generic_names.pop();
        if body.is_none() && kind != FnKind::TraitItem {
            self.err(f.name.span, format!("function `{}` needs a body", f.name.name));
            return None;
        }
        if body.is_none() {
            strip_param_mut(&mut params);
        }
        Some(self.rb.fn_(name_id, generics, params, ret, body, f.effects.is_async, sp))
    }

    /// Is method `it` of the type being lowered a witness of a requirement of a protocol the
    /// type conforms to?
    fn generic_witness(&self, it: &Item) -> bool {
        let Some(t) = self.self_types.last() else { return false };
        let Some(k) = member_key(it) else { return false };
        self.ix.conformances.get(t).into_iter().flatten().flat_map(|p| self.ix.owners_for(p)).any(|p| self.ix.protocols.get(&p).is_some_and(|pi| pi.is_witness(&k)))
    }

    /// Function-typed parameters (`impl FnMut`): a use stores them through `ts_shared_fn`
    /// rather than copying them (#215: also an initializer's `self.f = f`).
    pub(super) fn fn_param_names(&self, ps: &[Param]) -> HashSet<String> {
        ps.iter()
            .filter(|p| p.mode == ParamMode::Owned && matches!(self.norm_cow(&p.ty).kind, TypeKind::Function { .. }))
            .filter_map(|p| p.name.as_ref().map(|n| n.name.clone()))
            .collect()
    }

    fn receiver(&mut self, it: &Item, sp: rustc_span::Span) -> r::Param {
        let kind = if it.mods.is_mutating {
            r::SelfKind::Region(None, r::Mutability::Mut)
        } else if it.mods.is_consuming {
            r::SelfKind::Value(r::Mutability::Not)
        } else {
            r::SelfKind::Region(None, r::Mutability::Not)
        };
        self.rb.self_param(kind, sp.shrink_to_lo())
    }

    /// The type parameters of `f` that are lowered as `::rustyswift_rt::SequenceOf<X>`, with
    /// their `X`: `S: Sequence` (the standard protocol, and no other) with `where S.Element == X`,
    /// used only as the type of owned parameters (not in the result, nor inside another type, nor
    /// by name in the body other than as `S.Element`). The body sees each such parameter through
    /// `SeqOf`, so `S.Element` is `X` (docs/design/proposals/stdlib-in-rustyswift.md §5.2).
    fn sequence_of_params(&self, f: &FuncDecl) -> Vec<(String, Type)> {
        let Some(body) = &f.body else { return vec![] };
        if self.ix.protocols.contains_key("Sequence") {
            return vec![];
        }
        // (a debug dump of the body, made only for a function with a candidate parameter)
        let body_dbg = std::cell::OnceCell::new();
        let body_dbg = || body_dbg.get_or_init(|| format!("{:?}", body.stmts)).as_str();
        // (the standard library's `S: Sequence & ~Copyable`, a sequence read once: `SequenceOnce`)
        let core_lib = !self.with_core;
        let mut out = vec![];
        for gp in &f.generics.params {
            let n = &gp.name.name;
            let mut protos: Vec<String> = gp.bounds.iter().filter_map(type_head_name).collect();
            for r in &f.generics.where_clause {
                if let Requirement::Conforms(t, ps) = r
                    && type_head_name(t).as_deref() == Some(n.as_str())
                    && matches!(&t.kind, TypeKind::Path(s) if s.len() == 1)
                {
                    protos.extend(ps.iter().filter_map(type_head_name));
                }
            }
            if protos != ["Sequence"] || gp.bounds.iter().any(|b| !matches!(&b.kind, TypeKind::Path(s) if s.len() == 1 && s[0].generic_args.is_empty()) && !(core_lib && suppresses_copyable(b))) {
                continue;
            }
            let elems: Vec<&Type> = f
                .generics
                .where_clause
                .iter()
                .filter_map(|r| match r {
                    Requirement::SameType(a, b) if is_elem_path(a, n) => Some(b),
                    _ => None,
                })
                .collect();
            let [x] = elems.as_slice() else { continue };
            // does a type (or the body) use `S` other than in `S.Element`?
            let at = format!("Ident {{ name: {n:?}, span: ");
            let elem = "generic_args: [] }, PathSegment { name: Ident { name: \"Element\"";
            let other_use = |dbg: &str| {
                dbg.match_indices(&at).any(|(i, _)| {
                    let rest = &dbg[i + at.len()..];
                    // past the identifier's `Span { lo: …, hi: … } }, `
                    !rest.find("} }, ").is_some_and(|j| rest[j + 5..].starts_with(elem))
                })
            };
            let mentions = |t: &Type| other_use(&format!("{t:?}"));
            // the element type is not itself an associated type, nor does it mention `S`
            if format!("{x:?}").contains(&at) || matches!(&x.kind, TypeKind::Path(s) if s.len() > 1) {
                continue;
            }
            // `S` is only ever the whole type of an owned parameter
            let direct = |p: &Param| matches!(&p.ty.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == *n && s[0].generic_args.is_empty());
            if f.params.iter().any(|p| (direct(p) && (p.mode != ParamMode::Owned || p.name.is_none() || p.variadic)) || (!direct(p) && mentions(&p.ty)))
                || f.ret.as_ref().is_some_and(mentions)
                || f.generics.where_clause.iter().any(|r| match r {
                    Requirement::SameType(a, b) => !is_elem_path(a, n) && (mentions(a) || mentions(b)),
                    Requirement::Conforms(t, _) => mentions(t) && !matches!(&t.kind, TypeKind::Path(s) if s.len() == 1),
                })
                || other_use(body_dbg())
            {
                continue;
            }
            out.push((n.clone(), (*x).clone()));
        }
        out
    }

    /// Lower parameters; returns names whose uses must be dereferenced (inout/borrowing).
    pub(super) fn lower_params(&mut self, ps: &[Param], out: &mut ThinVec<r::Param>) -> HashSet<String> {
        let mut deref = HashSet::default();
        for p in ps {
            let psp = self.sp(p.span);
            let ty = match (&p.ty.kind, p.mode) {
                // `borrowing any P` is `&dyn P`: both `&value` and `&boxed` coerce to it
                // (`+ 'static`, as every `any P` value is: its object can be downcast through
                // `__ts_as_any_P`, which needs a `'static` object, and the reference keeps its
                // own short lifetime)
                (TypeKind::Any(ps), ParamMode::Borrowing) => {
                    let mut b = self.bounds(ps);
                    b.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, psp) }));
                    self.rb.ty_dyn(b, psp)
                }
                // `borrowing Animal` (a class with subclasses) is `&dyn Animal__Class` (`hier.rs`)
                (_, ParamMode::Borrowing) if let Some(c) = self.class_of_type(&p.ty).filter(|c| self.is_dispatch_class(c)) => {
                    self.dyn_class_ty_of(&c, &p.ty, psp)
                }
                _ => self.ty(&p.ty, TyPos::Param),
            };
            // `@escaping`: the closure may be stored (`ts_shared_fn`), so it owns its captures
            let mut ty = ty;
            if p.escaping
                && p.mode == ParamMode::Owned
                && let r::TyKind::ImplTrait(_, bounds) = &mut ty.kind
            {
                bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, psp) }));
                // an `@escaping` async closure may be stored or shared (`ts_shared_async_fn<N>`),
                // and the calls of a shared one may overlap: it is `impl AsyncFn`, so it cannot
                // mutate what it captured (as a `@Sendable` closure cannot)
                for b in bounds.iter_mut() {
                    if let r::GenericBound::Trait(poly) = b
                        && let Some(seg) = poly.trait_ref.path.segments.last_mut()
                        && seg.ident.name.as_str() == "AsyncFnMut"
                    {
                        seg.ident.name = rustc_span::Symbol::intern("AsyncFn");
                    }
                }
            }
            let ty = match p.mode {
                // the standard library's `extension Sequence`: `borrowing Element` is
                // `impl ::core::borrow::Borrow<Element>`, so a call passes an element or a borrow
                // of one (`xs.contains(x)`, `xs.contains(borrow x)`), as the runtime's
                // `Q: Borrow<Element>` took either; the body reads it through `&Element`
                // (`func`, #470)
                ParamMode::Borrowing if self.core_sequence_self => {
                    let mut path = self.rb.global_path(&["core", "borrow"], psp);
                    path.segments.push(self.rb.segment("Borrow", psp, Some(thin_vec![ty])));
                    self.rb.ty_impl(thin_vec![self.rb.trait_bound(path, false)], psp)
                }
                ParamMode::Borrowing => self.rb.ty_ref(false, ty, psp),
                ParamMode::Inout => self.rb.ty_ref(true, ty, psp),
                ParamMode::Owned | ParamMode::Consuming => ty,
            };
            let pat = match &p.name {
                Some(n) => {
                    // `borrowing Path`: a std type without a size is only ever used through its
                    // reference, so the parameter is not read as `*p` (passing it on to
                    // `std.fs.read_to_string(p)` passes the `&Path`, #427)
                    let unsized_std = p.mode == ParamMode::Borrowing
                        && matches!(&p.ty.kind, TypeKind::Path(segs) if segs.last().is_some_and(|s| s.generic_args.is_empty() && UNSIZED_STD_TYPES.contains(&s.name.name.as_str())))
                        && type_head_name(&p.ty).is_some_and(|h| !self.ix.types.contains(&h));
                    if matches!(p.mode, ParamMode::Inout | ParamMode::Borrowing) && !unsized_std {
                        deref.insert(n.name.clone());
                    }
                    // an `impl FnMut` parameter is called through `&mut`
                    let fn_param = p.mode == ParamMode::Owned && matches!(self.norm_cow(&p.ty).kind, TypeKind::Function { .. });
                    self.rb.pat_ident(&n.name, p.mode == ParamMode::Consuming || fn_param, self.sp(n.span))
                }
                None => self.rb.pat_wild(psp),
            };
            let mut param = self.rb.param(pat, ty, psp);
            // Swift does not warn about unused parameters
            param.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_variables"], false, psp));
            out.push(param);
        }
        deref
    }

    fn ret_type(&mut self, ret: Option<&Type>, effects: &Effects, sp: rustc_span::Span) -> Option<Box<r::Ty>> {
        let ok = ret.map(|t| self.ty(t, TyPos::Return));
        if effects.throws.is_some() {
            let ok = ok.unwrap_or_else(|| self.rb.ty_tuple(ThinVec::new(), sp));
            Some(self.result_ty(ok, effects, sp))
        } else {
            ok
        }
    }

    /// Function body with Swift's implicit single-expression return and `throws` wrapping.
    pub fn fn_body(&mut self, b: &Block, ret: Option<&Type>, throws: bool) -> Box<r::Block> {
        let sp = self.sp(b.span);
        let mut stmts = ThinVec::new();
        let single_expr = !is_void(ret) && b.stmts.len() == 1 && matches!(b.stmts[0].kind, StmtKind::Expr(_));
        if single_expr {
            let StmtKind::Expr(e) = &b.stmts[0].kind else { unreachable!() };
            // `var title: String { name }`: a copy of the borrowed `self`'s property (#348)
            let copied = self.copy_self_result(e);
            let v = if ret.is_some_and(|t| self.is_async_fn_type(t)) {
                self.expr_expect(copied.as_ref().unwrap_or(e), ret)
            } else {
                self.expr_unboxed(copied.as_ref().unwrap_or(e), ret)
            };
            // `func keep(_ f: any Filter) -> (Int) -> Bool { f.accepts }` (#395)
            let v = match ret {
                Some(rt) if copied.is_none() && matches!(self.norm_cow(rt).kind, TypeKind::Function { .. }) && self.borrowed_fn_value(e) => self.box_dyn_fn(v, rt),
                _ => v,
            };
            let v = if throws { self.ok(v) } else { v };
            stmts.push(self.rb.tail(v));
        } else {
            self.stmts_into(&b.stmts, &mut stmts);
            if throws && is_void(ret) {
                let unit = self.rb.unit(sp.shrink_to_hi());
                let ok = self.ok(unit);
                stmts.push(self.rb.tail(ok));
            }
        }
        self.rb.block(stmts, sp)
    }

    pub fn ok(&mut self, e: Box<r::Expr>) -> Box<r::Expr> {
        let sp = e.span;
        self.rb.call_global(&["std", "result", "Result", "Ok"], thin_vec![e], sp)
    }

    // ───────────────────────────────────────────────── structs & enums

    fn nominal(&mut self, it: &Item, n: Nominal<'_>, exts: Vec<&Item>) -> ThinVec<Box<r::Item>> {
        let sp = self.sp(it.span);
        let (name, generics, inherits, members) = match n {
            Nominal::Struct(s) => (&s.name, &s.generics, &s.inherits, &s.members),
            Nominal::Enum(e) => (&e.name, &e.generics, &e.inherits, &e.members),
        };
        let public = it.vis == Visibility::Public;
        self.self_types.push(name.name.clone());
        self.push_generics(generics);

        // all members and conformances (decl + extensions)
        let mut all_members: Vec<&Item> = members.iter().collect();
        let implied: Vec<Type>;
        let mut conformances: Vec<&Type> = inherits.iter().collect();
        // conditional extensions (`extension Stack where Element: Equatable`) get their own impls
        let mut conditional: Vec<(&Item, &ExtensionDecl)> = vec![];
        for x in &exts {
            if let ItemKind::Extension(xd) = &x.kind {
                if xd.where_clause.is_empty() {
                    all_members.extend(xd.members.iter());
                    conformances.extend(xd.inherits.iter());
                } else if xd.members.is_empty()
                    && !xd.inherits.is_empty()
                    && xd.inherits.iter().all(|c| type_head_name(c).is_some_and(|n| n == "Equatable" || n == "Hashable"))
                {
                    // `extension Pair: Equatable where A: Equatable, B: Equatable {}`: the derive
                    // is already conditional (`impl<A: PartialEq, B: PartialEq> PartialEq`)
                    conformances.extend(xd.inherits.iter());
                } else {
                    conditional.push((x, xd));
                }
            }
        }
        // the standard protocols the type's protocols refine (`struct K: Keyed` with
        // `protocol Keyed: Hashable`), as if it named them
        {
            let named: Vec<String> = conformances.iter().filter_map(|c| type_head_name(c)).collect();
            let mut more: Vec<String> = vec![];
            for p in named.iter().filter(|p| self.ix.protocols.contains_key(*p)) {
                for q in self.ix.owners_for(p) {
                    if !self.ix.protocols.contains_key(&q) && !named.contains(&q) && !more.contains(&q) {
                        more.push(q);
                    }
                }
            }
            implied = more.iter().map(|q| Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: q.clone(), span: name.span }, generic_args: vec![] }]), span: name.span }).collect();
        }
        conformances.extend(implied.iter());

        // `extension Box: CustomStringConvertible where T: CustomStringConvertible`: the type
        // prints through `description` when the condition holds (its `Display` and
        // `SwiftDescription` impls carry the `where` clause; #397)
        let is_describe = |c: &Type| matches!(type_head_name(c).as_deref(), Some("CustomStringConvertible" | "CustomDebugStringConvertible"));
        let cond_describe: Vec<&ExtensionDecl> = conditional
            .iter()
            .map(|(_, xd)| *xd)
            .filter(|xd| xd.inherits.iter().any(is_describe) && crate::same_type::ext_substitution(&generics.params.iter().map(|p| p.name.name.clone()).collect::<Vec<_>>(), &xd.where_clause).0.is_empty())
            .collect();
        if cond_describe.len() > 1 {
            self.err(cond_describe[1].inherits.iter().find(|c| is_describe(c)).map_or(it.span, |c| c.span), "only one conditional conformance to `CustomStringConvertible` is supported per type");
        }
        for xd in cond_describe.iter().take(1) {
            conformances.extend(xd.inherits.iter().filter(|c| is_describe(c)));
        }
        // conforming to `P: Q` conforms to `Q` too (#70): add the crate protocols `P` inherits
        let named: Vec<String> = conformances.iter().filter_map(|c| type_head_name(c)).collect();
        let mut parents: Vec<String> = vec![];
        for n in &named {
            if self.ix.protocols.contains_key(n) {
                for p in self.ix.owners_for(n) {
                    if self.ix.protocols.contains_key(&p) && !named.contains(&p) && !parents.contains(&p) {
                        parents.push(p);
                    }
                }
            }
        }
        let parent_tys: Vec<Type> = parents
            .into_iter()
            .map(|p| Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: p, span: it.span }, generic_args: vec![] }]), span: it.span })
            .collect();
        conformances.extend(parent_tys.iter());

        // a conformance to the core's `Strideable` compares by `distance(to:)`, as Swift's
        // `extension Strideable` does, where the type does not declare `==` and `<` itself
        let strideable_ops = self.strideable_ops(&conformances, &all_members, it.span);
        // operator functions become std operator trait impls (lowered after the type)
        let op_members: Vec<&Item> = all_members.iter().copied().chain(&strideable_ops).filter(|m| matches!(&m.kind, ItemKind::Func(f) if is_operator_name(&f.name.name))).collect();
        all_members.retain(|m| !matches!(&m.kind, ItemKind::Func(f) if is_operator_name(&f.name.name)));
        let user_op = |op: &str| op_members.iter().any(|m| matches!(&m.kind, ItemKind::Func(f) if f.name.name == op && !m.mods.is_prefix));

        // raw-value type for enums (`enum E: Int`)
        let mut raw_type: Option<&Type> = None;
        if let Nominal::Enum(_) = n
            && let Some(first) = inherits.first()
            && let TypeKind::Path(segs) = &first.kind
            && segs.len() == 1
            && RAW_TYPES.contains(&segs[0].name.name.as_str())
        {
            raw_type = Some(first);
        }

        // derives
        let mut derives: Vec<&str> = vec![];
        self.check_derive(&it.attrs);
        for d in Self::derive_paths(&it.attrs) {
            derives.push(Box::leak(d.into_boxed_str()));
        }
        let add = |d: &'static str, derives: &mut Vec<&str>| {
            if !derives.contains(&d) {
                derives.push(d);
            }
        };
        let mut display_from_description = false;
        let mut is_error = false;
        let mut case_iterable = false;
        let mut option_set = false;
        let mut numeric_level = 0u8;
        let mut trait_impls: Vec<(&Type, String)> = vec![]; // crate or foreign traits to impl
        // `struct Pool: ~Copyable`: a type that holds a value that cannot be copied (a std
        // `Receiver`, a `JoinHandle`) is not `Clone` (#427)
        let noncopyable = conformances.iter().any(|c| matches!(c.kind, TypeKind::Suppressed(_)));
        for c in &conformances {
            if raw_type.is_some_and(|r| std::ptr::eq(r, *c)) || matches!(c.kind, TypeKind::Suppressed(_)) {
                continue;
            }
            let cname = type_head_name(c).unwrap_or_default();
            match cname.as_str() {
                "Equatable" => add("PartialEq", &mut derives),
                "Hashable" => {
                    add("PartialEq", &mut derives);
                    add("Eq", &mut derives);
                    add("Hash", &mut derives);
                }
                "Comparable" => {
                    add("PartialEq", &mut derives);
                    add("PartialOrd", &mut derives);
                }
                "Copyable" => {
                    add("Clone", &mut derives);
                    add("Copy", &mut derives);
                }
                "CustomStringConvertible" => display_from_description = true,
                "Error" => is_error = true,
                "CaseIterable" => case_iterable = true,
                // a bit mask: plain data, compared and hashed by its raw value (#153)
                "OptionSet" => {
                    option_set = true;
                    for d in ["PartialEq", "Eq", "Hash", "Clone", "Copy"] {
                        add(d, &mut derives);
                    }
                }
                // (a protocol of the program's own with one of these names is just that protocol)
                // a literal where the type is expected calls its literal initializer (`literal_init`)
                "ExpressibleByIntegerLiteral"
                | "ExpressibleByFloatLiteral"
                | "ExpressibleByStringLiteral"
                | "ExpressibleByExtendedGraphemeClusterLiteral"
                | "ExpressibleByUnicodeScalarLiteral"
                | "ExpressibleByBooleanLiteral"
                | "ExpressibleByNilLiteral"
                | "ExpressibleByArrayLiteral"
                | "ExpressibleByDictionaryLiteral"
                    if !self.ix.protocols.contains_key(&cname) => {}
                "CustomDebugStringConvertible" | "Sendable" | "Codable" | "Encodable" | "Decodable" | "Identifiable" | "AsyncSequence" | "AsyncIteratorProtocol"
                    if !self.ix.protocols.contains_key(&cname) => {}
                "RandomNumberGenerator" if !self.ix.protocols.contains_key("RandomNumberGenerator") => {}
                // the runtime's numeric traits (`numeric_conformance_impls`): plain data, compared
                // by value
                "AdditiveArithmetic" | "Numeric" | "SignedNumeric" if !self.ix.protocols.contains_key(&cname) => {
                    numeric_level = numeric_level.max(match cname.as_str() {
                        "AdditiveArithmetic" => 1,
                        "Numeric" => 2,
                        _ => 3,
                    });
                    for d in ["PartialEq", "Clone", "Copy"] {
                        add(d, &mut derives);
                    }
                }
                p if super::is_collection_protocol(p) && !self.ix.protocols.contains_key(p) => {}
                "Sequence" | "IteratorProtocol" if !self.ix.protocols.contains_key(&cname) => {}
                _ => trait_impls.push((c, cname)),
            }
        }
        // `struct D: Named` with `protocol Named: CustomStringConvertible` prints its
        // `description` too (#306)
        display_from_description |= conformances.iter().any(|c| {
            type_head_name(c).is_some_and(|n| self.ix.protocols.contains_key(&n) && self.ix.owners_for(&n).iter().any(|p| p == "CustomStringConvertible"))
        });
        // `struct E: AppError` with `protocol AppError: Error` is an error too (#227)
        is_error |= conformances.iter().any(|c| {
            type_head_name(c).is_some_and(|n| self.ix.protocols.contains_key(&n) && self.ix.owners_for(&n).iter().any(|p| p == "Error"))
        });
        // a closure or an `any P` (`Box<dyn P>`) cannot derive `Debug`/`Clone`
        // (or a value of a type of the program's own that holds one: `struct F { var v: V }`)
        let has_fn_field = members.iter().any(|m| {
            matches!(&m.kind, ItemKind::Var(v) if v.getter.is_none() && v.ty.as_ref().is_some_and(|t| underivable_ty(t) || underivable_ty(&self.norm_cow(t)) || self.holds_underivable(t, &mut vec![])))
        }) || matches!(n, Nominal::Enum(e) if e.cases.iter().any(|c| c.payload.iter().flatten().any(|p| underivable_ty(&p.ty) || self.holds_underivable(&p.ty, &mut vec![]))));
        // a stored closure is a shared `Rc<dyn Fn>`, so it can be copied; an `any P` (`Box<dyn P>`)
        // cannot (#177)
        let has_existential_field = members.iter().any(|m| {
            matches!(&m.kind, ItemKind::Var(v) if v.getter.is_none() && v.ty.as_ref().is_some_and(|t| existential_ty(t, &self.clone_protos) || existential_ty(&self.norm_cow(t), &self.clone_protos)))
        }) || matches!(n, Nominal::Enum(e) if e.cases.iter().any(|c| c.payload.iter().flatten().any(|p| existential_ty(&p.ty, &self.clone_protos))));
        if !has_fn_field {
            // every value type can be printed and explicitly copied (`copy x`); moves stay the default
            add("Debug", &mut derives);
            add("Clone", &mut derives);
        } else if !has_existential_field {
            add("Clone", &mut derives);
        }
        if case_iterable || raw_type.is_some() {
            add("Clone", &mut derives);
        }
        // Swift synthesizes Equatable and Hashable for enums without associated values;
        // such a value is also a plain bit pattern, so it is `Copy` like Swift's trivial enums
        if let Nominal::Enum(e) = n
            && e.cases.iter().all(|c| c.payload.is_none())
        {
            for d in ["PartialEq", "Eq", "Hash", "Clone", "Copy"] {
                add(d, &mut derives);
            }
        }
        // a struct of plain values that a collection uses as its `Index` (`var startIndex:
        // RingIndex`): the runtime's `Collection` needs a `Copy` index, and Swift copies it freely
        if let Nominal::Struct(_) = n
            && !has_fn_field
            && derives.contains(&"Clone")
            && self.is_collection_index(&name.name)
            && members.iter().all(|m| match &m.kind {
                ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => {
                    v.ty.as_ref().is_some_and(|t| crate::index::type_head_name(t).is_some_and(|n| super::tyenv::numeric_rust(&n).is_some() || n == "Bool"))
                }
                _ => true,
            })
        {
            add("Copy", &mut derives);
        }
        if noncopyable {
            derives.retain(|d| !matches!(*d, "Clone" | "Copy"));
        }
        // a user `==` / `<` replaces the derived comparison
        if user_op("==") {
            derives.retain(|d| *d != "PartialEq");
        }
        if user_op("<") {
            derives.retain(|d| *d != "PartialOrd");
        }
        // a hand-written `func hash(into hasher: inout Hasher)` replaces the derived `Hash`
        let user_hash = all_members.iter().any(|m| {
            matches!(&m.kind, ItemKind::Func(f) if f.name.name == "hash" && !m.mods.is_static
                && matches!(f.params.as_slice(), [p] if p.label.as_ref().is_some_and(|l| l.name == "into")))
        });
        if user_hash {
            derives.retain(|d| *d != "Hash");
        }
        // a synthesized `Hashable` with `Double`/`Float` stored properties: Rust's floats are not
        // `Eq + Hash`, so the impls are written out, hashing each float by its bits; and with
        // `Set`/`Dictionary` ones, which are not `Hash` in Rust: `Hash` is written out, hashing
        // them independently of their order
        let mut float_hash: Option<(Vec<(String, FieldHash, Option<Type>)>, bool)> = None;
        if derives.contains(&"Hash")
            && let Nominal::Struct(_) = n
        {
            let fields: Vec<(String, FieldHash, Option<Type>)> = members
                .iter()
                .filter_map(|m| match &m.kind {
                    ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => Some(crate::index::stored_names(&v.pattern, v.ty.as_ref())),
                    _ => None,
                })
                .flatten()
                .map(|(f, t)| {
                    let k = t.as_ref().map_or(FieldHash::Plain, |t| match field_hash_kind(t) {
                        FieldHash::Plain => field_hash_kind(&self.norm_cow(t)),
                        k => k,
                    });
                    (f, k, t)
                })
                .collect();
            let floats = fields.iter().any(|(_, k, _)| *k == FieldHash::Float);
            if floats || fields.iter().any(|(_, k, _)| *k == FieldHash::Unordered) {
                derives.retain(|d| *d != "Hash" && (!floats || *d != "Eq"));
                float_hash = Some((fields, floats));
            }
        }
        // the same for an enum whose payloads hold them (`case number(Double)`): its case, then
        // each payload value
        let mut enum_hash: Option<(String, bool)> = None;
        if derives.contains(&"Hash")
            && let Nominal::Enum(e) = n
        {
            let hk = |t: &Type| match field_hash_kind(t) {
                FieldHash::Plain => field_hash_kind(&self.norm_cow(t)),
                k => k,
            };
            let kinds: Vec<FieldHash> = e.cases.iter().flat_map(|c| c.payload.iter().flatten()).map(|p| hk(&p.ty)).collect();
            let floats = kinds.contains(&FieldHash::Float);
            if floats || kinds.contains(&FieldHash::Unordered) {
                let mut n = 0;
                let mut arms = String::new();
                for c in &e.cases {
                    let info = self.ix.case_in(&name.name, &c.name.name).map(|(_, i)| i.clone());
                    let Some(ps) = &c.payload else {
                        arms.push_str(&format!("Self::r#{} => {{}}", c.name.name));
                        continue;
                    };
                    let all_labeled = !ps.is_empty() && ps.iter().all(|p| p.label.is_some());
                    let binds: Vec<String> = (0..ps.len()).map(|i| format!("__p{i}")).collect();
                    let pat = if all_labeled {
                        let fs: Vec<String> = ps.iter().zip(&binds).map(|(p, b)| format!("r#{}: {b}", p.label.as_ref().map_or("", |l| l.name.as_str()))).collect();
                        format!("Self::r#{} {{ {} }}", c.name.name, fs.join(", "))
                    } else {
                        format!("Self::r#{}({})", c.name.name, binds.join(", "))
                    };
                    let body: String = ps
                        .iter()
                        .enumerate()
                        .map(|(i, p)| {
                            // (a boxed `indirect` payload hashes as its value does)
                            let boxed = info.as_ref().is_some_and(|info| info.is_boxed(i));
                            let v = if boxed { format!("(&**{})", binds[i]) } else { binds[i].clone() };
                            self.hash_code(Some(&p.ty), &v, "state", &mut n)
                        })
                        .collect();
                    arms.push_str(&format!("{pat} => {{ {body} }}"));
                }
                derives.retain(|d| *d != "Hash" && (!floats || *d != "Eq"));
                enum_hash = Some((format!("::std::hash::Hash::hash(&::std::mem::discriminant(self), state); match self {{ {arms} }}"), floats));
            }
        }

        // generics for the type and its impls
        let g = self.generics(generics, vec![]);
        let self_ty = self.self_ty(name, generics);

        let mut out = ThinVec::new();
        let mut attrs = r::AttrVec::new();
        if !derives.is_empty() {
            attrs.push(self.rb.attr_list(self.sess, "derive", &derives, false, sp));
        }
        // Rust attributes (attribute macros, derive helpers such as `@serde(…)`) after the derive
        let mut rust = self.rust_attrs(&it.attrs);
        attrs.append(&mut rust);
        let type_item = match n {
            Nominal::Struct(_) => {
                let mut fields = ThinVec::new();
                for m in members {
                    if let ItemKind::Var(v) = &m.kind
                        && v.getter.is_none()
                        && !m.mods.is_static
                    {
                        for (fname, fty) in crate::index::stored_names(&v.pattern, v.ty.as_ref()) {
                            let fsp = self.sp(m.span);
                            let ty = match fty {
                                Some(t) => self.ty(&t, TyPos::Other),
                                None => match v.init.as_ref().and_then(literal_type) {
                                    Some(t) => self.rb.ty_name(t, fsp),
                                    None => {
                                        self.err_with_note(m.span, format!("cannot infer the type of stored property `{fname}` from its initializer"), format!("add a type annotation: `var {fname}: <Type> = …`"));
                                        self.rb.ty_infer(fsp)
                                    }
                                },
                            };
                            let id = self.rb.ident(&fname, fsp);
                            let mut fd = self.rb.field_def(Some(id), ty, m.vis == Visibility::Public, fsp);
                            fd.attrs = self.rust_attrs(&m.attrs);
                            if let Some(a) = self.codable_default_attr(&m.attrs, name, generics, &fname) {
                                fd.attrs.push(a);
                            }
                            fields.push(fd);
                        }
                    }
                }
                // generic parameters no stored property mentions (`struct Box<T> { let n: Int }`,
                // a nested type using its outer parameter in a method): a marker field
                if let Some(ty) = self.phantom_ty(&name.name, sp) {
                    let id = self.rb.ident("__phantom", sp);
                    fields.push(self.rb.field_def(Some(id), ty, false, sp));
                }
                r::ItemKind::Struct(self.ident(name), g.clone(), r::VariantData::Struct { fields, recovered: r::Recovered::No })
            }
            Nominal::Enum(e) => {
                let mut variants = ThinVec::new();
                for c in &e.cases {
                    let csp = self.sp(c.span);
                    let info = self.ix.case_in(&name.name, &c.name.name).map(|(_, i)| i.clone());
                    let data = match &c.payload {
                        None => r::VariantData::Unit(r::DUMMY_NODE_ID),
                        Some(ps) => {
                            let all_labeled = !ps.is_empty() && ps.iter().all(|p| p.label.is_some());
                            let fields: ThinVec<_> = ps
                                .iter()
                                .enumerate()
                                .map(|(i, p)| {
                                    let psp = self.sp(p.ty.span);
                                    let mut ty = self.ty(&p.ty, TyPos::Other);
                                    if let Some(info) = info.as_ref().filter(|info| info.is_boxed(i)) {
                                        ty = self.rb.ty_global_generic(info.pointer(), thin_vec![ty], psp);
                                    }
                                    let id = if all_labeled { p.label.as_ref().map(|l| self.ident(l)) } else { None };
                                    self.rb.field_def(id, ty, false, psp)
                                })
                                .collect();
                            if all_labeled {
                                r::VariantData::Struct { fields, recovered: r::Recovered::No }
                            } else {
                                r::VariantData::Tuple(fields, r::DUMMY_NODE_ID)
                            }
                        }
                    };
                    let disr = None;
                    let mut v = self.rb.variant(self.ident(&c.name), data, disr, csp);
                    v.attrs = self.rust_attrs(&c.attrs);
                    variants.push(v);
                }
                r::ItemKind::Enum(self.ident(name), g.clone(), r::EnumDef { variants })
            }
        };
        out.push(self.rb.item(type_item, attrs, public, sp));
        // a `Codable` raw-value enum is coded as its raw value (`codable.rs`)
        if let Some(raw) = raw_type {
            out.extend(self.codable_raw_value_impls(&it.attrs, name, raw, sp));
        }

        // route members: crate-protocol conformances get their requirements
        let route = |this: &Self, m: &Item| {
            member_key(m).and_then(|k| {
                trait_impls.iter().position(|(_, pname)| this.protocol_info(pname).is_some_and(|p| p.is_witness(&k)))
            })
        };
        // a stored property that satisfies a property requirement (`var name: String` for
        // `var name: String { get }`) stays a field; the impl gets a getter `{ copy self.name }` (#51)
        let witnesses: Vec<(usize, Item)> = all_members
            .iter()
            .filter_map(|m| {
                let ItemKind::Var(v) = &m.kind else { return None };
                if v.getter.is_some() || m.mods.is_static {
                    return None;
                }
                let i = route(self, m)?;
                // an unannotated stored property (`var name = "rex"`) has its initializer's type (#317)
                let inferred = if v.ty.is_none() { v.init.as_ref().and_then(|e| self.type_of(e)) } else { None };
                let (id, ty) = match (&v.pattern.kind, v.ty.as_ref().or(inferred.as_ref())) {
                    (PatternKind::Ident(id), Some(t)) => (id.clone(), t.clone()),
                    (PatternKind::Typed(p, t), _) if let PatternKind::Ident(id) = &p.kind => (id.clone(), t.clone()),
                    _ => return None,
                };
                let sp = m.span;
                let self_field = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), id.clone()), span: sp };
                // a stored closure (`Rc<dyn Fn>`) witnessing `var accepts: (Event) -> Bool { get }`:
                // the getter returns a closure that calls a second reference to it,
                // `let f = copy self.accepts; return { a in f(a) }`, so it does not borrow `self` (#395)
                let stmts = if let TypeKind::Function { params, .. } = &self.norm_cow(&ty).kind {
                    let f = Ident { name: "__witness_f".into(), span: sp };
                    let copy = Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(self_field)), span: sp };
                    let bind = VarDecl {
                        is_let: true,
                        pattern: Pattern { kind: PatternKind::Ident(f.clone()), span: sp },
                        ty: Some(ty.clone()),
                        init: Some(copy),
                        getter: None,
                        setter: None,
                        will_set: None,
                        did_set: None,
                        settable: false,
                    };
                    let bind = Item { attrs: vec![], vis: Visibility::Default, mods: Default::default(), kind: ItemKind::Var(bind), span: sp };
                    let names: Vec<Ident> = (0..params.len()).map(|i| Ident { name: format!("__a{i}"), span: sp }).collect();
                    let args = names.iter().map(|n| Arg { label: None, value: Expr { kind: ExprKind::Ident(n.clone(), vec![]), span: sp }, span: sp }).collect();
                    let call = Expr { kind: ExprKind::Call(Box::new(Expr { kind: ExprKind::Ident(f, vec![]), span: sp }), args), span: sp };
                    let cparams = names.into_iter().map(|n| ClosureParam { name: Some(n), mode: ParamMode::Owned, ty: None, span: sp }).collect();
                    let c = Closure { key_path: None, global_actor: None, sendable: false, captures: vec![], params: Some(cparams), effects: Effects::default(), ret: None, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(call), span: sp }], span: sp } };
                    let clo = Expr { kind: ExprKind::Closure(Box::new(c)), span: sp };
                    vec![Stmt { kind: StmtKind::Item(Box::new(bind)), span: sp }, Stmt { kind: StmtKind::Return(Some(clo)), span: sp }]
                } else {
                    vec![Stmt { kind: StmtKind::Expr(Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(self_field)), span: sp }), span: sp }]
                };
                let getter = Block { stmts, span: sp };
                // a `{ get set }` requirement: the impl also gets `set { self.name = newValue }`
                let setter = (!v.is_let && self.protocol_info(&trait_impls[i].1).is_some_and(|p| p.settable.contains(&id.name))).then(|| {
                        let self_field = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), id.clone()), span: sp };
                        let value = Expr { kind: ExprKind::Ident(Ident { name: "newValue".into(), span: sp }, vec![]), span: sp };
                        let assign = Expr { kind: ExprKind::Assign(AssignOp::Assign, Box::new(self_field), Box::new(value)), span: sp };
                        Accessor { param: None, span: sp, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(assign), span: sp }], span: sp } }
                    });
                let var = VarDecl { is_let: false, pattern: Pattern { kind: PatternKind::Ident(id), span: sp }, ty: Some(ty), init: None, getter: Some(getter), setter, will_set: None, did_set: None, settable: false };
                Some((i, Item { attrs: vec![], vis: m.vis, mods: Default::default(), kind: ItemKind::Var(var), span: sp }))
            })
            .collect();
        let mut routed: HashMap<usize, Vec<&Item>> = HashMap::default();
        for (i, w) in &witnesses {
            routed.entry(*i).or_default().push(w);
        }
        // stored-property defaults that may construct the struct again: `static func
        // __default_<field>() -> T { default }`, called by memberwise constructions (#362)
        let mut default_fns: Vec<Item> = vec![];
        if let Nominal::Struct(_) = n {
            for m in members {
                if let ItemKind::Var(v) = &m.kind
                    && v.getter.is_none()
                    && !m.mods.is_static
                    && let Some(d) = &v.init
                    && let [(fname, ty)] = crate::index::stored_names(&v.pattern, v.ty.as_ref()).as_slice()
                    && self.default_out_of_line(&name.name, fname)
                {
                    // an unannotated property has its initializer's type (an unknown one is
                    // reported with the struct's fields)
                    let indexed = self.ix.structs.get(&name.name).and_then(|i| i.fields.iter().find(|(f, _)| f == fname)).and_then(|(_, t)| t.clone());
                    let Some(fty) = ty.clone().or(indexed).or_else(|| self.type_of(d)) else { continue };
                    let fty = &fty;
                    // a closure is returned in a one-element array (see `default_fn_wrapped`)
                    let (ret, body) = if self.default_fn_wrapped(fty) {
                        (Type { kind: TypeKind::Array(Box::new(fty.clone())), span: fty.span }, Expr { kind: ExprKind::Array(vec![d.clone()]), span: d.span })
                    } else {
                        (fty.clone(), d.clone())
                    };
                    let f = FuncDecl {
                        name: Ident { name: Self::default_fn_name(fname), span: d.span },
                        generics: Generics::default(),
                        params: vec![],
                        effects: Effects::default(),
                        ret: Some(ret),
                        body: Some(Block { stmts: vec![Stmt { kind: StmtKind::Expr(body), span: d.span }], span: d.span }),
                    };
                    let mods = Modifiers { is_static: true, ..Default::default() };
                    default_fns.push(Item { attrs: vec![], vis: Visibility::Default, mods, kind: ItemKind::Func(f), span: m.span });
                }
            }
        }
        // an initializer requirement met by the struct's memberwise initializer
        let memberwise_witnesses = match n {
            Nominal::Struct(_) => self.memberwise_witnesses(name, &all_members, &trait_impls),
            Nominal::Enum(_) => vec![],
        };
        for (i, w) in &memberwise_witnesses {
            routed.entry(*i).or_default().push(w);
        }
        // a method that doesn't throw witnessing a `throws` requirement stays inherent (direct
        // calls get its plain value); the impl gets `func m(…) throws -> T { self.m(…) }`
        let throw_witnesses: Vec<(usize, Item)> = all_members.iter().filter_map(|m| self.throwing_witness(m, route(self, m)?, &trait_impls[route(self, m)?].1)).collect();
        for (i, w) in &throw_witnesses {
            routed.entry(*i).or_default().push(w);
        }
        let mut inherent: Vec<&Item> = default_fns.iter().collect();
        for m in &all_members {
            let stored = matches!(&m.kind, ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static);
            let forwarded = throw_witnesses.iter().any(|(_, w)| member_key(w) == member_key(m)) && matches!(m.kind, ItemKind::Func(_));
            let target = if forwarded || (stored && witnesses.iter().any(|(_, w)| member_key(w) == member_key(m))) { None } else { route(self, m) };
            match target {
                Some(i) => routed.entry(i).or_default().push(m),
                None => inherent.push(m),
            }
        }

        // inherent impl
        let mut assoc = ThinVec::new();
        self.inherent_type_params = self.describe_type_params(generics).map(|own| {
            let names: HashSet<String> = own.keys().cloned().collect();
            let by_method = super::describe::describe_methods(&names, &inherent);
            (own, by_method)
        });
        self.description_bounds.clear();
        for m in &inherent {
            self.member_into(m, &mut assoc, FnKind::Method, matches!(n, Nominal::Struct(_)));
        }
        self.inherent_type_params = None;
        // the impls that call `description` need what it prints to be printable (#397), and a
        // conditional `extension Box: CustomStringConvertible where T: …` conformance's bounds
        let desc_g = {
            let mut dg = match cond_describe.first() {
                Some(xd) => self.generics(generics, xd.where_clause.iter().collect()),
                None => g.clone(),
            };
            for t in std::mem::take(&mut self.description_bounds) {
                let tsp = self.sp(t.span);
                let ty = self.ty(&t, TyPos::Other);
                let path = self.rb.global_path(&["rustyswift_rt", "SwiftDescription"], tsp);
                let b = self.rb.trait_bound(path, false);
                dg.where_clause.predicates.push(self.rb.where_bound(ty, thin_vec![b], tsp));
                dg.where_clause.has_where_token = true;
            }
            dg
        };
        if let Nominal::Enum(e) = n {
            if let Some(rt) = raw_type {
                self.raw_value_members(e, rt, &mut assoc);
            }
            if case_iterable {
                self.all_cases_member(e, &mut assoc);
            }
        }
        let mut op_items = ThinVec::new();
        for m in &op_members {
            if let ItemKind::Func(f) = &m.kind {
                self.operator_fn(m, f, Some((&name.name, &g, &self_ty)), &mut assoc, &mut op_items);
            }
        }
        if !assoc.is_empty() {
            out.push(self.rb.impl_(g.clone(), None, self_ty.clone(), assoc, sp));
        }
        out.extend(op_items);
        for m in &all_members {
            if let ItemKind::Subscript(s) = &m.kind {
                self.subscript_impls(m, s, &g, &self_ty, &mut out);
            }
        }
        // protocol impls
        for (i, (pty, pname)) in trait_impls.iter().enumerate() {
            let mut assoc = ThinVec::new();
            for m in routed.remove(&i).unwrap_or_default() {
                // a stored property's generated witness (its setter assigns the property, which
                // runs its observers: `setter_fn`)
                self.witness_member = witnesses.iter().any(|(_, w)| std::ptr::eq(w, m));
                self.member_into(m, &mut assoc, FnKind::Method, false);
                self.witness_member = false;
            }
            for m in self.shadowing_members(pname, &name.name, &all_members) {
                self.member_into(&m, &mut assoc, FnKind::Method, false);
            }
            // an associated type without a `typealias` is inferred from the witnesses (#54)
            self.push_inferred_assoc_types(&name.name, pname, &all_members, &mut assoc);
            let psp = self.sp(pty.span);
            let path = match &pty.kind {
                TypeKind::Path(segs) => self.type_path(segs, psp),
                _ => {
                    self.err(pty.span, "expected a protocol name");
                    continue;
                }
            };
            out.push(self.rb.impl_(g.clone(), Some(path), self_ty.clone(), assoc, sp));
        }
        // `S: AsyncSequence` needs the runtime trait (`stream.rs`)
        let async_impls = self.async_conformance_impls(&conformances, &all_members, &g, &self_ty, sp);
        out.extend(async_impls);
        if user_hash {
            let src = "impl ::std::hash::Hash for __TsSelf { fn hash<__H: ::std::hash::Hasher>(&self, state: &mut __H) { \
                       ::rustyswift_rt::Hasher::ts_hash_with(state, |h| Self::hash__into(self, h)) } }";
            out.extend(self.glue_impl(src, &g, &self_ty, |_, _| {}, sp));
        }
        if let Some((fields, floats)) = float_hash {
            let mut n = 0;
            let body: String = fields.iter().map(|(f, _, t)| self.hash_code(t.as_ref(), &format!("(&self.{f})"), "state", &mut n)).collect();
            let src = format!("impl ::std::hash::Hash for __TsSelf {{ fn hash<__H: ::std::hash::Hasher>(&self, state: &mut __H) {{ {body} }} }}");
            // every type parameter is `Hash`, as a derive makes it (a conditional conformance,
            // `extension Bag: Hashable where T: Hashable`, has no other bound here); `Eq`
            // needs the derived `PartialEq`, which bounds each parameter by `PartialEq`
            let bounded = |this: &mut Self, tr: [&str; 3]| {
                let mut hg = g.clone();
                for p in &generics.params {
                    let b = this.rb.trait_bound(this.rb.global_path(&tr, sp), false);
                    let pred = this.rb.where_bound(this.rb.ty_name(&p.name.name, sp), thin_vec![b], sp);
                    hg.where_clause.predicates.push(pred);
                }
                hg
            };
            let hg = bounded(self, ["std", "hash", "Hash"]);
            out.extend(self.glue_impl(&src, &hg, &self_ty, |_, _| {}, sp));
            if floats {
                let eg = bounded(self, ["std", "cmp", "PartialEq"]);
                out.extend(self.glue_impl("impl ::std::cmp::Eq for __TsSelf {}", &eg, &self_ty, |_, _| {}, sp));
            }
        }
        if let Some((body, floats)) = enum_hash {
            let src = format!("impl ::std::hash::Hash for __TsSelf {{ fn hash<__H: ::std::hash::Hasher>(&self, state: &mut __H) {{ {body} }} }}");
            let bounded = |this: &mut Self, tr: [&str; 3]| {
                let mut hg = g.clone();
                for p in &generics.params {
                    let b = this.rb.trait_bound(this.rb.global_path(&tr, sp), false);
                    let pred = this.rb.where_bound(this.rb.ty_name(&p.name.name, sp), thin_vec![b], sp);
                    hg.where_clause.predicates.push(pred);
                }
                hg
            };
            let hg = bounded(self, ["std", "hash", "Hash"]);
            out.extend(self.glue_impl(&src, &hg, &self_ty, |_, _| {}, sp));
            if floats {
                let eg = bounded(self, ["std", "cmp", "PartialEq"]);
                out.extend(self.glue_impl("impl ::std::cmp::Eq for __TsSelf {}", &eg, &self_ty, |_, _| {}, sp));
            }
        }
        if display_from_description {
            self.display_via = self.description_protocol(&conformances, &all_members);
            out.push(self.display_impl(&desc_g, &self_ty, true, sp));
        }
        // Swift-format printing (`Point(x: 1, y: 2)`, `circle(radius: 2.0)`)
        let body = match n {
            Nominal::Struct(_) => super::describe::DescribeBody::Struct(
                members
                    .iter()
                    .filter_map(|m| match &m.kind {
                        ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => Some(crate::index::stored_names(&v.pattern, v.ty.as_ref())),
                        _ => None,
                    })
                    .flatten()
                    .map(|(f, _)| f)
                    .collect(),
            ),
            Nominal::Enum(e) => super::describe::DescribeBody::Enum(&e.cases),
        };
        let described = match self.description_impl(name, generics, &desc_g, &self_ty, &conformances, body, sp) {
            Some(i) => {
                out.push(i);
                true
            }
            None => false,
        };
        if numeric_level > 0 {
            if !display_from_description && !is_error {
                // the runtime's numeric traits print their values
                out.push(if described { self.error_display_impl(&desc_g, &self_ty, sp) } else { self.display_impl(&desc_g, &self_ty, false, sp) });
            }
            let impls = self.numeric_conformance_impls(&name.name, numeric_level, &op_members, &g, &self_ty, it.span, sp);
            out.extend(impls);
        }
        if option_set {
            match self.option_set_impl(&n, &members.iter().collect::<Vec<_>>(), &g, &self_ty, sp) {
                Some(i) => out.push(i),
                None => self.err(it.span, "an `OptionSet` needs a stored `rawValue` property with an integer type"),
            }
        }
        if is_error {
            if !display_from_description {
                // an error printed as `any Error` reads like Swift's `Oops(code: 1)` (#193)
                let dg = self.error_generics(&g, &[&["rustyswift_rt", "SwiftDescription"], &["std", "fmt", "Debug"]], sp);
                out.push(if described { self.error_display_impl(&dg, &self_ty, sp) } else { self.display_impl(&dg, &self_ty, false, sp) });
            }
            let eg = self.error_generics(&g, &[&["std", "fmt", "Debug"], &["std", "fmt", "Display"]], sp);
            let path = self.rb.global_path(&["std", "error", "Error"], sp);
            out.push(self.rb.impl_(eg, Some(path), self_ty.clone(), ThinVec::new(), sp));
            out.extend(self.error_from_inits(&name.name, generics, &all_members, &g, &self_ty, sp));
        }
        for (x_item, xd) in conditional {
            let xsp = self.sp(x_item.span);
            // `extension Box where T == String` (or `Box<String>`, #304): the members are for that
            // instantiation only, `impl Box<String>`; `same_type.rs` already put `String` in them
            let names: Vec<String> = generics.params.iter().map(|p| p.name.name.clone()).collect();
            let (subst, rest) = crate::same_type::ext_substitution(&names, &xd.where_clause);
            let (cg, self_ty) = if subst.is_empty() {
                (self.generics(generics, xd.where_clause.iter().collect()), self_ty.clone())
            } else {
                let kept = Generics { params: generics.params.iter().filter(|p| !subst.contains_key(&p.name.name)).cloned().collect(), where_clause: vec![], span: generics.span };
                let cg = self.generics(&kept, rest.iter().collect());
                let nsp = self.sp(name.span);
                let args: ThinVec<_> = generics
                    .params
                    .iter()
                    .map(|p| match subst.get(&p.name.name) {
                        Some(t) => self.ty(t, TyPos::Other),
                        None => self.rb.ty_name(&p.name.name, self.sp(p.name.span)),
                    })
                    .collect();
                let seg = self.rb.segment(&name.name, nsp, Some(args));
                (cg, self.rb.ty_path(self.rb.path_from_segments(thin_vec![seg], nsp)))
            };
            // the members see the extension's requirements (`where T: Numeric` types `0` as a `T`)
            self.push_generics(&Generics { params: generics.params.clone(), where_clause: xd.where_clause.clone(), span: generics.span });
            self.ext_subst = subst.clone();
            let mut routed: HashMap<String, Vec<&Item>> = HashMap::default();
            let mut inherent = ThinVec::new();
            // `extension Ring: Equatable where Element: Equatable { static func == … }`: the
            // operator's trait impl (`PartialEq`) carries the extension's requirements
            let cond_ops: Vec<&Item> = xd.members.iter().filter(|m| matches!(&m.kind, ItemKind::Func(f) if is_operator_name(&f.name.name))).collect();
            let has_op = |op: &str| cond_ops.iter().any(|m| matches!(&m.kind, ItemKind::Func(f) if f.name.name == op && !m.mods.is_prefix));
            if !cond_ops.is_empty() {
                let mut op_assoc = ThinVec::new();
                let mut op_items = ThinVec::new();
                for m in &cond_ops {
                    if let ItemKind::Func(f) = &m.kind {
                        self.operator_fn(m, f, Some((&name.name, &cg, &self_ty)), &mut op_assoc, &mut op_items);
                    }
                }
                if !op_assoc.is_empty() {
                    out.push(self.rb.impl_(cg.clone(), None, self_ty.clone(), op_assoc, xsp));
                }
                out.extend(op_items);
            }
            for m in &xd.members {
                if cond_ops.iter().any(|o| std::ptr::eq(*o, m)) {
                    continue;
                }
                let key = member_key(m);
                let target = key.as_ref().and_then(|k| {
                    xd.inherits.iter().filter_map(type_head_name).find(|p| self.ix.protocols.get(p).is_some_and(|pi| pi.is_witness(k)))
                });
                match target {
                    Some(p) => routed.entry(p).or_default().push(m),
                    None => self.member_into(m, &mut inherent, FnKind::Method, false),
                }
            }
            if !inherent.is_empty() {
                out.push(self.rb.impl_(cg.clone(), None, self_ty.clone(), inherent, xsp));
            }
            // `p[i]` reaches the subscript through `SubscriptGet`, implemented under the
            // extension's requirements too
            for m in &xd.members {
                if let ItemKind::Subscript(s) = &m.kind {
                    self.subscript_impls(m, s, &cg, &self_ty, &mut out);
                }
            }
            for c in &xd.inherits {
                let cname = type_head_name(c).unwrap_or_default();
                let TypeKind::Path(segs) = &c.kind else { continue };
                // (`CustomStringConvertible`: the printing impls above carry the condition)
                if matches!(cname.as_str(), "CustomStringConvertible" | "CustomDebugStringConvertible") && subst.is_empty() {
                    continue;
                }
                // (its operator is implemented above)
                if !self.ix.protocols.contains_key(&cname) && ((cname == "Equatable" && has_op("==")) || (cname == "Comparable" && has_op("<"))) {
                    continue;
                }
                if KNOWN_PROTOCOLS.contains(&cname.as_str()) && !self.ix.protocols.contains_key(&cname) {
                    self.err(c.span, format!("conditional conformance to `{cname}` is not supported yet; declare it on the type"));
                    continue;
                }
                let mut assoc = ThinVec::new();
                for m in routed.remove(&cname).unwrap_or_default() {
                    self.member_into(m, &mut assoc, FnKind::Method, false);
                }
                let path = self.type_path(segs, self.sp(c.span));
                out.push(self.rb.impl_(cg.clone(), Some(path), self_ty.clone(), assoc, xsp));
            }
            self.ext_subst.clear();
            self.generic_names.pop();
        }
        self.generic_names.pop();
        self.self_types.pop();
        out
    }

    /// `Name<T, U>` as a type (for impl headers)
    fn self_ty(&mut self, name: &Ident, generics: &Generics) -> Box<r::Ty> {
        let nsp = self.sp(name.span);
        let args: ThinVec<_> = generics.params.iter().map(|p| self.rb.ty_name(&p.name.name, self.sp(p.name.span))).collect();
        let seg = self.rb.segment(&name.name, nsp, Some(args));
        self.rb.ty_path(self.rb.path_from_segments(thin_vec![seg], nsp))
    }

    /// `impl Display for T` using `description` (or Debug when `from_description` is false).
    /// `struct Money: AdditiveArithmetic` (`Numeric`, `SignedNumeric`): the runtime's traits, so
    /// generic code over `T: AdditiveArithmetic` takes the type. `zero` is `Default`; `+=` and
    /// `-=` (`*=`) come from `+` and `-` (`*`) unless the type writes them.
    #[allow(clippy::too_many_arguments)]
    fn numeric_conformance_impls(&mut self, tname: &str, level: u8, ops: &[&Item], g: &r::Generics, self_ty: &Box<r::Ty>, span: rustyswift_syntax::Span, sp: rustc_span::Span) -> Vec<Box<r::Item>> {
        let has = |op: &str| ops.iter().any(|m| matches!(&m.kind, ItemKind::Func(f) if f.name.name == op && !m.mods.is_prefix));
        let mut need: Vec<&str> = vec!["+", "-"];
        if level >= 2 {
            need.push("*");
        }
        let missing: Vec<&str> = need.iter().copied().filter(|o| !has(o)).collect();
        if !missing.is_empty() {
            self.err(span, format!("type '{tname}' does not conform to protocol '{}': it needs `static func {}`", ["", "AdditiveArithmetic", "Numeric", "SignedNumeric"][level as usize], missing.join("`, `static func ")));
            return vec![];
        }
        if level >= 3 && !ops.iter().any(|m| matches!(&m.kind, ItemKind::Func(f) if f.name.name == "-" && m.mods.is_prefix)) {
            self.err(span, format!("type '{tname}' does not conform to protocol 'SignedNumeric': it needs `static prefix func -`"));
            return vec![];
        }
        let has_zero = self.ix.member_types.get(tname).is_some_and(|m| m.contains_key("zero"));
        let zero_call = self.ix.computed_on.contains(&(tname.to_string(), "zero".to_string())) || self.ix.lazy_statics.contains(&(tname.to_string(), "zero".to_string()));
        let zero = if zero_call { "Self::zero()" } else { "Self::zero" };
        if !has_zero {
            self.err(span, format!("type '{tname}' does not conform to protocol 'AdditiveArithmetic': it needs `static var zero: {tname}`"));
            return vec![];
        }
        let mut src = format!(
            "impl ::rustyswift_rt::AdditiveArithmetic for __TsSelf {{ \
               fn ts_from_int_literal(v: i128) -> Self {{ ::std::panic!(\"no integer literal of type {tname} ({{v}})\") }} }} \
             impl ::std::default::Default for __TsSelf {{ fn default() -> Self {{ {zero} }} }}"
        );
        for (op, tr, m, bin) in [("+=", "AddAssign", "add_assign", "+"), ("-=", "SubAssign", "sub_assign", "-"), ("*=", "MulAssign", "mul_assign", "*")] {
            if (bin != "*" || level >= 2) && !has(op) {
                src.push_str(&format!(" impl ::std::ops::{tr} for __TsSelf {{ fn {m}(&mut self, rhs: Self) {{ *self = *self {bin} rhs; }} }}"));
            }
        }
        if level >= 2 {
            src.push_str(" impl ::rustyswift_rt::Numeric for __TsSelf {}");
        }
        if level >= 3 {
            src.push_str(" impl ::rustyswift_rt::SignedNumeric for __TsSelf {}");
        }
        self.glue_impl(&src, g, self_ty, |_, _| {}, sp)
    }

    /// The associated types of `pname`: a member `typealias`, else inferred from the witnesses
    /// (#54): `type ID = String;` for `let id: String`.
    pub(super) fn push_inferred_assoc_types(&mut self, tname: &str, pname: &str, all_members: &[&Item], assoc: &mut ThinVec<Box<r::AssocItem>>) {
        // `typealias Element = Int` inside the type satisfies an associatedtype
        if let Some(pinfo) = self.protocol_info(pname) {
            for m in all_members {
                if let ItemKind::TypeAlias(t) = &m.kind
                    && pinfo.assoc_types.contains(&t.name.name)
                {
                    let tsp = self.sp(m.span);
                    let ty = self.ty(&t.ty, TyPos::Other);
                    let id = self.ident(&t.name);
                    let a = self.rb.assoc(
                        r::AssocItemKind::Type(Box::new(r::TyAlias {
                            defaultness: r::Defaultness::Implicit,
                            ident: id,
                            generics: self.rb.generics(ThinVec::new(), ThinVec::new(), tsp),
                            after_where_clause: r::WhereClause { has_where_token: false, predicates: ThinVec::new(), span: tsp },
                            bounds: ThinVec::new(),
                            ty: Some(ty),
                        })),
                        false,
                        tsp,
                    );
                    assoc.push(a);
                }
            }
        }
        if let Some(pinfo) = self.protocol_info(pname) {
            let aliased: HashSet<String> = all_members.iter().filter_map(|m| if let ItemKind::TypeAlias(t) = &m.kind { Some(t.name.name.clone()) } else { None }).collect();
            let mut assocs: Vec<&String> = pinfo.assoc_types.iter().filter(|a| !aliased.contains(*a)).collect();
            assocs.sort();
            // (or from a refining protocol's requirement the type also conforms to:
            // `protocol Child: Parent { subscript(i: Int) -> Element { get } }`)
            let refining: Vec<String> = self.ix.owners_for(tname).into_iter().filter(|q| q != pname && q != tname && self.ix.owners_for(q).iter().any(|o| o == pname)).collect();
            for a in assocs {
                if let Some(t) = self.infer_assoc_type(pname, a, all_members).or_else(|| refining.iter().find_map(|q| self.infer_assoc_type(q, a, all_members))) {
                    let tsp = self.sp(t.span);
                    let ty = self.ty(&t, TyPos::Other);
                    let item = self.rb.assoc(
                        r::AssocItemKind::Type(Box::new(r::TyAlias {
                            defaultness: r::Defaultness::Implicit,
                            ident: self.rb.ident(a, tsp),
                            generics: self.rb.generics(ThinVec::new(), ThinVec::new(), tsp),
                            after_where_clause: r::WhereClause { has_where_token: false, predicates: ThinVec::new(), span: tsp },
                            bounds: ThinVec::new(),
                            ty: Some(ty),
                        })),
                        false,
                        tsp,
                    );
                    assoc.push(item);
                }
            }
        }
    }

    /// The program's protocol whose extension gives a conforming type its `description`, when
    /// the type declares none (`extension Named { var description: String { … } }`): the
    /// generated `Display` calls `<Self as Named>::description`, since `Self::description` would
    /// also name `SwiftDescription::description`.
    pub(super) fn description_protocol(&self, conformances: &[&Type], members: &[&Item]) -> Option<String> {
        let own = members.iter().any(|m| match &m.kind {
            ItemKind::Var(v) => matches!(&v.pattern.kind, PatternKind::Ident(i) if i.name == "description"),
            _ => false,
        });
        if own {
            return None;
        }
        let mut found = vec![];
        for c in conformances {
            let Some(n) = type_head_name(c) else { continue };
            for p in self.ix.owners_for(&n) {
                if let Some(info) = self.ix.protocols.get(&p)
                    && info.ext_only.contains("description")
                    && !found.contains(&p)
                {
                    found.push(p);
                }
            }
        }
        if found.len() == 1 { found.pop() } else { None }
    }

    pub(super) fn display_impl(&mut self, g: &r::Generics, self_ty: &Box<r::Ty>, from_description: bool, sp: rustc_span::Span) -> Box<r::Item> {
        let via = self.display_via.take();
        let f_param = {
            let fmt_ty = self.rb.ty_path(self.rb.global_path(&["std", "fmt", "Formatter"], sp));
            let ty = self.rb.ty_ref(true, fmt_ty, sp);
            self.rb.param(self.rb.pat_ident("__f", false, sp), ty, sp)
        };
        let body_expr = if from_description {
            let path = match &via {
                // `<Self as Named>::description`
                Some(p) => {
                    let mut path = self.rb.path(&["description"], sp);
                    let me = self.rb.ty_path(self.rb.path(&["Self"], sp));
                    let tr = self.rb.path(&[p.as_str()], sp);
                    let n = tr.segments.len();
                    let mut segs = tr.segments;
                    segs.extend(path.segments.drain(..));
                    let full = r::Path { segments: segs, span: sp };
                    let q = r::QSelf { ty: me, path_span: sp, position: n };
                    self.rb.expr(r::ExprKind::Path(Some(Box::new(q)), full), sp)
                }
                None => self.rb.expr_path(self.rb.path(&["Self", "description"], sp)),
            };
            let desc = self.rb.call(path, thin_vec![self.rb.expr_ident("self", sp)], sp);
            let r = self.rb.addr_of(false, desc, sp);
            self.rb.call_global(&["std", "fmt", "Formatter", "write_str"], thin_vec![self.rb.expr_ident("__f", sp), r], sp)
        } else {
            self.rb.call_global(&["std", "fmt", "Debug", "fmt"], thin_vec![self.rb.expr_ident("self", sp), self.rb.expr_ident("__f", sp)], sp)
        };
        let ret = self.rb.ty_path(self.rb.global_path(&["std", "fmt", "Result"], sp));
        let f = self.rb.fn_(
            self.rb.ident("fmt", sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            thin_vec![self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), sp), f_param],
            Some(ret),
            Some(self.rb.block_of_expr(body_expr)),
            false,
            sp,
        );
        let path = self.rb.global_path(&["std", "fmt", "Display"], sp);
        self.rb.impl_(g.clone(), Some(path), self_ty.clone(), thin_vec![self.rb.assoc(r::AssocItemKind::Fn(f), false, sp)], sp)
    }

    /// The generics of a generic error type's `Display`/`Error` impls, with `where Self: …` for the
    /// traits they need: the derived `Debug` and description only hold when the payload types
    /// have them, which a bare `enum E<T>: Error` does not promise (#260).
    fn error_generics(&mut self, g: &r::Generics, traits: &[&[&str]], sp: rustc_span::Span) -> r::Generics {
        let mut g = g.clone();
        if !g.params.is_empty() {
            let bounds = traits.iter().map(|t| self.rb.trait_bound(self.rb.global_path(t, sp), false)).collect();
            let me = self.rb.ty_path(self.rb.path(&["Self"], sp));
            g.where_clause.predicates.push(self.rb.where_bound(me, bounds, sp));
        }
        g
    }

    /// `impl Display` for an error type without a `description`: its Swift description
    /// (`::rustyswift_rt::SwiftDescription::description(self)`), so `print(error)` on an `any Error`
    /// shows `Oops(code: 1)` (#193).
    fn error_display_impl(&mut self, g: &r::Generics, self_ty: &Box<r::Ty>, sp: rustc_span::Span) -> Box<r::Item> {
        let mut item = self.display_impl(g, self_ty, false, sp);
        let desc = self.rb.call_global(&["rustyswift_rt", "SwiftDescription", "description"], thin_vec![self.rb.expr_ident("self", sp)], sp);
        let r = self.rb.addr_of(false, desc, sp);
        let body = self.rb.call_global(&["std", "fmt", "Formatter", "write_str"], thin_vec![self.rb.expr_ident("__f", sp), r], sp);
        if let r::ItemKind::Impl(imp) = &mut item.kind
            && let Some(a) = imp.items.first_mut()
            && let r::AssocItemKind::Fn(f) = &mut a.kind
        {
            f.body = Some(self.rb.block_of_expr(body));
        }
        item
    }

    /// `impl SwiftOptionSet for T`: the raw value accessors the runtime's set algebra is built on (#153).
    fn option_set_impl(&mut self, n: &Nominal, members: &[&Item], g: &r::Generics, self_ty: &Box<r::Ty>, sp: rustc_span::Span) -> Option<Box<r::Item>> {
        let Nominal::Struct(_) = n else { return None };
        let raw_ty = members.iter().find_map(|m| match &m.kind {
            ItemKind::Var(v) if v.getter.is_none() && !m.mods.is_static => {
                crate::index::stored_names(&v.pattern, v.ty.as_ref()).into_iter().find(|(f, _)| f == "rawValue").and_then(|(_, t)| t)
            }
            _ => None,
        })?;
        let raw = self.ty(&raw_ty, TyPos::Other);
        let ty_assoc = self.rb.assoc_type(self.rb.ident("RawValue", sp), ThinVec::new(), Some(raw.clone()), sp);
        // fn ts_raw(&self) -> RawValue { self.rawValue }
        let get = self.rb.field(self.rb.expr_ident("self", sp), "rawValue", sp, sp);
        let f_raw = self.rb.fn_(
            self.rb.ident("ts_raw", sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            thin_vec![self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), sp)],
            Some(raw.clone()),
            Some(self.rb.block_of_expr(get)),
            false,
            sp,
        );
        // fn ts_from_raw(raw: RawValue) -> Self { Self { rawValue: raw, ..} } — through `init(rawValue:)`
        let has_init = members.iter().any(|m| matches!(&m.kind, ItemKind::Init(_)));
        let body = if has_init {
            self.rb.call(self.rb.expr_path(self.rb.path(&["Self", "init__rawValue"], sp)), thin_vec![self.rb.expr_ident("__raw", sp)], sp)
        } else {
            self.rb.struct_lit(self.rb.path(&["Self"], sp), vec![(self.rb.ident("rawValue", sp), self.rb.expr_ident("__raw", sp))], sp)
        };
        let f_from = self.rb.fn_(
            self.rb.ident("ts_from_raw", sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            thin_vec![self.rb.param(self.rb.pat_ident("__raw", false, sp), raw, sp)],
            Some(self.rb.ty_path(self.rb.path(&["Self"], sp))),
            Some(self.rb.block_of_expr(body)),
            false,
            sp,
        );
        let path = self.rb.global_path(&["rustyswift_rt", "SwiftOptionSet"], sp);
        let items = thin_vec![ty_assoc, self.rb.assoc(r::AssocItemKind::Fn(f_raw), false, sp), self.rb.assoc(r::AssocItemKind::Fn(f_from), false, sp)];
        Some(self.rb.impl_(g.clone(), Some(path), self_ty.clone(), items, sp))
    }

    /// Lower one member (method, computed/static property, init, nested type alias…) into an impl.
    pub fn member_into(&mut self, m: &Item, out: &mut ThinVec<Box<r::AssocItem>>, kind: FnKind, in_struct: bool) {
        // Rust attributes go on methods and initializers; a stored struct property's are on its field
        let first = out.len();
        let attrs = match &m.kind {
            ItemKind::Func(_) | ItemKind::Init(_) => self.rust_attrs(&m.attrs),
            ItemKind::Var(v) if in_struct && !m.mods.is_static && v.getter.is_none() => r::AttrVec::new(),
            // a computed property's `@inlinable` / `@inline(…)` go on its getter and its setter
            ItemKind::Var(v) if v.getter.is_some() => {
                let (inline, rest): (Vec<Attribute>, Vec<Attribute>) = m.attrs.iter().cloned().partition(super::attr::is_inline_attr);
                self.reject_rust_attrs(&rest, "this declaration");
                let attrs = self.rust_attrs(&inline);
                self.member_into_inner(m, out, kind, in_struct);
                for a in out.iter_mut().skip(first).filter(|a| matches!(a.kind, r::AssocItemKind::Fn(_))) {
                    a.attrs.extend(attrs.iter().cloned());
                }
                return;
            }
            _ => {
                self.reject_rust_attrs(&m.attrs, "this declaration");
                r::AttrVec::new()
            }
        };
        self.member_into_inner(m, out, kind, in_struct);
        if !attrs.is_empty()
            && let Some(a) = out.get_mut(first)
        {
            a.attrs.extend(attrs);
        }
    }

    fn member_into_inner(&mut self, m: &Item, out: &mut ThinVec<Box<r::AssocItem>>, kind: FnKind, in_struct: bool) {
        let sp = self.sp(m.span);
        let public = m.vis == Visibility::Public;
        match &m.kind {
            ItemKind::Func(f) => {
                if let Some(mut func) = self.func(m, f, kind) {
                    // a protocol extension's method that returns `Self` by value
                    // (`func copied() -> Self { self }`): `where Self: Sized + Clone`, so that
                    // `dyn P` (and a class's dispatch trait, which `P` is a supertrait of)
                    // exists, and its body can copy `self`. A class's reference (`Rc<C>`, through
                    // the protocol's impl for references) is the `Self` it is called on.
                    // (or that uses a class-constrained protocol's requirement with `Self`,
                    // `class_self.rs`)
                    if kind == FnKind::TraitItem
                        && !m.mods.is_static
                        && let Some(body) = &f.body
                        && (f.ret.as_ref().is_some_and(super::mentions_self_value) || self.self_types.last().is_some_and(|p| self.uses_class_self_reqs(p, body)) || casts_to_self(body))
                    {
                        let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], sp), false);
                        let clone = self.rb.trait_bound(self.rb.global_path(&["std", "clone", "Clone"], sp), false);
                        let mut bounds = thin_vec![sized, clone];
                        // (`x as? Self`: a downcast to the conforming type, `ts_any_cast`)
                        if casts_to_self(body) {
                            bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, sp) }));
                        }
                        let pred = self.rb.where_bound(self.rb.ty_name("Self", sp), bounds, sp);
                        func.generics.where_clause.predicates.push(pred);
                        func.generics.where_clause.has_where_token = true;
                    }
                    out.push(self.rb.assoc(r::AssocItemKind::Fn(func), public && kind != FnKind::TraitItem, sp));
                }
            }
            ItemKind::Var(v) => {
                if let Some(getter) = &v.getter {
                    // computed property → method
                    let PatternKind::Ident(id) = &v.pattern.kind else {
                        self.err(v.pattern.span, "a computed property needs a simple name");
                        return;
                    };
                    let Some(ty) = &v.ty else {
                        self.err(v.pattern.span, "a computed property needs a type annotation");
                        return;
                    };
                    let f = FuncDecl {
                        name: id.clone(),
                        generics: Generics::default(),
                        params: vec![],
                        effects: Effects::default(),
                        ret: Some(ty.clone()),
                        body: Some(getter.clone()),
                    };
                    if let Some(func) = self.func(m, &f, kind) {
                        out.push(self.rb.assoc(r::AssocItemKind::Fn(func), public && kind != FnKind::TraitItem, sp));
                    }
                    if let Some(set) = &v.setter {
                        let pname = set.param.clone().unwrap_or(Ident { name: "newValue".into(), span: set.span });
                        self.setter_fn(m, id, ty, pname, set.body.clone(), kind, public, out);
                    }
                } else if v.will_set.is_some() || v.did_set.is_some() {
                    // observed stored property: the field, plus `ts_set_<name>` running the observers
                    let (PatternKind::Ident(id), Some(ty)) = (&v.pattern.kind, &v.ty) else {
                        self.err(v.pattern.span, "an observed property needs a simple name and a type annotation");
                        return;
                    };
                    if m.mods.is_static || !in_struct {
                        self.err(v.pattern.span, "property observers are only supported on stored properties of structs");
                        return;
                    }
                    let mk = |k: ExprKind, span| Expr { kind: k, span };
                    let span = v.pattern.span;
                    let field = mk(ExprKind::Member(Box::new(mk(ExprKind::SelfValue, span)), id.clone()), span);
                    let new_name = v.will_set.as_ref().and_then(|a| a.param.clone()).unwrap_or(Ident { name: "newValue".into(), span });
                    let old_name = v.did_set.as_ref().and_then(|a| a.param.clone()).unwrap_or(Ident { name: "oldValue".into(), span });
                    let mut stmts = vec![];
                    let block_stmt = |b: &Block| Stmt { kind: StmtKind::Do { body: b.clone(), catches: vec![] }, span: b.span };
                    if let Some(w) = &v.will_set {
                        stmts.push(block_stmt(&w.body));
                    }
                    if let Some(d) = &v.did_set
                        && format!("{:?}", d.body).contains(&format!("name: {:?}", old_name.name))
                    {
                        let copy = mk(ExprKind::Ownership(OwnershipOp::Copy, Box::new(field.clone())), span);
                        let decl = VarDecl {
                            is_let: true,
                            pattern: Pattern { kind: PatternKind::Ident(old_name.clone()), span },
                            ty: None,
                            init: Some(copy),
                            getter: None,
                            setter: None,
                            will_set: None,
                            did_set: None,
                            settable: false,
                        };
                        let item = Item { attrs: vec![], vis: Visibility::Default, mods: Modifiers::default(), kind: ItemKind::Var(decl), span };
                        stmts.push(Stmt { kind: StmtKind::Item(Box::new(item)), span });
                    }
                    let store = mk(ExprKind::Assign(AssignOp::Assign, Box::new(field), Box::new(mk(ExprKind::Ident(new_name.clone(), vec![]), span))), span);
                    stmts.push(Stmt { kind: StmtKind::Expr(store), span });
                    if let Some(d) = &v.did_set {
                        stmts.push(block_stmt(&d.body));
                    }
                    self.setter_fn(m, id, ty, new_name, Block { stmts, span }, kind, public, out);
                } else if m.mods.is_static {
                    // static stored property → associated const
                    let PatternKind::Ident(id) = &v.pattern.kind else {
                        self.err(v.pattern.span, "a static property needs a simple name");
                        return;
                    };
                    let owner = self.self_type_name().unwrap_or_default();
                    // a `static var` is a global cell (#241), declared with the module's globals
                    if (!v.is_let || self.static_let_object(v)) && self.static_cell(&owner, &id.name).is_some() {
                        // a shared `static let` (`static let bus = Pool()`) also has a getter
                        // reading its cell, for a protocol's `static var bus: Pool { get }`
                        if v.is_let
                            && let Some(ty) = v.ty.clone().or_else(|| v.init.as_ref().and_then(|e| self.type_of(e)))
                        {
                            let span = id.span;
                            let read = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfType, span }), id.clone()), span };
                            let f = FuncDecl {
                                name: id.clone(),
                                generics: Generics::default(),
                                params: vec![],
                                effects: Effects::default(),
                                ret: Some(ty),
                                body: Some(Block { stmts: vec![Stmt { kind: StmtKind::Return(Some(read)), span }], span }),
                            };
                            let mut si = m.clone();
                            si.mods = Modifiers { is_static: true, ..Default::default() };
                            if let Some(func) = self.func(&si, &f, kind) {
                                out.push(self.rb.assoc(r::AssocItemKind::Fn(func), public && kind != FnKind::TraitItem, sp));
                            }
                        }
                        return;
                    }
                    if self.ix.lazy_statics.contains(&(owner, id.name.clone())) {
                        // `static let names = ["a"]` → `fn names() -> Vec<String> { … }`: Rust consts
                        // cannot allocate. Swift initializes the static once, lazily; the initializer
                        // is evaluated on each access here, which is the same for a pure initializer.
                        if !v.is_let {
                            self.err(v.pattern.span, "`static var` is not supported (Rust has no mutable statics without `unsafe`); use `static let`");
                        }
                        let init = v.init.clone().expect("lazy static has an initializer");
                        let Some(ty) = v.ty.clone().or_else(|| self.type_of(&init)) else {
                            self.err(v.pattern.span, "a static property needs a type annotation");
                            return;
                        };
                        let span = init.span;
                        let f = FuncDecl {
                            name: id.clone(),
                            generics: Generics::default(),
                            params: vec![],
                            effects: Effects::default(),
                            ret: Some(ty),
                            body: Some(Block { stmts: vec![Stmt { kind: StmtKind::Return(Some(init)), span }], span }),
                        };
                        let mut si = m.clone();
                        si.mods = Modifiers { is_static: true, ..Default::default() };
                        if let Some(func) = self.func(&si, &f, kind) {
                            out.push(self.rb.assoc(r::AssocItemKind::Fn(func), public && kind != FnKind::TraitItem, sp));
                        }
                        return;
                    }
                    let ctor_ty = match v.init.as_ref().map(|e| &e.kind) {
                        Some(ExprKind::Call(c, _)) => match &c.kind {
                            ExprKind::Ident(id, _) if self.ix.types.contains(&id.name) => Some(id.name.clone()),
                            ExprKind::SelfType => Some("Self".to_string()),
                            _ => None,
                        },
                        _ => None,
                    };
                    let ty = match (&v.ty, v.init.as_ref().and_then(literal_type)) {
                        (Some(t), _) => self.ty(t, TyPos::Other),
                        (None, Some(t)) => self.rb.ty_name(t, sp),
                        (None, None) if ctor_ty.is_some() => self.rb.ty_name(ctor_ty.as_deref().unwrap_or("Self"), sp),
                        (None, None) => {
                            self.err(v.pattern.span, "a static property needs a type annotation");
                            self.rb.ty_infer(sp)
                        }
                    };
                    let Some(init) = &v.init else {
                        self.err(v.pattern.span, "a static property needs an initial value");
                        return;
                    };
                    if !v.is_let {
                        self.err(v.pattern.span, "`static var` is not supported (Rust has no mutable statics without `unsafe`); use `static let`");
                    }
                    let body = self.expr_expect(init, v.ty.as_ref());
                    let c = r::ConstItem {
                        defaultness: r::Defaultness::Implicit,
                        ident: self.ident(id),
                        generics: self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
                        ty,
                        body: Some(body),
                        define_opaque: None,
                    };
                    out.push(self.rb.assoc(r::AssocItemKind::Const(Box::new(c)), public, sp));
                } else if !in_struct && kind != FnKind::TraitItem {
                    self.err(m.span, "stored properties are only allowed in structs");
                }
                // stored struct properties were emitted as fields
            }
            ItemKind::Init(init) => {
                if let Some(func) = self.init(m, init) {
                    out.push(self.rb.assoc(r::AssocItemKind::Fn(func), public, sp));
                }
            }
            ItemKind::Subscript(s) => self.subscript_methods(m, s, out),
            ItemKind::TypeAlias(_) => {} // handled as associated type when matching a protocol
            ItemKind::Extension(_) => self.err(m.span, "declaration is only valid at file scope"),
            ItemKind::Struct(_) | ItemKind::Enum(_) | ItemKind::Protocol(_) => {
                self.err(m.span, "nested type declarations are not supported here; move it to the top level")
            }
            _ => self.err(m.span, "this declaration is not allowed inside a type"),
        }
    }

    // ───────────────────────────────────────────────── subscripts and setters

    /// `mutating func ts_set_<prop>(_ <param>: T) { body }`; assignments to `x.prop` call it.
    #[allow(clippy::too_many_arguments)]
    fn setter_fn(&mut self, m: &Item, prop: &Ident, ty: &Type, param: Ident, body: Block, kind: FnKind, public: bool, out: &mut ThinVec<Box<r::AssocItem>>) {
        let sp = self.sp(m.span);
        let f = FuncDecl {
            name: Ident { name: format!("ts_set_{}", prop.name), span: prop.span },
            generics: Generics::default(),
            params: vec![Param { label: None, name: Some(param), mode: ParamMode::Owned, ty: ty.clone(), default: None, variadic: false, escaping: false, autoclosure: false, builder: None, isolated: false, sending: false, span: prop.span }],
            effects: Effects::default(),
            ret: None,
            body: Some(body),
        };
        let mut si = m.clone();
        // an object's setter writes through its cells: `&self` (#235)
        // (a `static` property's setter is a static function, `T::ts_set_s(v)`)
        si.mods = Modifiers { is_static: m.mods.is_static, is_mutating: !m.mods.is_static && !self.in_class_type(), ..Default::default() };
        // (the generated witness of a stored property is not its observer: its `self.x = v`
        // goes through the observed setter)
        let saved = if self.witness_member { self.observing.take() } else { self.observing.replace(prop.name.clone()) };
        let func = self.func(&si, &f, kind);
        self.observing = saved;
        if let Some(func) = func {
            out.push(self.rb.assoc(r::AssocItemKind::Fn(func), public && kind != FnKind::TraitItem, sp));
        }
    }

    /// Is the type being lowered a class?
    fn in_class_type(&self) -> bool {
        self.self_type_name().is_some_and(|n| self.ix.classes.contains_key(&n))
    }

    pub(super) fn subscript_index(&self, s: &SubscriptDecl) -> usize {
        let owner = self.self_type_name().unwrap_or_default();
        self.ix.subscripts.get(&owner).and_then(|v| v.iter().find(|i| i.kw_span == s.kw_span)).map_or(0, |i| i.index)
    }

    /// `subscript(i: I) -> R { get set }` → inherent `ts_subscript_get{n}(&self, i: I) -> R` and
    /// `ts_subscript_set{n}(&mut self, i: I, newValue: R)`; the runtime traits call them.
    fn subscript_methods(&mut self, m: &Item, s: &SubscriptDecl, out: &mut ThinVec<Box<r::AssocItem>>) {
        let sp = self.sp(m.span);
        let n = self.subscript_index(s);
        let kw = Ident { name: String::new(), span: s.kw_span };
        let Some(getter) = &s.getter else {
            self.err(s.kw_span, "a subscript needs a getter");
            return;
        };
        let get = FuncDecl {
            name: Ident { name: format!("ts_subscript_get{n}"), ..kw.clone() },
            generics: s.generics.clone(),
            params: s.params.clone(),
            effects: Effects::default(),
            ret: Some(s.ret.clone()),
            body: Some(getter.clone()),
        };
        let mut gi = m.clone();
        gi.mods = Modifiers::default();
        if let Some(f) = self.func(&gi, &get, FnKind::Method) {
            out.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, sp));
        }
        if let Some(set) = &s.setter {
            let mut params = s.params.clone();
            let pname = set.param.clone().unwrap_or(Ident { name: "newValue".into(), span: set.span });
            params.push(Param { label: None, name: Some(pname), mode: ParamMode::Owned, ty: s.ret.clone(), default: None, variadic: false, escaping: false, autoclosure: false, builder: None, isolated: false, sending: false, span: set.span });
            let f = FuncDecl {
                name: Ident { name: format!("ts_subscript_set{n}"), ..kw },
                generics: s.generics.clone(),
                params,
                effects: Effects::default(),
                ret: None,
                body: Some(set.body.clone()),
            };
            let mut si = m.clone();
            si.mods = Modifiers { is_mutating: !self.in_class_type(), ..Default::default() };
            if let Some(f) = self.func(&si, &f, FnKind::Method) {
                out.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, sp));
            }
        }
    }

    /// `impl SubscriptGet<I> for T` (and `SubscriptSet<I, R>`) forwarding to the inherent accessors.
    pub(super) fn subscript_impls(&mut self, m: &Item, s: &SubscriptDecl, g: &r::Generics, self_ty: &Box<r::Ty>, out: &mut ThinVec<Box<r::Item>>) {
        let sp = self.sp(m.span);
        // `subscript<T>(…)`, or a second subscript with the same index types: called through its
        // accessors (the impls would overlap, #235, #357)
        let owner = self.self_type_name().unwrap_or_default();
        if !s.generics.params.is_empty() || self.ix.subscripts.get(&owner).and_then(|v| v.iter().find(|i| i.kw_span == s.kw_span)).is_some_and(|i| i.direct) {
            return;
        }
        self.subscript_impls_with(s, g, self_ty, out, sp);
    }

    fn subscript_impls_with(&mut self, s: &SubscriptDecl, g: &r::Generics, self_ty: &Box<r::Ty>, out: &mut ThinVec<Box<r::Item>>, sp: rustc_span::Span) {
        let n = self.subscript_index(s);
        let tys: ThinVec<Box<r::Ty>> = s.params.iter().map(|p| self.ty(&p.ty, TyPos::Other)).collect();
        let idx_ty = if tys.len() == 1 { tys[0].clone() } else { self.rb.ty_tuple(tys.clone(), sp) };
        let names: Vec<String> = (0..s.params.len()).map(|i| format!("__i{i}")).collect();
        let idx_pat = if names.len() == 1 {
            self.rb.pat_ident(&names[0], false, sp)
        } else {
            let ps: ThinVec<r::Pat> = names.iter().map(|n| *self.rb.pat_ident(n, false, sp)).collect();
            self.rb.pat(r::PatKind::Tuple(ps), sp)
        };
        let args = |this: &mut Self| -> ThinVec<Box<r::Expr>> { names.iter().map(|n| this.rb.expr_ident(n, sp)).collect() };
        let ret = self.ty(&s.ret, TyPos::Other);
        // get
        let a = args(self);
        // (labeled indices are part of the accessor's name: `subscript(key k: String)`)
        let call = self.rb.method(self.rb.expr_ident("self", sp), &super::expr::subscript_accessor_name(&s.params, n, "get"), sp, a, sp);
        let f = self.rb.fn_(
            self.rb.ident("ts_get", sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            thin_vec![self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), sp), self.rb.param(idx_pat.clone(), idx_ty.clone(), sp)],
            Some(ret.clone()),
            Some(self.rb.block_of_expr(call)),
            false,
            sp,
        );
        let value = self.rb.assoc(
            r::AssocItemKind::Type(Box::new(r::TyAlias {
                defaultness: r::Defaultness::Implicit,
                ident: self.rb.ident("Value", sp),
                generics: self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
                after_where_clause: r::WhereClause { has_where_token: false, predicates: ThinVec::new(), span: sp },
                bounds: ThinVec::new(),
                ty: Some(ret.clone()),
            })),
            false,
            sp,
        );
        let mut p = self.rb.global_path(&["rustyswift_rt", "SubscriptGet"], sp);
        let last = p.segments.len() - 1;
        p.segments[last] = self.rb.segment("SubscriptGet", sp, Some(thin_vec![idx_ty.clone()]));
        out.push(self.rb.impl_(g.clone(), Some(p), self_ty.clone(), thin_vec![value, self.rb.assoc(r::AssocItemKind::Fn(f), false, sp)], sp));
        if s.setter.is_some() {
            let mut a = args(self);
            a.push(self.rb.expr_ident("__v", sp));
            let call = self.rb.method(self.rb.expr_ident("self", sp), &super::expr::subscript_accessor_name(&s.params, n, "set"), sp, a, sp);
            let f = self.rb.fn_(
                self.rb.ident("ts_set", sp),
                self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
                thin_vec![
                    self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Mut), sp),
                    self.rb.param(idx_pat, idx_ty.clone(), sp),
                    self.rb.param(self.rb.pat_ident("__v", false, sp), ret.clone(), sp)
                ],
                None,
                Some(self.rb.block_of_expr(call)),
                false,
                sp,
            );
            let mut p = self.rb.global_path(&["rustyswift_rt", "SubscriptSet"], sp);
            let last = p.segments.len() - 1;
            p.segments[last] = self.rb.segment("SubscriptSet", sp, Some(thin_vec![idx_ty, ret]));
            out.push(self.rb.impl_(g.clone(), Some(p), self_ty.clone(), thin_vec![self.rb.assoc(r::AssocItemKind::Fn(f), false, sp)], sp));
        }
    }

    // ───────────────────────────────────────────────── operator functions

    /// `static func + (lhs: V, rhs: V) -> V` → a static `ts_op_add` holding the body, plus
    /// `impl Add<V> for V { type Output = V; fn add(self, rhs: V) -> V { V::ts_op_add(self, rhs) } }`.
    /// `owner`: the declaring type's name, generics and Rust type (None at top level).
    pub fn operator_fn(&mut self, m: &Item, f: &FuncDecl, owner: Option<(&str, &r::Generics, &Box<r::Ty>)>, assoc: &mut ThinVec<Box<r::AssocItem>>, items: &mut ThinVec<Box<r::Item>>) {
        let sp = self.sp(m.span);
        let op = f.name.name.as_str();
        let prefix = m.mods.is_prefix;
        let Some((trait_path, method, kind)) = operator_trait(op, prefix) else {
            let hint = if matches!(op, "!=" | ">" | "<=" | ">=") { "; define `==` and `<`, the others are derived from them" } else { "" };
            self.err(f.name.span, format!("operator function `{op}` is not supported{hint}"));
            return;
        };
        let want = match kind {
            OpKind::Prefix => 1,
            _ => 2,
        };
        if f.params.len() != want {
            self.err(f.name.span, format!("operator `{op}` takes {want} operand{}", if want == 1 { "" } else { "s" }));
            return;
        }
        if owner.is_some() && !m.mods.is_static {
            self.err(f.name.span, "operator functions in a type must be `static`");
            return;
        }
        let fname = operator_fn_name(op, prefix).unwrap_or_default();
        // a public `==` (`<`) on two values of class `C` is public, and a global one's body is
        // `ts_op_eq_C` (`ts_op_lt_C`), a name a client of the library can find (`extern_class_eqs`)
        let class_eq = matches!(kind, OpKind::Eq | OpKind::Lt)
            .then(|| {
                let o = owner.map(|(n, _, _)| crate::index::named_type(n));
                let head = |t: &Type| type_head_name(&o.as_ref().map_or_else(|| t.clone(), |o| replace_self(t, o))).filter(|n| self.is_class(n));
                head(&f.params[0].ty).filter(|c| head(&f.params[1].ty).as_ref() == Some(c))
            })
            .flatten();
        let fname = match (&class_eq, owner) {
            (Some(c), None) if m.vis == Visibility::Public => format!("{fname}_{c}"),
            _ => {
                // `static func * (V, Int)` and `static func * (Int, V)`: one body function each (#144)
                let seen = self.op_fn_names.entry(format!("{}::{fname}", owner.map(|o| o.0).unwrap_or(""))).or_insert(0);
                *seen += 1;
                if *seen == 1 { fname } else { format!("{fname}_{}", *seen - 1) }
            }
        };
        let public = class_eq.is_some() && m.vis == Visibility::Public;
        // the body, as a static function with unlabeled parameters
        let mut body_fn = f.clone();
        body_fn.name = Ident { name: fname.clone(), span: f.name.span };
        for p in &mut body_fn.params {
            p.label = None;
        }
        let mut body_item = m.clone();
        body_item.mods.is_static = true;
        let kind_fn = if owner.is_some() { FnKind::Method } else { FnKind::Free };
        let Some(func) = self.func(&body_item, &body_fn, kind_fn) else { return };
        match owner {
            Some(_) => assoc.push(self.rb.assoc(r::AssocItemKind::Fn(func), public, sp)),
            None => items.push(self.rb.item(r::ItemKind::Fn(func), r::AttrVec::new(), public, sp)),
        }
        // the trait impl
        let owner_ty_swift = owner.map(|(n, _, _)| crate::index::named_type(n));
        let fix = |t: &Type| match &owner_ty_swift {
            Some(o) => replace_self(t, o),
            None => t.clone(),
        };
        let lhs = fix(&f.params[0].ty);
        // any other operator with a class operand, and a `<` outside `Comparable`, is a method of
        // a crate-local trait (`__TsOp_add`) implemented on the operand types and called where
        // the operator is used: Rust's `Add` cannot be implemented for `Rc<C>`
        let class_op = {
            let class_of = |t: &Type| type_head_name(t).filter(|n| self.is_class(n));
            let has_class = f.params.iter().any(|p| class_of(&fix(&p.ty)).is_some());
            match kind {
                _ if !has_class => false,
                OpKind::Eq => false,
                OpKind::Lt => {
                    let (lc, rc) = (class_of(&lhs), class_of(&fix(&f.params[1].ty)));
                    !(lc.is_some() && lc == rc && lc.as_deref().is_some_and(|c| self.ix.owners_for(c).iter().any(|o| o == "Comparable")))
                }
                _ => true,
            }
        };
        let (impl_generics, self_ty) = match owner {
            Some((_, g, _)) if class_op => (g.clone(), self.ty(&lhs, TyPos::Other)),
            Some((oname, g, oty)) if type_head_name(&lhs).as_deref() == Some(oname) => (g.clone(), (*oty).clone()),
            Some((_, g, _)) => (g.clone(), self.ty(&lhs, TyPos::Other)),
            None => {
                self.push_generics(&f.generics);
                let g = self.generics(&f.generics, vec![]);
                let t = self.ty(&lhs, TyPos::Other);
                self.generic_names.pop();
                (g, t)
            }
        };
        let call_path = match owner {
            Some((oname, _, _)) => self.rb.path(&[oname, &fname], sp),
            None => self.rb.path(&[&fname], sp),
        };
        let callee = self.rb.expr_path(call_path);
        let selfv = self.rb.expr_ident("self", sp);
        let rhsv = self.rb.expr_ident("__rhs", sp);
        let clone = |this: &mut Self, e: Box<r::Expr>| this.rb.method(e, "clone", sp, ThinVec::new(), sp);
        // a `borrowing` operand: the body function takes `&V`; the trait method owns its operand
        // (or, for `==`/`<`, already holds a `&V`), so it lends it (#211)
        let borrowed = |i: usize| f.params.get(i).is_some_and(|p| p.mode == ParamMode::Borrowing);
        // `==` (`<`) on two values of a class: `PartialEq` (`PartialOrd`) on the class's storage
        // (and on its dispatch trait object), emitted with the whole crate known (`class_eq_impls`)
        if matches!(kind, OpKind::Eq | OpKind::Lt) && !class_op {
            let class_of = |t: &Type| type_head_name(t).filter(|n| self.is_class(n));
            let (lc, rc) = (class_of(&lhs), class_of(&fix(&f.params[1].ty)));
            if let Some(c) = lc.as_ref().or(rc.as_ref()) {
                let known = if kind == OpKind::Eq { self.class_eqs.contains_key(c) } else { self.class_lts.contains_key(c) };
                if lc != rc || owner.is_some_and(|(o, _, _)| o != c) {
                    self.err(f.name.span, format!("an `{op}` on class '{c}' must compare two values of '{c}' in rustyswift, declared in '{c}' or at the top level"));
                } else if owner.is_none() && !f.generics.params.is_empty() {
                    self.err(f.name.span, format!("a generic `{op}` on class '{c}' is not supported in rustyswift; declare `static func {op}` in the class"));
                } else if known {
                    self.err(f.name.span, format!("invalid redeclaration of `{op}` for class '{c}'"));
                } else {
                    let call = match owner {
                        Some((o, _, _)) => format!("{o}::{fname}"),
                        None => fname.clone(),
                    };
                    let e = crate::lower::ClassEq { call, borrowed: [borrowed(0), borrowed(1)] };
                    if kind == OpKind::Eq {
                        self.class_eqs.insert(c.clone(), e);
                    } else {
                        self.class_lts.insert(c.clone(), e);
                    }
                }
                return;
            }
        }
        let lend = |this: &mut Self, e: Box<r::Expr>, i: usize| if borrowed(i) { this.rb.addr_of(false, e, sp) } else { e };
        let mut trait_args: ThinVec<Box<r::Ty>> = ThinVec::new();
        let mut fn_params = ThinVec::new();
        let mut ret: Option<Box<r::Ty>> = None;
        let mut extra: ThinVec<Box<r::AssocItem>> = ThinVec::new();
        let output = |this: &mut Self, extra: &mut ThinVec<Box<r::AssocItem>>| {
            let rt = f.ret.as_ref().map(fix).unwrap_or_else(|| crate::index::named_type("Void"));
            let ty = this.ty(&rt, TyPos::Other);
            extra.push(this.rb.assoc(
                r::AssocItemKind::Type(Box::new(r::TyAlias {
                    defaultness: r::Defaultness::Implicit,
                    ident: this.rb.ident("Output", sp),
                    generics: this.rb.generics(ThinVec::new(), ThinVec::new(), sp),
                    after_where_clause: r::WhereClause { has_where_token: false, predicates: ThinVec::new(), span: sp },
                    bounds: ThinVec::new(),
                    ty: Some(ty.clone()),
                })),
                false,
                sp,
            ));
            ty
        };
        let body = match kind {
            // `fn lt(self, rhs: R) -> bool`
            OpKind::Lt if class_op => {
                let rhs = fix(&f.params[1].ty);
                let rty = self.ty(&rhs, TyPos::Other);
                trait_args.push(rty.clone());
                fn_params.push(self.rb.self_param(r::SelfKind::Value(r::Mutability::Not), sp));
                fn_params.push(self.rb.param(self.rb.pat_ident("__rhs", false, sp), rty, sp));
                ret = Some(self.rb.ty_name("bool", sp));
                let a = lend(self, selfv, 0);
                let b = lend(self, rhsv, 1);
                self.rb.call(callee, thin_vec![a, b], sp)
            }
            OpKind::Prefix => {
                fn_params.push(self.rb.self_param(r::SelfKind::Value(r::Mutability::Not), sp));
                ret = Some(output(self, &mut extra));
                let a = lend(self, selfv, 0);
                self.rb.call(callee, thin_vec![a], sp)
            }
            OpKind::Binary | OpKind::Compound => {
                let rhs = fix(&f.params[1].ty);
                let rty = self.ty(&rhs, TyPos::Other);
                trait_args.push(rty.clone());
                let mutable = kind == OpKind::Compound;
                if mutable && f.params[0].mode != ParamMode::Inout {
                    self.err(f.params[0].span, format!("the left operand of `{op}` must be `inout`"));
                }
                fn_params.push(self.rb.self_param(if mutable { r::SelfKind::Region(None, r::Mutability::Mut) } else { r::SelfKind::Value(r::Mutability::Not) }, sp));
                fn_params.push(self.rb.param(self.rb.pat_ident("__rhs", false, sp), rty, sp));
                if !mutable {
                    ret = Some(output(self, &mut extra));
                }
                let a = if mutable { selfv } else { lend(self, selfv, 0) };
                let b = lend(self, rhsv, 1);
                self.rb.call(callee, thin_vec![a, b], sp)
            }
            OpKind::Eq | OpKind::Lt => {
                let rhs = fix(&f.params[1].ty);
                let rty = self.ty(&rhs, TyPos::Other);
                trait_args.push(rty.clone());
                fn_params.push(self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), sp));
                fn_params.push(self.rb.param(self.rb.pat_ident("__rhs", false, sp), self.rb.ty_ref(false, rty, sp), sp));
                let operand = |this: &mut Self, e: Box<r::Expr>, i: usize| if borrowed(i) { e } else { clone(this, e) };
                let a = operand(self, selfv, 0);
                let b = operand(self, rhsv, 1);
                if kind == OpKind::Eq {
                    ret = Some(self.rb.ty_name("bool", sp));
                    self.rb.call(callee, thin_vec![a, b], sp)
                } else {
                    // `<` alone gives the order: Less if a < b, Greater if b < a, else Equal
                    let ord = |this: &mut Self, v: &str| {
                        let o = this.rb.expr_global(&["std", "cmp", "Ordering", v], sp);
                        this.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![o], sp)
                    };
                    let lt_ab = self.rb.call(callee.clone(), thin_vec![a, b], sp);
                    let (rv, sv) = (self.rb.expr_ident("__rhs", sp), self.rb.expr_ident("self", sp));
                    let (b2, a2) = (operand(self, rv, 0), operand(self, sv, 1));
                    let lt_ba = self.rb.call(callee, thin_vec![b2, a2], sp);
                    let less = ord(self, "Less");
                    let greater = ord(self, "Greater");
                    let equal = ord(self, "Equal");
                    let inner = self.rb.if_(lt_ba, self.rb.block_of_expr(greater), Some(self.rb.block_expr(self.rb.block_of_expr(equal), None)), sp);
                    let ordering = self.rb.ty_global_generic(&["std", "cmp", "Ordering"], ThinVec::new(), sp);
                    ret = Some(self.rb.ty_global_generic(&["std", "option", "Option"], thin_vec![ordering], sp));
                    self.rb.if_(lt_ab, self.rb.block_of_expr(less), Some(self.rb.block_expr(self.rb.block_of_expr(inner), None)), sp)
                }
            }
        };
        let method = if class_op && kind == OpKind::Lt { "lt" } else { method };
        let tf = self.rb.fn_(
            self.rb.ident(method, sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            fn_params,
            ret,
            Some(self.rb.block_of_expr(body)),
            false,
            sp,
        );
        extra.push(self.rb.assoc(r::AssocItemKind::Fn(tf), false, sp));
        let local_trait = class_op.then(|| {
            self.class_op_traits.insert(method.to_string(), kind);
            format!("__TsOp_{method}")
        });
        let trait_path: Vec<&str> = match &local_trait {
            Some(t) => vec!["crate", t.as_str()],
            None => trait_path.to_vec(),
        };
        let mut tpath = if local_trait.is_some() { self.rb.path(&trait_path, sp) } else { self.rb.global_path(&trait_path, sp) };
        if !trait_args.is_empty() {
            let last = tpath.segments.len() - 1;
            tpath.segments[last] = self.rb.segment(trait_path[trait_path.len() - 1], sp, Some(trait_args));
        }
        items.push(self.rb.impl_(impl_generics, Some(tpath), self_ty, extra, sp));
    }

    // ───────────────────────────────────────────────── initializers

    /// `init(x: Int) { self.x = x }` → `fn init__x(x: i64) -> Self { let mut __self_x; …; Self { x: __self_x } }`
    fn init(&mut self, m: &Item, init: &InitDecl) -> Option<Box<r::Fn>> {
        let sp = self.sp(m.span);
        let Some(self_name) = self.self_type_name() else {
            self.err(init.kw_span, "`init` outside a type");
            return None;
        };
        // an enum's init, or a struct init that delegates (`self.init(…)`, `self = v`), builds
        // `self` as one value (#133)
        let value_style = self.ix.enums.contains_key(&self_name) || init.body.as_ref().is_some_and(init_assigns_self);
        let info = match self.ix.structs.get(&self_name).cloned() {
            _ if value_style => crate::index::StructInfo::default(),
            Some(info) => info,
            None => {
                self.err(init.kw_span, "initializers are only supported on structs and enums");
                return None;
            }
        };
        let name = crate::index::init_mangled(init);
        self.push_generics(&init.generics);
        let generics = self.generics(&init.generics, vec![]);
        let mut params = ThinVec::new();
        let deref_names = self.lower_params(&init.params, &mut params);
        let throws = init.effects.throws.is_some();
        let self_ty = self.rb.ty_name("Self", sp);
        let ret = if init.failable {
            self.rb.ty_global_generic(&["std", "option", "Option"], thin_vec![self_ty], sp)
        } else {
            self_ty
        };
        let ret = if throws { self.result_ty(ret, &init.effects, sp) } else { ret };
        let body = init.body.as_ref()?;
        let fields: Vec<String> = info.fields.iter().map(|(n, _)| n.clone()).collect();
        // an `@escaping` closure parameter the body names more than once (`self.f = f`, then
        // `f(x)`) is shared (`Rc<dyn Fn>`) from the start, as a function's is, so storing it
        // keeps it usable
        let dump = format!("{body:?}");
        let shared: Vec<(String, usize, bool)> = init
            .params
            .iter()
            .filter(|p| p.escaping && p.mode == ParamMode::Owned)
            .filter_map(|p| match self.norm_ty(&p.ty).kind {
                TypeKind::Function { params, effects, .. } if params.len() <= 6 => Some((p.name.as_ref()?.name.clone(), params.len(), effects.is_async)),
                _ => None,
            })
            .filter(|(n, _, is_async)| dump.matches(&format!("Ident(Ident {{ name: {n:?}, span")).count() >= 2 || (*is_async && used_as_value(body, n)))
            .collect();
        let mut fn_params = self.fn_param_names(&init.params);
        fn_params.retain(|n| !shared.iter().any(|(s, _, _)| s == n));
        self.fns.push(FnCtx {
            throws,
            deref_names,
            locals: init.params.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect(),
            vars: self.param_env(&init.params),
            init: Some(InitCtx { fields: fields.clone(), failable: init.failable, throws }),
            borrow_params: borrow_param_names(&init.params),
            fn_params,
            shared_async_fns: shared.iter().filter(|s| s.2).map(|s| s.0.clone()).collect(),
            shared_fns: shared.iter().map(|s| s.0.clone()).collect(),
            init_value: value_style.then(|| "__self_value".to_string()),
            is_async: init.effects.is_async,
            ..Default::default()
        });
        let bsp = self.sp(body.span);
        let mut stmts = ThinVec::new();
        for (n, arity, is_async) in &shared {
            let lsp = bsp.shrink_to_lo();
            let send = if self.sendable_fn_param(&init.params, n) { "send" } else { "shared" };
            let helper = if *is_async { format!("ts_{send}_async_fn{arity}") } else { format!("ts_{send}_fn{arity}") };
            let v = self.rb.call_global(&["rustyswift_rt", &helper], thin_vec![self.rb.expr_ident(n, lsp)], lsp);
            stmts.push(self.rb.local(self.rb.pat_ident(n, false, lsp), None, Some(v), None, lsp));
        }
        if value_style {
            // `let mut __self_value: Self;`, assigned by `self.init(…)` / `self = v`
            let lsp = bsp.shrink_to_lo();
            let pat = self.rb.pat_ident("__self_value", true, lsp);
            stmts.push(self.rb.local(pat, Some(self.rb.ty_name("Self", lsp)), None, None, lsp));
        }
        // declare field locals
        for (fname, fty) in &info.fields {
            let lsp = bsp.shrink_to_lo();
            let fty = if self.ext_subst.is_empty() { fty.clone() } else { fty.as_ref().map(|t| super::tyenv::subst(t, &self.ext_subst, None)) };
            let ty = fty.as_ref().map(|t| self.ty(t, TyPos::Other));
            let def = info.field_defaults.get(fname).map(|e| self.expr_expect(e, fty.as_ref()));
            let pat = self.rb.pat_ident(&format!("__self_{fname}"), true, lsp);
            stmts.push(self.rb.local(pat, ty, def, None, lsp));
        }
        // phase 2: from the first statement that uses `self` other than by its stored
        // properties (`setup()`, `self.total`, `print(self)`) every property is set, so `self`
        // is built there (`let mut __self_value = Self { … }`) and used as a value after
        let k = if value_style { body.stmts.len() } else { self.init_phase2_start(&body.stmts, &fields) };
        self.stmts_into(&body.stmts[..k], &mut stmts);
        if k < body.stmts.len() {
            let ssp = self.sp(body.stmts[k].span).shrink_to_lo();
            let mut lit_fields: Vec<_> = fields.iter().map(|f| (self.rb.ident(f, ssp), self.rb.expr_ident(&format!("__self_{f}"), ssp))).collect();
            if let Some(f) = self.phantom_field(&self_name, ssp) {
                lit_fields.push(f);
            }
            let lit = self.rb.struct_lit(self.rb.path(&["Self"], ssp), lit_fields, ssp);
            let pat = self.rb.pat_ident("__self_value", true, ssp);
            stmts.push(self.rb.local(pat, Some(self.rb.ty_name("Self", ssp)), Some(lit), None, ssp));
            let f = self.fcx();
            f.init_value = Some("__self_value".to_string());
            if let Some(i) = &mut f.init {
                i.fields.clear();
            }
            self.stmts_into(&body.stmts[k..], &mut stmts);
        }
        let end = self.init_result(bsp.shrink_to_hi());
        stmts.push(self.rb.tail(end));
        self.fns.pop();
        self.generic_names.pop();
        let block = self.rb.block(stmts, bsp);
        let id = self.rb.ident(&name, self.sp(init.kw_span));
        Some(self.rb.fn_(id, generics, params, Some(ret), Some(block), init.effects.is_async, sp))
    }

    /// The index of the first statement of an initializer's body that uses `self` other than
    /// through its stored properties (a method, a computed property, `self` as a value): the
    /// length of the body when none does.
    fn init_phase2_start(&self, stmts: &[Stmt], fields: &[String]) -> usize {
        use crate::index::MemberKind as K;
        // names the body binds (`for row in …`, `let x`, closure parameters) are not members
        // there, whatever the type declares: found in a debug dump of the body
        let dump = format!("{stmts:?}");
        let mut bound: crate::fx::HashSet<&str> = crate::fx::HashSet::default();
        for key in ["Pattern { kind: Ident(Ident { name: \"", "ClosureParam { name: Some(Ident { name: \""] {
            for part in dump.split(key).skip(1) {
                if let Some(end) = part.find('"') {
                    bound.insert(&part[..end]);
                }
            }
        }
        stmts
            .iter()
            .position(|s| {
                let (mut selfs, mut field_refs, mut members) = (0, 0, false);
                super::class::walk_stmt(s, &mut |e| {
                    match &e.kind {
                        ExprKind::SelfValue => selfs += 1,
                        ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) => {
                            if fields.contains(&n.name) {
                                field_refs += 1;
                            }
                        }
                        ExprKind::Ident(id, _) if !bound.contains(id.name.as_str()) && matches!(self.implicit_member_of(id), Some(K::Method | K::Computed)) => members = true,
                        _ => {}
                    }
                    true
                });
                members || selfs > field_refs
            })
            .unwrap_or(stmts.len())
    }

    /// The struct's generic parameters that no stored property mentions, as the type of its
    /// `__phantom` field (`PhantomData<fn() -> (T, …)>`); `None` when every one is used.
    pub fn phantom_ty(&mut self, name: &str, sp: rustc_span::Span) -> Option<Box<r::Ty>> {
        let info = self.ix.structs.get(name)?;
        let unused: Vec<String> = info
            .generic_params
            .iter()
            .filter(|p| !info.fields.iter().any(|(_, t)| t.as_ref().is_some_and(|t| crate::index::mentions_any(t, std::slice::from_ref(p)))))
            .cloned()
            .collect();
        if unused.is_empty() {
            return None;
        }
        let tys: ThinVec<_> = unused.iter().map(|p| self.rb.ty_name(p, sp)).collect();
        let tup = self.rb.ty_tuple(tys, sp);
        let f = r::FnDecl { inputs: ThinVec::new(), output: r::FnRetTy::Ty(tup) };
        let fnp = self.rb.ty(r::TyKind::FnPtr(Box::new(r::FnPtrTy { safety: r::Safety::Default, ext: r::Extern::None, generic_params: ThinVec::new(), decl: Box::new(f), decl_span: sp })), sp);
        Some(self.rb.ty_global_generic(&["std", "marker", "PhantomData"], thin_vec![fnp], sp))
    }

    /// `__phantom: PhantomData` for a struct literal of a type that has the marker field.
    pub fn phantom_field(&mut self, name: &str, sp: rustc_span::Span) -> Option<(rustc_span::Ident, Box<r::Expr>)> {
        let info = self.ix.structs.get(name)?;
        let any_unused = info.generic_params.iter().any(|p| !info.fields.iter().any(|(_, t)| t.as_ref().is_some_and(|t| crate::index::mentions_any(t, std::slice::from_ref(p)))));
        any_unused.then(|| (self.rb.ident("__phantom", sp), self.rb.expr_path(self.rb.global_path(&["std", "marker", "PhantomData"], sp))))
    }

    /// `Self { f: __self_f, … }` wrapped in Some/Ok as the init requires.
    pub fn init_result(&mut self, sp: rustc_span::Span) -> Box<r::Expr> {
        let ctx = self.fcx().init.clone().expect("init context");
        let mut fields: Vec<_> = ctx
            .fields
            .iter()
            .map(|f| (self.rb.ident(f, sp), self.rb.expr_ident(&format!("__self_{f}"), sp)))
            .collect();
        if let Some(n) = self.self_type_name()
            && let Some(f) = self.phantom_field(&n, sp)
        {
            fields.push(f);
        }
        let mut e = match self.fcx().init_value.clone() {
            Some(v) => self.rb.expr_ident(&v, sp),
            None => self.rb.struct_lit(self.rb.path(&["Self"], sp), fields, sp),
        };
        if ctx.failable {
            e = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![e], sp);
        }
        if ctx.throws {
            e = self.ok(e);
        }
        e
    }

    // ───────────────────────────────────────────────── enum extras

    fn raw_value_members(&mut self, e: &EnumDecl, raw: &Type, out: &mut ThinVec<Box<r::AssocItem>>) {
        let sp = self.sp(raw.span);
        let raw_name = type_head_name(raw).unwrap_or_default();
        let is_string = raw_name == "String";
        let is_char = raw_name == "Character";
        let mut next_int: i128 = 0;
        let mut values: Vec<(Ident, Box<r::Expr>, Box<r::Pat>)> = vec![];
        // `Character` raw values (`case on = "1"`): a `Character` is not a Rust primitive and has
        // no literal patterns, so `init(rawValue:)` matches with `ts_matches` guards
        let mut char_guards: Vec<Box<r::Expr>> = vec![];
        for c in &e.cases {
            if c.payload.is_some() {
                self.err(c.span, "enums with raw values cannot have associated values");
                return;
            }
            let csp = self.sp(c.span);
            let (val, pat): (Box<r::Expr>, Box<r::Pat>) = match &c.raw_value {
                Some(v) if is_char => {
                    let Some(text) = self.str_literal_text(v) else {
                        self.err(v.span, "a `Character` raw value must be a string literal");
                        return;
                    };
                    let val = self.character_value(&text, v.span, csp);
                    let lit = self.rb.str_lit(&text, csp);
                    let pr = self.rb.addr_of(false, lit, csp);
                    let rr = self.rb.addr_of(false, self.rb.expr_ident("__raw", csp), csp);
                    char_guards.push(self.rb.call_global(&["rustyswift_rt", "ts_matches"], thin_vec![pr, rr], csp));
                    (val, self.rb.pat_ident("__raw", false, csp))
                }
                None if is_char => {
                    self.err(c.span, "a `Character` raw value must be given explicitly");
                    return;
                }
                Some(v) => {
                    if let ExprKind::Int(t) = &v.kind
                        && let Ok(n) = t.parse::<i128>()
                    {
                        next_int = n + 1;
                    }
                    let lit = self.expr_raw_literal(v);
                    let pat_lit = if is_string { self.str_literal_text(v).map(|s| self.rb.str_lit(&s, csp)) } else { None };
                    let pat_e = match pat_lit {
                        Some(p) => p,
                        None => self.expr_raw_literal(v),
                    };
                    let pat = self.rb.pat_expr(pat_e);
                    let val = if is_string { self.to_string_call(lit, csp) } else { lit };
                    (val, pat)
                }
                None if is_string => {
                    let lit = self.rb.str_lit(&c.name.name, csp);
                    (self.to_string_call(lit.clone(), csp), self.rb.pat_expr(lit))
                }
                None => {
                    let n = next_int;
                    next_int += 1;
                    (self.rb.int(&n.to_string(), None, csp), self.rb.pat_expr(self.rb.int(&n.to_string(), None, csp)))
                }
            };
            values.push((c.name.clone(), val, pat));
        }
        let raw_ty = self.ty(raw, TyPos::Other);
        // fn rawValue(&self) -> R { match self { Self::a => v, … } }
        let arms: ThinVec<_> = values
            .iter()
            .map(|(n, v, _)| {
                let p = self.rb.pat_path(self.rb.path(&["Self", &n.name], sp));
                self.rb.arm(p, None, v.clone(), sp)
            })
            .collect();
        let m = self.rb.match_(self.rb.expr_ident("self", sp), arms, sp);
        let f = self.rb.fn_(
            self.rb.ident("rawValue", sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            thin_vec![self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), sp)],
            Some(raw_ty.clone()),
            Some(self.rb.block_of_expr(m)),
            false,
            sp,
        );
        out.push(self.rb.assoc(r::AssocItemKind::Fn(f), true, sp));
        // fn init__rawValue(rawValue: R) -> Option<Self>
        let mut arms: ThinVec<_> = values
            .iter()
            .enumerate()
            .map(|(i, (n, _, p))| {
                let v = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![self.rb.expr_path(self.rb.path(&["Self", &n.name], sp))], sp);
                self.rb.arm(p.clone(), char_guards.get(i).cloned(), v, sp)
            })
            .collect();
        arms.push(self.rb.arm(self.rb.pat_wild(sp), None, self.rb.expr_global(&["std", "option", "Option", "None"], sp), sp));
        let subject = if is_string {
            self.rb.method(self.rb.expr_ident("rawValue", sp), "as_str", sp, ThinVec::new(), sp)
        } else {
            self.rb.expr_ident("rawValue", sp)
        };
        let m = self.rb.match_(subject, arms, sp);
        let opt = self.rb.ty_global_generic(&["std", "option", "Option"], thin_vec![self.rb.ty_name("Self", sp)], sp);
        let f = self.rb.fn_(
            self.rb.ident("init__rawValue", sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            thin_vec![self.rb.param(self.rb.pat_ident("rawValue", false, sp), raw_ty, sp)],
            Some(opt),
            Some(self.rb.block_of_expr(m)),
            false,
            sp,
        );
        out.push(self.rb.assoc(r::AssocItemKind::Fn(f), true, sp));
    }

    fn all_cases_member(&mut self, e: &EnumDecl, out: &mut ThinVec<Box<r::AssocItem>>) {
        let sp = self.sp(e.name.span);
        if e.cases.iter().any(|c| c.payload.is_some()) {
            self.err(e.name.span, "`CaseIterable` requires cases without associated values");
            return;
        }
        let elems: ThinVec<_> = e.cases.iter().map(|c| self.rb.expr_path(self.rb.path(&["Self", &c.name.name], sp))).collect();
        let arr = self.rb.array(elems, sp);
        let v = self.rb.call_global(&["std", "vec", "Vec", "from"], thin_vec![arr], sp);
        let ret = self.rb.ty_global_generic(&["std", "vec", "Vec"], thin_vec![self.rb.ty_name("Self", sp)], sp);
        let f = self.rb.fn_(
            self.rb.ident("allCases", sp),
            self.rb.generics(ThinVec::new(), ThinVec::new(), sp),
            ThinVec::new(),
            Some(ret),
            Some(self.rb.block_of_expr(v)),
            false,
            sp,
        );
        out.push(self.rb.assoc(r::AssocItemKind::Fn(f), true, sp));
    }

    // ───────────────────────────────────────────────── protocols & extensions

    /// The protocols some class of the program conforms to (`hier_only`: some class of a
    /// hierarchy), directly or through the protocols they refine: one pass over the classes,
    /// instead of one per protocol.
    pub(super) fn class_conformed_protocols(&self, hier_only: bool) -> &HashSet<String> {
        let (all, hier) = self.class_conformed.get_or_init(|| {
            let (mut all, mut hier) = (HashSet::default(), HashSet::default());
            for c in self.ix.classes.keys() {
                let owners = self.ix.owners_for(c);
                if self.in_hierarchy(c) {
                    hier.extend(owners.iter().cloned());
                }
                all.extend(owners);
            }
            (all, hier)
        });
        if hier_only { hier } else { all }
    }

    /// The Rust operator trait a protocol's operator requirement on `Self` alone is: `+ (Self,
    /// Self) -> Self` is `Add<Self, Output = Self>`, prefix `- (Self) -> Self` is
    /// `Neg<Output = Self>`, `+= (inout Self, Self)` is `AddAssign<Self>`, `== / <` are
    /// `PartialEq` / `PartialOrd`.
    fn self_operator_bound(&mut self, m: &Item, f: &FuncDecl, sp: rustc_span::Span) -> Option<r::GenericBound> {
        if !m.mods.is_static || !f.generics.params.is_empty() || f.effects.throws.is_some() || f.effects.is_async {
            return None;
        }
        let (path, _, kind) = operator_trait(&f.name.name, m.mods.is_prefix)?;
        let is_self = |t: &Type| matches!(t.kind, TypeKind::SelfType) || matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Self" && s[0].generic_args.is_empty());
        let ret_self = f.ret.as_ref().is_some_and(is_self);
        let ret_bool = f.ret.as_ref().is_some_and(|t| matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Bool"));
        let owned = |p: &Param| matches!(p.mode, ParamMode::Owned | ParamMode::Borrowing) && is_self(&p.ty);
        // another operand (`Double` in `static func * (lhs: Double, rhs: Self) -> Self`): a plain
        // named type, not `Self`, an associated type or a generic (a supertrait cannot name them)
        let proto = self.self_types.last().cloned().unwrap_or_default();
        let plain = |this: &Self, p: &Param| {
            matches!(p.mode, ParamMode::Owned | ParamMode::Borrowing)
                && matches!(&p.ty.kind, TypeKind::Path(s) if s.len() == 1 && s[0].generic_args.is_empty()
                    && s[0].name.name != "Self"
                    && !this.ix.protocols.get(&proto).is_some_and(|i| i.assoc_types.contains(&s[0].name.name))
                    && !this.is_generic_name(&s[0].name.name)
                    && !this.ix.protocols.contains_key(&s[0].name.name))
        };
        // which operand is the other type: `(Self, X)` is Rust's `Mul<X>`; `(X, Self)` is the
        // runtime's `TsLMul<X>` (`op_lhs.rs`), for the arithmetic operators
        let mut other: Option<(usize, Type)> = None;
        let ok = match (kind, f.params.as_slice()) {
            (OpKind::Binary, [a, b]) if owned(a) && owned(b) => ret_self,
            (OpKind::Binary, [a, b]) if ret_self && owned(a) && plain(self, b) => {
                other = Some((1, b.ty.clone()));
                true
            }
            (OpKind::Binary, [a, b]) if ret_self && plain(self, a) && owned(b) && matches!(f.name.name.as_str(), "+" | "-" | "*" | "/" | "%") => {
                other = Some((0, a.ty.clone()));
                true
            }
            (OpKind::Prefix, [a]) => owned(a) && ret_self,
            (OpKind::Compound, [a, b]) => matches!(a.mode, ParamMode::Inout) && is_self(&a.ty) && owned(b) && f.ret.is_none(),
            (OpKind::Eq | OpKind::Lt, [a, b]) => owned(a) && owned(b) && ret_bool,
            _ => false,
        };
        if !ok {
            return None;
        }
        let other_ty = other.as_ref().map(|(_, t)| self.ty(t, TyPos::Other));
        let me = || self.rb.ty_name("Self", sp);
        let (args, eqs): (ThinVec<Box<r::Ty>>, Vec<(String, Box<r::Ty>)>) = match kind {
            OpKind::Binary => (thin_vec![other_ty.clone().unwrap_or_else(me)], vec![("Output".into(), me())]),
            OpKind::Prefix => (ThinVec::new(), vec![("Output".into(), me())]),
            OpKind::Compound => (thin_vec![me()], vec![]),
            _ => (ThinVec::new(), vec![]),
        };
        let (last, init) = path.split_last()?;
        if let Some((0, _)) = other {
            let name = format!("TsL{last}");
            let mut p = self.rb.global_path(&["rustyswift_rt"], sp);
            p.segments.push(self.rb.segment_with_constraints(&name, sp, args, eqs));
            return Some(self.rb.trait_bound(p, false));
        }
        let mut p = self.rb.global_path(init, sp);
        p.segments.push(self.rb.segment_with_constraints(last, sp, args, eqs));
        Some(self.rb.trait_bound(p, false))
    }

    fn protocol(&mut self, it: &Item, p: &ProtocolDecl, exts: Vec<&Item>) -> ThinVec<Box<r::Item>> {
        let sp = self.sp(it.span);
        self.self_types.push(p.name.name.clone());
        let class_proto = self.ix.class_protocols.contains(&p.name.name);
        let mut bounds = if class_proto { self.class_protocol_bounds(&p.inherits, sp) } else { self.bounds(&p.inherits) };
        // the core's numeric protocols refine the runtime's of the same name, which bring the
        // operators, literals and conversions (#481)
        // (numbers, not class references: no `Rc` forwarding)
        let core_numeric = self.is_core_numeric_decl(&p.name.name);
        // (`Strideable` is the core's alone)
        if core_numeric && p.name.name != "Strideable" {
            bounds.push(self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", &p.name.name], sp), false));
        }
        // requirements a class reference (`Rc<T>`) forwards to its object (class protocols)
        let mut forward: Vec<Box<r::Fn>> = vec![];
        let mut forwardable = !core_numeric;
        let mut generic_req = false;
        // instance requirements of a class-constrained protocol that take or return `Self`
        // (`class_self.rs`), and the first one where `Self` cannot be yet
        let mut class_self: Vec<super::class_self::ClassSelfReq> = vec![];
        let mut class_self_bad: Option<rustyswift_syntax::Span> = None;
        // a class conforms through its reference, which forwards static requirements and
        // initializers too (`self_reqs.rs`)
        let mut class_forwardable = !core_numeric;
        let mut self_reqs = vec![];
        let mut preds = ThinVec::new();
        for req in &p.where_clause {
            self.requirement(req, &mut preds);
        }
        let generics = self.rb.generics(ThinVec::new(), preds, sp);
        // `protocol P<Item>` names a declared associated type
        for a in &p.primary {
            let declared = self.ix.owners_for(&p.name.name).iter().any(|o| self.ix.protocols.get(o).is_some_and(|pi| pi.assoc_types.contains(&a.name)));
            if !declared {
                self.err(a.span, format!("an associated type named '{}' must be declared in the protocol '{}' or a protocol it inherits", a.name, p.name.name));
            }
        }
        // default implementations from protocol extensions, keyed by member key
        let mut defaults: HashMap<String, &Item> = HashMap::default();
        let mut extra: Vec<(&Item, &Vec<_>)> = vec![];
        // members shadowing a parent protocol's member of the same name (#121, #198)
        let mut shadowing: Vec<&Item> = vec![];
        for x in &exts {
            if let ItemKind::Extension(x) = &x.kind {
                if !x.inherits.is_empty() {
                    self.err(x.ty.span, "protocol extensions with conformances are not supported yet");
                }
                for m in &x.members {
                    match member_key(m) {
                        Some(k) if p.members.iter().any(|pm| member_key(pm).as_deref() == Some(&k)) => {
                            if !x.where_clause.is_empty() {
                                self.err(m.span, "a conditional default for a protocol requirement is not supported yet");
                            }
                            defaults.insert(k, m);
                        }
                        // a more specific default for a parent's requirement: goes into the parent's
                        // impls (#121)
                        Some(k) if x.where_clause.is_empty() && self.ix.shadows_requirement(&p.name.name, &k) => {}
                        Some(k) if x.where_clause.is_empty() && self.ix.shadowed_by_ext(&p.name.name, &k).is_some() => shadowing.push(m),
                        _ => extra.push((m, &x.where_clause)),
                    }
                }
            }
        }
        let mut items = ThinVec::new();
        // (`Sized` added for the operator supertraits)
        let mut op_sized = false;
        let mut subscript_bounds = ThinVec::new();
        let mut existential_subs = vec![];
        for m in &p.members {
            let msp = self.sp(m.span);
            match &m.kind {
                ItemKind::AssociatedType(a) => {
                    // (`Rc<C>` conforms with the object's: `type A = <__T as P>::A;`)
                    let mut b = self.bounds(&a.bounds);
                    // implicitly `Copyable` and never borrowing, like a generic parameter:
                    // `Clone + 'static` (#305)
                    let clone = self.rb.global_path(&["std", "clone", "Clone"], msp);
                    b.push(self.rb.trait_bound(clone, false));
                    b.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, msp) }));
                    let d = a.default.as_ref().map(|t| self.ty(t, TyPos::Other));
                    let id = self.ident(&a.name);
                    items.push(self.rb.assoc_type(id, b, d, msp));
                }
                ItemKind::Var(v) if v.getter.is_none() => {
                    // property requirement `var x: T { get }` → `fn x(&self) -> T;`
                    let (PatternKind::Ident(id), Some(ty)) = (&v.pattern.kind, &v.ty) else {
                        self.err(m.span, "a property requirement needs a name and a type");
                        continue;
                    };
                    let body = match member_key(m).and_then(|k| defaults.get(&k).copied()) {
                        Some(d) => match &d.kind {
                            ItemKind::Var(dv) => dv.getter.clone(),
                            _ => None,
                        },
                        None => None,
                    };
                    let f = FuncDecl {
                        name: id.clone(),
                        generics: Generics::default(),
                        params: vec![],
                        effects: Effects::default(),
                        ret: Some(ty.clone()),
                        body,
                    };
                    let self_shape = (class_proto && !m.mods.is_static && super::mentions_self_value(ty)).then(|| super::class_self::self_shape(ty));
                    if matches!(self_shape, Some(None)) {
                        class_self_bad.get_or_insert(id.span);
                    }
                    if let Some(mut func) = self.func(m, &f, FnKind::TraitItem) {
                        if m.mods.is_static {
                            forwardable = false;
                        }
                        if let Some(Some(shape)) = self_shape.clone() {
                            let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], msp), false);
                            func.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", msp), thin_vec![sized], msp));
                            func.generics.where_clause.has_where_token = true;
                            class_self.push(super::class_self::ClassSelfReq { name: func.ident.name.to_string(), params: vec![], ret: shape, decl: func.clone(), span: id.span, has_default: false });
                        }
                        forward.push(func.clone());
                        items.push(self.rb.assoc(r::AssocItemKind::Fn(func), false, msp));
                    }
                    // `{ get set }` → also `fn ts_set_x(&mut self, newValue: T);`
                    if v.settable && !m.mods.is_static {
                        let mut sm = m.clone();
                        sm.mods.is_mutating = true;
                        // a protocol extension's setter is the default
                        let default_set = match member_key(m).and_then(|k| defaults.get(&k).copied()).map(|d| &d.kind) {
                            Some(ItemKind::Var(dv)) => dv.setter.clone(),
                            _ => None,
                        };
                        let pname = default_set.as_ref().and_then(|a| a.param.clone()).unwrap_or(Ident { name: "newValue".into(), span: id.span });
                        let f = FuncDecl {
                            name: Ident { name: format!("ts_set_{}", id.name), span: id.span },
                            generics: Generics::default(),
                            params: vec![Param { label: None, name: Some(pname), mode: ParamMode::Owned, ty: ty.clone(), default: None, variadic: false, escaping: false, autoclosure: false, builder: None, isolated: false, sending: false, span: id.span }],
                            effects: Effects::default(),
                            ret: None,
                            body: default_set.map(|a| a.body),
                        };
                        let sized_self = |l: &Self, func: &mut Box<r::Fn>| {
                            let sized = l.rb.trait_bound(l.rb.global_path(&["std", "marker", "Sized"], msp), false);
                            func.generics.where_clause.predicates.push(l.rb.where_bound(l.rb.ty_name("Self", msp), thin_vec![sized], msp));
                            func.generics.where_clause.has_where_token = true;
                        };
                        if let Some(mut func) = self.func(&sm, &f, FnKind::TraitItem) {
                            // (a `Self` property: its setters are `where Self: Sized`, and the
                            // reference's go through the object's hidden `__ts_self___ts_set_ref_x`)
                            if matches!(self_shape, Some(Some(_))) {
                                sized_self(self, &mut func);
                            }
                            forward.push(func.clone());
                            items.push(self.rb.assoc(r::AssocItemKind::Fn(func), false, msp));
                        }
                        // a class's setter writes through its cells (`&self`): the object's impl
                        // overrides the hidden `__ts_set_ref_x`, which `Rc<C>` forwards to
                        let mut rm = m.clone();
                        rm.mods.is_mutating = false;
                        let fatal = Expr { kind: ExprKind::Call(Box::new(Expr { kind: ExprKind::Ident(Ident { name: "fatalError".into(), span: id.span }, vec![]), span: id.span }), vec![]), span: id.span };
                        let rf = FuncDecl { name: Ident { name: format!("__ts_set_ref_{}", id.name), span: id.span }, body: Some(Block { stmts: vec![Stmt { kind: StmtKind::Expr(fatal), span: id.span }], span: id.span }), ..f };
                        if let Some(mut func) = self.func(&rm, &rf, FnKind::TraitItem) {
                            if let Some(Some(shape)) = &self_shape {
                                sized_self(self, &mut func);
                                let mut decl = func.clone();
                                decl.body = None;
                                let pn = rf.params[0].name.as_ref().map_or("newValue".to_string(), |n| n.name.clone());
                                class_self.push(super::class_self::ClassSelfReq {
                                    name: func.ident.name.to_string(),
                                    params: vec![(pn, shape.clone())],
                                    ret: super::class_self::SelfShape::No,
                                    decl,
                                    span: id.span,
                                    has_default: false,
                                });
                            }
                            forward.push(func.clone());
                            items.push(self.rb.assoc(r::AssocItemKind::Fn(func), false, msp));
                        }
                    }
                }
                // `static func + (lhs: Self, rhs: Self) -> Self`: Rust's operator trait, as a
                // supertrait, which the conformers' own operators (and the numbers) implement
                ItemKind::Func(f) if f.body.is_none() && member_key(m).is_none_or(|k| !defaults.contains_key(&k)) && let Some(b) = self.self_operator_bound(m, f, msp) => {
                    if !op_sized {
                        op_sized = true;
                        bounds.push(self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], msp), false));
                        // (and copyable, as every value Swift's operators take is: a default
                        // implementation copies `Self` values, `xs.reduce(.zero, +)`)
                        bounds.push(self.rb.trait_bound(self.rb.global_path(&["std", "clone", "Clone"], msp), false));
                        bounds.push(r::GenericBound::Outlives(r::Lifetime { id: r::DUMMY_NODE_ID, ident: rustc_span::Ident::new(rustc_span::kw::StaticLifetime, msp) }));
                    }
                    bounds.push(b);
                    forwardable = false;
                    class_forwardable = false;
                }
                ItemKind::Func(f) => {
                    let mut f = f.clone();
                    if f.body.is_none()
                        && let Some(d) = member_key(m).and_then(|k| defaults.get(&k).copied())
                        && let ItemKind::Func(df) = &d.kind
                    {
                        f.body = df.body.clone();
                    }
                    if let Some(mut func) = self.func(m, &f, FnKind::TraitItem) {
                        // a static default that takes or returns `Self` by value
                        // (`Strideable._step`'s `-> Self?`): `where Self: Sized`, which the trait
                        // does not require, and which a conforming type meets
                        // An instance requirement that takes or returns `Self` (`func scaled(by:) ->
                        // Self`) is left out of `dyn P` the same way, so `any P` still exists, as
                        // in Swift (the member is then not called on an existential)
                        let sig = || f.params.iter().map(|p| &p.ty).chain(&f.ret);
                        if class_proto && !m.mods.is_static && sig().any(super::mentions_self_value) {
                            let params: Option<Vec<super::class_self::SelfShape>> = f.params.iter().map(|q| super::class_self::self_shape(&q.ty)).collect();
                            let ret = f.ret.as_ref().map_or(Some(super::class_self::SelfShape::No), super::class_self::self_shape);
                            let names: Vec<String> = func.sig.decl.inputs.iter().filter(|q| !q.is_self()).filter_map(|q| match &q.pat.kind {
                                r::PatKind::Ident(_, id, _) => Some(id.name.to_string()),
                                _ => None,
                            }).collect();
                            match (params, ret) {
                                (Some(ps), Some(ret)) if names.len() == ps.len() => {
                                    // (a `throws` one returns a `Result`)
                                    let ret = if f.effects.throws.is_some() && ret.has_self() { super::class_self::SelfShape::Result(Box::new(ret)) } else { ret };
                                    class_self.push(super::class_self::ClassSelfReq { name: func.ident.name.to_string(), params: names.into_iter().zip(ps).collect(), ret, decl: func.clone(), span: f.name.span, has_default: false });
                                }
                                _ => {
                                    class_self_bad.get_or_insert(f.name.span);
                                }
                            }
                        }
                        if (m.mods.is_static && f.body.is_some() && sig().any(super::mentions_self)) || (!m.mods.is_static && sig().any(super::mentions_self_value)) {
                            let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], msp), false);
                            let pred = self.rb.where_bound(self.rb.ty_name("Self", msp), thin_vec![sized], msp);
                            func.generics.where_clause.predicates.push(pred);
                            func.generics.where_clause.has_where_token = true;
                        }
                        if let Some(q) = class_self.last_mut()
                            && q.name == func.ident.name.as_str()
                        {
                            q.decl = func.clone();
                        }
                        if m.mods.is_static {
                            forwardable = false;
                        }
                        // a generic requirement forwards to a class's object, but makes no
                        // existential (`Rc<dyn P>`, `any P`)
                        if !f.generics.params.is_empty() {
                            generic_req = true;
                        }
                        // a result with `Self`: a class's object has no witness of its own
                        // (`self_reqs.rs`)
                        if !class_proto && f.generics.params.is_empty() && f.ret.as_ref().is_some_and(super::mentions_self_value) && !f.params.iter().any(|q| super::mentions_self(&q.ty)) {
                            self_reqs.push(super::self_reqs::SelfReq {
                                name: func.ident.name.to_string(),
                                is_static: m.mods.is_static,
                                is_init: false,
                                plain_self: f.ret.as_ref().is_some_and(|t| matches!(t.kind, TypeKind::SelfType)),
                                optional: f.ret.as_ref().is_some_and(|t| matches!(&t.kind, TypeKind::Optional(w) if matches!(w.kind, TypeKind::SelfType))),
                                any_ok: !m.mods.is_static && f.effects.throws.is_none() && !f.effects.is_async && f.ret.as_ref().is_some_and(|t| matches!(&t.kind, TypeKind::SelfType) || matches!(&t.kind, TypeKind::Optional(w) if matches!(w.kind, TypeKind::SelfType))),
                                decl: func.clone(),
                                span: f.name.span,
                            });
                        }
                        forward.push(func.clone());
                        items.push(self.rb.assoc(r::AssocItemKind::Fn(func), false, msp));
                    }
                }
                ItemKind::Init(i) => {
                    forwardable = false;
                    let mut params = ThinVec::new();
                    self.lower_params(&i.params, &mut params);
                    strip_param_mut(&mut params);
                    let self_ty = self.rb.ty_name("Self", msp);
                    let ret = if i.failable { self.rb.ty_global_generic(&["std", "option", "Option"], thin_vec![self_ty], msp) } else { self_ty };
                    // a throwing or `async` requirement has its witnesses' signature:
                    // `Result<Self, E>`, `async fn`
                    let ret = if i.effects.throws.is_some() { self.result_ty(ret, &i.effects, msp) } else { ret };
                    let id = self.rb.ident(&crate::index::init_mangled(i), self.sp(i.kw_span));
                    let g = self.rb.generics(ThinVec::new(), ThinVec::new(), msp);
                    let mut f = self.rb.fn_(id, g, params, Some(ret), None, i.effects.is_async, msp);
                    // (`Option<Self>`, `Result<Self, E>` and a future of `Self` need a sized `Self`)
                    if i.failable || i.effects.throws.is_some() || i.effects.is_async {
                        let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], msp), false);
                        f.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", msp), thin_vec![sized], msp));
                        f.generics.where_clause.has_where_token = true;
                    }
                    if !class_proto && i.generics.params.is_empty() && !i.params.iter().any(|q| super::mentions_self(&q.ty)) {
                        self_reqs.push(super::self_reqs::SelfReq {
                            name: f.ident.name.to_string(),
                            is_static: true,
                            is_init: true,
                            plain_self: !i.failable,
                            optional: i.failable,
                            any_ok: false,
                            decl: f.clone(),
                            span: i.kw_span,
                        });
                    }
                    forward.push(f.clone());
                    items.push(self.rb.assoc(r::AssocItemKind::Fn(f), false, msp));
                }
                // `subscript(i: Int) -> Cell { get set }` → supertraits
                // `SubscriptGet<i64, Value = Self::Cell>` (+ `SubscriptSet<i64, Self::Cell>`), which
                // every conformer's own subscript implements (#206)
                ItemKind::Subscript(s) if s.getter.is_none() && s.setter.is_none() => {
                    if !s.generics.params.is_empty() {
                        self.err(s.kw_span, "a protocol cannot require a generic subscript yet");
                        continue;
                    }
                    forwardable = false;
                    class_forwardable = false;
                    // (the protocol's associated types as `<Self as P>::Value`: a supertrait bound
                    // that names `Self::Value` asks rustc for the supertraits it is computing, and
                    // `SubscriptGet` has a `Value` of its own)
                    let tys: ThinVec<Box<r::Ty>> = s.params.iter().map(|p| self.ty(&p.ty, TyPos::Other)).collect();
                    let idx = if tys.len() == 1 { tys[0].clone() } else { self.rb.ty_tuple(tys, msp) };
                    let mut idx = idx;
                    let mut ret = self.ty(&s.ret, TyPos::Other);
                    // (each by the protocol declaring it: an inherited one is `<Self as Parent>::Element`)
                    let mut declaring: Vec<(String, String)> = vec![];
                    for o in self.ix.owners_for(&p.name.name) {
                        for a in self.ix.protocols.get(&o).map(|i| i.assoc_types.iter().cloned().collect::<Vec<_>>()).unwrap_or_default() {
                            if !declaring.iter().any(|(n, _)| *n == a) {
                                declaring.push((a, o.clone()));
                            }
                        }
                    }
                    let mut qualify = SelfAssocQualifier { declaring, span: msp, rb: &self.rb };
                    r::mut_visit::MutVisitor::visit_ty(&mut qualify, &mut idx);
                    r::mut_visit::MutVisitor::visit_ty(&mut qualify, &mut ret);
                    let mut get = self.rb.global_path(&["rustyswift_rt", "SubscriptGet"], msp);
                    let last = get.segments.len() - 1;
                    let value = r::AngleBracketedArg::Constraint(r::AssocItemConstraint {
                        id: r::DUMMY_NODE_ID,
                        ident: self.rb.ident("Value", msp),
                        gen_args: None,
                        kind: r::AssocItemConstraintKind::Equality { term: r::Term::Ty(ret.clone()) },
                        span: msp,
                    });
                    get.segments[last].args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
                        span: msp,
                        args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(idx.clone())), value],
                    })));
                    subscript_bounds.push(self.rb.trait_bound(get, false));
                    existential_subs.push((idx.clone(), ret.clone(), s.settable_requirement, msp));
                    if s.settable_requirement {
                        let mut set = self.rb.global_path(&["rustyswift_rt", "SubscriptSet"], msp);
                        let last = set.segments.len() - 1;
                        set.segments[last] = self.rb.segment("SubscriptSet", msp, Some(thin_vec![idx, ret]));
                        subscript_bounds.push(self.rb.trait_bound(set, false));
                    }
                }
                ItemKind::Subscript(_) => self.err(m.span, "a subscript requirement cannot have a body; write `{ get }` or `{ get set }`"),
                _ => self.err(m.span, "this declaration is not allowed in a protocol"),
            }
        }
        // a member shadowing the parent protocol's gets its own name (`ts_ext__Pet__intro`), so
        // both can be called; a call picks one by the receiver's static type (#198)
        for m in shadowing {
            let mut m = m.clone();
            match &mut m.kind {
                ItemKind::Func(f) => f.name.name = ext_member_name(&p.name.name, &f.name.name),
                ItemKind::Var(v) => {
                    if let PatternKind::Ident(id) = &mut v.pattern.kind {
                        id.name = ext_member_name(&p.name.name, &id.name);
                    }
                }
                _ => {}
            }
            self.member_into(&m, &mut items, FnKind::TraitItem, false);
        }
        for (m, wc) in extra {
            // `extension Container where Item: Comparable { func smallest() … }`: a default
            // method whose own where-clause carries the extension's predicates
            let mut lowered = ThinVec::new();
            let saved_assoc = std::mem::replace(
                &mut self.assoc_bounds,
                wc.iter()
                    .filter_map(|r| match r {
                        Requirement::Conforms(t, ps) => {
                            let name = match &t.kind {
                                TypeKind::Path(segs) if segs.len() == 1 => segs[0].name.name.clone(),
                                TypeKind::Path(segs) if segs.len() == 2 && segs[0].name.name == "Self" => segs[1].name.name.clone(),
                                _ => return None,
                            };
                            Some((name, ps.iter().filter_map(crate::index::type_head_name).collect()))
                        }
                        _ => None,
                    })
                    .collect(),
            );
            self.member_into(m, &mut lowered, FnKind::TraitItem, false);
            self.assoc_bounds = saved_assoc;
            // (`func allEqual(to other: Self)`: a `Self` by value needs `Self: Sized`)
            for a in lowered.iter_mut() {
                if let r::AssocItemKind::Fn(f) = &mut a.kind
                    && f.sig.decl.has_self()
                    && f.sig.decl.inputs.iter().skip(1).any(|p| matches!(&p.ty.kind, r::TyKind::Path(None, path) if path.segments.len() == 1 && path.segments[0].ident.name.as_str() == "Self"))
                {
                    let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], f.sig.span), false);
                    f.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", f.sig.span), thin_vec![sized], f.sig.span));
                    f.generics.where_clause.has_where_token = true;
                }
            }
            if !wc.is_empty() {
                let mut preds = ThinVec::new();
                for req in wc.iter() {
                    self.requirement(req, &mut preds);
                }
                for a in lowered.iter_mut() {
                    if let r::AssocItemKind::Fn(f) = &mut a.kind {
                        f.generics.where_clause.predicates.extend(preds.iter().cloned());
                        f.generics.where_clause.has_where_token = true;
                    }
                }
            }
            items.extend(lowered);
        }
        self.self_types.pop();
        self.self_req_trait_items(&p.name.name, self_reqs, it.vis == Visibility::Public, &mut items);
        // a protocol whose `any P` exists although it has static or initializer requirements:
        // those are `where Self: Sized`, not part of `dyn P` (they are called on a metatype)
        let existential = self.existential_protos.contains(&p.name.name);
        // a protocol a class of a hierarchy conforms to: its type members are `where Self:
        // Sized` too (`P` is a supertrait of the class's dispatch trait), and the hierarchy's
        // conformances implement the static ones (`hier.rs`, `hier_static_reqs`)
        let hier_conformed = !class_proto && self.ix.classes.keys().any(|c| self.in_hierarchy(c) && self.ix.owners_for(c).contains(&p.name.name));
        if hier_conformed {
            let inits: Vec<String> = self.ix.inits.get(&p.name.name).map(|v| v.iter().map(|f| f.mangled.clone()).collect()).unwrap_or_default();
            let statics: Vec<Box<r::Fn>> = items
                .iter()
                .filter_map(|a| match &a.kind {
                    r::AssocItemKind::Fn(f) if !f.sig.decl.has_self() && !inits.contains(&f.ident.name.to_string()) && !f.ident.name.as_str().starts_with("__ts_") && f.body.is_none() => Some(f.clone()),
                    _ => None,
                })
                .collect();
            if !statics.is_empty() {
                self.proto_static_reqs.insert(p.name.name.clone(), statics);
            }
        }
        if existential || (hier_conformed && self.proto_static_reqs.contains_key(&p.name.name)) {
            let mut statics: Vec<String> = vec![];
            for a in items.iter_mut() {
                let r::AssocItemKind::Fn(f) = &mut a.kind else { continue };
                if f.sig.decl.has_self() {
                    continue;
                }
                statics.push(format!("Self::{}(", f.ident.name));
                let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], f.sig.span), false);
                f.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", f.sig.span), thin_vec![sized], f.sig.span));
                f.generics.where_clause.has_where_token = true;
            }
            // a default that calls one of them (`"\(Self.kind) \(name)"` in an extension) needs
            // a sized `Self` too: it is not part of `dyn P` either
            for a in items.iter_mut() {
                let text = rustc_ast_pretty::pprust::assoc_item_to_string(a);
                let r::AssocItemKind::Fn(f) = &mut a.kind else { continue };
                if !f.sig.decl.has_self() || f.body.is_none() || !statics.iter().any(|s| text.contains(s.as_str())) {
                    continue;
                }
                let sized = self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], f.sig.span), false);
                f.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", f.sig.span), thin_vec![sized], f.sig.span));
                f.generics.where_clause.has_where_token = true;
            }
        }
        // `[any P]` is `Vec<Box<dyn P>>`: Swift copies such values, so `Box<dyn P>` is `Clone`
        // through a hidden supertrait every conformer gets from a blanket impl (#123, #201)
        let clone_glue = !class_proto && (forwardable || existential) && !generic_req && self.clone_protos.contains(&p.name.name);
        // (then `Self` is not `Clone` in the trait: a default outside `dyn P` (`where Self: Sized`)
        // that copies `self`, `func merged(with: Self) -> Self { self }`, says it is, as every
        // conformer is)
        if clone_glue {
            for a in items.iter_mut() {
                let r::AssocItemKind::Fn(f) = &mut a.kind else { continue };
                // (not the hidden witnesses, `__ts_rc_duplicate`, which a class's `Rc` forwards to)
                // (nor static members, which have no `self` to copy)
                if f.body.is_none() || f.ident.name.as_str().starts_with("__ts_") || !f.sig.decl.inputs.first().is_some_and(|p| p.is_self()) {
                    continue;
                }
                let sized_self = f.generics.where_clause.predicates.iter().any(|w| {
                    matches!(&w.kind, r::WherePredicateKind::BoundPredicate(b) if rustc_ast_pretty::pprust::ty_to_string(&b.bounded_ty) == "Self"
                        && b.bounds.iter().any(|x| matches!(x, r::GenericBound::Trait(t) if t.trait_ref.path.segments.last().is_some_and(|s| s.ident.name.as_str() == "Sized"))))
                });
                if sized_self {
                    let sp_ = f.sig.span;
                    let clone = self.rb.trait_bound(self.rb.global_path(&["std", "clone", "Clone"], sp_), false);
                    f.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", sp_), thin_vec![clone], sp_));
                }
            }
        }
        let mut bounds = bounds;
        bounds.extend(subscript_bounds);
        let pub_ = if it.vis == Visibility::Public { "pub " } else { "" };
        let glue_name = format!("__TsClone_{}", p.name.name);
        if clone_glue {
            bounds.push(self.rb.trait_bound(self.rb.path(&[&glue_name], sp), false));
        }
        // `any P.Type` (`exist_meta.rs`)
        let (mut metas, stat_decls, stat_impls) = if existential && clone_glue { self.existential_meta_items(&p.name.name, &items, it.vis == Visibility::Public, sp) } else { (ThinVec::new(), String::new(), String::new()) };
        // (an extension's instance member reads its type's static members through a hidden
        // supertrait: `exist_meta.rs`, `existential_self_static`)
        if !stat_decls.is_empty() {
            let pn = &p.name.name;
            let src = format!(
                "#[doc(hidden)] #[allow(non_camel_case_types, non_snake_case)] {pub_}trait __TsStat_{pn} {{ {stat_decls} }}\n\
                 #[allow(non_snake_case)] impl<__T: {pn}> __TsStat_{pn} for __T {{ {stat_impls} }}\n"
            );
            let stat = crate::tokens::parse_items(&self.sess.psess, &src, sp);
            if stat.len() != 2 {
                self.err(p.name.span, "internal error: could not build the static member support for `any` values of this protocol");
            }
            metas.extend(stat);
            bounds.push(self.rb.trait_bound(self.rb.path(&[&format!("__TsStat_{pn}")], sp), false));
        }
        // (the metatype of a hierarchy's dynamic class, `exist_meta.rs`)
        if existential && clone_glue && self.existential_meta_has_classes(&p.name.name) {
            let pn = &p.name.name;
            // (and the `any P` of an object made through the metatype, as its own class's
            // reference: `__ts_any_P`, overridden by each object of a hierarchy)
            let src = format!(
                "trait X {{ #[doc(hidden)] fn __ts_meta_dyn_{pn}(&self) -> ::std::option::Option<::std::rc::Rc<dyn __TsMeta_{pn}>> where Self: 'static {{ ::std::option::Option::None }} \
                 #[doc(hidden)] fn __ts_any_{pn}(self: ::std::rc::Rc<Self>) -> ::std::option::Option<::std::boxed::Box<dyn {pn}>> where Self: 'static {{ ::std::option::Option::None }} }}"
            );
            for parsed in crate::tokens::parse_items(&self.sess.psess, &src, sp) {
                if let r::ItemKind::Trait(t) = parsed.kind {
                    items.extend(t.items);
                }
            }
        }
        // (the value's conformances, for a dynamic cast to another protocol: `dyn_cast.rs`,
        // `conformance_items`)
        if clone_glue && self.conformance_glue {
            let src = "trait X { #[doc(hidden)] fn __ts_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> where Self: 'static { ::std::option::Option::None } }";
            for parsed in crate::tokens::parse_items(&self.sess.psess, src, sp) {
                if let r::ItemKind::Trait(t) = parsed.kind {
                    items.extend(t.items);
                }
            }
        }
        // (`type(of: x)` of an `any P` holding a hierarchy's reference: its dynamic class's
        // name, `self_reqs.rs` `dyn_class_type_names`)
        if clone_glue {
            let src = format!("trait X {{ #[doc(hidden)] fn __ts_dyn_type_name_{pn}(&self) -> ::std::option::Option<&'static str> where Self: 'static {{ ::std::option::Option::None }} }}", pn = p.name.name);
            for parsed in crate::tokens::parse_items(&self.sess.psess, &src, sp) {
                if let r::ItemKind::Trait(t) = parsed.kind {
                    items.extend(t.items);
                }
            }
        }
        let name = self.ident(&p.name);
        // (`class_self.rs`: each one's hidden `__ts_self_m`, which the references forward too)
        if class_self_bad.is_none() && !class_self.is_empty() {
            for q in class_self.iter_mut() {
                if let Some(h) = self.class_self_hidden(q, sp) {
                    forward.push(h.clone());
                    items.push(self.rb.assoc(r::AssocItemKind::Fn(h), false, sp));
                }
                // a protocol extension's implementation: `__ts_default_m`, called on the
                // reference of a class without a witness of its own (`class_self_impls`); the
                // requirement itself has none, every impl has its own
                if q.decl.body.is_some() {
                    let mut d = q.decl.clone();
                    d.ident = rustc_span::Ident::from_str_and_span(&format!("__ts_default_{}", q.name), d.ident.span);
                    let dsp = d.sig.span;
                    // (`Self` is a reference: copied, compared with `===`)
                    let clone = self.rb.trait_bound(self.rb.global_path(&["std", "clone", "Clone"], dsp), false);
                    let oref = self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "ObjectRef"], dsp), false);
                    d.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", dsp), thin_vec![clone, oref], dsp));
                    items.push(self.rb.assoc(r::AssocItemKind::Fn(d), false, sp));
                    for a in items.iter_mut() {
                        if let r::AssocItemKind::Fn(f) = &mut a.kind
                            && f.ident.name.as_str() == q.name
                        {
                            f.body = None;
                        }
                    }
                    q.decl.body = None;
                    q.has_default = true;
                }
            }
            self.class_self_reqs.insert(p.name.name.clone(), class_self);
        }
        let mut out = thin_vec![self.rb.trait_(name, generics, bounds, items, it.vis == Visibility::Public, sp)];
        if clone_glue {
            let pn = &p.name.name;
            // (`type(of: x)` of an `any P`: its metatype)
            let (meta_decl, meta_impl) = if existential {
                (
                    format!("fn __ts_meta_{pn}(&self) -> ::std::rc::Rc<dyn __TsMeta_{pn}> where Self: 'static;"),
                    if self.existential_meta_has_classes(pn) {
                        // (a class of a hierarchy: the dynamic class's, `__ts_meta_dyn_P`)
                        format!("fn __ts_meta_{pn}(&self) -> ::std::rc::Rc<dyn __TsMeta_{pn}> where Self: 'static {{ <__T as {pn}>::__ts_meta_dyn_{pn}(self).unwrap_or_else(|| ::std::rc::Rc::new(::rustyswift_rt::ts_metatype::<__T>())) }}")
                    } else {
                        format!("fn __ts_meta_{pn}(&self) -> ::std::rc::Rc<dyn __TsMeta_{pn}> where Self: 'static {{ ::std::rc::Rc::new(::rustyswift_rt::ts_metatype::<__T>()) }}")
                    },
                )
            } else {
                (String::new(), String::new())
            };
            // (an `Any` made from an `any P` holds the value, which answers conformance
            // questions through `P`)
            let to_any = if self.conformance_glue {
                format!("::rustyswift_rt::ts_any_with_conforms(::std::clone::Clone::clone(self), |__x: &__T, __p: &str| <__T as {pn}>::__ts_conforms(__x, __p))")
            } else {
                "::rustyswift_rt::ts_any(::std::clone::Clone::clone(self))".to_string()
            };
            // (and, through the object `dyn P`: its conformances, and the `Any` of its value
            // with the class object it may be, `__ts_object`, `object_cast_impls`)
            let dyn_conforms = if self.conformance_glue {
                self.object_cast_protos.insert(pn.clone());
                format!(
                    "#[doc(hidden)] #[allow(dead_code)] {pub_}fn __ts_dyn_conforms(&self, __p: &str) -> ::std::option::Option<::std::boxed::Box<dyn ::std::any::Any>> {{ <Self as {pn}>::__ts_conforms(self, __p) }} \
                     #[doc(hidden)] #[allow(dead_code)] {pub_}fn __ts_dyn_to_any(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny> {{ ::rustyswift_rt::ts_any_set_object(<Self as {glue_name}>::__ts_to_any_{pn}(self), <Self as {pn}>::__ts_object(self)) }}"
                )
            } else {
                String::new()
            };
            let src = format!(
                "#[doc(hidden)] #[allow(non_camel_case_types)] {pub_}trait {glue_name} {{ fn __ts_clone_{pn}(&self) -> ::std::boxed::Box<dyn {pn}> where Self: 'static; fn __ts_as_any_{pn}(&self) -> &dyn ::std::any::Any where Self: 'static; fn __ts_to_any_{pn}(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny> where Self: 'static {{ ::std::unreachable!() }} fn __ts_type_name_{pn}(&self) -> &'static str where Self: 'static {{ ::std::any::type_name::<Self>() }} {meta_decl} }}\n\
                 impl<__T: {pn} + ::std::clone::Clone> {glue_name} for __T {{ fn __ts_clone_{pn}(&self) -> ::std::boxed::Box<dyn {pn}> where Self: 'static {{ ::std::boxed::Box::new(::std::clone::Clone::clone(self)) }} fn __ts_as_any_{pn}(&self) -> &dyn ::std::any::Any where Self: 'static {{ self }} fn __ts_to_any_{pn}(&self) -> ::std::boxed::Box<dyn ::rustyswift_rt::SwiftAny> where Self: 'static {{ {to_any} }} fn __ts_type_name_{pn}(&self) -> &'static str where Self: 'static {{ <__T as {pn}>::__ts_dyn_type_name_{pn}(self).unwrap_or_else(::std::any::type_name::<__T>) }} {meta_impl} }}\n\
                 impl ::std::clone::Clone for ::std::boxed::Box<dyn {pn}> {{ fn clone(&self) -> Self {{ (**self).__ts_clone_{pn}() }} }}\n\
                 impl dyn {pn} {{ #[doc(hidden)] #[allow(dead_code)] {pub_}fn __ts_dyn_any(&self) -> &dyn ::std::any::Any {{ self.__ts_as_any_{pn}() }} {dyn_conforms} }}\n"
            );
            let glue = crate::tokens::parse_items(&self.sess.psess, &src, sp);
            if glue.len() != 4 {
                self.err(p.name.span, "internal error: could not build the copy support for `any` values of this protocol");
            }
            out.extend(glue);
            out.extend(metas);
            // `any P` conforms to `P` where an `open` generic method erases a type parameter to
            // it (#423, `hier.rs`)
            if self.erased_protos.contains(&p.name.name) {
                out.extend(self.erased_protocol_impl(&p.name.name, &forward, sp));
            }
        }
        // `any P` (`Box<dyn P>`) is subscripted through its object (#206)
        // (an inherited associated type counts: `protocol Child: Parent` has no `dyn Child`)
        let has_assoc = self.ix.owners_for(&p.name.name).iter().any(|o| self.ix.protocols.get(o).is_some_and(|i| !i.assoc_types.is_empty()));
        // (nor a protocol with operator requirements, a `Sized` trait with no `dyn P`)
        if !class_proto && !has_assoc && !op_sized {
            for (idx, ret, settable, msp) in existential_subs {
                let dynp = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(self.rb.path(&[&p.name.name], msp), false)], msp);
                let boxed = self.rb.ty_global_generic(&["std", "boxed", "Box"], thin_vec![dynp], msp);
                let inner = |this: &mut Self, m: bool| {
                    let me = this.rb.expr_ident("self", msp);
                    let d = this.rb.deref(this.rb.deref(me, msp), msp);
                    this.rb.addr_of(m, d, msp)
                };
                let obj = inner(self, false);
                let call = self.rb.call_global(&["rustyswift_rt", "SubscriptGet", "ts_get"], thin_vec![obj, self.rb.expr_ident("__i", msp)], msp);
                let f = self.rb.fn_(
                    self.rb.ident("ts_get", msp),
                    self.rb.generics(ThinVec::new(), ThinVec::new(), msp),
                    thin_vec![self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Not), msp), self.rb.param(self.rb.pat_ident("__i", false, msp), idx.clone(), msp)],
                    Some(ret.clone()),
                    Some(self.rb.block_of_expr(call)),
                    false,
                    msp,
                );
                let value = self.rb.assoc_type(self.rb.ident("Value", msp), ThinVec::new(), Some(ret.clone()), msp);
                let mut tp = self.rb.global_path(&["rustyswift_rt", "SubscriptGet"], msp);
                let last = tp.segments.len() - 1;
                tp.segments[last] = self.rb.segment("SubscriptGet", msp, Some(thin_vec![idx.clone()]));
                let g = self.rb.generics(ThinVec::new(), ThinVec::new(), msp);
                out.push(self.rb.impl_(g, Some(tp), boxed.clone(), thin_vec![value, self.rb.assoc(r::AssocItemKind::Fn(f), false, msp)], msp));
                if settable {
                    let obj = inner(self, true);
                    let call = self.rb.call_global(&["rustyswift_rt", "SubscriptSet", "ts_set"], thin_vec![obj, self.rb.expr_ident("__i", msp), self.rb.expr_ident("__v", msp)], msp);
                    let f = self.rb.fn_(
                        self.rb.ident("ts_set", msp),
                        self.rb.generics(ThinVec::new(), ThinVec::new(), msp),
                        thin_vec![
                            self.rb.self_param(r::SelfKind::Region(None, r::Mutability::Mut), msp),
                            self.rb.param(self.rb.pat_ident("__i", false, msp), idx.clone(), msp),
                            self.rb.param(self.rb.pat_ident("__v", false, msp), ret.clone(), msp)
                        ],
                        None,
                        Some(self.rb.block_of_expr(call)),
                        false,
                        msp,
                    );
                    let mut tp = self.rb.global_path(&["rustyswift_rt", "SubscriptSet"], msp);
                    let last = tp.segments.len() - 1;
                    tp.segments[last] = self.rb.segment("SubscriptSet", msp, Some(thin_vec![idx, ret]));
                    let g = self.rb.generics(ThinVec::new(), ThinVec::new(), msp);
                    out.push(self.rb.impl_(g, Some(tp), boxed, thin_vec![self.rb.assoc(r::AssocItemKind::Fn(f), false, msp)], msp));
                }
            }
        }
        let class_conforms = self.class_conformed_protocols(false).contains(&p.name.name);
        if !class_proto && (class_conforms || it.vis == Visibility::Public) && class_forwardable {
            // a class conforming to a protocol that is not class-constrained: `Rc<C>` conforms
            // too (for `T: P`), when every requirement can be forwarded through a shared reference.
            // A public protocol gets it for the classes of client modules too (#201)
            // `Arc<C>` for a `Sendable` class (`sendable.rs`)
            let (rc, arc) = self.class_forwarder_references(&p.name.name);
            for (want, reference) in [(rc, &["std", "rc", "Rc"][..]), (arc, &["std", "sync", "Arc"][..])] {
                if want && let Some(f) = self.class_conformance_forwarder(&p.name, &p.members, forward.clone(), sp, it.vis == Visibility::Public, reference) {
                    out.push(f);
                }
            }
        }
        if let Some(at) = class_self_bad {
            self.err(at, format!("a requirement of class-constrained protocol '{}' with 'Self' in a function type or a dictionary's key is not supported in rustyswift yet", p.name.name));
        } else if class_proto {
            if forwardable {
                // (`Arc` for a protocol that refines `Sendable`: its classes are `Sendable`)
                let reference: &[&str] = if self.is_arc_class_protocol(&p.name.name) { &["std", "sync", "Arc"] } else { &["std", "rc", "Rc"] };
                // a `Sendable` class that conforms is held in a `SharedObject` as an `any P`
                let shared = !self.is_arc_class_protocol(&p.name.name)
                    && self.sendable_classes.iter().any(|c| self.ix.owners_for(c).iter().skip(1).any(|q| *q == p.name.name));
                if shared {
                    out.push(self.class_protocol_forwarder(&p.name, forward.clone(), sp, false, false, &["rustyswift_rt", "SharedObject"]));
                }
                out.push(self.class_protocol_forwarder(&p.name, forward, sp, false, false, reference));
            } else {
                self.err(p.name.span, "a class-constrained protocol with static requirements, initializers or subscript requirements is not supported yet");
            }
        }
        out
    }

    /// The protocols whose existential `any P` is copyable (#123, #201): `Box<dyn P>` is `Clone`
    /// through a hidden supertrait `__TsClone_P`, which every conforming type implements (a
    /// blanket impl for `Clone` types; a class's object gets its own, see `class.rs`). Swift
    /// requires every conformer to be `Copyable`, so this is Swift's rule. A protocol qualifies
    /// when `any P` exists: no `Self`, static, generic or associated-type requirements (in the
    /// protocol or its extensions), not class-constrained (that existential is an `Rc`, already
    /// `Clone`), and it refines only qualifying protocols or `Error` and the description
    /// protocols. The answer depends only on declarations, so a library and its clients agree on
    /// it (imported interfaces are included).
    pub fn compute_clone_protocols(&mut self, file: &File) {
        fn walk<'f>(items: &'f [Item], protos: &mut Vec<&'f ProtocolDecl>, exts: &mut Vec<&'f ExtensionDecl>) {
            for it in items {
                match &it.kind {
                    ItemKind::Protocol(p) => protos.push(p),
                    ItemKind::Extension(x) => {
                        exts.push(x);
                        walk(&x.members, protos, exts);
                    }
                    ItemKind::Struct(d) | ItemKind::Class(d) => walk(&d.members, protos, exts),
                    ItemKind::Enum(e) => walk(&e.members, protos, exts),
                    _ => {}
                }
            }
        }
        let extern_items = std::mem::take(&mut self.extern_items);
        let (mut protos, mut exts) = (vec![], vec![]);
        walk(&file.items, &mut protos, &mut exts);
        walk(&extern_items, &mut protos, &mut exts);
        let mentions_self = |t: &Type| {
            let d = format!("{t:?}");
            d.contains("SelfType") || d.contains("name: \"Self\"")
        };
        let member_ok = |m: &Item| match &m.kind {
            ItemKind::Func(f) => {
                !m.mods.is_static && f.generics.params.is_empty() && !f.params.iter().any(|q| mentions_self(&q.ty)) && !f.ret.as_ref().is_some_and(mentions_self)
            }
            ItemKind::Var(v) => !m.mods.is_static && !v.ty.as_ref().is_some_and(mentions_self),
            _ => false,
        };
        // a requirement may take or return `Self` (`func scaled(by:) -> Self`): it is
        // `where Self: Sized` in the trait, so not part of `dyn P`
        let requirement_ok = |m: &Item| match &m.kind {
            ItemKind::Func(f) => !m.mods.is_static && f.generics.params.is_empty(),
            _ => member_ok(m),
        };
        // an extension's method returning `Self` (`func me() -> Self`, `-> Self?`): `where Self:
        // Sized + Clone` (`member_into_inner`), so not part of `dyn P` either
        let self_result_ok = |m: &Item| match &m.kind {
            ItemKind::Func(f) => !m.mods.is_static && f.generics.params.is_empty() && f.body.is_some() && !f.params.iter().any(|q| mentions_self(&q.ty)),
            _ => false,
        };
        // a protocol with static or initializer requirements (or static extension members) whose
        // existential the program uses (`any P`, or `P` as a value's type), or that is public (a
        // client may use it): those members are `where Self: Sized`, so `any P` exists, and they
        // are called on a metatype (`any P.Type`, `existential_metas`)
        let statics = |p: &ProtocolDecl| {
            let own = |ms: &[Item]| ms.iter().any(|m| m.mods.is_static || matches!(m.kind, ItemKind::Init(_)));
            own(&p.members) || exts.iter().any(|x| type_head_name(&x.ty).as_deref() == Some(p.name.name.as_str()) && own(&x.members))
        };
        let public: HashSet<String> = file
            .items
            .iter()
            .filter(|it| it.vis == Visibility::Public)
            .filter_map(|it| match &it.kind {
                ItemKind::Protocol(p) => Some(p.name.name.clone()),
                _ => None,
            })
            .chain(extern_items.iter().filter_map(|it| match &it.kind {
                ItemKind::Protocol(p) => Some(p.name.name.clone()),
                _ => None,
            }))
            .collect();
        let mut existential: HashSet<String> = HashSet::default();
        if protos.iter().any(|p| statics(p)) {
            let dump = format!("{:?}", file.items);
            for p in &protos {
                let n = &p.name.name;
                if self.ix.class_protocols.contains(n) || !p.primary.is_empty() || !statics(p) {
                    continue;
                }
                // (an operator requirement makes the trait `Sized`: no `dyn P`)
                if p.members.iter().any(|m| m.mods.is_static && matches!(&m.kind, ItemKind::Func(f) if f.body.is_none() && operator_trait(&f.name.name, m.mods.is_prefix).is_some())) {
                    continue;
                }
                let head = format!("Type {{ kind: Path([PathSegment {{ name: Ident {{ name: {n:?}, ");
                let used = ["Any([", "ty: Some(", "ty: ", "ret: Some(", "Array(", "Optional("].iter().any(|pre| dump.contains(&format!("{pre}{head}")));
                if used || public.contains(n) {
                    existential.insert(n.clone());
                }
            }
        }
        let static_ok = |m: &Item| m.mods.is_static || matches!(m.kind, ItemKind::Init(_));
        let mut set: HashSet<String> = HashSet::default();
        for p in &protos {
            let name = &p.name.name;
            let ex = existential.contains(name);
            let mut own_exts = exts.iter().filter(|x| type_head_name(&x.ty).as_deref() == Some(name.as_str()));
            // (an extension's default implementation of a requirement is held to the
            // requirement's rule: `func merged(with: Self) -> Self { self }`)
            let required = |m: &Item| {
                matches!(&m.kind, ItemKind::Func(f) if !m.mods.is_static
                    && p.members.iter().any(|r| matches!(&r.kind, ItemKind::Func(g) if !r.mods.is_static && g.name.name == f.name.name
                        && param_labels(&g.params) == param_labels(&f.params))))
            };
            if !self.ix.class_protocols.contains(name)
                && p.primary.is_empty()
                && p.where_clause.is_empty()
                && p.members.iter().all(|m| requirement_ok(m) || (ex && static_ok(m) && !matches!(&m.kind, ItemKind::Func(f) if !f.generics.params.is_empty())))
                && own_exts.all(|x| x.where_clause.is_empty() && x.members.iter().all(|m| member_ok(m) || (required(m) && requirement_ok(m)) || self_result_ok(m) || (ex && m.mods.is_static && matches!(&m.kind, ItemKind::Func(f) if f.generics.params.is_empty()))))
            {
                set.insert(name.clone());
            }
        }
        loop {
            let drop: Vec<String> = protos
                .iter()
                .filter(|p| set.contains(&p.name.name))
                .filter(|p| {
                    !p.inherits.iter().all(|t| {
                        type_head_name(t).is_some_and(|n| set.contains(&n) || matches!(n.as_str(), "Error" | "CustomStringConvertible" | "CustomDebugStringConvertible" | "Sendable"))
                    })
                })
                .map(|p| p.name.name.clone())
                .collect();
            if drop.is_empty() {
                break;
            }
            for d in drop {
                set.remove(&d);
            }
        }
        self.extern_items = extern_items;
        self.clone_protos = set;
        self.existential_protos = existential;
    }

    /// `extension Int { … }` → private extension trait + impl (orphan rule).
    fn foreign_extension(&mut self, it: &Item, x: &ExtensionDecl) -> ThinVec<Box<r::Item>> {
        let sp = self.sp(it.span);
        let mut out = ThinVec::new();
        let head = type_head_name(&x.ty).unwrap_or_default();
        // `extension Sequence`/`extension Collection` (#120): the members extend Arrays, and
        // Strings by delegating to an Array of their Characters
        let seq_ext = head == "Sequence" && !self.ix.protocols.contains_key(&head);
        // `extension Collection` (and the refined collection protocols, #330): an extension trait
        // implemented for every `__C: ::rustyswift_rt::Collection`, so it reaches Arrays, Strings,
        // ranges, dictionaries, sets and the program's own collections alike
        let coll_ext = (super::is_collection_protocol(&head) && !self.ix.protocols.contains_key(&head)).then(|| head.clone());
        // the standard library's `extension Sequence` (#470): implemented for every receiver of
        // the runtime's algorithms, `impl<__K, Element, __S: ?Sized +
        // ::rustyswift_rt::SwiftElements<__K, Element = Element>> Ext<__K, Element> for __S`, so it
        // replaces their members on Arrays, ranges and iterators, Sets, Dictionaries, Strings, the
        // program's sequences and the views of generic ones alike
        let core_seq = seq_ext && !self.with_core;
        let seq_ext = seq_ext || coll_ext.is_some();
        // `extension BinaryInteger` (and the other numeric protocols): an extension trait
        // implemented for every `__N: ::rustyswift_rt::BinaryInteger`, so it reaches every
        // primitive number that conforms; `Self` is a generic parameter of that protocol, so a
        // literal of type `Self` is `ts_int_literal::<Self>(…)`
        let num_ext = (super::is_numeric_protocol(&head) && (!self.ix.protocols.contains_key(&head) || self.is_core_numeric_decl(&head))).then(|| head.clone());
        let array_ty;
        let x_ty = if seq_ext {
            array_ty = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Array".into(), span: x.ty.span }, generic_args: vec![] }]), span: x.ty.span };
            &array_ty
        } else {
            &x.ty
        };
        let head = if seq_ext { "Array".to_string() } else { head };
        // implicit generic parameters of std generic types
        let implicit: &[&str] = match (&x_ty.kind, head.as_str()) {
            (TypeKind::Path(segs), "Array" | "Set") if segs[0].generic_args.is_empty() => &["Element"],
            (TypeKind::Path(segs), "Dictionary") if segs[0].generic_args.is_empty() => &["Key", "Value"],
            (TypeKind::Path(segs), "Optional") if segs[0].generic_args.is_empty() => &["Wrapped"],
            (TypeKind::Path(segs), "Result") if segs[0].generic_args.is_empty() => &["Success", "Failure"],
            (TypeKind::Path(segs), "Range" | "ClosedRange") if segs[0].generic_args.is_empty() => &["Bound"],
            _ => &[],
        };
        // `extension Array where Element == Int` (#304): `Element` is fixed, so the extension
        // trait is implemented for `Vec<i64>` only (`same_type.rs` put `Int` in the members)
        let names: Vec<String> = implicit.iter().map(|s| s.to_string()).collect();
        let (subst, rest) = crate::same_type::ext_substitution(&names, &x.where_clause);
        let free: Vec<&str> = implicit.iter().copied().filter(|n| !subst.contains_key(*n)).collect();
        // a Dictionary's keys and a Set's elements are `Hashable`, as Swift declares them
        let hashed = matches!((head.as_str(), free.first()), ("Dictionary", Some(&"Key")) | ("Set", Some(&"Element")));
        let gen_params: Vec<GenericParam> = free
            .iter()
            .enumerate()
            .map(|(i, n)| GenericParam {
                name: Ident { name: n.to_string(), span: x.ty.span },
                // (and a Result's `Failure` is an `Error`)
                bounds: match (hashed && i == 0, head == "Result" && *n == "Failure") {
                    (true, _) => vec![Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Hashable".into(), span: x.ty.span }, generic_args: vec![] }]), span: x.ty.span }],
                    (_, true) => vec![Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Error".into(), span: x.ty.span }, generic_args: vec![] }]), span: x.ty.span }],
                    // (the standard library's sequence elements may borrow: `xs.iter()`'s are `&T`)
                    _ if core_seq => vec![Type {
                        kind: TypeKind::Suppressed(Box::new(Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Escapable".into(), span: x.ty.span }, generic_args: vec![] }]), span: x.ty.span })),
                        span: x.ty.span,
                    }],
                    _ => vec![],
                },
            })
            .collect();
        let gens = Generics { params: gen_params, where_clause: if subst.is_empty() { x.where_clause.clone() } else { rest }, span: x.ty.span };
        // (with their protocols: `where Element: Numeric` types `0` as an `Element`)
        match &num_ext {
            Some(proto) => {
                let bound = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: proto.clone(), span: x.ty.span }, generic_args: vec![] }]), span: x.ty.span };
                let self_param = GenericParam { name: Ident { name: "Self".into(), span: x.ty.span }, bounds: vec![bound] };
                self.push_generics(&Generics { params: vec![self_param], where_clause: x.where_clause.clone(), span: x.ty.span });
            }
            None => self.push_generics(&gens),
        }
        let self_ty = match (&x_ty.kind, implicit.is_empty()) {
            (TypeKind::Path(segs), false) => {
                let mut segs = segs.clone();
                segs[0].generic_args = implicit
                    .iter()
                    .map(|n| {
                        subst.get(*n).cloned().unwrap_or_else(|| Type {
                            kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.to_string(), span: x.ty.span }, generic_args: vec![] }]),
                            span: x.ty.span,
                        })
                    })
                    .collect();
                self.ty(&Type { kind: TypeKind::Path(segs), span: x.ty.span }, TyPos::Other)
            }
            _ => self.ty(x_ty, TyPos::Other),
        };
        // the standard library's (`stdlib/`) `extension Array` extends `[Element]`, one autoderef
        // step past `Vec`: a program's own member of the same name, on `Vec`, is found first and
        // shadows it, as in Swift; mutable slices (`a[lo..<hi]`) get the members too
        // (a program protocol's conformance is `Vec`'s: a `Vec` is what generic code passes)
        let conformer_ty = self_ty.clone();
        let self_ty = if !self.with_core && head == "Array" && !seq_ext && !subst.contains_key("Element") {
            self.rb.ty_slice(self.rb.ty_name("Element", sp), sp)
        } else {
            self_ty
        };
        let implicit: &[&str] = &free;
        self.self_types.push(if num_ext.is_some() { "Self".to_string() } else { head.clone() });
        let saved_foreign = self.foreign_ext_depth.replace(self.self_types.len());
        let saved_head = std::mem::replace(&mut self.foreign_ext_head, type_head_name(&x.ty).unwrap_or_default());
        let text = crate::index::text_extension_owner(it, &self.foreign_ext_head).unwrap_or_default();
        let saved_text = std::mem::replace(&mut self.foreign_ext_text, text);
        let mut impl_generics = self.generics(&gens, vec![]);
        let self_ty = match &coll_ext {
            // `impl<__N: ::rustyswift_core::BinaryInteger> Ext for __N` (the trait of `numeric_trait_path`)
            None if let Some(proto) = &num_ext => {
                let bounds = thin_vec![self.rb.trait_bound(self.numeric_trait_path(proto, sp), false)];
                impl_generics.params.push(self.rb.generic_param(self.rb.ident("__N", sp), bounds));
                self.rb.ty_name("__N", sp)
            }
            Some(proto) => {
                // `impl<Element, __C: ::rustyswift_rt::Collection<Element = Element>> Ext<Element> for __C`
                let elem = match subst.get("Element") {
                    Some(t) => self.ty(t, TyPos::Other),
                    None => self.rb.ty_name("Element", sp),
                };
                let mut cpath = self.rb.global_path(&["rustyswift_rt"], sp);
                cpath.segments.push(self.rb.segment_with_constraints("Collection", sp, ThinVec::new(), vec![("Element".into(), elem)]));
                let mut bounds = thin_vec![self.rb.trait_bound(cpath, false)];
                if proto != "Collection" {
                    bounds.push(self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", proto], sp), false));
                }
                impl_generics.params.push(self.rb.generic_param(self.rb.ident("__C", sp), bounds));
                self.collection_self = true;
                self.collection_assoc_used = false;
                self.rb.ty_name("__C", sp)
            }
            // `impl<Element, __S: ::rustyswift_rt::SequenceView<Element = Element>> Ext<Element> for __S`
            // (#372): the members reach every sequence (Arrays, Strings, ranges, Sets, Dictionaries,
            // `AnySequence`, lazy and class sequences, the program's own) without copying it
            None if seq_ext => {
                let elem = match subst.get("Element") {
                    Some(t) => self.ty(t, TyPos::Other),
                    None => self.rb.ty_name("Element", sp),
                };
                let mut spath = self.rb.global_path(&["rustyswift_rt"], sp);
                let bounds = if core_seq {
                    let k = self.rb.ty_name("__K", sp);
                    spath.segments.push(self.rb.segment_with_constraints("SwiftElements", sp, thin_vec![k], vec![("Element".into(), elem)]));
                    // `@_arrayLike extension Sequence`: only the array-like receivers
                    // (`__K: ::rustyswift_rt::sequence::kind::ArrayLike`); Sets, Dictionaries and
                    // Strings keep their own `contains`, `filter` and slicing (#470)
                    let kb = if it.attrs.iter().any(|a| a.path.len() == 1 && a.name.name == "_arrayLike") {
                        thin_vec![self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "sequence", "kind", "ArrayLike"], sp), false)]
                    } else {
                        ThinVec::new()
                    };
                    impl_generics.params.insert(0, self.rb.generic_param(self.rb.ident("__K", sp), kb));
                    let sized = self.rb.global_path(&["std", "marker", "Sized"], sp);
                    thin_vec![self.rb.trait_bound(sized, true), self.rb.trait_bound(spath, false)]
                } else {
                    spath.segments.push(self.rb.segment_with_constraints("SequenceView", sp, ThinVec::new(), vec![("Element".into(), elem)]));
                    thin_vec![self.rb.trait_bound(spath, false)]
                };
                impl_generics.params.push(self.rb.generic_param(self.rb.ident("__S", sp), bounds));
                self.sequence_self = true;
                self.core_sequence_self = core_seq;
                self.rb.ty_name("__S", sp)
            }
            None => self_ty,
        };

        // conformances of a foreign type to crate protocols: `impl P for i64`
        for c in &x.inherits {
            let cname = type_head_name(c).unwrap_or_default();
            if self.ix.protocols.contains_key(&cname) {
                let pinfo = self.ix.protocols.get(&cname).cloned().unwrap_or_default();
                let mut assoc = ThinVec::new();
                for m in &x.members {
                    if member_key(m).is_some_and(|k| pinfo.is_witness(&k)) {
                        self.member_into(m, &mut assoc, FnKind::Method, false);
                    }
                    // `typealias Magnitude = UInt64` satisfies an associated type
                    if let ItemKind::TypeAlias(t) = &m.kind
                        && pinfo.assoc_types.contains(&t.name.name)
                    {
                        let tsp = self.sp(m.span);
                        let ty = self.ty(&t.ty, TyPos::Other);
                        let id = self.ident(&t.name);
                        assoc.push(self.rb.assoc(
                            r::AssocItemKind::Type(Box::new(r::TyAlias {
                                defaultness: r::Defaultness::Implicit,
                                ident: id,
                                generics: self.rb.generics(ThinVec::new(), ThinVec::new(), tsp),
                                after_where_clause: r::WhereClause { has_where_token: false, predicates: ThinVec::new(), span: tsp },
                                bounds: ThinVec::new(),
                                ty: Some(ty),
                            })),
                            false,
                            tsp,
                        ));
                    }
                }
                // (`extension Array: Container {}`: the requirements Array's own members meet)
                let conf_ty = if coll_ext.is_none() && num_ext.is_none() && !seq_ext { conformer_ty.clone() } else { self_ty.clone() };
                let (fwd, module) = self.builtin_forwarders(&cname, &type_head_name(&x.ty).unwrap_or_default(), x, &pinfo, &impl_generics, &conf_ty, sp);
                assoc.extend(fwd);
                out.extend(module);
                let csp = self.sp(c.span);
                let TypeKind::Path(segs) = &c.kind else { continue };
                let path = self.type_path(segs, csp);
                out.push(self.rb.impl_(impl_generics.clone(), Some(path), conf_ty, assoc, sp));
            } else if (KNOWN_PROTOCOLS.contains(&cname.as_str()) || builtin_protocol(&cname).is_some()) && !self.ix.protocols.contains_key(&cname) {
                self.err(c.span, format!("cannot add a conformance to `{cname}` to `{}`, a type from another module; wrap it in a struct", type_head_name(&x.ty).unwrap_or_default()));
            }
        }
        // remaining members → extension trait
        let conform_keys: HashSet<String> = x
            .inherits
            .iter()
            .filter_map(type_head_name)
            .filter_map(|n| self.ix.protocols.get(&n).cloned())
            .flat_map(|p| p.methods.iter().chain(&p.properties).filter(|k| p.is_witness(k)).cloned().collect::<Vec<_>>())
            .collect();
        let conform_assoc: HashSet<String> =
            x.inherits.iter().filter_map(type_head_name).filter_map(|n| self.ix.protocols.get(&n)).flat_map(|p| p.assoc_types.iter().cloned()).collect();
        let members: Vec<&Item> = x
            .members
            .iter()
            .filter(|m| !member_key(m).is_some_and(|k| conform_keys.contains(&k)))
            .filter(|m| !matches!(&m.kind, ItemKind::TypeAlias(t) if conform_assoc.contains(&t.name.name)))
            .collect();
        // a library's extension with `public` members and others: the public ones go in the
        // exported trait, the others in a trait of the library's own, so clients reach only the
        // public ones
        let groups: Vec<Vec<&Item>> = if self.library && self.with_core && members.iter().any(|m| m.vis == Visibility::Public) && members.iter().any(|m| m.vis != Visibility::Public) {
            let (public, own): (Vec<&Item>, Vec<&Item>) = members.into_iter().partition(|m| m.vis == Visibility::Public);
            vec![public, own]
        } else {
            vec![members]
        };
        for members in groups {
            if members.is_empty() {
                continue;
            }
            // the standard library's (`stdlib/`) extension traits are public, for programs'
            // `use ::rustyswift_core::*;`, and named apart from a program's own `__Ext_…`, which would
            // shadow the glob's
            let core_ext = !self.with_core && members.iter().any(|m| m.vis == Visibility::Public);
            // so are a library's with `public` members (`extension String { public func shout() }`),
            // which its clients' `use ::Lib::*` brings into scope; their names carry the crate's,
            // so a client's own `__Ext_String_…` does not shadow them
            let lib_ext = self.library && self.with_core && members.iter().any(|m| m.vis == Visibility::Public);
            let prefix = if core_ext {
                "Core".to_string()
            } else if lib_ext {
                format!("Lib{}", sanitize(&self.module_name()))
            } else {
                String::new()
            };
            let tname = self.gensym(&format!("{prefix}Ext_{}_", sanitize(&head)));
            let public_trait = core_ext || lib_ext;
            let mut sig_fns: Vec<r::Fn> = Vec::new();
            let mut sigs = ThinVec::new();
            let mut impls = ThinVec::new();
            let mut twin_sigs = ThinVec::new();
            let mut twin_impls = ThinVec::new();
            for m in &members {
                let mut with_body = ThinVec::new();
                self.member_into(m, &mut with_body, FnKind::Method, false);
                // a member its `extension Collection` twin shares: chosen through `TwinProbe` (#384)
                let twin = seq_ext
                    && matches!(&m.kind, ItemKind::Func(f) if super::twin_probe(self.ix, &f.name.name, &mangle(&f.name.name, &param_labels(&f.params))));
                for mut a in with_body {
                    // a member of an `extension Sequence` that returns (or takes) `Self` copies the
                    // sequence: a clone, or a lazy sequence's remaining elements (#372, #384)
                    if seq_ext
                        && coll_ext.is_none()
                        && let r::AssocItemKind::Fn(f) = &mut a.kind
                        && mentions_self_ty(&f.sig.decl)
                    {
                        let clone = self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "SeqCopy"], sp), false);
                        f.generics.where_clause.predicates.push(self.rb.where_bound(self.rb.ty_name("Self", sp), thin_vec![clone], sp));
                    }
                    if let r::AssocItemKind::Fn(f) = &a.kind {
                        let mut sig = (**f).clone();
                        sig.body = None;
                        strip_param_mut(&mut sig.sig.decl.inputs);
                        sig_fns.push(sig.clone());
                        let sig = self.rb.assoc(r::AssocItemKind::Fn(Box::new(sig)), false, a.span);
                        if twin { twin_sigs.push(sig) } else { sigs.push(sig) }
                    } else {
                        self.err(m.span, "only methods and computed properties can be added to a type from another crate");
                    }
                    a.vis = self.rb.vis(false, a.span);
                    if twin { twin_impls.push(a) } else { impls.push(a) }
                }
            }
            // the members with a twin go in a trait of their own, which the probe implements too
            for (tname, sigs, impls, twin) in [(tname.clone(), sigs, impls, false), (format!("{tname}twin"), twin_sigs, twin_impls, true)] {
                if twin && sigs.is_empty() {
                    continue;
                }
                let tid = self.rb.ident(&tname, sp);
                let params: Vec<&str> = if core_seq { std::iter::once("__K").chain(implicit.iter().copied()).collect() } else { implicit.to_vec() };
                let trait_params: ThinVec<_> = params.iter().map(|n| self.rb.generic_param(self.rb.ident(n, sp), ThinVec::new())).collect();
                let trait_generics = self.rb.generics(trait_params, ThinVec::new(), sp);
                let fns: Vec<r::Fn> = sigs.iter().filter_map(|a| match &a.kind {
                    r::AssocItemKind::Fn(f) => Some((**f).clone()),
                    _ => None,
                }).collect();
                // (`trait Ext: ::rustyswift_rt::BinaryInteger`: `Self` is a sized number in the signatures)
                // (`trait Ext: ::rustyswift_rt::Collection` when a signature names `Self::Index` or
                // `Slice<Self>`)
                let supers = match &num_ext {
                    Some(proto) => thin_vec![self.rb.trait_bound(self.numeric_trait_path(proto, sp), false)],
                    None if coll_ext.is_some() && self.collection_assoc_used => {
                        thin_vec![self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "Collection"], sp), false)]
                    }
                    // (`trait Ext: Sized` for a concrete standard type: `init?(hex:)` returns
                    // `Option<Self>`)
                    None if !seq_ext && coll_ext.is_none() && matches!(head.as_str(), "Int" | "Double" | "Float" | "Bool" | "String" | "Character" | "UInt8" | "UInt16" | "UInt32" | "UInt64" | "UInt" | "Int8" | "Int16" | "Int32" | "Int64") && !self.ix.types.contains(&head) => {
                        thin_vec![self.rb.trait_bound(self.rb.global_path(&["std", "marker", "Sized"], sp), false)]
                    }
                    None => ThinVec::new(),
                };
                out.push(self.rb.trait_(tid, trait_generics, supers, sigs, public_trait, sp));
                let targs: ThinVec<_> = params.iter().map(|n| self.rb.ty_name(n, sp)).collect();
                let seg = self.rb.segment(&tname, sp, Some(targs));
                let tpath = self.rb.path_from_segments(thin_vec![seg], sp);
                if twin && let Some(i) = self.twin_probe_impl(&fns, &impl_generics, &tpath, coll_ext.is_some(), &mut out, sp) {
                    out.push(i);
                }
                out.push(self.rb.impl_(impl_generics.clone(), Some(tpath), self_ty.clone(), impls, sp));
            }
        }
        self.collection_self = false;
        self.sequence_self = false;
        self.core_sequence_self = false;
        self.foreign_ext_depth = saved_foreign;
        self.foreign_ext_head = saved_head;
        self.foreign_ext_text = saved_text;
        self.self_types.pop();
        self.generic_names.pop();
        out
    }

    /// The impl through which a call picks between an `extension Collection` member and its
    /// `extension Sequence` twin (#384): `impl<'__a, …> Ext<Element> for TwinProbe<'__a, __C>`
    /// (Collection) or `for &TwinProbe<'__a, __S>` (Sequence), each method forwarding to the
    /// extension trait's: `Ext::<Element>::m(self.0, a)`.
    fn twin_probe_impl(&mut self, sigs: &[r::Fn], g: &r::Generics, tpath: &r::Path, collection: bool, extra: &mut ThinVec<Box<r::Item>>, sp: rustc_span::Span) -> Option<Box<r::Item>> {
        let (param, recv) = if collection { ("__C", "") } else { ("__S", "&") };
        // the probe is the program's own type, so Rust knows that no Collection or `SequenceView`
        // impl can make the two impls overlap
        let decl = if std::mem::replace(&mut self.twin_probe_declared, true) {
            ""
        } else {
            "#[doc(hidden)] pub struct __TsTwinProbe<'a, T: ?Sized>(pub &'a T);"
        };
        let src = format!("{decl} impl<'__a> __X for {recv}crate::__TsTwinProbe<'__a, {param}> {{}}");
        let mut parsed = crate::tokens::parse_items(&self.sess.psess, &src, sp);
        let imp_item = parsed.pop()?;
        extra.extend(parsed);
        let r::ItemKind::Impl(imp) = &imp_item.kind else { return None };
        let mut generics = g.clone();
        generics.params.insert(0, imp.generics.params.first()?.clone());
        let mut items = ThinVec::new();
        for f in sigs {
            let mut args = thin_vec![self.rb.field(self.rb.expr_ident("self", sp), "0", sp, sp)];
            for p in f.sig.decl.inputs.iter().skip(1) {
                let r::PatKind::Ident(_, id, None) = &p.pat.kind else { return None };
                args.push(self.rb.expr_ident(id.name.as_str(), sp));
            }
            let mut path = tpath.clone();
            path.segments.push(self.rb.segment(f.ident.name.as_str(), sp, None));
            let call = self.rb.call(self.rb.expr_path(path), args, sp);
            let mut g = f.clone();
            g.body = Some(self.rb.block(thin_vec![self.rb.tail(call)], sp));
            items.push(self.rb.assoc(r::AssocItemKind::Fn(Box::new(g)), false, sp));
        }
        Some(self.rb.impl_(generics, Some(tpath.clone()), imp.self_ty.clone(), items, sp))
    }

    // ───────────────────────────────────────────────── helpers

    fn expr_raw_literal(&mut self, e: &Expr) -> Box<r::Expr> {
        match &e.kind {
            ExprKind::Str(_) => {
                let s = self.str_literal_text(e).unwrap_or_default();
                self.rb.str_lit(&s, self.sp(e.span))
            }
            _ => self.expr(e),
        }
    }

    pub fn str_literal_text(&self, e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Str(parts) => {
                let mut s = String::new();
                for p in parts {
                    match p {
                        StrPart::Lit(l) => s.push_str(l),
                        StrPart::Interp(_) => return None,
                    }
                }
                Some(s)
            }
            _ => None,
        }
    }

    pub fn to_string_call(&mut self, e: Box<r::Expr>, sp: rustc_span::Span) -> Box<r::Expr> {
        self.rb.call_global(&["std", "string", "String", "from"], thin_vec![e], sp)
    }
}

#[derive(Clone, Copy)]
enum Nominal<'x> {
    Struct(&'x StructDecl),
    Enum(&'x EnumDecl),
}

/// Key used to match a member against protocol requirements: mangled func name or property name.
/// The Rust name of protocol `proto`'s extension member `name` that shadows a parent
/// protocol's member of the same name (#198). The diagnostics show it as `name`.
pub fn ext_member_name(proto: &str, name: &str) -> String {
    format!("ts_ext__{proto}__{name}")
}

impl<'a> Lcx<'a> {
    /// The defaults from a refined protocol's extension that implement protocol `proto`'s
    /// requirement of the same name in `ty`'s impl of `proto` (#121): Swift picks the most
    /// specific default as the witness. A member `ty` declares itself wins over both.
    pub(super) fn shadowing_members(&self, proto: &str, ty: &str, own: &[&Item]) -> Vec<Item> {
        let Some(cands) = self.shadow_exts.get(proto) else { return vec![] };
        let owners = self.ix.owners_for(ty);
        let own_keys: HashSet<String> = own.iter().filter_map(|m| member_key(m)).collect();
        let mut out: Vec<(String, Item)> = vec![];
        for (p, m) in cands {
            let Some(k) = member_key(m) else { continue };
            if !owners.contains(p) || own_keys.contains(&k) || !self.ix.shadows_requirement(p, &k) {
                continue;
            }
            match out.iter().position(|(_, o)| member_key(o).as_deref() == Some(&k)) {
                // the more refined of two candidates (one refines the other)
                Some(i) if self.ix.owners_for(p).contains(&out[i].0) => out[i] = (p.clone(), m.clone()),
                Some(_) => {}
                None => out.push((p.clone(), m.clone())),
            }
        }
        out.into_iter().map(|(_, m)| m).collect()
    }
}

impl Lcx<'_> {
    /// The initializer requirements of `trait_impls` that struct `sname`'s memberwise
    /// initializer meets, as Swift's implicit initializer does (no `init` in the struct's body,
    /// none with the requirement's labels in an extension): `init(x: Int, y: Int) { self.x = x;
    /// self.y = y }`, with the requirement's effects.
    fn memberwise_witnesses(&self, sname: &Ident, all_members: &[&Item], trait_impls: &[(&Type, String)]) -> Vec<(usize, Item)> {
        let Some(info) = self.ix.structs.get(&sname.name) else { return vec![] };
        if info.body_init || trait_impls.is_empty() {
            return vec![];
        }
        let own: HashSet<String> = all_members.iter().filter_map(|m| member_key(m)).collect();
        let mut out: Vec<(usize, Item)> = vec![];
        for (ti, (_, pname)) in trait_impls.iter().enumerate() {
            let mut keys: HashSet<String> = HashSet::default();
            for o in self.ix.owners_for(pname) {
                let Some(reqs) = self.ix.inits.get(&o) else { continue };
                if !self.ix.protocols.contains_key(&o) {
                    continue;
                }
                for f in reqs {
                    if own.contains(&f.mangled) || !f.generics.is_empty() || !self.protocol_info(pname).is_some_and(|i| i.is_witness(&f.mangled)) || !keys.insert(f.mangled.clone()) {
                        continue;
                    }
                    // `init()` when every stored property has a default (Swift's implicit
                    // no-argument initializer): the defaults
                    if f.labels.is_empty() && !f.failable && !f.throws && !f.is_async && info.fields.iter().all(|(n, _)| info.field_defaults.contains_key(n)) {
                        let sp = sname.span;
                        let init = InitDecl { failable: false, generics: Generics::default(), params: vec![], effects: Effects::default(), body: Some(Block { stmts: vec![], span: sp }), kw_span: sp, rust_base: None };
                        out.push((ti, Item { attrs: vec![], vis: Visibility::Default, mods: Default::default(), kind: ItemKind::Init(init), span: sp }));
                        continue;
                    }
                    // the labels are the memberwise initializer's, the stored properties in
                    // order (Swift does not leave out a defaulted one here)
                    let mut params = vec![];
                    for (fname, fty) in &info.fields {
                        if info.field_defaults.contains_key(fname) && info.let_fields.contains(fname) {
                            continue;
                        }
                        params.push((fname.clone(), fty.clone()));
                    }
                    if params.len() != f.labels.len() || params.iter().zip(&f.labels).any(|((n, t), l)| t.is_none() || l.as_deref() != Some(n.as_str())) {
                        continue;
                    }
                    let params: Vec<(String, Type)> = params.into_iter().map(|(n, t)| (n, t.unwrap())).collect();
                    let sp = sname.span;
                    let id = |n: &str| Ident { name: n.to_string(), span: sp };
                    let ps = params
                        .iter()
                        .map(|(n, t)| Param { label: Some(id(n)), name: Some(id(n)), mode: ParamMode::Owned, ty: t.clone(), default: None, variadic: false, escaping: false, autoclosure: false, builder: None, isolated: false, sending: false, span: sp })
                        .collect();
                    let stmts = params
                        .iter()
                        .map(|(n, _)| {
                            let field = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), id(n)), span: sp };
                            let value = Expr { kind: ExprKind::Ident(id(n), vec![]), span: sp };
                            Stmt { kind: StmtKind::Expr(Expr { kind: ExprKind::Assign(AssignOp::Assign, Box::new(field), Box::new(value)), span: sp }), span: sp }
                        })
                        .collect();
                    let init = InitDecl {
                        failable: f.failable,
                        generics: Generics::default(),
                        params: ps,
                        effects: Effects { is_async: f.is_async, throws: f.throws.then(|| f.throws_ty.clone().map(Box::new)), ..Default::default() },
                        body: Some(Block { stmts, span: sp }),
                        kw_span: sp,
                        rust_base: None,
                    };
                    out.push((ti, Item { attrs: vec![], vis: Visibility::Default, mods: Default::default(), kind: ItemKind::Init(init), span: sp }));
                }
            }
        }
        out
    }

}

impl Lcx<'_> {
    /// For a method `m` that doesn't throw, routed to the impl of protocol `pname` (index `i`)
    /// whose requirement throws: the forwarding witness (`throwing_forwarder`).
    pub(super) fn throwing_witness(&self, m: &Item, i: usize, pname: &str) -> Option<(usize, Item)> {
        let ItemKind::Func(f) = &m.kind else { return None };
        // (variadic and autoclosure parameters can't be forwarded as they are)
        if f.effects.throws.is_some() || f.effects.rethrows || m.mods.is_static || !f.generics.params.is_empty() || f.params.iter().any(|p| p.variadic || p.autoclosure) {
            return None;
        }
        let key = member_key(m)?;
        let req = self.ix.methods_on(pname, &f.name.name).into_iter().find(|r| r.mangled == key && !r.is_static)?;
        if !req.throws || req.rethrows {
            return None;
        }
        Some((i, throwing_forwarder(m, f, req.throws_ty.clone())))
    }
}

/// `func m(_ a: A) throws -> T { return self.m(a) }`: the witness of a `throws` requirement that
/// forwards to the type's own method `f`, which doesn't throw.
pub(super) fn throwing_forwarder(m: &Item, f: &FuncDecl, throws_ty: Option<Type>) -> Item {
    let sp = m.span;
    let params: Vec<Param> = f
        .params
        .iter()
        .enumerate()
        .map(|(i, p)| Param { name: Some(p.name.clone().unwrap_or(Ident { name: format!("__fw{i}"), span: sp })), ..p.clone() })
        .collect();
    let args = params
        .iter()
        .map(|p| {
            let value = Expr { kind: ExprKind::Ident(p.name.clone().expect("named"), vec![]), span: sp };
            let value = if matches!(p.mode, ParamMode::Inout) { Expr { kind: ExprKind::InOut(Box::new(value)), span: sp } } else { value };
            Arg { label: p.label.clone(), value, span: sp }
        })
        .collect();
    let callee = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: sp }), f.name.clone()), span: sp };
    let call = Expr { kind: ExprKind::Call(Box::new(callee), args), span: sp };
    let call = if f.effects.is_async { Expr { kind: ExprKind::Await(Box::new(call)), span: sp } } else { call };
    let stmt = Stmt { kind: StmtKind::Return(Some(call)), span: sp };
    let mut effects = f.effects.clone();
    effects.throws = Some(throws_ty.map(Box::new));
    let g = FuncDecl { name: f.name.clone(), generics: f.generics.clone(), params, effects, ret: f.ret.clone(), body: Some(Block { stmts: vec![stmt], span: sp }) };
    Item { attrs: vec![], vis: m.vis, mods: m.mods.clone(), kind: ItemKind::Func(g), span: sp }
}

/// The standard types whose own members can meet a program protocol's requirements in an
/// extension that adds the conformance (`extension Array: Container {}`), with the type their
/// elements have (what an associated type such as `Item` is then).
fn builtin_conformer_element(head: &str) -> Option<Option<&'static str>> {
    Some(match head {
        "Array" | "Set" => Some("Element"),
        "String" => Some("Character"),
        "Range" | "ClosedRange" => Some("Bound"),
        "Optional" => Some("Wrapped"),
        "Dictionary" | "Int" | "Int8" | "Int16" | "Int32" | "Int64" | "UInt" | "UInt8" | "UInt16" | "UInt32" | "UInt64" | "Double" | "Float" | "Bool" | "Character" => None,
        _ => return None,
    })
}

/// A requirement of `m` that a standard type's own member of the same name can meet: an
/// instance method without a body, or a read-only property, as a function declaration
/// (`var count: Int { get }` → `func count() -> Int`).
fn forwardable_requirement(m: &Item, pinfo: &crate::index::ProtocolInfo) -> Option<FuncDecl> {
    if m.mods.is_static {
        return None;
    }
    match &m.kind {
        ItemKind::Func(f) if f.body.is_none() && !is_operator_name(&f.name.name) => Some(f.clone()),
        ItemKind::Var(v) if v.getter.is_none() && v.setter.is_none() => {
            let (PatternKind::Ident(id), Some(ty)) = (&v.pattern.kind, &v.ty) else { return None };
            if pinfo.settable.contains(&id.name) {
                return None;
            }
            Some(FuncDecl { name: id.clone(), generics: Generics::default(), params: vec![], effects: Effects::default(), ret: Some(ty.clone()), body: None })
        }
        _ => None,
    }
}

/// `ty` with each associated type `assoc` names replaced by `elem` (`Item` → `Element`).
fn subst_assoc(ty: &Type, assoc: &HashSet<String>, elem: &Type) -> Type {
    let mut t = ty.clone();
    fn go(t: &mut Type, assoc: &HashSet<String>, elem: &Type) {
        match &mut t.kind {
            TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && assoc.contains(&segs[0].name.name) => *t = elem.clone(),
            TypeKind::Path(segs) if segs.len() == 2 && segs[0].name.name == "Self" && assoc.contains(&segs[1].name.name) => *t = elem.clone(),
            TypeKind::Path(segs) => segs.iter_mut().for_each(|s| s.generic_args.iter_mut().for_each(|a| go(a, assoc, elem))),
            TypeKind::Array(e) | TypeKind::Optional(e) => go(e, assoc, elem),
            TypeKind::Dictionary(k, v) => {
                go(k, assoc, elem);
                go(v, assoc, elem);
            }
            TypeKind::Tuple(ts, _) => ts.iter_mut().for_each(|x| go(x, assoc, elem)),
            TypeKind::Function { params, ret, .. } => {
                params.iter_mut().for_each(|x| go(x, assoc, elem));
                go(ret, assoc, elem);
            }
            _ => {}
        }
    }
    go(&mut t, assoc, elem);
    t
}

impl Lcx<'_> {
    /// For each `extension Array: Container {}` (a standard type, a program protocol): the
    /// names call sites use for the members of the standard type that meet a requirement
    /// (`builtin_witness_alias`), since the protocol's method is then as good a candidate as the
    /// runtime's and Rust calls the method ambiguous.
    fn builtin_witness_aliases(&mut self, items: &[&Item]) {
        for it in items {
            let ItemKind::Extension(x) = &it.kind else { continue };
            let Some(head) = type_head_name(&x.ty) else { continue };
            if self.ix.is_local_type(&head) || builtin_conformer_element(&head).is_none() {
                continue;
            }
            let given: HashSet<String> = x.members.iter().filter_map(member_key).collect();
            for c in &x.inherits {
                let Some(p) = type_head_name(c) else { continue };
                let Some(pinfo) = self.ix.protocols.get(&p) else { continue };
                for m in self.proto_plain_reqs.get(&p).into_iter().flatten() {
                    let Some(f) = forwardable_requirement(m, pinfo) else { continue };
                    let key = mangle(&f.name.name, &param_labels(&f.params));
                    if given.contains(&key) {
                        continue;
                    }
                    let name = super::expr::rename_method(&key).to_string();
                    let alias = format!("__tsb_{p}_{name}");
                    self.builtin_witness_alias.entry((head.clone(), name)).or_insert(alias);
                }
            }
        }
    }

    /// The requirements of `proto` that a standard type's own members meet in its conformance
    /// `x` (`extension Array: Container {}`): witnesses that forward to them, and the
    /// associated types (the type's element). The forwarding calls are made in a module that
    /// does not see the protocol (`mod __tsb_Container_Array`, where the struct `Container`
    /// shadows it), so they reach the runtime's members; that module's trait `H` gives call
    /// sites unambiguous names for them (`builtin_witness_alias`).
    #[allow(clippy::too_many_arguments)]
    fn builtin_forwarders(
        &mut self,
        proto: &str,
        head: &str,
        x: &ExtensionDecl,
        pinfo: &crate::index::ProtocolInfo,
        impl_generics: &r::Generics,
        self_ty: &r::Ty,
        sp: rustc_span::Span,
    ) -> (ThinVec<Box<r::AssocItem>>, Vec<Box<r::Item>>) {
        let mut assoc = ThinVec::new();
        if self.ix.is_local_type(head) {
            return (assoc, vec![]);
        }
        let Some(elem) = builtin_conformer_element(head) else { return (assoc, vec![]) };
        let elem = elem.map(|n| Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.into(), span: x.ty.span }, generic_args: vec![] }]), span: x.ty.span });
        let given: HashSet<String> = x.members.iter().filter_map(member_key).collect();
        let aliased: HashSet<String> = x.members.iter().filter_map(|m| match &m.kind {
            ItemKind::TypeAlias(t) => Some(t.name.name.clone()),
            _ => None,
        }).collect();
        let reqs: Vec<(Item, FuncDecl)> = self
            .proto_plain_reqs
            .get(proto)
            .into_iter()
            .flatten()
            .filter_map(|m| forwardable_requirement(m, pinfo).map(|f| (m.clone(), f)))
            .filter(|(_, f)| !given.contains(&mangle(&f.name.name, &param_labels(&f.params))))
            .collect();
        // the associated types: the element type
        let mut names: Vec<&String> = pinfo.assoc_types.iter().filter(|a| !aliased.contains(*a)).collect();
        names.sort();
        if let Some(e) = &elem {
            for a in names {
                let t = self.ty(e, TyPos::Other);
                assoc.push(self.rb.assoc_type(self.rb.ident(a, sp), ThinVec::new(), Some(t), sp));
            }
        }
        if reqs.is_empty() {
            return (assoc, vec![]);
        }
        let modname = self.gensym(&format!("tsb_{proto}_{head}_"));
        let mut h_sigs = ThinVec::new();
        let mut h_impls = ThinVec::new();
        for (m, mut f) in reqs {
            if let Some(e) = &elem {
                for p in &mut f.params {
                    p.ty = subst_assoc(&p.ty, &pinfo.assoc_types, e);
                }
                f.ret = f.ret.as_ref().map(|r| subst_assoc(r, &pinfo.assoc_types, e));
            }
            let msp = self.sp(m.span);
            f.body = Some(Block { stmts: vec![], span: m.span });
            let Some(func) = self.func(&m, &f, FnKind::Method) else { continue };
            let name = func.ident.name.to_string();
            let alias = self.builtin_witness_alias.get(&(head.to_string(), name.clone())).cloned().unwrap_or_else(|| format!("__tsb_{proto}_{name}"));
            let args: ThinVec<Box<r::Expr>> = func
                .sig
                .decl
                .inputs
                .iter()
                .filter(|p| !p.is_self())
                .filter_map(|p| match &p.pat.kind {
                    r::PatKind::Ident(_, id, _) => Some(self.rb.expr_ident(id.as_str(), msp)),
                    _ => None,
                })
                .collect();
            let self_e = self.rb.expr_ident("self", msp);
            // `fn __tsb_Container_ts_append(&mut self, item: Element) { self.ts_append(item) }`
            let mut hf = (*func).clone();
            hf.ident = self.rb.ident(&alias, msp);
            let call = self.rb.method(self_e.clone(), &name, msp, args.clone(), msp);
            hf.body = Some(self.rb.block(thin_vec![self.rb.tail(call)], msp));
            let mut hs = hf.clone();
            hs.body = None;
            strip_param_mut(&mut hs.sig.decl.inputs);
            // the witness: `fn ts_append(&mut self, item: Element) { __tsb_…::H::__tsb_…(self, item) }`
            let mut w = (*func).clone();
            let mut wargs = thin_vec![self_e];
            wargs.extend(args);
            let callee = self.rb.expr_path(self.rb.path(&[&modname, "H", &alias], msp));
            w.body = Some(self.rb.block(thin_vec![self.rb.tail(self.rb.call(callee, wargs, msp))], msp));
            assoc.push(self.rb.assoc(r::AssocItemKind::Fn(Box::new(w)), false, msp));
            h_sigs.push(self.rb.assoc(r::AssocItemKind::Fn(Box::new(hs)), false, msp));
            h_impls.push(self.rb.assoc(r::AssocItemKind::Fn(Box::new(hf)), false, msp));
        }
        if h_sigs.is_empty() {
            return (assoc, vec![]);
        }
        // `pub trait H<Element>` / `impl<Element: …> H<Element> for Vec<Element>`
        let tparams: ThinVec<r::GenericParam> = impl_generics
            .params
            .iter()
            .filter(|g| matches!(g.kind, r::GenericParamKind::Type { .. }))
            .map(|g| self.rb.generic_param(g.ident, ThinVec::new()))
            .collect();
        let targs: Vec<String> = tparams.iter().map(|g| g.ident.as_str().to_string()).collect();
        let h_trait = self.rb.trait_(self.rb.ident("H", sp), self.rb.generics(tparams, ThinVec::new(), sp), ThinVec::new(), h_sigs, true, sp);
        let mut hpath = self.rb.path(&["H"], sp);
        if !targs.is_empty() {
            let tys: ThinVec<Box<r::Ty>> = targs.iter().map(|n| self.rb.ty_name(n, sp)).collect();
            hpath.segments.last_mut().expect("seg").args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
                span: sp,
                args: tys.into_iter().map(|t| r::AngleBracketedArg::Arg(r::GenericArg::Type(t))).collect(),
            })));
        }
        let h_impl = self.rb.impl_(impl_generics.clone(), Some(hpath), Box::new(self_ty.clone()), h_impls, sp);
        let mut body: ThinVec<Box<r::Item>> = thin_vec![self.rb.use_glob(&["rustyswift_rt", "prelude"], sp)];
        let mut sup = crate::tokens::parse_items(&self.sess.psess, &format!("#[allow(unused_imports)] use super::*; #[allow(dead_code)] struct {proto};"), sp);
        body.extend(sup.drain(..));
        body.push(h_trait);
        body.push(h_impl);
        let spans = r::ModSpans { inner_span: sp, inject_use_span: sp };
        let mut module = self.rb.item(r::ItemKind::Mod(r::Safety::Default, self.rb.ident(&modname, sp), r::ModKind::Loaded(body, r::Inline::Yes, spans)), r::AttrVec::new(), false, sp);
        module.attrs.extend(crate::tokens::parse_items(&self.sess.psess, "#[allow(non_snake_case, non_camel_case_types, unused_imports)] struct __X;", sp).into_iter().flat_map(|i| i.attrs.clone()));
        let import = crate::tokens::parse_items(&self.sess.psess, &format!("#[allow(unused_imports)] use {modname}::H as _;"), sp);
        let mut out = vec![module];
        out.extend(import);
        (assoc, out)
    }
}

pub fn member_key(m: &Item) -> Option<String> {
    match &m.kind {
        ItemKind::Func(f) => Some(mangle(&f.name.name, &param_labels(&f.params))),
        ItemKind::Var(v) => match &v.pattern.kind {
            PatternKind::Ident(id) => Some(id.name.clone()),
            _ => None,
        },
        ItemKind::Init(i) => Some(crate::index::init_mangled(i)),
        _ => None,
    }
}

impl Lcx<'_> {
    /// `#[serde(skip, default = "P::__ts_codable_default_x")]` for a stored property that
    /// decoding fills from its default value (`codable.rs`).
    fn codable_default_attr(&mut self, attrs: &[Attribute], ty: &Ident, generics: &Generics, prop: &str) -> Option<r::Attribute> {
        let a = attrs.iter().find(|a| a.path.len() == 1 && a.name.name == crate::codable::DEFAULT_ATTR)?;
        let how = match a.meta.as_deref() {
            Some([AttrArg::Path(p)]) => p.clone(),
            _ => return None,
        };
        let mut path = self.ident(ty).as_str().to_string();
        if !generics.params.is_empty() {
            let ps: Vec<&str> = generics.params.iter().map(|p| p.name.name.as_str()).collect();
            path = format!("{path}::<{}>", ps.join(", "));
        }
        let path = format!("{path}::{}", crate::codable::default_fn(prop));
        let sp = a.span;
        let default = AttrArg::Labeled(Ident { name: "default".into(), span: sp }, Box::new(AttrArg::Lit(AttrLit { kind: AttrLitKind::Str(path), span: sp })));
        let id = Ident { name: "serde".into(), span: sp };
        let serde = Attribute { name: id.clone(), path: vec![id], args: vec![], meta: Some(vec![AttrArg::Path(how), default]), call_args: None, generic_args: vec![], span: sp };
        self.rust_attrs(std::slice::from_ref(&serde)).pop()
    }

    /// `Serialize` and `Deserialize` of a `Codable` raw-value enum: its raw value, as Swift codes
    /// it, and Swift's error for a value with no case.
    fn codable_raw_value_impls(&mut self, attrs: &[Attribute], name: &Ident, raw: &Type, sp: rustc_span::Span) -> Vec<Box<r::Item>> {
        let Some(a) = attrs.iter().find(|a| a.path.len() == 1 && a.name.name == crate::codable::RAW_VALUE_ATTR) else { return vec![] };
        let wants = |t: &str| a.meta.iter().flatten().any(|m| matches!(m, AttrArg::Path(p) if p.len() == 1 && p[0].name == t));
        let raw_name = match &raw.kind {
            TypeKind::Path(segs) => segs[0].name.name.clone(),
            _ => return vec![],
        };
        let raw_rust = match raw_name.as_str() {
            "String" => "::std::string::String",
            "Character" => "char",
            n => match super::tyenv::numeric_rust(n) {
                Some(t) => t,
                None => return vec![],
            },
        };
        let ty = self.ident(name).as_str().to_string();
        let shown = &name.name;
        let mut src = String::new();
        if wants("Serialize") {
            src.push_str(&format!(
                "impl ::serde::Serialize for {ty} {{ fn serialize<__S: ::serde::Serializer>(&self, s: __S) -> ::std::result::Result<__S::Ok, __S::Error> {{ ::serde::Serialize::serialize(&self.rawValue(), s) }} }}"
            ));
        }
        if wants("Deserialize") {
            src.push_str(&format!(
                "impl<'de> ::serde::Deserialize<'de> for {ty} {{ fn deserialize<__D: ::serde::Deserializer<'de>>(d: __D) -> ::std::result::Result<Self, __D::Error> {{ \
                 let raw: {raw_rust} = ::serde::Deserialize::deserialize(d)?; \
                 let shown = ::std::format!(\"{{}}\", raw); \
                 Self::init__rawValue(raw).ok_or_else(|| <__D::Error as ::serde::de::Error>::custom(::std::format!(\"Cannot initialize {shown} from invalid {raw_name} value {{}}\", shown))) }} }}"
            ));
        }
        crate::tokens::parse_items(&self.sess.psess, &src, sp).into_iter().collect()
    }
}

/// Rust type name for an unannotated literal initializer.
pub fn literal_type(e: &Expr) -> Option<&'static str> {
    match &e.kind {
        ExprKind::Int(_) => Some("i64"),
        ExprKind::Float(_) => Some("f64"),
        ExprKind::Bool(_) => Some("bool"),
        ExprKind::Char(_) => Some("char"),
        ExprKind::Str(_) => Some("String"),
        ExprKind::Unary(UnOp::Neg, inner) => literal_type(inner),
        _ => None,
    }
}

fn sanitize(s: &str) -> String {
    s.chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect()
}

#[allow(dead_code)]
fn is_builtin_type_name(n: &str) -> bool {
    builtin_type(n).is_some()
}

/// Is this function name an operator (`+`, `==`, `+=`)?
pub fn is_operator_name(n: &str) -> bool {
    n.chars().next().is_some_and(|c| !(c.is_alphanumeric() || c == '_'))
}

/// What a Swift operator function implements: (std trait path, trait method, kind).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum OpKind {
    /// `fn add(self, rhs: R) -> Output`
    Binary,
    /// `fn add_assign(&mut self, rhs: R)`
    Compound,
    /// `fn neg(self) -> Output`
    Prefix,
    /// `PartialEq::eq`
    Eq,
    /// `PartialOrd::partial_cmp` from `<`
    Lt,
}

pub fn operator_trait(op: &str, prefix: bool) -> Option<(&'static [&'static str], &'static str, OpKind)> {
    use OpKind::*;
    Some(match (op, prefix) {
        ("-", true) => (&["std", "ops", "Neg"], "neg", Prefix),
        ("!", true) | ("~", true) => (&["std", "ops", "Not"], "not", Prefix),
        ("+", false) => (&["std", "ops", "Add"], "add", Binary),
        ("-", false) => (&["std", "ops", "Sub"], "sub", Binary),
        ("*", false) => (&["std", "ops", "Mul"], "mul", Binary),
        ("/", false) => (&["std", "ops", "Div"], "div", Binary),
        ("%", false) => (&["std", "ops", "Rem"], "rem", Binary),
        ("&", false) => (&["std", "ops", "BitAnd"], "bitand", Binary),
        ("|", false) => (&["std", "ops", "BitOr"], "bitor", Binary),
        ("^", false) => (&["std", "ops", "BitXor"], "bitxor", Binary),
        ("<<", false) => (&["std", "ops", "Shl"], "shl", Binary),
        (">>", false) => (&["std", "ops", "Shr"], "shr", Binary),
        ("+=", false) => (&["std", "ops", "AddAssign"], "add_assign", Compound),
        ("-=", false) => (&["std", "ops", "SubAssign"], "sub_assign", Compound),
        ("*=", false) => (&["std", "ops", "MulAssign"], "mul_assign", Compound),
        ("/=", false) => (&["std", "ops", "DivAssign"], "div_assign", Compound),
        ("%=", false) => (&["std", "ops", "RemAssign"], "rem_assign", Compound),
        ("&=", false) => (&["std", "ops", "BitAndAssign"], "bitand_assign", Compound),
        ("|=", false) => (&["std", "ops", "BitOrAssign"], "bitor_assign", Compound),
        ("^=", false) => (&["std", "ops", "BitXorAssign"], "bitxor_assign", Compound),
        ("<<=", false) => (&["std", "ops", "ShlAssign"], "shl_assign", Compound),
        (">>=", false) => (&["std", "ops", "ShrAssign"], "shr_assign", Compound),
        ("==", false) => (&["std", "cmp", "PartialEq"], "eq", Eq),
        ("<", false) => (&["std", "cmp", "PartialOrd"], "partial_cmp", Lt),
        _ => return None,
    })
}

/// The Rust name of the static function holding an operator's body: `ts_op_add`.
pub fn operator_fn_name(op: &str, prefix: bool) -> Option<String> {
    operator_trait(op, prefix).map(|(_, m, k)| match k {
        OpKind::Lt => "ts_op_lt".to_string(),
        _ => format!("ts_op_{m}"),
    })
}

/// `t` with `Self` replaced by `with`.
pub fn replace_self(t: &Type, with: &Type) -> Type {
    let k = match &t.kind {
        TypeKind::SelfType => return with.clone(),
        TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == "Self" && segs[0].generic_args.is_empty() => return with.clone(),
        TypeKind::Path(segs) => TypeKind::Path(
            segs.iter()
                .map(|s| PathSegment { name: s.name.clone(), generic_args: s.generic_args.iter().map(|a| replace_self(a, with)).collect() })
                .collect(),
        ),
        TypeKind::Array(e) => TypeKind::Array(Box::new(replace_self(e, with))),
        TypeKind::Optional(e) => TypeKind::Optional(Box::new(replace_self(e, with))),
        TypeKind::Dictionary(k, v) => TypeKind::Dictionary(Box::new(replace_self(k, with)), Box::new(replace_self(v, with))),
        TypeKind::Tuple(ts, ls) => TypeKind::Tuple(ts.iter().map(|t| replace_self(t, with)).collect(), ls.clone()),
        other => other.clone(),
    };
    Type { kind: k, span: t.span }
}

/// A declaration without a body (a protocol requirement) cannot have `mut` parameter patterns.
pub(super) fn strip_param_mut(params: &mut ThinVec<r::Param>) {
    for p in params.iter_mut() {
        if let r::PatKind::Ident(mode, ..) = &mut p.pat.kind {
            mode.1 = r::Mutability::Not;
        }
    }
}

impl<'a> Lcx<'a> {
    /// Is `name` the `Index` of a collection of the program (the type of its `startIndex`)?
    fn is_collection_index(&self, name: &str) -> bool {
        self.ix.member_types.values().any(|m| m.get("startIndex").and_then(type_head_name).is_some_and(|t| t == name))
    }

    /// The `==` and `<` a conformance to the core's `Strideable` gives a type that does not
    /// declare them, as Swift's `extension Strideable` does: `x == y` is
    /// `x.distance(to: copy y) == 0` and `x < y` is `x.distance(to: copy y) > 0`. (A blanket
    /// `impl<T: Strideable> PartialEq for T` in the core would conflict with every other impl.)
    fn strideable_ops(&self, conformances: &[&Type], members: &[&Item], span: rustyswift_syntax::Span) -> Vec<Item> {
        if !conformances.iter().filter_map(|c| type_head_name(c)).any(|c| self.core_protocol_refines(&c, "Strideable")) {
            return vec![];
        }
        let declared = |op: &str| members.iter().any(|m| matches!(&m.kind, ItemKind::Func(f) if f.name.name == op && m.mods.is_static && !m.mods.is_prefix));
        // (an empty span: synthesized, so `type_of` does not memoize it)
        let span = rustyswift_syntax::Span { lo: span.lo, hi: span.lo };
        let id = |n: &str| Ident { name: n.to_string(), span };
        let e = |kind: ExprKind| Expr { kind, span };
        let self_ty = Type { kind: TypeKind::SelfType, span };
        let param = |n: &str| Param { label: None, name: Some(id(n)), mode: ParamMode::Borrowing, ty: self_ty.clone(), default: None, variadic: false, escaping: false, autoclosure: false, builder: None, isolated: false, sending: false, span };
        [("==", BinOp::Eq), ("<", BinOp::Gt)]
            .into_iter()
            .filter(|(op, _)| !declared(op))
            .map(|(op, cmp)| {
                let y = e(ExprKind::Ownership(OwnershipOp::Copy, Box::new(e(ExprKind::Ident(id("y"), vec![])))));
                let callee = e(ExprKind::Member(Box::new(e(ExprKind::Ident(id("x"), vec![]))), id("distance")));
                let d = e(ExprKind::Call(Box::new(callee), vec![Arg { label: Some(id("to")), value: y, span }]));
                let body = e(ExprKind::Binary(cmp, Box::new(d), Box::new(e(ExprKind::Int("0".into())))));
                let f = FuncDecl {
                    name: id(op),
                    generics: Generics::default(),
                    params: vec![param("x"), param("y")],
                    effects: Effects::default(),
                    ret: Some(crate::index::named_type("Bool")),
                    body: Some(Block { stmts: vec![Stmt { kind: StmtKind::Return(Some(body)), span }], span }),
                };
                Item { attrs: vec![], vis: Visibility::Default, mods: Modifiers { is_static: true, ..Default::default() }, kind: ItemKind::Func(f), span }
            })
            .collect()
    }

    /// The type a conforming type's witnesses give an associated type: `enqueue(_ e: Element)`
    /// witnessed by `enqueue(_ e: T)` gives `Element = T` (methods first, then properties).
    fn infer_assoc_type(&self, proto: &str, assoc: &str, members: &[&Item]) -> Option<Type> {
        // the protocol's own index: a requirement of the core's (`Strideable`'s `distance(to:)`)
        // is read from the core's interface
        let ix = self.protocol_index(proto).unwrap_or(self.ix);
        for m in members {
            match &m.kind {
                ItemKind::Func(f) => {
                    let mangled = mangle(&f.name.name, &param_labels(&f.params));
                    for req in ix.methods_on(proto, &f.name.name) {
                        if req.mangled != mangled || req.param_types.len() != f.params.len() {
                            continue;
                        }
                        let pairs = req.param_types.iter().zip(f.params.iter().map(|p| &p.ty));
                        let rets = req.ret.iter().zip(f.ret.iter());
                        for (r, w) in pairs.chain(rets) {
                            if let Some(t) = bind_assoc(r, w, assoc) {
                                return Some(t);
                            }
                        }
                    }
                }
                ItemKind::Var(v) => {
                    let (PatternKind::Ident(id), Some(wt)) = (&v.pattern.kind, v.ty.as_ref()) else { continue };
                    if let Some(rt) = ix.member_types.get(proto).and_then(|m| m.get(&id.name))
                        && let Some(t) = bind_assoc(rt, wt, assoc)
                    {
                        return Some(t);
                    }
                }
                // a subscript witnessing a protocol's subscript requirement (#206)
                ItemKind::Subscript(w) => {
                    for req in ix.subscripts.get(proto).into_iter().flatten().filter(|r| r.params.len() == w.params.len()) {
                        let pairs = req.params.iter().map(|p| &p.ty).zip(w.params.iter().map(|p| &p.ty));
                        for (r, wt) in pairs.chain(std::iter::once((&req.ret, &w.ret))) {
                            if let Some(t) = bind_assoc(r, wt, assoc) {
                                return Some(t);
                            }
                        }
                    }
                }
                _ => {}
            }
        }
        None
    }
}

/// Rewrites `Self::X` to `<Self as P>::X`, `P` the protocol declaring `X`.
struct SelfAssocQualifier<'a> {
    /// associated type → the protocol declaring it
    declaring: Vec<(String, String)>,
    span: rustc_span::Span,
    rb: &'a crate::rb::Rb,
}

impl r::mut_visit::MutVisitor for SelfAssocQualifier<'_> {
    fn visit_ty(&mut self, t: &mut r::Ty) {
        if let r::TyKind::Path(None, p) = &t.kind
            && p.segments.len() == 2
            && p.segments[0].ident.name.as_str() == "Self"
            && p.segments[1].args.is_none()
            && let Some((assoc, proto)) = self.declaring.iter().find(|(n, _)| p.segments[1].ident.name.as_str() == n)
        {
            let sp = t.span;
            *t = *self.rb.ty_qpath(self.rb.ty_name("Self", sp), self.rb.path(&[proto], self.span), assoc, sp);
            return;
        }
        r::mut_visit::walk_ty(self, t);
    }
}

/// Match a requirement's type against a witness's: the part of `wit` where `req` names `assoc`.
pub(super) fn bind_assoc(req: &Type, wit: &Type, assoc: &str) -> Option<Type> {
    match (&req.kind, &wit.kind) {
        (TypeKind::Path(rs), _) if rs.iter().map(|s| s.name.name.as_str()).collect::<Vec<_>>() == ["Self", assoc] || (rs.len() == 1 && rs[0].name.name == assoc && rs[0].generic_args.is_empty()) => {
            Some(wit.clone())
        }
        // `T.Type` against a class's metatype (`Doc.Type`, `meta.rs`): `T` is `Doc`
        (TypeKind::Path(rs), TypeKind::Path(ws))
            if rs.len() == 2 && ws.len() == 2 && rs[0].name.name == assoc && rs[0].generic_args.is_empty() && rs[1].name.name == "Type" && ws[1].name.name == "Type" =>
        {
            Some(Type { kind: TypeKind::Path(vec![ws[0].clone()]), span: wit.span })
        }
        (TypeKind::Optional(a), TypeKind::Optional(b)) | (TypeKind::Array(a), TypeKind::Array(b)) => bind_assoc(a, b, assoc),
        (TypeKind::Dictionary(k1, v1), TypeKind::Dictionary(k2, v2)) => bind_assoc(k1, k2, assoc).or_else(|| bind_assoc(v1, v2, assoc)),
        (TypeKind::Tuple(a, _), TypeKind::Tuple(b, _)) if a.len() == b.len() => a.iter().zip(b).find_map(|(x, y)| bind_assoc(x, y, assoc)),
        (TypeKind::Function { params: p1, ret: r1, .. }, TypeKind::Function { params: p2, ret: r2, .. }) if p1.len() == p2.len() => {
            p1.iter().zip(p2).find_map(|(x, y)| bind_assoc(x, y, assoc)).or_else(|| bind_assoc(r1, r2, assoc))
        }
        (TypeKind::Path(a), TypeKind::Path(b)) if a.len() == b.len() => a.iter().zip(b).find_map(|(x, y)| {
            if x.generic_args.len() != y.generic_args.len() {
                return None;
            }
            x.generic_args.iter().zip(&y.generic_args).find_map(|(p, q)| bind_assoc(p, q, assoc))
        }),
        _ => None,
    }
}

/// An existential (`any P`) that is not copyable (`P` not in `clone_protos`), possibly inside a
/// collection, optional or tuple: not `Clone`.
fn existential_ty(t: &Type, clone_protos: &HashSet<String>) -> bool {
    match &t.kind {
        TypeKind::Any(ps) => !(ps.len() == 1 && type_head_name(&ps[0]).is_some_and(|n| clone_protos.contains(&n) || n == "AnyObject" || n == "Error")),
        TypeKind::Array(e) | TypeKind::Optional(e) => existential_ty(e, clone_protos),
        TypeKind::Dictionary(k, v) => existential_ty(k, clone_protos) || existential_ty(v, clone_protos),
        TypeKind::Tuple(ts, _) => ts.iter().any(|t| existential_ty(t, clone_protos)),
        TypeKind::Function { .. } => false,
        _ => false,
    }
}

/// A function type or an existential, possibly inside a collection, optional or tuple.
impl Lcx<'_> {
    /// Does a value of type `t` hold a closure or an `any P` through a struct or enum of the
    /// program's own (which then derives no `Debug`)? `seen`: the types on the way, for recursion.
    fn holds_underivable(&self, t: &Type, seen: &mut Vec<String>) -> bool {
        match &t.kind {
            TypeKind::Array(e) | TypeKind::Optional(e) => self.holds_underivable(e, seen),
            TypeKind::Dictionary(k, v) => self.holds_underivable(k, seen) || self.holds_underivable(v, seen),
            TypeKind::Tuple(ts, _) => ts.iter().any(|t| self.holds_underivable(t, seen)),
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = &segs[0].name.name;
                if segs[0].generic_args.iter().any(|a| underivable_ty(a) || self.holds_underivable(a, seen)) {
                    return true;
                }
                if seen.contains(n) {
                    return false;
                }
                seen.push(n.clone());
                let found = if let Some(info) = self.ix.structs.get(n) {
                    info.fields.iter().filter_map(|(_, t)| t.as_ref()).any(|t| underivable_ty(t) || self.holds_underivable(t, seen))
                } else if let Some(cases) = self.ix.enums.get(n) {
                    cases.iter().flat_map(|(_, c)| c.payload_types.iter().flatten()).any(|t| underivable_ty(t) || self.holds_underivable(t, seen))
                } else {
                    false
                };
                seen.pop();
                found
            }
            _ => false,
        }
    }
}

fn underivable_ty(t: &Type) -> bool {
    match &t.kind {
        TypeKind::Function { .. } | TypeKind::Any(_) => true,
        TypeKind::Array(e) | TypeKind::Optional(e) => underivable_ty(e),
        TypeKind::Dictionary(k, v) => underivable_ty(k) || underivable_ty(v),
        TypeKind::Tuple(ts, _) => ts.iter().any(underivable_ty),
        _ => false,
    }
}

/// The names of the `borrowing` parameters.
pub(super) fn borrow_param_names(params: &[Param]) -> crate::fx::HashSet<String> {
    params.iter().filter(|p| p.mode == ParamMode::Borrowing).filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect()
}

/// Does an initializer body delegate (`self.init(…)`) or assign `self` as a whole (`self = v`)?
/// Found in a `Debug` dump of the body, as `globals.rs` finds uses (an initializer's `self`
/// cannot occur in a nested type).
fn init_assigns_self(body: &Block) -> bool {
    let dump = format!("{body:?}");
    let delegates = dump.match_indices("Member(Expr { kind: SelfValue, span: Span {").any(|(i, _)| {
        let rest = &dump[i..];
        rest.find(" } }, Ident { name: ").is_some_and(|j| j < 80 && rest[j..].starts_with(" } }, Ident { name: \"init\""))
    });
    delegates || dump.contains("Assign(Assign, Expr { kind: SelfValue")
}

/// Is `name` read inside a closure literal that is itself inside a closure literal in `b`?
fn used_in_nested_closure(b: &Block, name: &str) -> bool {
    let mut found = false;
    super::class::walk_block(b, &mut |e| {
        if let ExprKind::Closure(outer) = &e.kind {
            super::class::walk_block(&outer.body, &mut |e2| {
                if let ExprKind::Closure(inner) = &e2.kind {
                    super::class::walk_block(&inner.body, &mut |e3| {
                        if matches!(&e3.kind, ExprKind::Ident(id, _) if id.name == name) {
                            found = true;
                        }
                        !found
                    });
                }
                !found
            });
        }
        !found
    });
    found
}

/// Whether `b` copies `name` (`copy name`).
fn copied_in(b: &Block, name: &str) -> bool {
    let mut found = false;
    super::class::walk_block(b, &mut |e| {
        if let ExprKind::Ownership(OwnershipOp::Copy, inner) = &e.kind
            && matches!(&inner.kind, ExprKind::Ident(id, _) if id.name == name)
        {
            found = true;
        }
        !found
    });
    found
}

/// Whether `b` uses `name` other than by calling it (`self.op = op`, `ops.append(op)`,
/// `return op`): an `@escaping` async parameter used so is shared from the start
/// (`ts_shared_async_fn<N>`), since a stored async closure is an `Rc` (`ty.rs`).
fn used_as_value(b: &Block, name: &str) -> bool {
    let (mut uses, mut calls) = (0, 0);
    super::class::walk_block(b, &mut |e| {
        match &e.kind {
            ExprKind::Ident(id, _) if id.name == name => uses += 1,
            ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Ident(id, _) if id.name == name) => calls += 1,
            _ => {}
        }
        true
    });
    uses > calls
}

/// Whether a closure in `b` (at any depth) uses `name`.
fn used_in_closure(b: &Block, name: &str) -> bool {
    let mut found = false;
    super::class::walk_block(b, &mut |e| {
        if let ExprKind::Closure(c) = &e.kind {
            super::class::walk_block(&c.body, &mut |e2| {
                if matches!(&e2.kind, ExprKind::Ident(id, _) if id.name == name) {
                    found = true;
                }
                !found
            });
        }
        !found
    });
    found
}

/// `return` statements of a function body, not counting those inside closures or nested
/// functions (#218).
pub fn count_returns(stmts: &[Stmt]) -> usize {
    fn in_expr(e: &Expr) -> usize {
        match &e.kind {
            ExprKind::If(i) => {
                count_returns(&i.then_block.stmts)
                    + match &i.else_branch {
                        Some(ElseBranch::If(x)) => in_expr(x),
                        Some(ElseBranch::Block(b)) => count_returns(&b.stmts),
                        None => 0,
                    }
            }
            ExprKind::Switch(s) => s.cases.iter().map(|c| count_returns(&c.body)).sum(),
            _ => 0,
        }
    }
    stmts
        .iter()
        .map(|s| match &s.kind {
            StmtKind::Return(_) => 1,
            StmtKind::Expr(e) => in_expr(e),
            StmtKind::Guard { else_block, .. } => count_returns(&else_block.stmts),
            StmtKind::While { body, .. } | StmtKind::Repeat { body, .. } | StmtKind::For { body, .. } => count_returns(&body.stmts),
            StmtKind::Do { body, catches } => count_returns(&body.stmts) + catches.iter().map(|c| count_returns(&c.body.stmts)).sum::<usize>(),
            StmtKind::Labeled(_, s) => count_returns(std::slice::from_ref(&**s)),
            StmtKind::Item(it) => match &it.kind {
                ItemKind::Stmt(s) => count_returns(std::slice::from_ref(s)),
                _ => 0,
            },
            _ => 0,
        })
        .sum()
}

impl Lcx<'_> {
    /// The parameters of a generic type that its inherent methods may print (#233): those without
    /// a `CustomStringConvertible` constraint, with the protocols they are constrained to.
    pub(super) fn describe_type_params(&self, g: &Generics) -> Option<HashMap<String, Vec<String>>> {
        let mut own: HashMap<String, Vec<String>> = HashMap::default();
        for p in &g.params {
            own.insert(p.name.name.clone(), p.bounds.iter().map(super::expr::path_key).collect());
        }
        for r in &g.where_clause {
            if let Requirement::Conforms(t, ps) = r
                && let Some(v) = own.get_mut(&super::expr::path_key(t))
            {
                v.extend(ps.iter().map(super::expr::path_key));
            }
        }
        own.retain(|_, ps| !ps.iter().any(|p| p == "CustomStringConvertible"));
        (!own.is_empty()).then_some(own)
    }
}

/// Does a lowered signature name `Self` (in a parameter or the result)?
fn mentions_self_ty(d: &r::FnDecl) -> bool {
    let has = |t: &r::Ty| rustc_ast_pretty::pprust::ty_to_string(t).split(|c: char| !c.is_alphanumeric() && c != '_').any(|w| w == "Self");
    d.inputs.iter().skip(1).any(|p| has(&p.ty)) || matches!(&d.output, r::FnRetTy::Ty(t) if has(t))
}

/// The Swift free functions and types that a std module may also export (`std::cmp::max`,
/// `std::mem::swap`, `std::iter::zip`): pinned by an explicit `use` in a file that imports a std
/// module, so the Swift meaning wins (#427). They come from the runtime's prelude, or from
/// `rustyswift_core` for [`CORE_LIBRARY_FUNCTIONS`].
const CORE_FUNCTIONS: &[&str] =
    &["abs", "assert", "ceil", "fatalError", "floor", "max", "min", "pow", "precondition", "readLine", "sqrt", "swap", "zip", "Character", "UTF8", "UTF16", "UTF32"];
/// The ones of [`CORE_FUNCTIONS`] that `rustyswift_core` (the standard library's RustySwift
/// part, `stdlib/`) defines, not the runtime.
const CORE_LIBRARY_FUNCTIONS: &[&str] = &["assert", "ceil", "fatalError", "floor", "max", "min", "pow", "precondition", "readLine", "sqrt", "swap", "zip"];

impl<'a> Lcx<'a> {
    /// Rust statements hashing `v` (a reference to a value of Swift type `t`) into `st` the way
    /// Swift does: `Double` by its bits, `Set` and `Dictionary` independently of their order,
    /// at any depth (`[String: Set<Int>]`).
    fn hash_code(&self, t: Option<&Type>, v: &str, st: &str, n: &mut usize) -> String {
        let plain = format!("::std::hash::Hash::hash({v}, {st});");
        let Some(t) = t else { return plain };
        let t = self.norm_cow(t);
        if !self.hash_needs_care(&t) {
            return plain;
        }
        *n += 1;
        let k = *n;
        let args = |t: &Type| match &t.kind {
            TypeKind::Path(segs) => segs.last().map(|s| s.generic_args.clone()).unwrap_or_default(),
            _ => vec![],
        };
        match &t.kind {
            TypeKind::Optional(i) => {
                let inner = self.hash_code(Some(i), &format!("__x{k}"), st, n);
                format!("match {v} {{ ::std::option::Option::Some(__x{k}) => {{ {st}.write_u8(1); {inner} }} ::std::option::Option::None => {st}.write_u8(0), }}")
            }
            TypeKind::Array(e) => {
                let inner = self.hash_code(Some(e), &format!("__e{k}"), st, n);
                format!("{st}.write_usize(({v}).len()); for __e{k} in ({v}).iter() {{ {inner} }}")
            }
            TypeKind::Dictionary(kt, vt) => self.hash_map_code(kt, vt, v, st, k, n),
            _ => match type_head_name(&t).as_deref() {
                Some("Double" | "Float" | "Float32" | "Float64") => format!("::rustyswift_rt::HashFloat::ts_hash_float({v}, {st});"),
                Some("Set") if let [e] = args(&t).as_slice() => {
                    let inner = self.hash_code(Some(e), &format!("__e{k}"), &format!("__h{k}"), n);
                    format!("::rustyswift_rt::ts_hash_set_by({v}, {st}, |__e{k}, __h{k}| {{ {inner} }});")
                }
                Some("Dictionary") if let [kt, vt] = args(&t).as_slice() => self.hash_map_code(kt, vt, v, st, k, n),
                _ => plain,
            },
        }
    }

    fn hash_map_code(&self, kt: &Type, vt: &Type, v: &str, st: &str, k: usize, n: &mut usize) -> String {
        let h = format!("__h{k}");
        let kc = self.hash_code(Some(kt), &format!("__k{k}"), &h, n);
        let vc = self.hash_code(Some(vt), &format!("__v{k}"), &h, n);
        format!("::rustyswift_rt::ts_hash_map_by({v}, {st}, |__k{k}, __v{k}, {h}| {{ {kc} {vc} }});")
    }

    /// Is a value of type `t` hashed other than by Rust's `Hash` (`hash_code`)?
    fn hash_needs_care(&self, t: &Type) -> bool {
        let t = self.norm_cow(t);
        match &t.kind {
            TypeKind::Optional(i) | TypeKind::Array(i) => self.hash_needs_care(i),
            TypeKind::Dictionary(..) => true,
            _ => matches!(type_head_name(&t).as_deref(), Some("Double" | "Float" | "Float32" | "Float64" | "Set" | "Dictionary")),
        }
    }
}

/// How a stored property is hashed in a synthesized `Hashable` conformance.
#[derive(Clone, Copy, PartialEq)]
enum FieldHash {
    Plain,
    /// `Double`, `Float`: by their bits
    Float,
    /// `Set`, `Dictionary`: independently of their order
    Unordered,
}

/// How a value of type `t` is hashed in a synthesized `Hashable` conformance
/// (at any depth: `[Double]?` holds floats, `[String: Set<Int>]` sets)
fn field_hash_kind(t: &Type) -> FieldHash {
    let parts: Vec<&Type> = match &t.kind {
        TypeKind::Optional(i) | TypeKind::Array(i) => vec![&**i],
        TypeKind::Dictionary(k, v) => vec![&**k, &**v],
        TypeKind::Path(segs) => segs.last().map(|s| s.generic_args.iter().collect()).unwrap_or_default(),
        _ => vec![],
    };
    let own = match (&t.kind, type_head_name(t).as_deref()) {
        (_, Some("Double" | "Float" | "Float32" | "Float64")) => FieldHash::Float,
        (TypeKind::Dictionary(..), _) | (_, Some("Set" | "Dictionary")) => FieldHash::Unordered,
        _ => FieldHash::Plain,
    };
    parts.into_iter().map(field_hash_kind).chain([own]).fold(FieldHash::Plain, |a, b| match (a, b) {
        (FieldHash::Float, _) | (_, FieldHash::Float) => FieldHash::Float,
        (FieldHash::Unordered, _) | (_, FieldHash::Unordered) => FieldHash::Unordered,
        _ => FieldHash::Plain,
    })
}

/// Is `t` the path `n.Element`?
fn is_elem_path(t: &Type, n: &str) -> bool {
    matches!(&t.kind, TypeKind::Path(s) if s.len() == 2 && s[0].name.name == n && s[1].name.name == "Element" && s[0].generic_args.is_empty() && s[1].generic_args.is_empty())
}

/// `~Copyable`, as a generic parameter's bound.
fn suppresses_copyable(b: &Type) -> bool {
    matches!(&b.kind, TypeKind::Suppressed(inner) if type_head_name(inner).as_deref() == Some("Copyable"))
}

/// Does a body cast to `Self` (`x as? Self`, `x is Self`, `x as! Self`)?
fn casts_to_self(body: &rustyswift_syntax::ast::Block) -> bool {
    !super::class::walk_block(body, &mut |e| !matches!(&e.kind, ExprKind::Cast(_, _, t) if matches!(t.kind, TypeKind::SelfType)))
}
