//! `--ide-facts <file>`: what an editor needs for go-to-definition and hover, read from rustc's
//! own analysis of the lowered program (`docs/design/lsp.md`, section 5a).
//!
//! The lowering gives generated nodes the spans of the Swift constructs, so rustc's resolution
//! and type-check results already point into `.swift` files. This walks the HIR after analysis
//! and writes one JSON object per line:
//!
//! ```text
//! {"use":["/abs/main.swift",lo,hi],"def":["/abs/geo.swift",lo,hi]}
//! {"type":["/abs/main.swift",lo,hi],"ty":"[Int]"}
//! ```
//!
//! Offsets are bytes into the named file. A fact is kept only when its span is exactly one
//! identifier of a `.swift` file, which drops the generated glue that shares a larger span.
//! Types are spelled the Swift way by the diagnostics' type rewriting; a type that rewriting
//! does not handle is left out.
//!
//! rustc runs `after_analysis` only when analysis found no errors, so a module with errors has
//! no facts; the editor then uses its syntactic fallback.

use crate::fx::HashSet;
use std::fmt::Write as _;
use std::path::PathBuf;

use rustc_hir as hir;
use rustc_hir::def::Res;
use rustc_hir::intravisit::{self, Visitor};
use rustc_middle::hir::nested_filter;
use rustc_middle::ty::{self, TyCtxt, TypeVisitableExt, TypeckResults};
use rustc_span::{FileName, Span};

use crate::diagnostics::text::rewrite_whole_type;

/// Crates that are never rustyswift libraries.
const RUST_CRATES: &[&str] = &["std", "core", "alloc", "rustyswift_rt", "proc_macro", "compiler_builtins"];

/// A byte range of one file.
type Loc = (PathBuf, u32, u32);

struct Facts<'tcx> {
    tcx: TyCtxt<'tcx>,
    results: Option<&'tcx TypeckResults<'tcx>>,
    out: String,
    /// one definition and one type per use span (the outermost node of generated glue wins)
    seen_use: HashSet<Loc>,
    seen_type: HashSet<Loc>,
    /// `canonicalize` is a system call; once per file
    canonical: std::cell::RefCell<crate::fx::HashMap<PathBuf, PathBuf>>,
}

/// Write the facts of the analyzed crate to `path`.
pub fn write(tcx: TyCtxt<'_>, path: &std::path::Path) -> std::io::Result<()> {
    let mut f = Facts { tcx, results: None, out: String::new(), seen_use: HashSet::default(), seen_type: HashSet::default(), canonical: Default::default() };
    tcx.hir_visit_all_item_likes_in_crate(&mut f);
    std::fs::write(path, f.out)
}

fn is_ident(s: &str) -> bool {
    let s = s.strip_prefix('`').and_then(|s| s.strip_suffix('`')).unwrap_or(s);
    !s.is_empty() && s.chars().all(|c| c.is_alphanumeric() || c == '_') && !s.starts_with(|c: char| c.is_ascii_digit())
}

fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out
}

fn loc_json((file, lo, hi): &Loc) -> String {
    format!("[\"{}\",{lo},{hi}]", escape(&file.to_string_lossy()))
}

impl<'tcx> Facts<'tcx> {
    /// The file and offsets of `sp`, if it is in a `.swift` file (not a macro expansion).
    fn loc(&self, sp: Span) -> Option<Loc> {
        if sp.is_dummy() || sp.from_expansion() {
            return None;
        }
        let sm = self.tcx.sess.source_map();
        let lo = sm.lookup_byte_offset(sp.lo());
        let hi = sm.lookup_byte_offset(sp.hi());
        if !std::sync::Arc::ptr_eq(&lo.sf, &hi.sf) {
            return None;
        }
        let path = match &lo.sf.name {
            FileName::Real(r) => r.local_path()?.to_path_buf(),
            _ => return None,
        };
        if path.extension().is_none_or(|e| e != "swift") {
            return None;
        }
        let path = self.canonical.borrow_mut().entry(path.clone()).or_insert_with(|| path.canonicalize().unwrap_or(path)).clone();
        Some((path, lo.pos.0, hi.pos.0))
    }

