//! Formatting with a width and a precision, without Foundation (#427): `String(x, format: ".2")`
//! and its interpolation form `"\(x, format: ".2")"` (the parser turns the second into the
//! first). The format is Rust's format spec, the part after `:` in `{:>8.2}`, so it lowers to
//! `{ let __f = &x; ::std::format!("{:>8.2}", __f) }`.

use rustc_ast::token::TokenKind;
use thin_vec::thin_vec;
use rustyswift_syntax::ast::*;

use super::Lcx;
use crate::rb::PExpr;

/// `String(x, format: spec)`: one unlabeled argument, then `format:`.
pub fn is_format_spec_call(args: &[Arg]) -> bool {
    matches!(args, [a, f] if a.label.is_none() && f.label.as_ref().is_some_and(|l| l.name == "format"))
}

/// Foundation's `String(format: f, a, …)`: the first argument is labeled `format`. It was
/// removed with the rest of the Foundation-style layer (#427).
pub fn is_printf_format_call(args: &[Arg]) -> bool {
    args.first().is_some_and(|a| a.label.as_ref().is_some_and(|l| l.name == "format")) && args[1..].iter().all(|a| a.label.is_none())
}

impl Lcx<'_> {
    /// `String(format: "%.2f", x)`: an error that names the replacement.
    pub fn printf_format_removed(&mut self, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        self.err_with_note(
            args[0].value.span,
            "`String(format:)` is Foundation and is not available",
            "use a Rust format spec instead: `\"\\(x, format: \".2\")\"` or `String(x, format: \">8\")`",
        );
        self.rb.err_expr(sp)
    }

    pub fn string_format_spec(&mut self, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        let Some(spec) = self.str_literal_text(&args[1].value) else {
            self.err(args[1].value.span, "the format must be a string literal, such as `\".2\"` or `\">8\"`");
            return self.rb.err_expr(sp);
        };
        if spec.contains(['{', '}']) {
            self.err(args[1].value.span, "a format is a Rust format spec without braces, such as `\">8.2\"` for `{:>8.2}`");
            return self.rb.err_expr(sp);
        }
        let a = &args[0].value;
        let v = if super::expr::is_place_like(a) { self.place(a, false) } else { self.expr(a) };
        let vsp = v.span;
        let r = self.rb.addr_of(false, v, vsp);
        let tmp = self.gensym("f");
        let local = self.rb.local(self.rb.pat_ident(&tmp, false, vsp), None, Some(r), None, vsp);
        let fsp = self.sp(args[1].value.span);
        let tts = vec![
            self.rb.tok_str(&format!("{{:{spec}}}"), fsp),
            self.rb.tok(TokenKind::Comma, fsp),
            self.rb.tok_ident(&tmp, vsp),
        ];
        let m = self.rb.mac_expr(&["std", "format"], tts, sp);
        self.rb.block_expr(self.rb.block(thin_vec![local, self.rb.tail(m)], sp), None)
    }
}
