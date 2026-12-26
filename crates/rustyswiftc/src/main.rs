//! `rustyswiftc` – the rustyswift compiler: a Swift-syntax frontend running inside rustc.
//!
//! Usage: `rustyswiftc file.swift [-o out] [-D NAME] [--emit-ast-debug] [--emit-implicit-copies] [--no-implicit-copies] [-W implicit-copy] [-W unneeded-copy] [--threads <N | auto>] [-swift-version <5 | 6>] [-strict-concurrency=complete] [--ide-facts <file>] [any rustc flags…]`
//!
//! Our parser builds a `rustc_ast::Crate` in memory (spans point into the `.swift`
//! file); rustc does expansion, resolution, type checking, borrow checking and codegen.

#![feature(rustc_private)]

extern crate rustc_ast;
extern crate rustc_ast_pretty;
extern crate rustc_driver;
extern crate rustc_errors;
extern crate rustc_hir;
extern crate rustc_interface;
extern crate rustc_lint_defs;
extern crate rustc_middle;
extern crate rustc_parse;
extern crate rustc_session;
extern crate rustc_span;
extern crate thin_vec;
// rustc's own allocator: the `rustc` binary links jemalloc in place of the system malloc, and
// a driver that doesn't spends a large share of its time in glibc's malloc and free (rustc's
// passes and our lowering allocate heavily). The sysroot's jemalloc defines the unprefixed
// `malloc` family on Linux, so linking it is enough; the statics below keep it linked.
#[cfg(target_os = "linux")]
extern crate tikv_jemalloc_sys as jemalloc_sys;

mod diagnostics;
mod fx;
mod file_private;
mod ide;
mod inherit;
mod inferred_reqs;
mod codable;
mod lazy_props;
mod observed_props;
mod wrappers;
mod index;
mod liveness;
mod lower;
mod member_where;
mod module;
mod local_types;
mod nested;
mod same_type;
mod stdlib_core;
mod overloads;
mod result_builders;
mod rb;
mod tokens;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use rustc_driver::{Callbacks, Compilation};
use rustc_interface::interface;
use rustc_session::config::Input;
use rustc_span::FileName;
use rustyswift_syntax::diag::Level;

struct RustySwiftCallbacks {
    /// the module's source files (one, or several compiled together)
    inputs: Vec<PathBuf>,
    /// the crate name to use when none is given (`--crate-name`)
    default_name: String,
    dump_ast: bool,
    /// `--emit-implicit-copies`: print the moves that implicit copies would turn into copies
    /// (`liveness.rs`); the generated code does not change
    emit_copies: bool,
    /// `--implicit-copies` (or `RUSTYSWIFT_IMPLICIT_COPIES=1`): a move followed by a use of the same
    /// binding is a copy (`lower/copies.rs`); off by default
    implicit_copies: bool,
    /// the `implicit-copy` lint's level (`-W implicit-copy`); `None`: allowed
    copy_lint: Option<rustyswift_syntax::diag::Level>,
    /// the `unneeded-copy` lint's level (`-W unneeded-copy`); `None`: allowed
    unneeded_lint: Option<rustyswift_syntax::diag::Level>,
    /// with `implicit_copies`: the parameters inferred `borrowing`
    inferred_params: crate::fx::HashSet<rustyswift_syntax::Span>,
    /// the interface of a library, written once analysis succeeds
    interface: Option<(PathBuf, String)>,
    /// `--ide-facts <file>`: definitions and types for editors (`ide.rs`)
    ide_facts: Option<PathBuf>,
    /// `String` arguments of Rust calls that rustc wants borrowed (`diagnostics::borrow_probe`)
    borrow_args: crate::fx::HashSet<rustyswift_syntax::Span>,
    /// lent temporaries rustc found dropped while still borrowed (`diagnostics::borrow_probe`)
    hoist_args: crate::fx::HashSet<rustyswift_syntax::Span>,
    /// compiling the standard library's RustySwift part itself (`stdlib_core.rs`)
    core_mode: bool,
    /// the interface of the standard library's RustySwift part (`librustyswift_core.rustyswiftmodule`)
    core_interface: Option<PathBuf>,
    /// `-D NAME`: the custom conditions of `#if` (`DEBUG` is added in a debug build)
    defines: Vec<String>,
    /// `--threads N`: the threaded executor with `N` workers (`0`: one per CPU)
    threads: Option<usize>,
    /// region isolation's checks: Swift 6's errors with `-swift-version 6`, warnings with
    /// `--threads` or `-strict-concurrency=complete` (`lower/region.rs`)
    region_mode: lower::region::RegionMode,
}

impl Callbacks for RustySwiftCallbacks {
    fn config(&mut self, config: &mut interface::Config) {
        // rustc's own parser runs on `config.input` before our callback: give it an empty stub.
        config.input = Input::Str { name: FileName::Custom("rustyswift-stub".into()), input: String::new() };
        config.opts.edition = rustc_span::edition::Edition::Edition2024;
        if config.opts.crate_name.is_none() {
            let name: String = self.default_name.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect();
            config.opts.crate_name = Some(name);
        }
        // Render rustc's diagnostics in Swift terms (see `diagnostics/mod.rs`).
        // `RUSTYSWIFT_RUST_DIAGNOSTICS=1` shows rustc's original output, for debugging the lowering.
        let opts = config.opts.clone();
        config.psess_created = Some(Box::new(move |psess| {
            let em = diagnostics::emitter(&opts, psess.clone_source_map());
            psess.dcx().set_emitter(em);
        }));
    }

    fn after_crate_root_parsing(&mut self, compiler: &interface::Compiler, krate: &mut rustc_ast::Crate) -> Compilation {
        // `#if` is evaluated by the parser against the session's target (`if_config`)
        let config = build_config(&compiler.sess, &self.defines);
        rustyswift_syntax::ifconfig::with_build_config(config, || self.lower_crate(compiler, krate))
    }

    fn after_analysis<'tcx>(&mut self, compiler: &interface::Compiler, tcx: rustc_middle::ty::TyCtxt<'tcx>) -> Compilation {
        if let Some(path) = &self.ide_facts
            && let Err(e) = ide::write(tcx, path)
        {
            compiler.sess.dcx().err(format!("couldn't write the IDE facts {}: {e}", path.display()));
        }
        if let Some((path, text)) = self.interface.take()
            && let Err(e) = std::fs::write(&path, text)
        {
            compiler.sess.dcx().err(format!("couldn't write the module interface {}: {e}", path.display()));
        }
        Compilation::Continue
    }
}

