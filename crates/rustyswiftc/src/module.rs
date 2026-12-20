//! Modules: several `.swift` files compiled together as one crate, like a Swift module.
//!
//! - **Loading.** Every file is loaded into rustc's `SourceMap`, so a diagnostic names the file
//!   it is in. The rustyswift AST uses byte offsets; each file is parsed at its own offset from the
//!   first file's start (`parse_at`), so one [`Rb`] maps every span of every file.
//! - **One index, one lowering.** The files' items are concatenated into one [`File`]; the
//!   declaration index and the lowering see the whole module, so every top-level declaration
//!   is visible in every file (extensions, conformances and top-level `let`s included).
//! - **Top-level code** is allowed only in `main.swift` (or in the only file), as in Swift.
//! - **Access control** (`modularize`, multi-file modules only): each file becomes a private
//!   Rust module, so `private`/`fileprivate` declarations (Rust-private) are visible in their
//!   own file only. Every other declaration is `pub(crate)` (Swift's default `internal`) or
//!   `pub` (`public`). One crate-level module re-exports every file's non-private names, and
//!   each file module imports it with a glob, plus explicitly the names it mentions (an explicit
//!   import beats the runtime prelude's and `import`ed modules' globs).
//!   The crate root re-exports the `public` names, for libraries.
//! - **Libraries** (`--crate-type lib`) also get a textual interface, `lib<name>.rustyswiftmodule`
//!   next to the `.rlib`: the module's `public` declarations, sliced from the source. An
//!   `import Name` of a crate passed with `--extern Name=…/libName.rlib` loads that interface
//!   into the declaration index (`load_interfaces`), so calls get their argument labels, fields
//!   and `throws` right, while the items themselves come from the crate through `use ::Name::*`.

use crate::fx::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustc_ast as ast;
use rustc_session::Session;
use rustc_span::{BytePos, Span};
use thin_vec::ThinVec;
use rustyswift_syntax::ast::{File, Item, ItemKind, StructDecl, TypeKind, Visibility};

use crate::rb::Rb;

/// One source file of the module (or one loaded interface).
#[derive(Clone)]
pub struct Unit {
    pub path: PathBuf,
    /// offset of the file's first byte from the module's base (the first file's start)
    pub lo: u32,
    pub src: Arc<String>,
    pub file: File,
    pub is_main: bool,
}

impl Unit {
    pub fn hi(&self) -> u32 {
        self.lo + self.src.len() as u32
    }
    /// The source text of a span of this file.
    pub fn text(&self, s: rustyswift_syntax::Span) -> &str {
        let lo = s.lo.saturating_sub(self.lo) as usize;
        let hi = s.hi.saturating_sub(self.lo) as usize;
        self.src.get(lo..hi).unwrap_or("")
    }
}

/// The `.swift` files under `dir`, sorted, skipping hidden directories and `.build`.
pub fn sources_in(dir: &Path, out: &mut Vec<PathBuf>) -> std::io::Result<()> {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(dir)?.filter_map(|e| e.ok().map(|e| e.path())).collect();
    entries.sort();
    for e in entries {
        let hidden = e.file_name().and_then(|n| n.to_str()).is_some_and(|n| n.starts_with('.'));
        if e.is_dir() && !hidden {
            sources_in(&e, out)?;
        } else if e.extension().is_some_and(|x| x == "swift") {
            out.push(e);
        }
    }
    Ok(())
}

/// Parse `src` as if it started at byte `lo` of a larger text, so its spans are offsets from the
/// module's base (in time linear in the file alone).
pub fn parse_at(src: &str, lo: u32) -> (File, Vec<rustyswift_syntax::Diagnostic>) {
    rustyswift_syntax::parse_file_at(src, lo)
}

/// Load a file into the source map and parse it at its offset from `base`.
pub fn load(sess: &Session, path: &Path, base: Option<BytePos>) -> Result<(Unit, BytePos, Vec<rustyswift_syntax::Diagnostic>), String> {
    let sf = sess.source_map().load_file(path).map_err(|e| format!("couldn't read {}: {e}", path.display()))?;
    let src = sf.src.clone().ok_or_else(|| format!("couldn't read {}", path.display()))?;
    let base = base.unwrap_or(sf.start_pos);
    let lo = (sf.start_pos - base).0;
    let (file, diags) = parse_at(&src, lo);
    Ok((Unit { path: path.to_path_buf(), lo, src, file, is_main: false }, base, diags))
}

