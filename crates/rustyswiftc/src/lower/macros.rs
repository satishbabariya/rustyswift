//! Rust macros called from RustySwift (#427): `#vec(1, 2, 3)`, `#writeln(&out, "{}", x)`,
//! `#matches(x, case .some(1))`, `#serde_json.json(point)`; and Swift's own `#` forms (`#line`,
//! `#file`, `#function`, `#warning("…")`). See `docs/design/decisions/427-rust-macros.md`.
//!
//! A macro call lowers to a placeholder call, `__rustyswift_macro(path, args…)`, whose arguments
//! are the lowered arguments (a labeled one is `name = value`, a `case` pattern is `let P = guard`
//! with `_` for no guard). `tokens::fill` turns it into a `MacCall` once the module passes that
//! rewrite paths have run, printing each argument into the macro's token stream.

use rustc_ast as r;
use rustyswift_syntax::ast::*;
use rustyswift_syntax::parser::SWIFT_POUND_FORMS;
use thin_vec::{ThinVec, thin_vec};

use super::Lcx;
use super::expr::is_place_like;
use crate::rb::PExpr;

/// The function a macro call is lowered to until `tokens::fill` makes it a `MacCall`.
pub const MACRO_PLACEHOLDER: &str = "__rustyswift_macro";

impl Lcx<'_> {
    /// `#name(args)`, `#path.name(args)`.
    pub fn rust_macro_call(&mut self, m: &MacroName, args: &[Arg], name_span: rustyswift_syntax::Span, sp: rustc_span::Span) -> PExpr {
        if m.path.len() == 1 && SWIFT_POUND_FORMS.contains(&m.path[0].name.as_str()) {
            return self.pound_call(m, args, name_span, sp);
        }
        let psp = self.sp(name_span);
        let segs: Vec<&str> = m.path.iter().map(|s| s.name.as_str()).collect();
        let mut path = self.rb.path(&segs, psp);
        for (seg, id) in path.segments.iter_mut().zip(&m.path) {
            seg.ident.span = self.sp(id.span);
        }
        let mut out: ThinVec<PExpr> = thin_vec![self.rb.expr_path(path)];
        for (i, a) in args.iter().enumerate() {
            let asp = self.sp(a.value.span);
            let v = match &a.value.kind {
                ExprKind::CasePattern(p) => {
                    if a.label.is_some() {
                        self.err(a.span, "a `case` pattern argument has no label");
                    }
                    let st = if i > 0 { self.type_of(&args[i - 1].value) } else { None };
                    let pat = self.pat_refutable(p, None, st.as_ref());
                    let guard = self.take_pat_guard(asp).unwrap_or_else(|| self.rb.expr(r::ExprKind::Underscore, asp));
                    self.rb.expr(r::ExprKind::Let(pat, guard, asp, r::Recovered::No), asp)
                }
                // a string literal is Rust's, as written: a format string, `#env("HOME")`
                ExprKind::Str(_) if let Some(text) = self.str_literal_text(&a.value) => self.rb.str_lit(&text, asp),
                // the scrutinee of a pattern argument (`#matches(s, case "a")`)
                _ if args.get(i + 1).is_some_and(|n| matches!(n.value.kind, ExprKind::CasePattern(_))) => {
                    let ExprKind::CasePattern(p) = &args[i + 1].value.kind else { unreachable!() };
                    self.match_subject_for(&a.value, &[&**p])
                }
                // a place is passed as the place: the macro borrows or moves it
                _ if is_place_like(&a.value) => self.place(&a.value, false),
                _ => self.expr(&a.value),
            };
            let v = match &a.label {
                Some(l) => {
                    let lsp = self.sp(l.span);
                    let name = self.rb.expr_path(self.rb.path(&[l.name.as_str()], lsp));
                    self.rb.expr(r::ExprKind::Assign(name, v, lsp), self.sp(a.span))
                }
                None => v,
            };
            out.push(v);
        }
        let f = self.rb.expr_path(self.rb.path(&[MACRO_PLACEHOLDER], psp));
        self.rb.call(f, out, sp)
    }

    /// `#line`, `#file`, `#function`, … (not called): the Swift literal it stands for.
    pub fn pound_literal(&mut self, m: &MacroName, span: rustyswift_syntax::Span, sp: rustc_span::Span) -> Option<Expr> {
        let name = m.path.iter().map(|s| s.name.as_str()).collect::<Vec<_>>().join(".");
        let loc = self.sess.source_map().lookup_char_pos(sp.lo());
        let file = || loc.file.name.prefer_local_unconditionally().to_string();
        let kind = match name.as_str() {
            "line" => ExprKind::Int(loc.line.to_string()),
            "column" => ExprKind::Int((loc.col.0 + 1).to_string()),
            "file" | "filePath" => ExprKind::Str(vec![StrPart::Lit(file())]),
            "fileID" => {
                let f = file();
                let base = std::path::Path::new(&f).file_name().map_or(f.clone(), |b| b.to_string_lossy().into_owned());
                let module = self.sess.opts.crate_name.clone().unwrap_or_default();
                ExprKind::Str(vec![StrPart::Lit(format!("{module}/{base}"))])
            }
            "function" => {
                let f = m.function.clone().unwrap_or_else(|| self.sess.opts.crate_name.clone().unwrap_or_default());
                ExprKind::Str(vec![StrPart::Lit(f)])
            }
            _ if SWIFT_POUND_FORMS.contains(&name.as_str()) => {
                self.unavailable_pound_form(&name, span);
                return None;
            }
            _ => {
                self.err_with_note(
                    span,
                    format!("a Rust macro is called with parentheses: `#{name}(…)`"),
                    "Swift's own `#` forms are `#line`, `#column`, `#file`, `#fileID`, `#filePath` and `#function`",
                );
                return None;
            }
        };
        Some(Expr { kind, span })
    }

    /// `#warning("…")`, `#error("…")`, and the Swift forms that are not available when called.
    fn pound_call(&mut self, m: &MacroName, args: &[Arg], span: rustyswift_syntax::Span, sp: rustc_span::Span) -> PExpr {
        let name = m.path[0].name.as_str();
        match name {
            "warning" | "error" => {
                let msg = match args {
                    [a] if a.label.is_none() => self.str_literal_text(&a.value),
                    _ => None,
                };
                let Some(msg) = msg else {
                    self.err(span, format!("`#{name}` takes one string literal: `#{name}(\"message\")`"));
                    return self.rb.err_expr(sp);
                };
                let at = args[0].value.span;
                if name == "warning" {
                    self.diags.push(rustyswift_syntax::Diagnostic::warning(at, msg));
                    self.rb.unit(sp)
                } else {
                    self.err(at, msg);
                    self.rb.err_expr(sp)
                }
            }
            "line" | "column" | "file" | "filePath" | "fileID" | "function" => {
                let msg = format!("`#{name}` is Swift's, not a macro to call: write `#{name}` without parentheses");
                match rust_twin(name) {
                    Some(r) => self.err_with_note(span, msg, format!("Rust's `{r}!()` is `#std.{r}()`")),
                    None => self.err(span, msg),
                }
                self.rb.err_expr(sp)
            }
            _ => {
                self.unavailable_pound_form(name, span);
                self.rb.err_expr(sp)
            }
        }
    }

    fn unavailable_pound_form(&mut self, name: &str, span: rustyswift_syntax::Span) {
        let note = match name {
            "available" | "unavailable" => "it checks an Apple platform version, and RustySwift has none",
            "selector" => "it names an Objective-C method",
            "keyPath" => "it is Objective-C's; a key path is `\\Type.property`",
            "warning" | "error" => "it takes a string literal: `#warning(\"message\")`",
            "colorLiteral" | "imageLiteral" | "fileLiteral" => "playground literals are Xcode's",
            "expect" | "require" => "Swift Testing is not available; use `#assert(…)` or `#assert_eq(…)`",
            _ => "it is a Swift compiler or SwiftUI form",
        };
        self.err_with_note(span, format!("`#{name}` is not available in RustySwift"), note);
    }

    /// `case <pattern>` outside a macro's arguments.
    pub fn stray_case_pattern(&mut self, span: rustyswift_syntax::Span, sp: rustc_span::Span) -> PExpr {
        self.err(span, "a `case` pattern is only an argument of a Rust macro, such as `#matches(x, case .some(1))`");
        self.rb.err_expr(sp)
    }
}

/// Rust's macro for a Swift `#` form.
fn rust_twin(name: &str) -> Option<&'static str> {
    match name {
        "line" => Some("line"),
        "column" => Some("column"),
        "file" | "filePath" => Some("file"),
        _ => None,
    }
}
