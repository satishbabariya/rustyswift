//! `import` of a Rust crate passed with `--extern`.
//!
//! Swift's `import Module` brings every public name of the module into scope. For a crate given
//! to the compiler with `--extern name=…`, tswift does the same:
//!
//! | tswift                       | Rust                                    |
//! |------------------------------|-----------------------------------------|
//! | `import serde`               | `use ::serde::*;`                       |
//! | `import serde_json.to_string`| `use ::serde_json::to_string;`          |
//!
//! so `@derive(Serialize)` finds serde's derive macro and `to_string(borrow p)` calls
//! `serde_json::to_string`. Any other `import` (`import Foundation`) is still accepted and
//! ignored. The imports are added after lowering (the lowering ignores `import`); the lowering
//! itself uses absolute paths (`::std::result::Result`), so a glob that exports a `Result` or an
//! `Error` cannot capture them.

use rustc_ast as ast;
use rustc_span::Span;
use thin_vec::ThinVec;
use tswift_syntax::ast::{File, ItemKind};

use crate::rb::Rb;

pub fn inject(sess: &rustc_session::Session, rb: &Rb, file: &File, krate: &mut ast::Crate) {
    for item in &file.items {
        let ItemKind::Import(path) = &item.kind else { continue };
        let Some(first) = path.first() else { continue };
        if first.name == "tswift_rt" || sess.opts.externs.get(&first.name).is_none() {
            continue;
        }
        let sp: Span = rb.sp(item.span);
        let segs: Vec<&str> = path.iter().map(|id| id.name.as_str()).collect();
        let mut it = if segs.len() == 1 {
            rb.use_glob(&segs, sp)
        } else {
            let mut segments = ThinVec::with_capacity(segs.len() + 1);
            segments.push(ast::PathSegment::path_root(sp));
            segments.extend(path.iter().map(|id| ast::PathSegment::from_ident(rb.ident(&id.name, rb.sp(id.span)))));
            rb.use_simple(rb.path_from_segments(segments, sp), sp)
        };
        // a glob that only brings in a derive macro, or a trait used for its methods, may look
        // unused to rustc
        it.attrs.push(rb.attr_list(sess, "allow", &["unused_imports"], false, sp));
        krate.items.push(it);
    }
}