/// Top-level code outside `main.swift`, or in a library, is an error.
pub fn check_top_level(units: &[Unit], lib_only: bool, diags: &mut Vec<rustyswift_syntax::Diagnostic>) {
    for u in units {
        let Some(stmt) = u.file.items.iter().find(|i| matches!(i.kind, ItemKind::Stmt(_))) else { continue };
        if lib_only {
            diags.push(
                rustyswift_syntax::Diagnostic::error(stmt.span, "expressions are not allowed at the top level of a library")
                    .with_note("a library has no `main.swift`; move this code into a function"),
            );
        } else if !u.is_main {
            let name = u.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            diags.push(
                rustyswift_syntax::Diagnostic::error(stmt.span, "expressions are not allowed at the top level")
                    .with_note(format!("top-level code is only allowed in `main.swift`, and `{name}` is another file of the module")),
            );
        }
    }
}

/// All files' items as one file: the other files first, then `main.swift`, so top-level
/// `let`s of other files come before the program's code.
pub fn combine(units: &[Unit]) -> File {
    let mut items = vec![];
    for u in units.iter().filter(|u| !u.is_main).chain(units.iter().filter(|u| u.is_main)) {
        items.extend(u.file.items.iter().cloned());
    }
    let lo = units.iter().map(|u| u.lo).min().unwrap_or(0);
    let hi = units.iter().map(|u| u.hi()).max().unwrap_or(0);
    File { items, span: rustyswift_syntax::Span::new(lo, hi), inactive: units.iter().flat_map(|u| u.file.inactive.iter().copied()).collect(), actor_fn_types: units.iter().any(|u| u.file.actor_fn_types) }
}

// ─────────────────────────────────────────────────────────────── interfaces

pub const INTERFACE_EXT: &str = "rustyswiftmodule";

/// The module's interface: its `public` declarations, plus extensions of its public types,
/// sliced from the source.
/// The types that inference gave to stored properties written without one (`static var table =
/// defaults()`), as `: T` to write after the name in an interface: name end → text (#252).
pub fn inferred_annotations(file: &File) -> crate::fx::HashMap<u32, String> {
    fn walk(items: &[Item], out: &mut crate::fx::HashMap<u32, String>) {
        for it in items {
            let members = match &it.kind {
                ItemKind::Struct(s) | ItemKind::Class(s) => &s.members,
                ItemKind::Enum(e) => &e.members,
                ItemKind::Extension(x) => &x.members,
                _ => continue,
            };
            for m in members {
                if let ItemKind::Var(v) = &m.kind
                    && let Some(t) = &v.ty
                    // an inferred type carries the pattern's span (lower/infer.rs)
                    && t.span == v.pattern.span
                    && v.getter.is_none()
                {
                    out.insert(v.pattern.span.hi, format!(": {}", crate::lower::type_source(t)));
                }
            }
            walk(members, out);
        }
    }
    let mut out = crate::fx::HashMap::default();
    walk(&file.items, &mut out);
    out
}