/// The build configuration of `#if` (`rustyswift_syntax::ifconfig`): the session's target cfg
/// (`target_os`, `target_arch`, …), the `-D` conditions plus `DEBUG` when debug assertions are on
/// (a build without `-O`, as `rustyswift build` and `run` make by default), and the modules
/// `canImport` finds: Rust's standard crates, `--extern` crates, and the libraries (a `.rlib` or a
/// RustySwift interface) in a `-L` directory. See `docs/design/decisions/if-config.md`.
fn build_config(sess: &rustc_session::Session, defines: &[String]) -> rustyswift_syntax::ifconfig::BuildConfig {
    let cfg = &sess.config;
    let value = |key: &str| cfg.iter().find(|(k, v)| k.as_str() == key && v.is_some()).and_then(|(_, v)| v.map(|v| v.as_str().to_string()));
    let mut flags: std::collections::HashSet<String> = defines.iter().cloned().collect();
    if cfg.iter().any(|(k, v)| k.as_str() == "debug_assertions" && v.is_none()) {
        flags.insert("DEBUG".into());
    }
    let externs: crate::fx::HashSet<String> = sess.opts.externs.iter().map(|(name, _)| name.clone()).collect();
    let dirs: Vec<PathBuf> = sess.opts.search_paths.iter().map(|sp| sp.dir.to_path_buf()).collect();
    let own = sess.opts.crate_name.clone();
    rustyswift_syntax::ifconfig::BuildConfig {
        os: value("target_os").unwrap_or_default(),
        arch: value("target_arch").unwrap_or_default(),
        abi: value("target_abi").unwrap_or_default(),
        little_endian: value("target_endian").is_none_or(|e| e == "little"),
        pointer_width: value("target_pointer_width").and_then(|w| w.parse().ok()).unwrap_or(64),
        flags,
        can_import: std::rc::Rc::new(move |path: &[String]| {
            let Some(name) = path.first() else { return false };
            rustyswift_syntax::ifconfig::always_importable(path)
                || externs.contains(name)
                || own.as_ref() == Some(name)
                || dirs.iter().any(|d| {
                    d.join(format!("lib{name}.{}", module::INTERFACE_EXT)).is_file()
                        || d.join(format!("lib{name}.rlib")).is_file()
                        || std::fs::read_dir(d).is_ok_and(|rd| {
                            rd.filter_map(|e| e.ok()).any(|e| e.file_name().to_str().is_some_and(|f| f.starts_with(&format!("lib{name}-")) && f.ends_with(".rlib")))
                        })
                })
        }),
    }
}

