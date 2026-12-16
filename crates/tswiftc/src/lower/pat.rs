//! Patterns: irrefutable (`let`, `for`, parameters) and refutable (`switch`, `if case`).

use rustc_ast as r;
use thin_vec::ThinVec;
use tswift_syntax::ast::*;

use super::Lcx;

impl<'a> Lcx<'a> {
    /// Irrefutable binding pattern. `mutable` comes from `var`.
    pub fn pat_irrefutable(&mut self, p: &Pattern, mutable: bool) -> Box<r::Pat> {
        let sp = self.sp(p.span);
        match &p.kind {
            PatternKind::Wildcard => self.rb.pat_wild(sp),
            PatternKind::Ident(id) => {
                if let Some(f) = self.fns.last_mut() {
                    f.locals.insert(id.name.clone());
                    f.deref_names.remove(&id.name);
                }
                self.rb.pat_ident(&id.name, mutable, self.sp(id.span))
            }
            PatternKind::Binding { is_let, inner } => self.pat_irrefutable(inner, !*is_let),
            PatternKind::Tuple(ps) => {
                let ps: ThinVec<_> = ps.iter().map(|p| *self.pat_irrefutable(p, mutable)).collect();
                self.rb.pat(r::PatKind::Tuple(ps), sp)
            }
            PatternKind::Typed(inner, _) => self.pat_irrefutable(inner, mutable),
            _ => self.pat_refutable(p, Some(mutable), None),
        }
    }

    /// Refutable pattern. `binding`: `Some(mutable)` when under `let`/`var`.
    /// `expected_enum`: enum the subject is known to be (for `.case` resolution).
    pub fn pat_refutable(&mut self, p: &Pattern, binding: Option<bool>, expected_enum: Option<&str>) -> Box<r::Pat> {
        let sp = self.sp(p.span);
        match &p.kind {
            PatternKind::Wildcard => self.rb.pat_wild(sp),
            PatternKind::Ident(id) => match binding {
                Some(m) => {
                    if let Some(f) = self.fns.last_mut() {
                        f.locals.insert(id.name.clone());
                        f.deref_names.remove(&id.name);
                    }
                    self.rb.pat_ident(&id.name, m, self.sp(id.span))
                }
                None => {
                    self.err_with_note(
                        id.span,
                        format!("bare identifier `{}` in a pattern", id.name),
                        format!("write `let {0}` to bind a new value, or `.{0}` for an enum case", id.name),
                    );
                    self.rb.pat_wild(sp)
                }
            },
            PatternKind::Binding { is_let, inner } => self.pat_refutable(inner, Some(!*is_let), expected_enum),
            PatternKind::Tuple(ps) => {
                let ps: ThinVec<_> = ps.iter().map(|p| *self.pat_refutable(p, binding, None)).collect();
                self.rb.pat(r::PatKind::Tuple(ps), sp)
            }
            PatternKind::Typed(inner, _) => self.pat_refutable(inner, binding, expected_enum),
            PatternKind::OptionalSome(inner) => {
                let i = self.pat_refutable(inner, binding, None);
                self.rb.pat_some(i, sp)
            }
            PatternKind::Literal(e) => {
                if let ExprKind::Nil = e.kind {
                    return self.rb.pat_path(self.rb.global_path(&["std", "option", "Option", "None"], sp));
                }
                if let ExprKind::Str(_) = e.kind {
                    self.err(p.span, "string literal patterns are not supported yet; compare with `==` in an `if`");
                }
                let lit = self.literal_for_pattern(e);
                self.rb.pat_expr(lit)
            }
            PatternKind::Range { lo, hi, closed } => {
                // `"a"..."z"`: Swift Character ranges are written with string literals
                let lo = lo.as_ref().map(|e| self.char_or_literal(e));
                let hi = hi.as_ref().map(|e| self.char_or_literal(e));
                self.rb.pat_range(lo, hi, *closed, sp)
            }
            PatternKind::EnumCase { ty, case, payload } => self.pat_enum_case(p, ty.as_deref(), case, payload.as_deref(), binding, expected_enum),
            PatternKind::Is(_) => {
                self.err(p.span, "`is` patterns need dynamic casts, which tswift does not have");
                self.rb.pat_wild(sp)
            }
        }
    }

    fn char_or_literal(&mut self, e: &Expr) -> Box<r::Expr> {
        if let Some(t) = self.str_literal_text(e) {
            let mut cs = t.chars();
            if let (Some(c), None) = (cs.next(), cs.next()) {
                return self.rb.char_lit(c, self.sp(e.span));
            }
        }
        self.literal_for_pattern(e)
    }