pub fn interface(units: &[Unit], crate_name: &str, globals: &[String], inferred: &crate::fx::HashMap<u32, String>) -> String {
    let public_types: HashSet<String> = units
        .iter()
        .flat_map(|u| &u.file.items)
        .filter(|i| i.vis == Visibility::Public)
        .filter_map(|i| match &i.kind {
            ItemKind::Struct(s) | ItemKind::Class(s) => Some(s.name.name.clone()),
            ItemKind::Enum(e) => Some(e.name.name.clone()),
            ItemKind::Protocol(p) => Some(p.name.name.clone()),
            _ => None,
        })
        .collect();
    let mut out = format!("// rustyswift module interface of `{crate_name}`: its public declarations (generated by rustyswiftc)\n");
    for u in units {
        let name = u.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let mut wrote = false;
        for it in &u.file.items {
            // a hoisted nested type is written as part of its enclosing type (#295)
            let hoisted = match &it.kind {
                ItemKind::Struct(s) | ItemKind::Class(s) => crate::nested::is_hoisted(&s.name.name),
                ItemKind::Enum(e) => crate::nested::is_hoisted(&e.name.name),
                ItemKind::Protocol(p) => crate::nested::is_hoisted(&p.name.name),
                _ => false,
            };
            let keep = !hoisted
                && match &it.kind {
                    ItemKind::Func(_) | ItemKind::Struct(_) | ItemKind::Class(_) | ItemKind::Enum(_) | ItemKind::Protocol(_) | ItemKind::TypeAlias(_) => {
                        it.vis == Visibility::Public
                    }
                    ItemKind::Extension(x) => crate::index::type_head_name(&x.ty).is_some_and(|n| public_types.contains(&n)) && matches!(x.ty.kind, TypeKind::Path(_)),
                    _ => false,
                };
            if keep {
                if !wrote {
                    out.push_str(&format!("\n// {name}\n"));
                    wrote = true;
                }
                // with the inferred types of unannotated stored properties: a client cannot
                // work them out from an initializer that calls internal code (#252)
                let mut at = it.span.lo;
                let mut ends: Vec<u32> = inferred.keys().copied().filter(|e| *e > it.span.lo && *e <= it.span.hi).collect();
                ends.sort();
                for e in ends {
                    push_active(&mut out, u, rustyswift_syntax::Span::new(at, e));
                    out.push_str(&inferred[&e]);
                    at = e;
                }
                push_active(&mut out, u, rustyswift_syntax::Span::new(at, it.span.hi));
                out.push('\n');
            }
        }
    }
    // the custom operators the library declares (`infix operator <>: AdditionPrecedence`):
    // a client parses its uses of them with their precedence
    let ops = rustyswift_syntax::operator_decls(units.iter().map(|u| u.src.as_str()));
    if !ops.is_empty() {
        out.push_str("\n// operators\n");
        out.push_str(&ops.render());
    }
    // public global variables, with their types (their initializers stay in the library, #241)
    if !globals.is_empty() {
        out.push_str("\n// global variables\n");
        for g in globals {
            out.push_str(g);
            out.push('\n');
        }
    }
    out
}

/// The text of `span` without what conditional compilation left out (`File::inactive`): an
/// interface holds the declarations the library was compiled with, not its `#if` blocks.
fn push_active(out: &mut String, u: &Unit, span: rustyswift_syntax::Span) {
    let mut at = span.lo;
    for r in u.file.inactive.iter().filter(|r| r.hi > span.lo && r.lo < span.hi) {
        if r.lo > at {
            out.push_str(u.text(rustyswift_syntax::Span::new(at, r.lo)));
        }
        at = at.max(r.hi);
    }
    if at < span.hi {
        out.push_str(u.text(rustyswift_syntax::Span::new(at, span.hi)));
    }
}

/// Where the interface of the crate being built goes: next to the output file
/// (`libfoo.rlib` → `libfoo.rustyswiftmodule`), else `<out-dir>/lib<crate>.rustyswiftmodule`.
pub fn interface_path(sess: &Session, crate_name: &str) -> PathBuf {
    if let Some(rustc_session::config::OutFileName::Real(p)) = &sess.io.output_file {
        return p.with_extension(INTERFACE_EXT);
    }
    let dir = sess.io.output_dir.clone().unwrap_or_default();
    dir.join(format!("lib{crate_name}.{INTERFACE_EXT}"))
}

/// The interface file of an `--extern` crate, if it is a rustyswift library.
pub fn find_interface(sess: &Session, name: &str) -> Option<PathBuf> {
    let entry = sess.opts.externs.get(name)?;
    let mut cands = vec![];
    if let rustc_session::config::ExternLocation::ExactPaths(paths) = &entry.location {
        for p in paths {
            cands.push(p.original().with_extension(INTERFACE_EXT));
            cands.push(p.canonicalized().with_extension(INTERFACE_EXT));
        }
    }
    for sp in &sess.opts.search_paths {
        cands.push(sp.dir.join(format!("lib{name}.{INTERFACE_EXT}")));
    }
    cands.into_iter().find(|p| p.is_file())
}