impl RustySwiftCallbacks {
    fn lower_crate(&mut self, compiler: &interface::Compiler, krate: &mut rustc_ast::Crate) -> Compilation {
        let sess = &compiler.sess;
        let mut timer = PassTimer::new(sess.opts.unstable_opts.time_passes);
        // 1. load every file into the source map, then lex + parse each at its offset
        let mut units = vec![];
        let mut base = None;
        let mut errors = false;
        let mut parse_diags = vec![];
        // a custom operator declared in one file is used in the others: the parser of each file
        // knows the whole module's `operator` and `precedencegroup` declarations
        // (and the operators of the libraries it imports, from their interfaces)
        let mut sources: Vec<String> = self.inputs.iter().filter_map(|p| std::fs::read_to_string(p).ok()).collect();
        let imported: std::collections::BTreeSet<String> = sources.iter().flat_map(|s| rustyswift_syntax::imported_modules(s)).collect();
        for m in imported {
            if let Some(p) = module::find_interface(sess, &m)
                && let Ok(text) = std::fs::read_to_string(p)
            {
                sources.push(text);
            }
        }
        if self.inputs.len() == 1 && sources.len() == 1 {
            sources.clear();
        }
        let decls = rustyswift_syntax::operator_decls(sources.iter().map(|s| s.as_str()));
        rustyswift_syntax::parser::with_module_operators(decls, || {
            for path in &self.inputs {
                match module::load(sess, path, base) {
                    Ok((mut u, b, diags)) => {
                        base = Some(b);
                        u.is_main = self.inputs.len() == 1 || path.file_name().is_some_and(|n| n == "main.swift");
                        parse_diags.extend(diags);
                        units.push(u);
                    }
                    Err(e) => sess.dcx().fatal(e),
                }
            }
        });
        let Some(base) = base else { sess.dcx().fatal("no input files") };
        let rb = rb::Rb { base };
        errors |= emit(sess, &rb, &parse_diags);
        let types = &sess.opts.crate_types;
        let lib_only = !types.is_empty() && !types.iter().any(|t| format!("{t:?}") == "Executable");
        let mut diags = vec![];
        if units.len() > 1 || lib_only {
            module::check_top_level(&units, lib_only, &mut diags);
        }
        timer.pass("rustyswift_parse");
        // 2. the interfaces of imported rustyswift libraries (one index over everything, below)
        let mut externals = module::load_interfaces(sess, base, &units, &mut diags);
        // the standard library's RustySwift part, indexed from its interface: calls of its public
        // free functions resolve like calls of the program's own (`Index::core_funcs`, proposal §6
        // step 7), and its protocols' requirements type a generic parameter's members (`Index::core`)
        let mut core_unit = None;
        let mut core_shared: Vec<String> = vec![];
        let mut core_hidden: Vec<(String, String)> = vec![];
        let core_index = match &self.core_interface {
            Some(p) => match module::load(sess, p, Some(base)) {
                Ok((mut u, _, d)) if !d.iter().any(|d| d.level == rustyswift_syntax::diag::Level::Error) => {
                    let _ = stdlib_core::apply_silgen_names(&mut u.file, true);
                    // (not when the program, or a library it imports, declares a type of that name)
                    let mut own = module::declared_types(&units);
                    // a library's own declaration of the name is imported by name, over the
                    // core's glob (`use ::Keys::Identifiable;`)
                    for x in &externals {
                        let stem = x.path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
                        let krate = stem.strip_prefix("lib").unwrap_or(stem).to_string();
                        for n in module::declared_types(std::slice::from_ref(x)) {
                            if stdlib_core::SHARED_PROTOCOLS.contains(&n.as_str()) && !own.contains(&n) {
                                core_hidden.push((krate.clone(), n.clone()));
                            }
                        }
                        own.extend(module::declared_types(std::slice::from_ref(x)));
                    }
                    let mut shared = u.clone();
                    // (only the ones the program or its libraries name: each is lowered with it)
                    let named = |n: &str| units.iter().chain(externals.iter()).any(|u| u.src.contains(n));
                    shared.file.items.retain(|it| matches!(&it.kind, rustyswift_syntax::ast::ItemKind::Protocol(p) if stdlib_core::SHARED_PROTOCOLS.contains(&p.name.name.as_str()) && !own.contains(&p.name.name) && named(&p.name.name)));
                    core_shared = shared.file.items.iter().filter_map(|it| match &it.kind {
                        rustyswift_syntax::ast::ItemKind::Protocol(p) => Some(p.name.name.clone()),
                        _ => None,
                    }).collect();
                    core_unit = (!shared.file.items.is_empty()).then_some(shared);
                    Some(std::rc::Rc::new(index::Index::build(&u.file)))
                }
                _ => None,
            },
            None => None,
        };
        // the core's protocols that the program's own types conform to like a library's
        // (`Identifiable`), unless the program declares its own of that name
        if let Some(core) = core_unit {
            externals.push(core);
        }
        let libraries: Vec<String> = externals
            .iter()
            .filter_map(|u| u.path.file_stem().and_then(|s| s.to_str()).map(|s| s.strip_prefix("lib").unwrap_or(s).to_string()))
            .collect();
        // result builders: a marked closure or body becomes calls of the builder's static methods
        // (`result_builders.rs`), before nested types are hoisted (their names are still written)
        diags.extend(result_builders::desugar(&mut units, &mut externals));
        // `Codable`: serde's derives, `CodingKeys` as renames (`codable.rs`), before nested types
        // (a `CodingKeys` enum) are hoisted
        diags.extend(codable::desugar(&mut units, sess.opts.externs.get("serde").is_some()));
        // nested types become top-level types (#280), the libraries' too (#295)
        diags.extend(nested::hoist(&mut units, &mut externals, &libraries));
        // so do types declared in function bodies (#294); their own nested types are hoisted by
        // a second pass
        let (local_diags, local_nested) = local_types::hoist(&mut units);
        diags.extend(local_diags);
        if local_nested {
            for d in nested::hoist(&mut units, &mut [], &libraries) {
                if !diags.iter().any(|x| x.span == d.span && x.message == d.message) {
                    diags.push(d);
                }
            }
        }
        // `where T == U`: one parameter replaces the other (#296); `extension Array where Element ==
        // Int` uses `Int` for `Element` (#304)
        // `func f() where First == Second` inside `Pair`: the member moves to a constrained
        // extension (`member_where.rs`)
        // `let ledger: Ledger` (a protocol without `any`): `any Ledger`, as in Swift 5
        file_private::bare_protocol_existentials(&mut units, &mut externals);
        // `extension Collection { subscript(safe i: Index) … }`: a method, and `xs[safe: i]` its call
        file_private::labeled_extension_subscripts(&mut units, &mut externals);
        diags.extend(member_where::hoist(&mut units, &mut externals));
        same_type::rewrite(&mut units, &mut externals);
        // `func f<K, V>(_ d: [K: V])`: `K: Hashable`, as Swift infers it from the signature
        inferred_reqs::infer(&mut units, &mut externals);
        // `@Wrapper var x`: the wrapper's storage and a computed property (`wrappers.rs`)
        diags.extend(wrappers::desugar(&mut units, &mut externals));
        // `lazy var`: a stored `LazyVar` and a computed property that fills it
        diags.extend(lazy_props::desugar(&mut units, &mut externals));
        // `willSet`/`didSet` on a class's stored property: storage and a computed property
        diags.extend(observed_props::desugar(&mut units, &mut externals));
        // two files' `private` declarations of one name get per-file names (#240)
        file_private::mangle(&mut units);
        // `func main()` beside top-level code is an ordinary function: renamed off the entry point
        file_private::rename_main_beside_top_level(&mut units);
        timer.pass("rustyswift_hoist_rewrite");
        let file = module::combine(&units);
        errors |= emit(sess, &rb, &diags);
        if errors {
            return Compilation::Stop;
        }
        let mut file = file;
        // `Swift.min`, `Lib.f`: module qualification is dropped (#265)
        let qualified = file_private::strip_module_qualifiers(&mut file, &libraries, &module::declared_types(&externals));
        // `extension StringProtocol { … }` (or `Substring`): a substring is a `String`, so the
        // members are `String`'s (docs/book/reference/strings.md)
        let mut declared = module::declared_types(&externals);
        declared.extend(module::declared_types(&units));
        for item in &mut file.items {
            if let rustyswift_syntax::ast::ItemKind::Extension(x) = &mut item.kind
                && x.where_clause.is_empty()
                && let rustyswift_syntax::ast::TypeKind::Path(segs) = &mut x.ty.kind
                && let [seg] = segs.as_mut_slice()
                && seg.generic_args.is_empty()
                && matches!(seg.name.name.as_str(), "StringProtocol" | "Substring")
                && !declared.contains(&seg.name.name)
            {
                // (marked with the type it was written for: Swift calls `sub.shout` of an
                // `extension Substring` beside an `extension StringProtocol` one, `lower::text_ext_pick`)
                let span = seg.name.span;
                let written = std::mem::replace(&mut seg.name.name, "String".into());
                let name = rustyswift_syntax::ast::Ident { name: "_textExtension".into(), span };
                item.attrs.push(rustyswift_syntax::ast::Attribute {
                    path: vec![name.clone()],
                    name,
                    args: vec![rustyswift_syntax::ast::Ident { name: written, span }],
                    meta: None,
                    call_args: None,
                    generic_args: vec![],
                    span,
                });
            }
        }
        // the declarations, whose bodies Swift type-checks after the top-level code
        diagnostics::set_declarations(
            file.items.iter().filter(|it| !matches!(it.kind, rustyswift_syntax::ast::ItemKind::Stmt(_) | rustyswift_syntax::ast::ItemKind::Var(_) | rustyswift_syntax::ast::ItemKind::Import(_))).map(|it| rb.sp(it.span)).collect(),
        );
        // two top-level `let`s or `var`s of one name (Rust would accept a local's, and report two
        // globals' generated statics)
        if emit(sess, &rb, &lower::redeclared_vars(file.items.iter())) {
            return Compilation::Stop;
        }
        // a body that can end without its `return`: shown when the compilation ends, unless Rust
        // finds other errors (Swift checks a program's flow once it type-checks; see
        // `diagnostics::SwiftEmitter::flow`)
        emit(sess, &rb, &lower::missing_returns(&file.items));
        // the core's functions with fixed Rust names (`@_silgen_name`)
        if emit(sess, &rb, &stdlib_core::apply_silgen_names(&mut file, self.core_mode)) {
            return Compilation::Stop;
        }
        // a top-level `var x: T?` without an initializer starts as `nil`, as in Swift (#271)
        for item in &mut file.items {
            if let rustyswift_syntax::ast::ItemKind::Var(v) = &mut item.kind
                && !v.is_let
                && v.init.is_none()
                && v.getter.is_none()
                && v.setter.is_none()
                && matches!(v.ty.as_ref().map(|t| &t.kind), Some(rustyswift_syntax::ast::TypeKind::Optional(_)))
            {
                let span = v.ty.as_ref().map_or(item.span, |t| t.span);
                v.init = Some(rustyswift_syntax::ast::Expr { kind: rustyswift_syntax::ast::ExprKind::Nil, span });
            }
        }
        if self.emit_copies {
            print_implicit_copies(&units, &file);
        }
        {
            let extern_files: Vec<&rustyswift_syntax::ast::File> = externals.iter().map(|u| &u.file).collect();
            // class hierarchies: Swift's declaration errors (`docs/design/proposals/class-inheritance.md`)
            if emit(sess, &rb, &inherit::check(&file, &extern_files)) {
                return Compilation::Stop;
            }
        }
        // the hierarchy passes run over the crate and its libraries' interfaces together: a
        // client subclass sees a library class as the library compiled it (proposal 6.3)
        if emit(sess, &rb, &inherit::rewrite_with_externals(&mut file, &mut externals)) {
            return Compilation::Stop;
        }
        // a library's overloads by parameter type get the Rust names the library compiled
        // them to, from their signatures (#301)
        let mut extern_overloads = overloads::Overloads::default();
        for i in 0..externals.len() {
            let others: Vec<rustyswift_syntax::ast::File> = externals.iter().enumerate().filter(|(j, _)| *j != i).map(|(_, u)| u.file.clone()).collect();
            let others: Vec<&rustyswift_syntax::ast::File> = others.iter().collect();
            let mut ignored = vec![];
            for (k, v) in overloads::rename_with(&mut externals[i].file, &mut ignored, &others) {
                extern_overloads.entry(k).or_default().extend(v);
            }
        }
        let build = |file: &rustyswift_syntax::ast::File| {
            let mut ix = if externals.is_empty() {
                index::Index::build(file)
            } else {
                let mut all = file.clone();
                for u in &externals {
                    all.items.extend(u.file.items.iter().cloned());
                }
                index::Index::build(&all)
            };
            ix.external = module::declared_types(&externals);
            ix.core_funcs = core_index.as_ref().map(|c| c.funcs_by_base.clone()).unwrap_or_default();
            ix.core = core_index.clone();
            ix
        };
        timer.pass("rustyswift_inherit");
        let extern_files: Vec<&rustyswift_syntax::ast::File> = externals.iter().map(|u| &u.file).collect();
        // functions that differ only in parameter types get one Rust name each (#266)
        let mut overload_diags = vec![];
        let mut overloads = overloads::rename_with(&mut file, &mut overload_diags, &extern_files);
        for (k, v) in extern_overloads {
            overloads.entry(k).or_default().extend(v);
        }
        if emit(sess, &rb, &overload_diags) {
            return Compilation::Stop;
        }
        timer.pass("rustyswift_overloads");
        let mut ix = build(&file);
        // stored properties without an annotation get their initializer's type (#124); a type
        // learned in one round (`static let zero = Money(…)`) can type another property in the
        // next (`var balance = Money.zero`, #267), so this runs until nothing changes
        for _ in 0..8 {
            let mut lcx = lower::Lcx::new(rb, sess, &ix);
            lcx.overloads = overloads.clone();
            if !lcx.infer_stored_types(&mut file) {
                break;
            }
            ix = build(&file);
        }
        timer.pass("rustyswift_index_infer");
        // 3. lower
        let main = units.iter().find(|u| u.is_main).unwrap_or(&units[0]);
        let whole = rb.sp(rustyswift_syntax::Span::new(main.lo, main.hi()));
        let extern_items: Vec<rustyswift_syntax::ast::Item> = externals.iter().flat_map(|u| u.file.items.iter().cloned()).collect();
        // each interface item's crate (`libGeometry.rustyswiftmodule` → `Geometry`), for its globals
        let extern_crates: Vec<String> = externals
            .iter()
            .flat_map(|u| {
                let stem = u.path.file_stem().and_then(|s| s.to_str()).unwrap_or_default();
                let name = stem.strip_prefix("lib").unwrap_or(stem).to_string();
                std::iter::repeat_n(name, u.file.items.len())
            })
            .collect();
        let implicit_copies = self.implicit_copies;
        let core_mode = self.core_mode;
        let threads = self.threads;
        let region_mode = self.region_mode;
        let setup = |lcx: &mut lower::Lcx| {
            lcx.qualified = qualified.keys().copied().collect();
            lcx.qualifier = qualified.iter().map(|(k, (q, _))| (*k, q.clone())).collect();
            lcx.overloads = overloads.clone();
            if units.len() > 1 {
                lcx.main_file = Some((main.lo, main.hi()));
            }
            lcx.access.files = units.iter().map(|u| (u.lo, u.hi())).collect();
            lcx.extern_items = extern_items.clone();
            lcx.core_shared_protocols = core_shared.iter().cloned().collect();
            lcx.core_hidden = core_hidden.clone();
            lcx.library = lib_only;
            lcx.implicit_copies = implicit_copies;
            lcx.extern_crates = extern_crates.clone();
            lcx.with_core = !core_mode;
            lcx.set_threads(threads);
            lcx.region_mode = region_mode;
        };
        // `--implicit-copies`: parameters inferred `borrowing` (C2, `lower/copies.rs`). Every
        // candidate starts borrowed; a trial lowering reports the ones it had to copy, which
        // become owned, until none is copied (an owned parameter can make its callers' arguments
        // copies, so this repeats)
        // (a trial lowered exactly as the final lowering would be, with no lints and no probe
        // results, that copied nothing is the final lowering: it is kept, not done again)
        let plain = self.copy_lint.is_none() && self.unneeded_lint.is_none() && self.borrow_args.is_empty() && self.hoist_args.is_empty();
        let mut kept: Option<Lowered> = None;
        if implicit_copies {
            let mut inferred = {
                let mut probe = lower::Lcx::new(rb, sess, &ix);
                setup(&mut probe);
                probe.param_candidates(&file)
            };
            for _ in 0..MAX_INFER_ROUNDS {
                if inferred.is_empty() {
                    break;
                }
                let trial_file = lower::with_borrowing_params(&file, &inferred);
                let trial_ix = build(&trial_file);
                let mut trial = lower::Lcx::new(rb, sess, &trial_ix);
                setup(&mut trial);
                trial.inferred_params = inferred.clone();
                let k = trial.lower_file(&trial_file, whole);
                if trial.param_copies.is_empty() {
                    if plain {
                        kept = Some(Lowered::take(k, &mut trial));
                        drop(trial);
                        file = trial_file;
                        self.inferred_params = std::mem::take(&mut inferred);
                    }
                    break;
                }
                inferred.retain(|p| !trial.param_copies.contains(p));
            }
            if !inferred.is_empty() {
                file = lower::with_borrowing_params(&file, &inferred);
                ix = build(&file);
                self.inferred_params = inferred;
            }
        }
        let lowered = match kept {
            Some(l) => l,
            None => {
                let mut lcx = lower::Lcx::new(rb, sess, &ix);
                setup(&mut lcx);
                lcx.inferred_params = std::mem::take(&mut self.inferred_params);
                lcx.copy_lint = self.copy_lint;
                lcx.unneeded_lint = self.unneeded_lint;
                lcx.borrow_args = self.borrow_args.clone();
                lcx.hoist_args = self.hoist_args.clone();
                let k = lcx.lower_file(&file, whole);
                Lowered::take(k, &mut lcx)
            }
        };
        let Lowered { krate: k, diags: lowered_diags, borrow_candidates, lent_temps, public_globals } = lowered;
        // the candidates for rustc to confirm (`diagnostics::borrow_probe`)
        diagnostics::borrow_probe::with(|p| {
            p.candidates = borrow_candidates.iter().filter(|s| !self.borrow_args.contains(s)).map(|&s| {
                let r = rb.sp(s);
                ((r.lo().0, r.hi().0), s)
            }).collect();
            p.temps = lent_temps.iter().filter(|s| !self.hoist_args.contains(s)).map(|&s| {
                let r = rb.sp(s);
                ((r.lo().0, r.hi().0), s)
            }).collect();
        });
        if emit(sess, &rb, &lowered_diags) {
            return Compilation::Stop;
        }
        timer.pass("rustyswift_lower");
        let mut attrs = std::mem::take(&mut krate.attrs); // keep -Zcrate-attr injections
        *krate = k;
        // `Lib.f()`: the library's own `f`, even when another import has an `f` too
        module::qualify_library_paths(&rb, krate, &qualified, &libraries);
        attrs.append(&mut krate.attrs);
        krate.attrs = attrs;
        // 4. one Rust module per file (the `import` uses are lowered in place); token streams
        //    for procedural macros (derives and attribute macros)
        if units.len() > 1 {
            let mut private = crate::fx::HashSet::default();
            module::private_spans(&rb, &file.items, &mut private);
            module::modularize(sess, &rb, &units, &private, krate);
        }
        timer.pass("rustyswift_modularize");
        tokens::fill(&sess.psess, krate);
        timer.pass("rustyswift_tokens");
        if self.dump_ast {
            eprintln!("{}", rustc_ast_pretty::pprust::crate_to_string_for_macros(krate));
        }
        if types.iter().any(|t| matches!(format!("{t:?}").as_str(), "Rlib" | "Dylib")) {
            let name = sess.opts.crate_name.clone().unwrap_or_else(|| self.default_name.clone());
            self.interface = Some((module::interface_path(sess, &name), module::interface(&units, &name, &public_globals, &module::inferred_annotations(&file))));
        }
        timer.pass("rustyswift_interface");
        Compilation::Continue
    }

}