    fn literal_for_pattern(&mut self, e: &Expr) -> Box<r::Expr> {
        match &e.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Char(_) | ExprKind::Bool(_) => self.expr(e),
            ExprKind::Str(parts) => {
                let s: String = parts.iter().map(|p| if let StrPart::Lit(s) = p { s.as_str() } else { "" }).collect();
                self.rb.str_lit(&s, self.sp(e.span))
            }
            ExprKind::Unary(UnOp::Neg, inner) if matches!(inner.kind, ExprKind::Int(_) | ExprKind::Float(_)) => self.expr(e),
            _ => {
                self.err(e.span, "only literals can be used here in a pattern");
                self.rb.err_expr(self.sp(e.span))
            }
        }
    }

    fn pat_enum_case(
        &mut self,
        p: &Pattern,
        ty: Option<&[PathSegment]>,
        case: &Ident,
        payload: Option<&[PatternArg]>,
        binding: Option<bool>,
        expected_enum: Option<&str>,
    ) -> Box<r::Pat> {
        let sp = self.sp(p.span);
        let Some(target) = self.resolve_case_target(ty, case, expected_enum) else {
            return self.rb.pat_wild(sp);
        };
        let sub = |this: &mut Self, a: &PatternArg| this.pat_refutable(&a.pattern, binding, None);
        match target {
            CaseTarget::Builtin(path_segs, has_payload) => {
                let path = self.rb.global_path(path_segs, self.sp(case.span));
                match (payload, has_payload) {
                    (Some(args), true) => {
                        let ps: ThinVec<_> = args.iter().map(|a| *sub(self, a)).collect();
                        self.rb.pat_tuple_struct(path, ps, sp)
                    }
                    (None, true) => self.rb.pat_tuple_struct(path, thin_vec::thin_vec![*self.rb.pat(r::PatKind::Rest, sp)], sp),
                    (None, false) => self.rb.pat_path(path),
                    (Some(_), false) => {
                        self.err(p.span, format!("`.{}` has no associated values", case.name));
                        self.rb.pat_wild(sp)
                    }
                }
            }
            CaseTarget::Crate { enum_name, info } => {
                let path = self.case_path(&enum_name, case);
                match (&info.payload, payload) {
                    (None, None) => self.rb.pat_path(path),
                    (None, Some(_)) => {
                        self.err(p.span, format!("enum case `{}` has no associated values", case.name));
                        self.rb.pat_wild(sp)
                    }
                    (Some(_), None) => {
                        if info.is_struct_variant() {
                            self.rb.pat(r::PatKind::Struct(None, path, ThinVec::new(), r::PatFieldsRest::Rest(sp)), sp)
                        } else {
                            self.rb.pat_tuple_struct(path, thin_vec::thin_vec![*self.rb.pat(r::PatKind::Rest, sp)], sp)
                        }
                    }
                    (Some(labels), Some(args)) => {
                        if labels.len() != args.len() {
                            self.err(
                                p.span,
                                format!("enum case `{}` has {} associated values, but the pattern has {}", case.name, labels.len(), args.len()),
                            );
                            return self.rb.pat_wild(sp);
                        }
                        for (l, a) in labels.iter().zip(args) {
                            if let (Some(al), Some(l)) = (&a.label, l)
                                && al.name != *l
                            {
                                self.err(al.span, format!("expected label `{l}`, found `{}`", al.name));
                            }
                        }
                        if info.is_struct_variant() {
                            let fields: Vec<_> = labels
                                .iter()
                                .zip(args)
                                .map(|(l, a)| {
                                    let id = self.rb.ident(l.as_deref().unwrap_or("_"), self.sp(a.pattern.span));
                                    (id, sub(self, a))
                                })
                                .collect();
                            self.rb.pat_struct(path, fields, sp)
                        } else {
                            let ps: ThinVec<_> = args.iter().map(|a| *sub(self, a)).collect();
                            self.rb.pat_tuple_struct(path, ps, sp)
                        }
                    }
                }
            }
        }
    }
}

pub enum CaseTarget {
    /// Option/Result variant: (global path, has payload)
    Builtin(&'static [&'static str], bool),
    Crate { enum_name: String, info: crate::index::CaseInfo },
}

impl<'a> Lcx<'a> {
    /// Find which enum a `.case` / `Type.case` refers to.
    pub fn resolve_case_target(&mut self, ty: Option<&[PathSegment]>, case: &Ident, expected_enum: Option<&str>) -> Option<CaseTarget> {
        let builtin = |name: &str| -> Option<CaseTarget> {
            Some(match name {
                "some" => CaseTarget::Builtin(&["std", "option", "Option", "Some"], true),
                "none" => CaseTarget::Builtin(&["std", "option", "Option", "None"], false),
                "success" => CaseTarget::Builtin(&["std", "result", "Result", "Ok"], true),
                "failure" => CaseTarget::Builtin(&["std", "result", "Result", "Err"], true),
                _ => return None,
            })
        };
        if let Some(segs) = ty {
            let tname = segs.last().map(|s| s.name.name.as_str()).unwrap_or("");
            if tname == "Optional" || tname == "Result" {
                if let Some(t) = builtin(&case.name) {
                    return Some(t);
                }
            }
            let tname = if tname == "Self" { self.self_type_name().unwrap_or_default() } else { tname.to_string() };
            return match self.ix.case_in(&tname, &case.name) {
                Some((e, info)) => Some(CaseTarget::Crate { enum_name: e.to_string(), info: info.clone() }),
                None => {
                    self.err(case.span, format!("`{tname}` has no case `{}`", case.name));
                    None
                }
            };
        }
        if let Some(e) = expected_enum {
            if let Some((e, info)) = self.ix.case_in(e, &case.name) {
                return Some(CaseTarget::Crate { enum_name: e.to_string(), info: info.clone() });
            }
        }
        if let Some((e, info)) = self.ix.resolve_case(&case.name) {
            return Some(CaseTarget::Crate { enum_name: e.to_string(), info: info.clone() });
        }
        if let Some(t) = builtin(&case.name) {
            return Some(t);
        }
        match self.ix.cases_by_name.get(&case.name) {
            Some(owners) if owners.len() > 1 => {
                let list = owners.iter().map(|o| format!("`{o}.{}`", case.name)).collect::<Vec<_>>().join(", ");
                self.err_with_note(case.span, format!("ambiguous enum case `.{}`", case.name), format!("write one of {list}"));
            }
            _ => self.err(case.span, format!("cannot find enum case `.{}` in this crate", case.name)),
        }
        None
    }

    /// `Enum::case` path (handles `Self`).
    pub fn case_path(&mut self, enum_name: &str, case: &Ident) -> r::Path {
        let csp = self.sp(case.span);
        self.rb.path(&[enum_name, &case.name], csp)
    }
}