/// Load the interfaces of the rustyswift libraries the module imports. Returns their units (to be
/// indexed, not lowered).
pub fn load_interfaces(sess: &Session, base: BytePos, units: &[Unit], diags: &mut Vec<rustyswift_syntax::Diagnostic>) -> Vec<Unit> {
    let mut seen = HashSet::default();
    let mut out = vec![];
    for it in units.iter().flat_map(|u| &u.file.items) {
        let ItemKind::Import(path) = &it.kind else { continue };
        let Some(first) = path.first() else { continue };
        if !seen.insert(first.name.clone()) {
            continue;
        }
        let Some(p) = find_interface(sess, &first.name) else { continue };
        match load(sess, &p, Some(base)) {
            Ok((u, _, d)) => {
                if d.iter().any(|d| d.level == rustyswift_syntax::diag::Level::Error) {
                    diags.push(rustyswift_syntax::Diagnostic::error(first.span, format!("the interface of module `{}` ({}) does not parse", first.name, p.display())));
                    diags.extend(d);
                    continue;
                }
                out.push(u);
            }
            Err(e) => diags.push(rustyswift_syntax::Diagnostic::error(first.span, e)),
        }
    }
    out
}

/// The type names an interface declares (so the lowering treats them as another crate's).
pub fn declared_types(units: &[Unit]) -> HashSet<String> {
    let mut out = HashSet::default();
    for u in units {
        for it in &u.file.items {
            match &it.kind {
                ItemKind::Struct(s) | ItemKind::Class(s) => out.insert(s.name.name.clone()),
                ItemKind::Enum(e) => out.insert(e.name.name.clone()),
                ItemKind::Protocol(p) => out.insert(p.name.name.clone()),
                ItemKind::TypeAlias(t) => out.insert(t.name.name.clone()),
                _ => false,
            };
        }
    }
    out
}

// ─────────────────────────────────────────────────────────────── access control

/// Spans of the `private`/`fileprivate` declarations (top level and members).
pub fn private_spans(rb: &Rb, items: &[Item], out: &mut HashSet<(BytePos, BytePos)>) {
    // the (hoisted) nested types of such a struct, which its defaults may construct there
    // too (`private var heap = Heap<Entry>(…)`)
    let built: Vec<String> = items
        .iter()
        .filter_map(|it| match &it.kind {
            ItemKind::Struct(s) if implicit_init_builds_private(s) => Some(format!("{}__nested__", s.name.name)),
            _ => None,
        })
        .collect();
    for it in items {
        let nested_in_built = type_item_name(it).is_some_and(|n| built.iter().any(|b| n.starts_with(b.as_str())));
        if matches!(it.vis, Visibility::Private | Visibility::FilePrivate) && !nested_in_built {
            let sp = rb.sp(it.span);
            out.insert((sp.lo(), sp.hi()));
        }
        match &it.kind {
            // A struct whose stored properties all have defaults and that declares no `init` has
            // an internal `init()`, which any file may call (`Engine()`); it is lowered where it
            // is called, as a struct expression, so its `private` stored properties are
            // `pub(crate)` fields. (Other uses of them are still Swift's error, `access.rs`.)
            // (and so for `fileprivate` ones)
            ItemKind::Struct(s) if implicit_init_builds_private(s) => {
                let fields: Vec<Item> = s.members.iter().filter(|m| !(is_private(m) && is_stored(m))).cloned().collect();
                private_spans(rb, &fields, out)
            }
            ItemKind::Struct(s) | ItemKind::Class(s) => private_spans(rb, &s.members, out),
            ItemKind::Enum(e) => private_spans(rb, &e.members, out),
            ItemKind::Protocol(p) => private_spans(rb, &p.members, out),
            ItemKind::Extension(x) => private_spans(rb, &x.members, out),
            _ => {}
        }
    }
}

fn type_item_name(it: &Item) -> Option<&str> {
    match &it.kind {
        ItemKind::Struct(s) | ItemKind::Class(s) => Some(&s.name.name),
        ItemKind::Enum(e) => Some(&e.name.name),
        _ => None,
    }
}