/// What the lowering of a crate produces, for the passes after it.
struct Lowered {
    krate: rustc_ast::Crate,
    diags: Vec<rustyswift_syntax::Diagnostic>,
    borrow_candidates: crate::fx::HashSet<rustyswift_syntax::Span>,
    lent_temps: crate::fx::HashSet<rustyswift_syntax::Span>,
    public_globals: Vec<String>,
}

impl Lowered {
    fn take(krate: rustc_ast::Crate, lcx: &mut lower::Lcx) -> Self {
        Lowered {
            krate,
            diags: std::mem::take(&mut lcx.diags),
            borrow_candidates: std::mem::take(&mut lcx.borrow_candidates),
            lent_temps: std::mem::take(&mut lcx.lent_temps),
            public_globals: std::mem::take(&mut lcx.public_globals),
        }
    }
}

/// Diagnostics shown from one stage (see `emit`).
const MAX_DIAGNOSTICS: usize = 200;

/// Render rustyswift diagnostics through rustc. Returns true if any error was emitted.
/// `-Z time-passes`: the time and memory of the frontend's own passes, in rustc's format
struct PassTimer {
    on: bool,
    last: std::time::Instant,
}

impl PassTimer {
    fn new(on: bool) -> Self {
        PassTimer { on, last: std::time::Instant::now() }
    }