    /// The location of `sp` if its source text is one identifier (when the text is available).
    fn ident_loc(&self, sp: Span) -> Option<Loc> {
        let loc = self.loc(sp)?;
        match self.tcx.sess.source_map().span_to_snippet(sp) {
            Ok(text) if !is_ident(&text) => None,
            _ => Some(loc),
        }
    }

    fn def_loc(&self, res: Res) -> Option<Loc> {
        match res {
            Res::Local(hid) => match self.tcx.hir_node(hid) {
                hir::Node::Pat(hir::Pat { kind: hir::PatKind::Binding(_, _, ident, _), .. }) => self.ident_loc(ident.span),
                _ => None,
            },
            Res::Def(_, def_id) => self.def_id_loc(def_id),
            Res::SelfTyAlias { alias_to, .. } => self.def_id_loc(alias_to),
            _ => None,
        }
    }

    fn def_id_loc(&self, def_id: hir::def_id::DefId) -> Option<Loc> {
        if !def_id.is_local() {
            // Rust crates have no `.swift` sources; skipping them avoids decoding their spans
            // (and importing their source files' line tables), which is most of the cost
            let krate = self.tcx.crate_name(def_id.krate);
            if RUST_CRATES.contains(&krate.as_str()) {
                return None;
            }
            return self.loc(self.tcx.def_ident_span(def_id)?);
        }
        let sp = self.tcx.def_ident_span(def_id)?;
        if let Some(l) = self.ident_loc(sp) {
            return Some(l);
        }
        // a stored property's field carries the span of its whole declaration (`var x: Int`):
        // narrow it to the first occurrence of the name
        let (file, lo, _) = self.loc(sp)?;
        let text = self.tcx.sess.source_map().span_to_snippet(sp).ok()?;
        let name = self.tcx.opt_item_name(def_id)?;
        let name = name.as_str().trim_start_matches("r#");
        let at = text.match_indices(name).map(|(i, _)| i).find(|&i| {
            let before = text[..i].chars().next_back();
            let after = text[i + name.len()..].chars().next();
            !before.is_some_and(|c| c.is_alphanumeric() || c == '_') && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
        })?;
        Some((file, lo + at as u32, lo + (at + name.len()) as u32))
    }

    fn add_use(&mut self, use_sp: Span, def: Option<Loc>) {
        let (Some(u), Some(d)) = (self.ident_loc(use_sp), def) else { return };
        if self.seen_use.insert(u.clone()) {
            let _ = writeln!(self.out, "{{\"use\":{},\"def\":{}}}", loc_json(&u), loc_json(&d));
        }
    }

    fn add_type(&mut self, sp: Span, ty: Option<ty::Ty<'tcx>>) {
        let Some(ty) = ty else { return };
        if ty.references_error() {
            return;
        }
        let Some(l) = self.ident_loc(sp) else { return };
        if self.seen_type.contains(&l) {
            return;
        }
        // canonical paths (`alloc::vec::Vec`): finding the visible re-export (`std::vec::Vec`)
        // computes a map over every crate, a fixed 5 ms, and the rewriting strips both
        let rust = ty::print::with_no_trimmed_paths!(ty::print::with_no_visible_paths!(ty.to_string()));
        let Some(swift) = rewrite_whole_type(&rust) else { return };
        // a borrowed or `inout` place still holds a value of the plain type
        let mut swift = swift.strip_prefix("inout ").or_else(|| swift.strip_prefix("borrowing ")).unwrap_or(&swift).to_string();
        // an `indirect` payload is stored boxed; its binding is the payload
        if let Some(inner) = swift.strip_prefix("Box<").and_then(|t| t.strip_suffix('>')) {
            swift = inner.to_string();
        }
        // the lowering's own wrappers (cells, borrows of generated glue) are not Swift types
        if swift.contains("__") || swift.contains("Global<") || swift.contains("RefCell<") || swift.contains("Unref") {
            return;
        }
        self.seen_type.insert(l.clone());
        let _ = writeln!(self.out, "{{\"type\":{},\"ty\":\"{}\"}}", loc_json(&l), escape(&swift));
    }
}