fn is_stored(m: &Item) -> bool {
    matches!(&m.kind, ItemKind::Var(v) if !m.mods.is_static && v.getter.is_none())
}

/// Does the struct have an implicit `init()` that sets a `private` / `fileprivate` stored property?
fn implicit_init_builds_private(s: &StructDecl) -> bool {
    !s.members.iter().any(|m| matches!(m.kind, ItemKind::Init(_)))
        && s.members.iter().filter(|m| is_stored(m)).all(|m| matches!(&m.kind, ItemKind::Var(v) if v.init.is_some()))
        && s.members.iter().any(|m| is_private(m) && is_stored(m))
}

fn is_private(m: &Item) -> bool {
    matches!(m.vis, Visibility::Private | Visibility::FilePrivate)
}

fn pub_crate(sp: Span) -> ast::Visibility {
    let path = ast::Path::from_ident(rustc_span::Ident::new(rustc_span::kw::Crate, sp));
    ast::Visibility {
        kind: ast::VisibilityKind::Restricted { path: Box::new(path), id: ast::DUMMY_NODE_ID, shorthand: true },
        span: sp.shrink_to_lo(),
    }
}

struct Files {
    ranges: Vec<(BytePos, BytePos)>,
    main: usize,
}

impl Files {
    fn of(&self, sp: Span) -> usize {
        if sp.is_dummy() {
            return self.main;
        }
        self.ranges.iter().position(|(lo, hi)| *lo <= sp.lo() && sp.lo() <= *hi).unwrap_or(self.main)
    }
}

/// Internal (not private) declarations are `pub(crate)`. `in_file` is the file of the module the
/// declaration ends up in: a `private` member of an extension in another file is lowered into
/// the type's `impl`, so it stays visible crate-wide (looser than Swift).
fn set_vis(vis: &mut ast::Visibility, sp: Span, private: &HashSet<(BytePos, BytePos)>, files: &Files, in_file: usize) {
    if !matches!(vis.kind, ast::VisibilityKind::Inherited) {
        return;
    }
    if private.contains(&(sp.lo(), sp.hi())) && files.of(sp) == in_file {
        return;
    }
    *vis = pub_crate(sp);
}

fn fix_item(it: &mut ast::Item, private: &HashSet<(BytePos, BytePos)>, files: &Files, in_file: usize) {
    let sp = it.span;
    match &mut it.kind {
        ast::ItemKind::Fn(_)
        | ast::ItemKind::Enum(..)
        | ast::ItemKind::Union(..)
        | ast::ItemKind::Trait(_)
        | ast::ItemKind::TyAlias(_)
        | ast::ItemKind::Const(_)
        | ast::ItemKind::Static(_) => set_vis(&mut it.vis, sp, private, files, in_file),
        ast::ItemKind::Struct(_, _, data) => {
            let fields = match data {
                ast::VariantData::Struct { fields, .. } | ast::VariantData::Tuple(fields, _) => &mut fields[..],
                ast::VariantData::Unit(_) => &mut [],
            };
            for f in fields {
                set_vis(&mut f.vis, f.span, private, files, in_file);
            }
            set_vis(&mut it.vis, sp, private, files, in_file);
        }
        ast::ItemKind::Impl(imp) if imp.of_trait.is_none() => {
            for a in imp.items.iter_mut() {
                set_vis(&mut a.vis, a.span, private, files, in_file);
            }
        }
        _ => {}
    }
}

/// The name an item declares in the type or value namespace, if it can be imported.
fn declared_name(it: &ast::Item) -> Option<rustc_span::Ident> {
    match &it.kind {
        ast::ItemKind::Fn(f) => Some(f.ident),
        ast::ItemKind::Struct(id, ..) | ast::ItemKind::Enum(id, ..) | ast::ItemKind::Union(id, ..) => Some(*id),
        ast::ItemKind::Trait(t) => Some(t.ident),
        ast::ItemKind::TyAlias(t) => Some(t.ident),
        ast::ItemKind::Const(c) => Some(c.ident),
        ast::ItemKind::Static(s) => Some(s.ident),
        _ => None,
    }
}