    fn pass(&mut self, name: &str) {
        if self.on {
            let now = std::time::Instant::now();
            let rss = std::fs::read_to_string("/proc/self/statm")
                .ok()
                .and_then(|s| s.split_whitespace().nth(1).and_then(|p| p.parse::<u64>().ok()))
                .map_or(String::new(), |pages| format!("; rss: {:>4}MB", pages * 4096 / 1_000_000));
            eprintln!("time: {:>7.3}{rss}\t{name}", (now - self.last).as_secs_f64());
            self.last = now;
        }
    }
}

fn emit(sess: &rustc_session::Session, rb: &rb::Rb, diags: &[rustyswift_syntax::Diagnostic]) -> bool {
    let dcx = sess.dcx();
    let mut errors = false;
    for (i, d) in diags.iter().enumerate() {
        // Junk input can produce one error per token; past this many, the rest is noise and
        // rendering it takes minutes.
        if i == MAX_DIAGNOSTICS {
            let rest = diags[i..].iter().filter(|d| d.level == Level::Error).count();
            if rest > 0 {
                errors = true;
                dcx.err(format!("{rest} more errors not shown"));
            }
            break;
        }
        let sp = rb.sp(d.span);
        let mut db = match d.level {
            Level::Error => {
                errors = true;
                dcx.struct_span_err(sp, overloads::source_name(&d.message))
            }
            Level::Warning => dcx.struct_span_warn(sp, overloads::source_name(&d.message)),
        };
        // an overload's signature-hashed name never reaches the user (#317)
        for (lsp, label) in &d.labels {
            db = db.with_span_label(rb.sp(*lsp), overloads::source_name(label));
        }
        for n in &d.notes {
            db = db.with_note(overloads::source_name(n));
        }
        if let Some((ssp, repl, msg)) = &d.suggestion {
            db = db.with_span_suggestion(rb.sp(*ssp), msg.clone(), repl.clone(), rustc_errors::Applicability::MaybeIncorrect);
        }
        db.emit();
    }
    errors
}

/// Find the directory holding `librustyswift_rt.rlib` (built by the same toolchain).
fn runtime_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("RUSTYSWIFT_RT_DIR") {
        return Some(PathBuf::from(d));
    }
    let exe = std::env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe); // `~/.rustyswift/bin/rustyswiftc` may be a symlink
    let dir = exe.parent()?;
    [dir.to_path_buf(), dir.join("..").join("lib").join("rustyswift"), PathBuf::from(env!("RUSTYSWIFT_RT_BUILTIN_DIR"))]
        .into_iter()
        .find(|cand| cand.join("librustyswift_rt.rlib").exists())
}

/// The runtime directory for the executor asked for: `dir` itself, or with `--threads N` its `mt/`
/// subdirectory, which holds the runtime built with the threaded executor (`build.rs`).
fn threaded_runtime(dir: PathBuf, threads: Option<usize>) -> Result<PathBuf, String> {
    if threads.is_none() {
        return Ok(dir);
    }
    let mt = dir.join("mt");
    if mt.join("librustyswift_rt.rlib").is_file() {
        Ok(mt)
    } else {
        Err(format!("`--threads` needs the threaded runtime, which is missing ({})", mt.join("librustyswift_rt.rlib").display()))
    }
}

/// The `implicit-copy` lint's level, from rustc-style lint flags naming it (`-W implicit-copy`,
/// `-Dimplicit-copy`, `--allow=implicit-copy`, …; the last one wins), which are taken out of
/// `args` since rustc does not know the lint, or else from `RUSTYSWIFT_IMPLICIT_COPY_LINT`
/// (`warn`, `deny`, `allow`). Allowed by default.
fn take_copy_lint(args: &mut Vec<String>, lint: &str, env: &str) -> Result<Option<rustyswift_syntax::diag::Level>, String> {
    use rustyswift_syntax::diag::Level;
    let level = |flag: &str| match flag {
        "-W" | "--warn" | "warn" => Ok(Some(Level::Warning)),
        "-D" | "--deny" | "-F" | "--forbid" | "deny" | "forbid" => Ok(Some(Level::Error)),
        "-A" | "--allow" | "allow" => Ok(None),
        _ => Err(format!("`{env}` must be `warn`, `deny` or `allow`, not `{flag}`")),
    };
    let snake = lint.replace('-', "_");
    let is_lint = |s: &str| s == lint || s == snake;
    let mut found = None;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].clone();
        let flag = ["-W", "-D", "-A", "-F", "--warn", "--deny", "--allow", "--forbid"].into_iter().find(|f| a == *f || a.starts_with(f));
        if let Some(f) = flag {
            if a == f && args.get(i + 1).is_some_and(|n| is_lint(n)) {
                found = Some(level(f)?);
                args.drain(i..i + 2);
                continue;
            }
            let rest = a[f.len()..].trim_start_matches('=');
            if is_lint(rest) {
                found = Some(level(f)?);
                args.remove(i);
                continue;
            }
        }
        i += 1;
    }
    match found {
        Some(l) => Ok(l),
        None => match std::env::var(env) {
            Ok(v) if !v.is_empty() => level(v.as_str()),
            _ => Ok(None),
        },
    }
}

