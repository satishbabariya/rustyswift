//! The Foundation-style string subset of the runtime (#278, `rustyswift_rt::foundation`):
//! `CharacterSet` members written as `.whitespaces`, and `String(format:)`.

use thin_vec::ThinVec;
use rustyswift_syntax::ast::*;

use super::Lcx;
use crate::rb::PExpr;

/// The `CharacterSet` constants of the runtime.
pub const CHARACTER_SETS: &[&str] = &[
    "whitespaces",
    "newlines",
    "whitespacesAndNewlines",
    "decimalDigits",
    "letters",
    "uppercaseLetters",
    "lowercaseLetters",
    "alphanumerics",
    "punctuationCharacters",
    "symbols",
    "controlCharacters",
];

impl Lcx<'_> {
    /// `.whitespaces` where a `CharacterSet` is expected, or where nothing of the crate has that
    /// name (an argument of `trimmingCharacters(in:)`).
    pub fn character_set_member(&self, expected: Option<&Type>, name: &Ident, sp: rustc_span::Span) -> Option<PExpr> {
        if !CHARACTER_SETS.contains(&name.name.as_str()) {
            return None;
        }
        let fits = match expected.map(|t| &t.kind) {
            Some(TypeKind::Path(segs)) => segs.len() == 1 && segs[0].name.name == "CharacterSet" && !self.ix.types.contains("CharacterSet"),
            None | Some(TypeKind::Infer) => !self.ix.cases_by_name.contains_key(&name.name) && !self.ix.types.contains("CharacterSet"),
            Some(_) => false,
        };
        fits.then(|| self.rb.expr_path(self.rb.global_path(&["rustyswift_rt", "CharacterSet", &name.name], sp)))
    }

    /// `String(format: f, a, b)` → `::rustyswift_rt::ts_format(f, &[ts_format_arg(&a), …])`
    pub fn string_format(&mut self, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        let f = self.expr(&args[0].value);
        let mut items: ThinVec<PExpr> = ThinVec::new();
        for a in &args[1..] {
            let v = if super::expr::is_place_like(&a.value) { self.place(&a.value, false) } else { self.expr(&a.value) };
            let vsp = v.span;
            let r = self.rb.addr_of(false, v, vsp);
            items.push(self.rb.call_global(&["rustyswift_rt", "ts_format_arg"], ThinVec::from([r]), vsp));
        }
        let arr = self.rb.array(items, sp);
        let arr = self.rb.addr_of(false, arr, sp);
        self.rb.call_global(&["rustyswift_rt", "ts_format"], ThinVec::from([f, arr]), sp)
    }
}

/// `String(format:…)`: the first argument is labeled `format`.
pub fn is_string_format(args: &[Arg]) -> bool {
    args.first().is_some_and(|a| a.label.as_ref().is_some_and(|l| l.name == "format")) && args[1..].iter().all(|a| a.label.is_none())
}