fn mod_name(path: &Path, i: usize) -> String {
    let stem: String = path.file_stem().and_then(|s| s.to_str()).unwrap_or("file").chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect();
    format!("__file{i}_{stem}")
}

/// `use ::rustyswift_rt::prelude::*;` or `use ::rustyswift_core::*;`: which of the two crates.
fn prelude_use(it: &ast::Item) -> Option<&'static str> {
    let ast::ItemKind::Use(t) = &it.kind else { return None };
    if !matches!(t.kind, ast::UseTreeKind::Glob(_)) {
        return None;
    }
    t.prefix.segments.iter().find_map(|s| match s.ident.name.as_str() {
        "rustyswift_rt" => Some("rustyswift_rt"),
        "rustyswift_core" => Some("rustyswift_core"),
        _ => None,
    })
}

/// `Lib.f()` and `Lib.Point` keep their library: the path to the name whose module qualifier
/// `strip_module_qualifiers` dropped (#265) becomes `::Lib::f`, so two imported libraries can
/// declare the same name and the qualifier picks one, as in Swift.
pub fn qualify_library_paths(rb: &Rb, krate: &mut ast::Crate, qualified: &HashMap<u32, (String, String)>, libraries: &[String]) {
    let mut by_pos: HashMap<BytePos, (String, String)> = HashMap::default();
    for (lo, (m, name)) in qualified {
        if libraries.contains(m) {
            by_pos.insert(rb.base + BytePos(*lo), (m.clone(), name.clone()));
        }
    }
    if by_pos.is_empty() {
        return;
    }
    let mut q = Qualifier { by_pos };
    for it in krate.items.iter_mut() {
        rustc_ast::mut_visit::MutVisitor::visit_item(&mut q, it);
    }
}

struct Qualifier {
    by_pos: HashMap<BytePos, (String, String)>,
}

impl rustc_ast::mut_visit::MutVisitor for Qualifier {
    fn visit_path(&mut self, path: &mut ast::Path) {
        if let Some(first) = path.segments.first_mut()
            && first.ident.name != rustc_span::symbol::kw::PathRoot
            && let Some((m, name)) = self.by_pos.get(&first.ident.span.lo()).or_else(|| self.by_pos.get(&path.span.lo()))
        {
            let seg = first.ident.name;
            let seg = seg.as_str();
            if seg.starts_with(crate::lower::globals::CELLS) {
                // a library's global: its own static of cells (`__tsG_Lib.x`)
                first.ident.name = rustc_span::Symbol::intern(&format!("{}{m}", crate::lower::globals::CELLS));
            } else if seg == name || seg.strip_prefix(name.as_str()).is_some_and(|r| r.starts_with("_ts")) {
                let sp = first.ident.span.shrink_to_lo();
                let module = ast::PathSegment::from_ident(rustc_span::Ident::from_str_and_span(m, sp));
                path.segments.insert(0, module);
                path.segments.insert(0, ast::PathSegment::path_root(sp));
            }
        }
        rustc_ast::mut_visit::walk_path(self, path);
    }
}

/// The module that re-exports every file's non-private names (see [`modularize`]). The `·` is a
/// character no Swift identifier the lexer accepts can contain, so no declaration can collide
/// with it; rustc takes any symbol in an AST it is given.
const ALL_MOD: &str = "__rustyswift·module";
/// The module that re-exports every file's non-private traits: each file imports it with a
/// glob, as a method call needs its trait in scope without naming it.
const TRAITS_MOD: &str = "__rustyswift·traits";

/// Every identifier an item mentions: in paths, and in the tokens of macro calls (`format!`).
#[derive(Default)]
struct Mentions {
    names: HashSet<rustc_span::Symbol>,
}

impl Mentions {
    fn tokens(&mut self, ts: &rustc_ast::tokenstream::TokenStream) {
        for tt in ts.iter() {
            match tt {
                rustc_ast::tokenstream::TokenTree::Token(t, _) => {
                    match t.kind {
                        rustc_ast::token::TokenKind::Ident(name, _) => {
                            self.names.insert(name);
                        }
                        // a derive's helper named by a string that it calls as a path:
                        // `@serde(default: "max")` lowers to `#[serde(default = "max")]`
                        rustc_ast::token::TokenKind::Literal(rustc_ast::token::Lit { kind: rustc_ast::token::LitKind::Str, symbol, .. }) => {
                            for seg in symbol.as_str().split("::") {
                                self.names.insert(rustc_span::Symbol::intern(seg.trim()));
                            }
                        }
                        _ => {}
                    }
                }
                rustc_ast::tokenstream::TokenTree::Delimited(_, _, _, inner) => self.tokens(inner),
            }
        }
    }
}