/// Compilations at most for arguments rustc wants borrowed: one more per call whose
/// error only shows once an earlier one is fixed.
const MAX_BORROW_ROUNDS: usize = 3;

/// Trial lowerings to infer `borrowing` parameters at most (each round makes at least one more
/// parameter owned; the rounds after the last leave the remaining copies in place).
const MAX_INFER_ROUNDS: usize = 4;

/// `--emit-implicit-copies`: one line per move that implicit copies would turn into a copy,
/// `file:line:col: copy `name` (used later | not owned)`, and per `for` loop that would borrow
/// its sequence, `file:line:col: borrow `xs` (for loop)`, in source order.
fn print_implicit_copies(units: &[module::Unit], file: &rustyswift_syntax::ast::File) {
    let a = liveness::analyze(file, &Default::default(), false);
    let mut out: Vec<(rustyswift_syntax::Span, &str, &str)> = a
        .moves
        .iter()
        .filter(|s| s.needs_copy())
        .map(|s| (s.span, "copy", if s.kind == liveness::MoveKind::NotOwned { "not owned" } else { "used later" }))
        .collect();
    out.extend(a.borrowed_fors.iter().map(|&sp| (sp, "borrow", "for loop")));
    out.sort_by_key(|(sp, ..)| (sp.lo, sp.hi));
    for (span, what, why) in out {
        let Some(u) = units.iter().find(|u| u.lo <= span.lo && span.lo < u.hi()) else { continue };
        let before = &u.src[..(span.lo - u.lo) as usize];
        let line = before.matches('\n').count() + 1;
        let col = before.len() - before.rfind('\n').map_or(0, |i| i + 1) + 1;
        eprintln!("{}:{line}:{col}: {what} `{}` ({why})", u.path.display(), &u.src[(span.lo - u.lo) as usize..(span.hi - u.lo) as usize]);
    }
}

fn usage() -> ExitCode {
    eprintln!("usage: rustyswiftc <file.swift | dir>... [-o <out>] [-D <condition>]... [--emit-ast-debug] [--emit-implicit-copies] [--no-implicit-copies] [-W implicit-copy] [-W unneeded-copy] [--threads <N | auto>] [-swift-version <5 | 6>] [-strict-concurrency=complete] [--ide-facts <file>] [rustc options…]");
    eprintln!("Several files (or a directory of them) are compiled together as one module.");
    ExitCode::from(2)
}

/// rustc options that take their value as the next argument.
const VALUE_FLAGS: &[&str] = &[
    "-o", "-L", "-l", "-C", "-Z", "-W", "-A", "-D", "-F", "--out-dir", "--crate-type", "--crate-name", "--edition", "--emit",
    "--extern", "--cfg", "--check-cfg", "--target", "--cap-lints", "--sysroot", "--error-format", "--json", "--print",
    "--explain", "--remap-path-prefix", "--color", "--diagnostic-width", "--codegen", "--warn", "--allow", "--deny",
    "--forbid", "--force-warn", "--env-set",
];

/// Split the command line into the module's source files and rustc's arguments. Positional
/// arguments are `.swift` files or directories of them; rustc sees the first file as its input.
/// Source size from which rustc's parallel front end (`-Z threads`) is used: type checking, MIR
/// building and borrow checking of a large module take a quarter less time on 4 cores. Small
/// programs stay on one thread, where the order of diagnostics is fixed.
const PARALLEL_FRONTEND_BYTES: u64 = 256 * 1024;

/// `-Z threads=N` for a large module: `RUSTYSWIFT_THREADS` if set (`1` turns it off), else the
/// available cores (at most 8) when the sources pass [`PARALLEL_FRONTEND_BYTES`]. None when the
/// command line sets `-Z threads` itself.
/// Does the command line itself set rustc's thread count (`-Zthreads=N`, or `-Z threads=N`)?
/// Another flag's value (`-o -Zthreads=x`, an output named so) is skipped, not read as one.
fn explicit_threads(args: &[String]) -> bool {
    // (`args[0]` is the program name)
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with("-Zthreads=") {
            return true;
        }
        if VALUE_FLAGS.contains(&a.as_str()) {
            if a == "-Z" && args.get(i + 1).is_some_and(|v| v.starts_with("threads=")) {
                return true;
            }
            i += 2;
            continue;
        }
        i += 1;
    }
    false
}

fn frontend_threads(inputs: &[PathBuf], args: &[String]) -> Option<usize> {
    if explicit_threads(args) {
        return None;
    }
    if let Some(n) = std::env::var("RUSTYSWIFT_THREADS").ok().and_then(|v| v.parse::<usize>().ok()) {
        return (n > 1).then_some(n);
    }
    let bytes: u64 = inputs.iter().filter_map(|p| std::fs::metadata(p).ok()).map(|m| m.len()).sum();
    if bytes < PARALLEL_FRONTEND_BYTES {
        return None;
    }
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(8);
    (cores > 1).then_some(cores)
}

fn split_args(args: &[String]) -> Result<(Vec<PathBuf>, String, Vec<String>), String> {
    let mut sources = vec![];
    let mut dir_name = None;
    let mut rustc = vec![args[0].clone()];
    let mut i = 1;
    while i < args.len() {
        let a = &args[i];
        if VALUE_FLAGS.contains(&a.as_str()) {
            rustc.push(a.clone());
            if let Some(v) = args.get(i + 1) {
                rustc.push(v.clone());
            }
            i += 2;
            continue;
        }
        if a.starts_with('-') && a.len() > 1 {
            rustc.push(a.clone());
        } else if a.ends_with(".swift") {
            sources.push(PathBuf::from(a));
        } else if Path::new(a).is_dir() {
            let mut found = vec![];
            module::sources_in(Path::new(a), &mut found).map_err(|e| format!("cannot read {a}: {e}"))?;
            if found.is_empty() {
                return Err(format!("no `.swift` files in {a}"));
            }
            let canon = Path::new(a).canonicalize().unwrap_or_else(|_| PathBuf::from(a));
            dir_name = dir_name.or_else(|| canon.file_name().map(|n| n.to_string_lossy().into_owned()));
            sources.extend(found);
        } else {
            rustc.push(a.clone());
        }
        i += 1;
    }
    // the same file twice is one file
    let mut seen = crate::fx::HashSet::default();
    sources.retain(|p| seen.insert(p.canonicalize().unwrap_or_else(|_| p.clone())));
    if sources.is_empty() {
        return Err("no `.swift` input file given".into());
    }
    let mains: Vec<&PathBuf> = sources.iter().filter(|p| p.file_name().is_some_and(|n| n == "main.swift")).collect();
    if mains.len() > 1 {
        return Err(format!("a module can have only one `main.swift`: {} and {}", mains[0].display(), mains[1].display()));
    }
    let stem = |p: &Path| p.file_stem().and_then(|s| s.to_str()).unwrap_or("main").to_string();
    let default_name = match (&dir_name, sources.len()) {
        (_, 1) if dir_name.is_none() => stem(&sources[0]),
        (Some(d), _) => d.clone(),
        (None, _) => stem(mains.first().copied().unwrap_or(&sources[0])),
    };
    rustc.push(sources[0].display().to_string());
    Ok((sources, default_name, rustc))
}

