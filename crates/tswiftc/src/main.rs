//! `tswiftc` – the tswift compiler: a Swift-syntax frontend running inside rustc.
//!
//! Usage: `tswiftc file.tswift [-o out] [--emit-ast-debug] [any rustc flags…]`
//!
//! Our parser builds a `rustc_ast::Crate` in memory (spans point into the `.tswift`
//! file); rustc does expansion, resolution, type checking, borrow checking and codegen.

#![feature(rustc_private)]

extern crate rustc_ast;
extern crate rustc_ast_pretty;
extern crate rustc_driver;
extern crate rustc_errors;
extern crate rustc_interface;
extern crate rustc_lint_defs;
extern crate rustc_session;
extern crate rustc_span;
extern crate thin_vec;

mod diagnostics;
mod index;
mod lower;
mod rb;

use std::path::PathBuf;
use std::process::ExitCode;

use rustc_driver::{Callbacks, Compilation};
use rustc_interface::interface;
use rustc_session::config::Input;
use rustc_span::{FileName, Span, SyntaxContext};
use tswift_syntax::diag::Level;

struct TswiftCallbacks {
    path: PathBuf,
    dump_ast: bool,
}

impl Callbacks for TswiftCallbacks {
    fn config(&mut self, config: &mut interface::Config) {
        // rustc's own parser runs on `config.input` before our callback: give it an empty stub.
        config.input = Input::Str { name: FileName::Custom("tswift-stub".into()), input: String::new() };
        config.opts.edition = rustc_span::edition::Edition::Edition2024;
        if config.opts.crate_name.is_none() {
            let stem = self.path.file_stem().and_then(|s| s.to_str()).unwrap_or("main");
            let name: String = stem.chars().map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' }).collect();
            config.opts.crate_name = Some(name);
        }
        // Render rustc's diagnostics in Swift terms (see `diagnostics/mod.rs`).
        // `TSWIFT_RUST_DIAGNOSTICS=1` shows rustc's original output, for debugging the lowering.
        if std::env::var_os("TSWIFT_RUST_DIAGNOSTICS").is_none_or(|v| v.is_empty() || v == "0") {
            let opts = config.opts.clone();
            config.psess_created = Some(Box::new(move |psess| {
                let em = diagnostics::emitter(&opts, psess.clone_source_map());
                psess.dcx().set_emitter(em);
            }));
        }
    }

    fn after_crate_root_parsing(&mut self, compiler: &interface::Compiler, krate: &mut rustc_ast::Crate) -> Compilation {
        let sess = &compiler.sess;
        let sf = match sess.source_map().load_file(&self.path) {
            Ok(sf) => sf,
            Err(e) => sess.dcx().fatal(format!("couldn't read {}: {e}", self.path.display())),
        };
        let Some(src) = sf.src.clone() else {
            sess.dcx().fatal(format!("couldn't read {}", self.path.display()));
        };
        let rb = rb::Rb { base: sf.start_pos };
        let whole = Span::new(sf.start_pos, sf.start_pos + rustc_span::BytePos(src.len() as u32), SyntaxContext::root(), None);

        // 1. lex + parse
        let (file, diags) = tswift_syntax::parse_file(&src);
        if emit(sess, &rb, &diags) {
            return Compilation::Stop;
        }
        // 2. index + lower
        let ix = index::Index::build(&file);
        let mut lcx = lower::Lcx::new(rb, sess, &ix);
        let k = lcx.lower_file(&file, whole);
        if emit(sess, &rb, &lcx.diags) {
            return Compilation::Stop;
        }
        let mut attrs = std::mem::take(&mut krate.attrs); // keep -Zcrate-attr injections
        *krate = k;
        // The injected `use tswift_rt::prelude::*;` is unused in programs that need nothing
        // from the runtime; that warning would point at the user's first line.
        if let Some(first) = krate.items.first_mut()
            && matches!(first.kind, rustc_ast::ItemKind::Use(_))
        {
            first.attrs.push(rb.attr_list(sess, "allow", &["unused_imports"], false, first.span));
        }
        attrs.append(&mut krate.attrs);
        krate.attrs = attrs;
        if self.dump_ast {
            eprintln!("{}", rustc_ast_pretty::pprust::crate_to_string_for_macros(krate));
        }
        Compilation::Continue
    }
}