impl<'a> rustc_ast::visit::Visitor<'a> for Mentions {
    fn visit_ident(&mut self, ident: &'a rustc_span::Ident) {
        self.names.insert(ident.name);
    }
    fn visit_mac_call(&mut self, mac: &'a ast::MacCall) {
        self.tokens(&mac.args.tokens);
        rustc_ast::visit::walk_mac(self, mac);
    }
    fn visit_attribute(&mut self, attr: &'a ast::Attribute) {
        if let ast::AttrKind::Normal(item) = &attr.kind
            && let ast::AttrArgs::Delimited(d) = &item.item.args
        {
            self.tokens(&d.tokens);
        }
        rustc_ast::visit::walk_attribute(self, attr);
    }
}

/// Split a lowered multi-file crate into one Rust module per file (see the module docs).
pub fn modularize(sess: &Session, rb: &Rb, units: &[Unit], private: &HashSet<(BytePos, BytePos)>, krate: &mut ast::Crate) {
    let files = Files { ranges: units.iter().map(|u| (rb.base + BytePos(u.lo), rb.base + BytePos(u.hi()))).collect(), main: units.iter().position(|u| u.is_main).unwrap_or(0) };
    let names: Vec<String> = units.iter().enumerate().map(|(i, u)| mod_name(&u.path, i)).collect();
    let mut per_file: Vec<ThinVec<Box<ast::Item>>> = units.iter().map(|_| ThinVec::new()).collect();
    let mut prelude: Vec<Box<ast::Item>> = vec![];
    for mut it in std::mem::take(&mut krate.items) {
        if let Some(c) = prelude_use(&it)
            && !prelude.iter().any(|p| prelude_use(p) == Some(c))
        {
            prelude.push(it);
            continue;
        }
        // the program's `main` (its body can start with another file's top-level `let`s)
        let is_main = matches!(&it.kind, ast::ItemKind::Fn(fun) if fun.ident.name.as_str() == "main");
        let f = if is_main { files.main } else { files.of(it.span) };
        fix_item(&mut it, private, &files, f);
        per_file[f].push(it);
    }

    // names each file exports to the others; a name declared in two files is a redeclaration
    let mut exported: Vec<Vec<rustc_span::Ident>> = vec![vec![]; units.len()];
    let mut public: Vec<Vec<rustc_span::Ident>> = vec![vec![]; units.len()];
    let mut first: HashMap<rustc_span::Symbol, (usize, Span)> = HashMap::default();
    for (f, items) in per_file.iter().enumerate() {
        for it in items {
            let Some(id) = declared_name(it) else { continue };
            if matches!(it.vis.kind, ast::VisibilityKind::Inherited) {
                continue;
            }
            if let Some((g, prev)) = first.get(&id.name) {
                if *g != f {
                    sess.dcx()
                        .struct_span_err(it.span, format!("invalid redeclaration of `{}`", id.name))
                        .with_span_label(*prev, format!("`{}` previously declared here", id.name))
                        .emit();
                }
                continue;
            }
            first.insert(id.name, (f, it.span));
            exported[f].push(id);
            if matches!(it.vis.kind, ast::VisibilityKind::Public) {
                public[f].push(id);
            }
        }
    }

    // every name each file declares itself (a private one too): not imported from elsewhere
    let traits_of: Vec<HashSet<rustc_span::Symbol>> =
        per_file.iter().map(|items| items.iter().filter(|it| matches!(it.kind, ast::ItemKind::Trait(_))).filter_map(|it| declared_name(it)).map(|id| id.name).collect()).collect();
    let own: Vec<HashSet<rustc_span::Symbol>> = per_file.iter().map(|items| items.iter().filter_map(|it| declared_name(it)).map(|id| id.name).collect()).collect();
    let allow = |sp: Span| rb.attr_list(sess, "allow", &["unused_imports", "private_interfaces", "private_bounds"], false, sp);
    let crate_sp = krate.spans.inner_span.shrink_to_lo();
    // One module re-exports every file's non-private names (`pub(crate) use crate::f::Name;`),
    // and each file imports explicitly the other files' names it mentions from it. Only the
    // traits come in by a glob (of a second module), as a method call needs its trait in scope
    // without naming it: rustc copies every name of a glob into each importing module, so a
    // glob of all names made resolution files × names (4.2 s of a 300-file module, now 1.1 s).
    let mut all: ThinVec<Box<ast::Item>> = ThinVec::new();
    let mut traits: ThinVec<Box<ast::Item>> = ThinVec::new();
    let mut by_name: HashSet<rustc_span::Symbol> = HashSet::default();
    for (g, ids) in exported.iter().enumerate() {
        for id in ids {
            by_name.insert(id.name);
            let mut u = rb.use_simple(rb.path(&["crate", &names[g], id.name.as_str()], crate_sp), crate_sp);
            u.vis = pub_crate(crate_sp);
            if traits_of[g].contains(&id.name) {
                traits.push(u.clone());
            }
            all.push(u);
        }
    }
    let mut root: ThinVec<Box<ast::Item>> = ThinVec::new();
    for (name, items) in [(ALL_MOD, all), (TRAITS_MOD, traits)] {
        let spans = ast::ModSpans { inner_span: krate.spans.inner_span, inject_use_span: crate_sp };
        let mut m = rb.item(ast::ItemKind::Mod(ast::Safety::Default, rb.ident(name, crate_sp), ast::ModKind::Loaded(items, ast::Inline::Yes, spans)), ast::AttrVec::new(), false, crate_sp);
        m.attrs.push(allow(crate_sp));
        root.push(m);
    }
    for (f, items) in per_file.into_iter().enumerate() {
        let sp = files.ranges.get(f).map(|(lo, hi)| Span::new(*lo, *hi, rustc_span::SyntaxContext::root(), None)).unwrap_or(krate.spans.inner_span);
        let at = sp.shrink_to_lo();
        let mut body: ThinVec<Box<ast::Item>> = ThinVec::new();
        body.extend(prelude.iter().cloned());
        body.push(rb.item(ast::ItemKind::Use(ast::UseTree { prefix: rb.path(&["crate", TRAITS_MOD], at), kind: ast::UseTreeKind::Glob(at) }), ast::AttrVec::new(), false, at));
        let mut mentioned = Mentions::default();
        for it in &items {
            rustc_ast::visit::Visitor::visit_item(&mut mentioned, it);
        }
        let mut wanted: Vec<rustc_span::Symbol> = mentioned.names.into_iter().filter(|n| by_name.contains(n) && !own[f].contains(n)).collect();
        wanted.sort_by(|a, b| a.as_str().cmp(b.as_str()));
        for name in wanted {
            body.push(rb.use_simple(rb.path(&["crate", ALL_MOD, name.as_str()], at), at));
        }
        let has_main = items.iter().any(|it| matches!(&it.kind, ast::ItemKind::Fn(fun) if fun.ident.name.as_str() == "main"));
        body.extend(items);
        let mod_id = rb.ident(&names[f], at);
        let spans = ast::ModSpans { inner_span: sp, inject_use_span: at };
        let mut m = rb.item(ast::ItemKind::Mod(ast::Safety::Default, mod_id, ast::ModKind::Loaded(body, ast::Inline::Yes, spans)), ast::AttrVec::new(), false, sp);
        m.attrs.push(allow(at));
        root.push(m);
        if has_main && f == files.main {
            // (unused in a library, whose top-level code never runs)
            let mut u = rb.use_simple(rb.path(&["crate", &names[f], "main"], at), at);
            u.attrs.push(allow(at));
            root.push(u);
        }
        for id in &public[f] {
            let mut u = rb.use_simple(rb.path(&["crate", &names[f], id.name.as_str()], id.span), id.span);
            u.vis = rb.vis(true, id.span);
            root.push(u);
        }
    }
    krate.items = root;
}
