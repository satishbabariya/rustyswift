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
        let mut stmts = thin_vec![local];
        // `"<width$"`: a width or precision named by a variable, which is an `Int`; Rust's
        // formatting takes a `usize`, so a local of that name holds it converted (#427)
        for name in spec_arg_names(&spec) {
            let id = Expr { kind: ExprKind::Ident(Ident { name: name.clone(), span: args[1].value.span }, vec![]), span: args[1].value.span };
            let v = self.expr(&id);
            let mut path = self.rb.global_path(&["rustyswift_rt", "ts_convert"], fsp);
            path.segments.last_mut().unwrap().args = Some(Box::new(rustc_ast::GenericArgs::AngleBracketed(rustc_ast::AngleBracketedArgs {
                span: fsp,
                args: thin_vec![
                    rustc_ast::AngleBracketedArg::Arg(rustc_ast::GenericArg::Type(self.rb.ty_name("usize", fsp))),
                    rustc_ast::AngleBracketedArg::Arg(rustc_ast::GenericArg::Type(self.rb.ty_infer(fsp))),
                ],
            })));
            let conv = self.rb.call(self.rb.expr_path(path), thin_vec![v], fsp);
            stmts.push(self.rb.local(self.rb.pat_ident(&name, false, fsp), None, Some(conv), None, fsp));
        }
        let tts = vec![
            self.rb.tok_str(&format!("{{:{spec}}}"), fsp),
            self.rb.tok(TokenKind::Comma, fsp),
            self.rb.tok_ident(&tmp, vsp),
        ];
        let m = self.rb.mac_expr(&["std", "format"], tts, sp);
        stmts.push(self.rb.tail(m));
        self.rb.block_expr(self.rb.block(stmts, sp), None)
    }
}

/// The variables a format spec names for its width or precision (`width` in `"<width$"`, `p` in
/// `".p$"`); positional ones (`1$`) are not names.
fn spec_arg_names(spec: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for (i, _) in spec.match_indices('$') {
        let start = spec[..i].rfind(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).map_or(0, |j| j + 1);
        let name = &spec[start..i];
        if name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && !out.iter().any(|n| n == name) {
            out.push(name.to_string());
        }
    }
    out
}