/// Render tswift diagnostics through rustc. Returns true if any error was emitted.
fn emit(sess: &rustc_session::Session, rb: &rb::Rb, diags: &[tswift_syntax::Diagnostic]) -> bool {
    let dcx = sess.dcx();
    let mut errors = false;
    for d in diags {
        let sp = rb.sp(d.span);
        let mut db = match d.level {
            Level::Error => {
                errors = true;
                dcx.struct_span_err(sp, d.message.clone())
            }
            Level::Warning => dcx.struct_span_warn(sp, d.message.clone()),
        };
        for (lsp, label) in &d.labels {
            db = db.with_span_label(rb.sp(*lsp), label.clone());
        }
        for n in &d.notes {
            db = db.with_note(n.clone());
        }
        if let Some((ssp, repl, msg)) = &d.suggestion {
            db = db.with_span_suggestion(rb.sp(*ssp), msg.clone(), repl.clone(), rustc_errors::Applicability::MaybeIncorrect);
        }
        db.emit();
    }
    errors
}

/// Find the directory holding `libtswift_rt.rlib` (built by the same toolchain).
fn runtime_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("TSWIFT_RT_DIR") {
        return Some(PathBuf::from(d));
    }
    let exe = std::env::current_exe().ok()?;
    let exe = exe.canonicalize().unwrap_or(exe); // `~/.tswift/bin/tswiftc` may be a symlink
    let dir = exe.parent()?;
    for cand in [dir.to_path_buf(), dir.join("..").join("lib").join("tswift"), PathBuf::from(env!("TSWIFT_RT_BUILTIN_DIR"))] {
        if cand.join("libtswift_rt.rlib").exists() {
            return Some(cand);
        }
    }
    None
}

fn usage() -> ExitCode {
    eprintln!("usage: tswiftc <file.tswift> [-o <out>] [--emit-ast-debug] [rustc options…]");
    ExitCode::from(2)
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().collect();
    let dump_ast = if let Some(i) = args.iter().position(|a| a == "--emit-ast-debug") {
        args.remove(i);
        true
    } else {
        false
    };
    if args.iter().any(|a| a == "--help" || a == "-h") || args.len() < 2 {
        return usage();
    }
    let Some(path) = args.iter().skip(1).find(|a| a.ends_with(".tswift")).cloned() else {
        eprintln!("error: no `.tswift` input file given");
        return usage();
    };
    let mut rustc_args = args.clone();
    rustc_args.extend(["--edition".into(), "2024".into(), "-C".into(), "overflow-checks=on".into()]);
    match runtime_dir() {
        Some(dir) => {
            let rlib = dir.join("libtswift_rt.rlib");
            rustc_args.push("--extern".into());
            rustc_args.push(format!("tswift_rt={}", rlib.display()));
        }
        None => {
            eprintln!("error: cannot find the tswift runtime (libtswift_rt.rlib); set TSWIFT_RT_DIR");
            return ExitCode::from(1);
        }
    }
    let early = rustc_session::EarlyDiagCtxt::new(rustc_session::output::ErrorOutputType::default());
    rustc_driver::init_rustc_env_logger(&early);
    rustc_driver::install_ice_hook("https://github.com/tswift-lang/tswift/issues", |_| ());
    let mut cb = TswiftCallbacks { path: PathBuf::from(path), dump_ast };
    let code = rustc_driver::catch_with_exit_code(|| rustc_driver::compiler_entrypoint(&rustc_args, &mut cb));
    code
}