impl<'tcx> Visitor<'tcx> for Facts<'tcx> {
    type NestedFilter = nested_filter::OnlyBodies;

    fn maybe_tcx(&mut self) -> TyCtxt<'tcx> {
        self.tcx
    }

    fn visit_nested_body(&mut self, id: hir::BodyId) {
        let old = self.results.replace(self.tcx.typeck_body(id));
        let body = self.tcx.hir_body(id);
        self.visit_body(body);
        self.results = old;
    }

    fn visit_qpath(&mut self, qpath: &'tcx hir::QPath<'tcx>, id: hir::HirId, _sp: Span) {
        let (res, seg_sp) = match qpath {
            hir::QPath::Resolved(_, path) => (path.res, path.segments.last().map(|s| s.ident.span)),
            hir::QPath::TypeRelative(_, seg) => (self.results.map_or(Res::Err, |r| r.qpath_res(qpath, id)), Some(seg.ident.span)),
        };
        if let Some(use_sp) = seg_sp {
            let def = self.def_loc(res);
            self.add_use(use_sp, def);
        }
        intravisit::walk_qpath(self, qpath, id);
    }

    fn visit_expr(&mut self, e: &'tcx hir::Expr<'tcx>) {
        if let Some(r) = self.results {
            // a wrapped variable's use, `level` read as `_level.wrappedValue` (`wrappers.rs`): the
            // member's name has an empty span; the name written has the wrapped value's type
            let member = match e.kind {
                hir::ExprKind::MethodCall(seg, ..) => Some(seg.ident),
                hir::ExprKind::Field(_, ident) => Some(ident),
                _ => None,
            };
            if let Some(ident) = member
                && ident.span.is_empty()
                && ident.name.as_str() == "wrappedValue"
            {
                self.add_type(e.span, r.expr_ty_opt(e));
            }
            match e.kind {
                hir::ExprKind::Path(ref qpath) => {
                    let sp = match qpath {
                        hir::QPath::Resolved(_, p) => p.segments.last().map(|s| s.ident.span),
                        hir::QPath::TypeRelative(_, s) => Some(s.ident.span),
                    };
                    if let Some(sp) = sp {
                        self.add_type(sp, r.expr_ty_opt(e));
                    }
                }
                hir::ExprKind::MethodCall(seg, ..) => {
                    let def = r.type_dependent_def_id(e.hir_id).and_then(|d| self.def_id_loc(d));
                    self.add_use(seg.ident.span, def);
                }
                hir::ExprKind::Field(base, ident) => {
                    let def = r
                        .expr_ty_adjusted_opt(base)
                        .map(|t| t.peel_refs())
                        .and_then(|t| t.ty_adt_def())
                        .filter(|adt| adt.is_struct())
                        .and_then(|adt| {
                            let idx = r.field_index(e.hir_id);
                            adt.non_enum_variant().fields.get(idx).map(|f| f.did)
                        })
                        .and_then(|d| self.def_id_loc(d));
                    self.add_use(ident.span, def);
                    self.add_type(ident.span, r.expr_ty_opt(e));
                }
                _ => {}
            }
        }
        intravisit::walk_expr(self, e);
    }

    fn visit_pat(&mut self, p: &'tcx hir::Pat<'tcx>) {
        if let (Some(r), hir::PatKind::Binding(_, hid, ident, _)) = (self.results, p.kind) {
            self.add_type(ident.span, r.node_type_opt(hid));
        }
        intravisit::walk_pat(self, p);
    }
}