/// Take the `-D NAME` (`-DNAME`) arguments: the custom conditions of `#if`, as `swiftc -D`. A
/// value that is not a Swift identifier (`-D unused-imports`, `-D clippy::all`), and `-D warnings`,
/// stay rustc's `--deny` (lint levels); `-D NAME=1` is an error, as in Swift.
fn take_defines(args: &mut Vec<String>) -> Result<Vec<String>, String> {
    let mut out = vec![];
    let mut i = 1;
    while i < args.len() {
        let (value, width) = match args[i].as_str() {
            "-D" if i + 1 < args.len() => (args[i + 1].clone(), 2),
            a if a.starts_with("-D") && a.len() > 2 => (a[2..].to_string(), 1),
            _ => {
                i += 1;
                continue;
            }
        };
        if let Some((name, _)) = value.split_once('=')
            && rustyswift_syntax::ifconfig::is_flag_name(name)
        {
            return Err(format!("conditional compilation flags do not have values in Swift; they are either present or absent (rather than '{value}')"));
        }
        if value == "warnings" || !rustyswift_syntax::ifconfig::is_flag_name(&value) {
            i += width;
            continue;
        }
        out.push(value);
        args.drain(i..i + width);
    }
    Ok(out)
}

/// Take `--threads N` (`--threads=N`): the threaded executor with `N` workers, `auto` (`0`) for
/// one per CPU (docs/design/proposals/multithreaded-concurrency.md). The last one wins.
fn take_threads(args: &mut Vec<String>) -> Result<Option<usize>, String> {
    let mut out = None;
    let mut i = 1;
    while i < args.len() {
        let (value, width) = match args[i].as_str() {
            "--threads" => match args.get(i + 1) {
                Some(v) => (v.clone(), 2),
                None => return Err("`--threads` needs a number of worker threads (or `auto`)".into()),
            },
            a if a.starts_with("--threads=") => (a["--threads=".len()..].to_string(), 1),
            _ => {
                i += 1;
                continue;
            }
        };
        out = Some(parse_threads(&value)?);
        args.drain(i..i + width);
    }
    Ok(out)
}

/// Take swiftc's `-swift-version N` / `-language-mode N` (`5` or `6`, default `5`) and
/// `-strict-concurrency=minimal|targeted|complete`: the language mode, and whether the
/// concurrency checks are complete. They decide how region isolation reports
/// (`lower/region.rs`).
fn take_language_mode(args: &mut Vec<String>) -> Result<(u32, bool), String> {
    let mut mode = 5;
    let mut strict = false;
    let mut i = 1;
    while i < args.len() {
        let a = args[i].clone();
        let (flag, value, width) = match a.as_str() {
            "-swift-version" | "-language-mode" => match args.get(i + 1) {
                Some(v) => (a.clone(), v.clone(), 2),
                None => return Err(format!("`{a}` needs a language mode (`5` or `6`)")),
            },
            "-strict-concurrency" => match args.get(i + 1) {
                Some(v) => (a.clone(), v.clone(), 2),
                None => return Err("`-strict-concurrency` needs `minimal`, `targeted` or `complete`".into()),
            },
            _ => match a.split_once('=') {
                Some((f @ ("-swift-version" | "-language-mode" | "-strict-concurrency"), v)) => (f.to_string(), v.to_string(), 1),
                _ => {
                    i += 1;
                    continue;
                }
            },
        };
        if flag == "-strict-concurrency" {
            strict = match value.as_str() {
                "complete" => true,
                "minimal" | "targeted" => false,
                _ => return Err(format!("`-strict-concurrency` takes `minimal`, `targeted` or `complete`, not `{value}`")),
            };
        } else {
            mode = match value.as_str() {
                "5" | "6" => value.parse().unwrap_or(5),
                _ => return Err(format!("`{flag}` takes a language mode, `5` or `6`, not `{value}`")),
            };
        }
        args.drain(i..i + width);
    }
    Ok((mode, strict))
}

/// A worker count: a positive number, or `auto` (`0`: one per CPU).
fn parse_threads(v: &str) -> Result<usize, String> {
    match v {
        "auto" => Ok(0),
        _ => match v.parse::<usize>() {
            Ok(n) if n > 0 => Ok(n),
            _ => Err(format!("`--threads` takes a positive number of worker threads or `auto`, not `{v}`")),
        },
    }
}

/// Remove every `flag` from `args`; was it there?
fn take_flag(args: &mut Vec<String>, flag: &str) -> bool {
    let n = args.len();
    args.retain(|a| a != flag);
    args.len() != n
}

/// Stack size of the compiler thread (see `main`). The passes after the parser, ours and rustc's,
/// recurse once per level of an expression tree, and the parser bounds its height
/// (`MAX_TREE_HEIGHT`, 6000 levels; nesting, at up to about 27 KiB a level, only to `MAX_DEPTH`,
/// 128). A link of a chain takes 3 to 8 KiB in a debug build (less in release), so the worst
/// tree at that bound, two nested chains of `x[0][0]…`, needs about 48 MiB, most of it in
/// rustc's own passes (AST lowering); this leaves more than twice that to spare. rustc's
/// `ensure_sufficient_stack` is not in this toolchain's rustc-dev, so the stack is sized for the
/// bound instead. `tests/robustness/stack_budget.sh` keeps the cost per level within budget.
const COMPILER_STACK: usize = 128 << 20;

#[cfg(target_os = "linux")]
mod use_jemalloc {
    use std::os::raw::{c_int, c_void};
    #[used]
    static _F1: unsafe extern "C" fn(usize, usize) -> *mut c_void = super::jemalloc_sys::calloc;
    #[used]
    static _F2: unsafe extern "C" fn(*mut *mut c_void, usize, usize) -> c_int = super::jemalloc_sys::posix_memalign;
    #[used]
    static _F3: unsafe extern "C" fn(usize, usize) -> *mut c_void = super::jemalloc_sys::aligned_alloc;
    #[used]
    static _F4: unsafe extern "C" fn(usize) -> *mut c_void = super::jemalloc_sys::malloc;
    #[used]
    static _F5: unsafe extern "C" fn(*mut c_void, usize) -> *mut c_void = super::jemalloc_sys::realloc;
    #[used]
    static _F6: unsafe extern "C" fn(*mut c_void) = super::jemalloc_sys::free;
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().collect();
    let dump_ast = if let Some(i) = args.iter().position(|a| a == "--emit-ast-debug") {
        args.remove(i);
        true
    } else {
        false
    };
    let emit_copies = if let Some(i) = args.iter().position(|a| a == "--emit-implicit-copies") {
        args.remove(i);
        true
    } else {
        false
    };
    // implicit copies are on by default; `--no-implicit-copies` (or `RUSTYSWIFT_IMPLICIT_COPIES=0`)
    // restores explicit copies, and `--implicit-copies` (or the variable set to anything else)
    // asks for them explicitly. The last flag wins over the variable.
    let mut implicit_copies = std::env::var_os("RUSTYSWIFT_IMPLICIT_COPIES").is_none_or(|v| v != "0");
    while let Some(i) = args.iter().position(|a| a == "--implicit-copies" || a == "--no-implicit-copies") {
        implicit_copies = args.remove(i) == "--implicit-copies";
    }
    let lints = take_copy_lint(&mut args, "implicit-copy", "RUSTYSWIFT_IMPLICIT_COPY_LINT").and_then(|c| Ok((c, take_copy_lint(&mut args, "unneeded-copy", "RUSTYSWIFT_UNNEEDED_COPY_LINT")?)));
    let (copy_lint, unneeded_lint) = match lints {
        Ok(levels) => levels,
        Err(e) => {
            eprintln!("error: {e}");
            return usage();
        }
    };
    let defines = match take_defines(&mut args) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("error: {e}");
            return usage();
        }
    };
    let threads = match take_threads(&mut args) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("error: {e}");
            return usage();
        }
    };
    let region_mode = match take_language_mode(&mut args) {
        Ok((6, _)) => lower::region::RegionMode::Error,
        Ok((_, strict)) if strict || threads.is_some() => lower::region::RegionMode::Warn,
        Ok(_) => lower::region::RegionMode::Off,
        Err(e) => {
            eprintln!("error: {e}");
            return usage();
        }
    };
    let core_mode = take_flag(&mut args, stdlib_core::CORE_FLAG);
    let build_core = take_flag(&mut args, stdlib_core::BUILD_FLAG);
    let ide_facts = match args.iter().position(|a| a == "--ide-facts") {
        Some(i) if i + 1 < args.len() => {
            let p = PathBuf::from(args.remove(i + 1));
            args.remove(i);
            Some(p)
        }
        Some(_) => {
            eprintln!("error: `--ide-facts` needs a file");
            return usage();
        }
        None => None,
    };
    if build_core {
        // build the standard library's RustySwift part now (an install does this once)
        let built = runtime_dir()
            .ok_or_else(|| "cannot find the rustyswift runtime (librustyswift_rt.rlib); set RUSTYSWIFT_RT_DIR".to_string())
            .and_then(|d| threaded_runtime(d, threads))
            .and_then(|d| stdlib_core::rlib(&d, threads.is_some()));
        return match built {
            Ok(p) => {
                println!("{}", p.display());
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::from(1)
            }
        };
    }
    if args.iter().any(|a| a == "--help" || a == "-h") || args.len() < 2 {
        return usage();
    }
    let (inputs, default_name, args) = match split_args(&args) {
        Ok(x) => x,
        Err(e) => {
            eprintln!("error: {e}");
            return usage();
        }
    };
    let mut rustc_args = args.clone();
    let mut core_interface = None;
    rustc_args.extend(["--edition".into(), "2024".into(), "-C".into(), "overflow-checks=on".into()]);
    if let Some(n) = frontend_threads(&inputs, &args) {
        rustc_args.extend(["-Z".into(), format!("threads={n}")]);
    }
    match runtime_dir().map(|d| threaded_runtime(d, threads)) {
        Some(Err(e)) => {
            eprintln!("error: {e}");
            return ExitCode::from(1);
        }
        Some(Ok(dir)) => {
            let rlib = dir.join("librustyswift_rt.rlib");
            rustc_args.push("--extern".into());
            rustc_args.push(format!("rustyswift_rt={}", rlib.display()));
            // the standard library's RustySwift part, built with this compiler on first use
            if !core_mode {
                match stdlib_core::rlib(&dir, threads.is_some()) {
                    Ok(core) => {
                        rustc_args.push("--extern".into());
                        rustc_args.push(format!("{}={}", stdlib_core::CRATE, core.display()));
                        core_interface = Some(core.with_extension(module::INTERFACE_EXT)).filter(|p| p.is_file());
                    }
                    Err(e) => {
                        eprintln!("error: {e}");
                        return ExitCode::from(1);
                    }
                }
            }
        }
        None => {
            eprintln!("error: cannot find the rustyswift runtime (librustyswift_rt.rlib); set RUSTYSWIFT_RT_DIR");
            return ExitCode::from(1);
        }
    }
    let early = rustc_session::EarlyDiagCtxt::new(rustc_session::output::ErrorOutputType::default());
    rustc_driver::init_rustc_env_logger(&early);
    rustc_driver::install_ice_hook("https://github.com/rustyswift-lang/rustyswift/issues", |_| ());
    // rustc runs the compiler (and so our parser and lowering) on a thread with an 8 MiB
    // stack. rustyswift's lowering recurses once per link of an expression chain, and so do
    // rustc's own passes on the AST it is given, so a long `a + b + …` chain overflowed it
    // (issue #84). The parser bounds nesting, chain length and the height of the tree
    // (`MAX_DEPTH`, `MAX_CHAIN`, `MAX_TREE_HEIGHT`); this stack covers those bounds with room
    // to spare. Only touched pages are committed.
    // `RUST_MIN_STACK` still overrides it.
    if std::env::var_os("RUST_MIN_STACK").is_none() {
        let _ = rustc_interface::util::STACK_SIZE.set(COMPILER_STACK);
    }
    let mut cb = RustySwiftCallbacks {
        inputs,
        default_name,
        dump_ast,
        emit_copies,
        implicit_copies,
        copy_lint,
        unneeded_lint,
        inferred_params: Default::default(),
        interface: None,
        ide_facts,
        borrow_args: Default::default(),
        hoist_args: Default::default(),
        core_mode,
        core_interface,
        defines,
        threads,
        region_mode,
    };
    // A value passed where a Rust function takes a reference (#427): when rustc's errors say an
    // argument must be borrowed, the crate is lowered and checked again with it borrowed; the
    // first attempt's diagnostics are not shown (`diagnostics::borrow_probe`)
    let mut round = 0;
    loop {
        round += 1;
        diagnostics::borrow_probe::with(|p| *p = diagnostics::borrow_probe::Probe { on: round < MAX_BORROW_ROUNDS, ..Default::default() });
        let code = rustc_driver::catch_with_exit_code(|| rustc_driver::compiler_entrypoint(&rustc_args, &mut cb));
        let (hits, hoists) = diagnostics::borrow_probe::with(|p| (std::mem::take(&mut p.hits), std::mem::take(&mut p.hoists)));
        if (hits.is_empty() && hoists.is_empty()) || round == MAX_BORROW_ROUNDS {
            return code;
        }
        cb.borrow_args.extend(hits);
        cb.hoist_args.extend(hoists);
    }
}

#[cfg(test)]
mod thread_option_tests {
    use super::explicit_threads;

    fn args(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn thread_options_are_recognized() {
        assert!(explicit_threads(&args(&["rustyswiftc", "main.swift", "-Zthreads=4"])));
        assert!(explicit_threads(&args(&["rustyswiftc", "-Z", "threads=2", "main.swift"])));
    }

    #[test]
    fn flag_values_are_not_thread_options() {
        assert!(!explicit_threads(&args(&["rustyswiftc", "main.swift", "-o", "threads=cache"])));
        assert!(!explicit_threads(&args(&["rustyswiftc", "main.swift", "-o", "-Zthreads=cache"])));
        assert!(!explicit_threads(&args(&["rustyswiftc", "-Z", "time-passes", "main.swift"])));
    }
}
