//! Patterns: irrefutable (`let`, `for`, parameters) and refutable (`switch`, `if case`).

use rustc_ast as r;
use thin_vec::ThinVec;
use rustyswift_syntax::ast::*;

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
                    f.vars.remove(&id.name);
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
    /// `expected`: the subject's type when the type environment knows it (`.case` resolution,
    /// and the types of the names the pattern binds).
    pub fn pat_refutable(&mut self, p: &Pattern, binding: Option<bool>, expected: Option<&Type>) -> Box<r::Pat> {
        self.pat_depth += 1;
        let r = self.pat_refutable_inner(p, binding, expected);
        self.pat_depth -= 1;
        r
    }

    /// A text literal pattern (`case "+"`, `case "a"..."m"` on a `String`) matches like Swift's
    /// `~=`: a binding, and the guard `::rustyswift_rt::ts_matches(&PATTERN, &binding)` pushed to
    /// `pat_guards` for the user of the pattern. At the top level the binding is `ref`, so the
    /// subject is not moved; nested, it follows the default binding mode.
    fn text_pattern(&mut self, pattern: Box<r::Expr>, sp: rustc_span::Span) -> Box<r::Pat> {
        let name = self.gensym("p");
        let pat = if self.pat_depth == 1 { self.rb.pat_ident_ref(&name, sp) } else { self.rb.pat_ident(&name, false, sp) };
        let pr = self.rb.addr_of(false, pattern, sp);
        let v = self.rb.addr_of(false, self.rb.expr_ident(&name, sp), sp);
        let g = self.rb.call_global(&["rustyswift_rt", "ts_matches"], thin_vec::thin_vec![pr, v], sp);
        self.pat_guards.push(g);
        pat
    }

    /// Take the guards of the pattern just lowered, joined with `&&`.
    pub fn take_pat_guard(&mut self, sp: rustc_span::Span) -> Option<Box<r::Expr>> {
        let gs = std::mem::take(&mut self.pat_guards);
        gs.into_iter().reduce(|a, b| self.rb.binary(r::BinOpKind::And, sp, a, b, sp))
    }

    fn pat_refutable_inner(&mut self, p: &Pattern, binding: Option<bool>, expected: Option<&Type>) -> Box<r::Pat> {
        let sp = self.sp(p.span);
        match &p.kind {
            PatternKind::Wildcard => self.rb.pat_wild(sp),
            PatternKind::Ident(id) => match binding {
                Some(m) => {
                    if let Some(f) = self.fns.last_mut() {
                        f.locals.insert(id.name.clone());
                        f.deref_names.remove(&id.name);
                    }
                    self.bind_var(&id.name, expected.cloned());
                    // a copy made from a reference (`Owned`) is made mutable by its rebinding; a
                    // `mut` binding is not allowed while matching through a reference
                    let m = m && !self.owned_binds.contains(&id.span.lo);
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
            PatternKind::Binding { is_let, inner } => self.pat_refutable(inner, Some(!*is_let), expected),
            PatternKind::Tuple(ps) => {
                let tys: Vec<Option<Type>> = match expected.map(|t| self.norm_ty(t).kind) {
                    Some(TypeKind::Tuple(ts, _)) if ts.len() == ps.len() => ts.into_iter().map(Some).collect(),
                    _ => vec![None; ps.len()],
                };
                let ps: ThinVec<_> = ps.iter().zip(tys).map(|(p, t)| *self.pat_refutable(p, binding, t.as_ref())).collect();
                self.rb.pat(r::PatKind::Tuple(ps), sp)
            }
            PatternKind::Typed(inner, t) => {
                let t = t.clone();
                self.pat_refutable(inner, binding, Some(&t))
            }
            PatternKind::OptionalSome(inner) => {
                let it = optional_inner(self, expected);
                // `case "hi"?` at the top: the subject is matched by value, so a text pattern's
                // binding inside the `Some` is `ref` too and the subject is not moved
                let top_text = self.pat_depth == 1 && matches!(inner.kind, PatternKind::Literal(_) | PatternKind::Range { .. });
                if top_text {
                    self.pat_depth -= 1;
                }
                let i = self.pat_refutable(inner, binding, it.as_ref());
                if top_text {
                    self.pat_depth += 1;
                }
                self.rb.pat_some(i, sp)
            }
            PatternKind::Literal(e) => {
                if let ExprKind::Nil = e.kind {
                    return self.rb.pat_path(self.rb.global_path(&["std", "option", "Option", "None"], sp));
                }
                if let ExprKind::Str(_) | ExprKind::Char(_) = e.kind {
                    let lit = self.literal_for_pattern(e);
                    return self.text_pattern(lit, sp);
                }
                // `[3, 2]`: the value is compared with `==` (`Cmp(&[3, 2], …).ts_eq()`)
                if let ExprKind::Array(_) = e.kind {
                    return self.eq_pattern(e, expected, sp);
                }
                // `case limit:` with `limit` a value in scope: an expression pattern
                if let ExprKind::Ident(id, _) = &e.kind {
                    let known = self.type_of(e).is_some() || self.is_global(&id.name) || self.fns.last().is_some_and(|f| f.locals.contains(&id.name));
                    if !known {
                        let id = id.clone();
                        return self.pat_refutable_inner(&Pattern { kind: PatternKind::Ident(id), span: p.span }, None, expected);
                    }
                    return self.eq_pattern(e, expected, sp);
                }
                // `case .num(1)` against a `Double` payload: a floating-point literal
                let int_lit = |e: &Expr| matches!(e.kind, ExprKind::Int(_)) || matches!(&e.kind, ExprKind::Unary(UnOp::Neg, i) if matches!(i.kind, ExprKind::Int(_)));
                if int_lit(e)
                    && let Some(t) = expected.filter(|t| matches!(self.numeric_of(t), Some("f64" | "f32")))
                {
                    let t = t.clone();
                    let lit = self.expr_expect(e, Some(&t));
                    return self.rb.pat_expr(lit);
                }
                let lit = self.literal_for_pattern(e);
                self.rb.pat_expr(lit)
            }
            PatternKind::Range { lo, hi, closed }
                if expected.is_some_and(|t| self.is_type_named(t, "String"))
                    && (lo.is_some() || hi.is_some())
                    && [lo, hi].iter().all(|b| b.as_ref().is_none_or(|e| matches!(e.kind, ExprKind::Str(_)))) =>
            {
                // a range of strings matches a String subject by (canonical) comparison
                let lo = lo.as_ref().map(|e| self.literal_for_pattern(e));
                let hi = hi.as_ref().map(|e| self.literal_for_pattern(e));
                let range = self.rb.range(lo, hi, *closed, sp);
                let range = self.rb.paren(range, sp);
                self.text_pattern(range, sp)
            }
            PatternKind::Range { lo, hi, closed }
                if (lo.is_some() || hi.is_some()) && [lo, hi].iter().all(|b| b.as_ref().is_none_or(|e| matches!(e.kind, ExprKind::Str(_) | ExprKind::Char(_)))) =>
            {
                // `"a"..."z"` on a `Character`: a range of one-scalar literals, matched like `~=`
                // (a `Character` is not a Rust primitive, so it has no range patterns)
                let lo = lo.as_ref().map(|e| self.char_or_literal(e));
                let hi = hi.as_ref().map(|e| self.char_or_literal(e));
                let range = self.rb.range(lo, hi, *closed, sp);
                let range = self.rb.paren(range, sp);
                self.text_pattern(range, sp)
            }
            PatternKind::Range { lo, hi, closed } => {
                let lo = lo.as_ref().map(|e| self.literal_for_pattern(e));
                let hi = hi.as_ref().map(|e| self.literal_for_pattern(e));
                self.rb.pat_range(lo, hi, *closed, sp)
            }
            PatternKind::EnumCase { ty, case, payload } => self.pat_enum_case(p, ty.as_deref(), case, payload.as_deref(), binding, expected),
            PatternKind::Cast(..) => {
                self.err(p.span, "`as` patterns are only supported in `catch` clauses");
                self.rb.pat_wild(sp)
            }
            PatternKind::Is(_) => {
                self.err(p.span, "an `is` pattern here is not supported in rustyswift: use it as a whole `switch` case, in `if case is T = x`, or test `x is T`");
                self.rb.pat_wild(sp)
            }
        }
    }

    /// An expression pattern matched by `==`: a binding of the value, and the guard
    /// `Cmp(&e, &v).ts_eq()`.
    fn eq_pattern(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> Box<r::Pat> {
        // text compares canonically, as `==` does (`"\u{E9}"` matches `"e\u{301}"`)
        if expected.is_some_and(|t| self.is_type_named(t, "String") || self.is_type_named(t, "Substring") || self.is_type_named(t, "Character")) {
            let v = self.expr_expect(e, expected);
            return self.text_pattern(v, sp);
        }
        let v = self.expr_expect(e, expected);
        let name = self.gensym("p");
        let pat = if self.pat_depth == 1 { self.rb.pat_ident_ref(&name, sp) } else { self.rb.pat_ident(&name, false, sp) };
        // `{ let __pv = e; Cmp(&__pv, ts_pattern_ref(&__pv, &v)).ts_eq() }`: the comparison `==`
        // makes (canonical text inside arrays too)
        let pv = self.gensym("pv");
        let local = self.rb.local(self.rb.pat_ident(&pv, false, sp), None, Some(v), None, sp);
        let pr = || self.rb.addr_of(false, self.rb.expr_ident(&pv, sp), sp);
        let x = self.rb.addr_of(false, self.rb.expr_ident(&name, sp), sp);
        let as_pattern = self.rb.call_global(&["rustyswift_rt", "ts_pattern_ref"], thin_vec::thin_vec![pr(), x], sp);
        let cmp = self.rb.call_global(&["rustyswift_rt", "Cmp"], thin_vec::thin_vec![pr(), as_pattern], sp);
        let eq = self.rb.method(cmp, "ts_eq", sp, thin_vec::ThinVec::new(), sp);
        let b = self.rb.block(thin_vec::thin_vec![local, self.rb.tail(eq)], sp);
        self.pat_guards.push(self.rb.block_expr(b, None));
        pat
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
        // the subject's type is always known to rustc here: numeric literals stay unsuffixed
        let infer = super::tyenv::infer_ty();
        match &e.kind {
            ExprKind::Char(c) => self.rb.char_lit(*c, self.sp(e.span)),
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => self.expr_expect(e, Some(&infer)),
            ExprKind::Str(parts) => {
                let s: String = parts.iter().map(|p| if let StrPart::Lit(s) = p { s.as_str() } else { "" }).collect();
                self.rb.str_lit(&s, self.sp(e.span))
            }
            ExprKind::Unary(UnOp::Neg, inner) if matches!(inner.kind, ExprKind::Int(_) | ExprKind::Float(_)) => self.expr_expect(e, Some(&infer)),
            // `Int.min..<0`: a constant path (`i64::MIN`) is a valid range-pattern bound
            ExprKind::Member(..) => self.expr(e),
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
        expected: Option<&Type>,
    ) -> Box<r::Pat> {
        let sp = self.sp(p.span);
        // `case .number(let n)` on a `Token?` subject: Swift matches through Optional promotion,
        // as `.number(let n)?` (#312); `.none` and `.some` are Optional's own cases
        if !matches!(case.name.as_str(), "none" | "some")
            && let Some(inner) = optional_inner(self, expected)
        {
            let inner_pat = self.pat_enum_case(p, ty, case, payload, binding, Some(&inner));
            return self.rb.pat_some(inner_pat, sp);
        }
        let expected_enum = self.expect_enum(expected, &case.name);
        let Some(target) = self.resolve_case_target(ty, case, expected_enum.as_deref()) else {
            return self.rb.pat_wild(sp);
        };
        let sub = |this: &mut Self, a: &PatternArg, t: Option<&Type>| this.pat_refutable(&a.pattern, binding, t);
        // an `indirect` payload is a `Box<T>`: a sub-pattern that looks inside it (anything but a
        // plain name, which `Unref` rebinds, or `_`) matches through a deref pattern (#139)
        let boxed = |this: &mut Self, a: &PatternArg, t: Option<&Type>| {
            let inner = this.pat_refutable(&a.pattern, binding, t);
            if matches!(inner.kind, r::PatKind::Wild | r::PatKind::Ident(..)) {
                return inner;
            }
            let sp = inner.span;
            this.rb.pat(r::PatKind::Deref(inner), sp)
        };
        match target {
            CaseTarget::Builtin(path_segs, has_payload) => {
                let path = self.rb.global_path(path_segs, self.sp(case.span));
                // `.some(x)` against a known `T?` binds `x: T`; `.success(x)` and `.failure(e)`
                // against a known `Result<T, E>` bind `x: T` and `e: E`
                let inner = match case.name.as_str() {
                    "some" => optional_inner(self, expected),
                    "success" => result_part(self, expected, 0),
                    "failure" => result_part(self, expected, 1),
                    _ => expected.and_then(|t| self.stream_case_payload(t, &case.name)),
                };
                match (payload, has_payload) {
                    (Some(args), true) => {
                        let ps: ThinVec<_> = args.iter().map(|a| *sub(self, a, inner.as_ref())).collect();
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
                        // inside the enum's own methods its generic parameters are in scope, so a
                        // generic payload (`case let .node(l, x, r)` with `x: T`) has its type (#182)
                        let own = self.self_type_name().as_deref() == Some(enum_name.as_str());
                        let mut info = info.clone();
                        if own {
                            for (t, d) in info.payload_types.iter_mut().zip(&info.declared_payload_types) {
                                if t.is_none() {
                                    *t = Some(d.clone());
                                }
                            }
                        }
                        // an unboxed payload of an `indirect` case is still bound as a copy, as a
                        // boxed one is (`Owned`): a by-reference match binds `&T` there
                        if info.indirect {
                            for (i, a) in args.iter().enumerate() {
                                if !info.is_boxed(i) {
                                    self.mark_owned_binds(&a.pattern);
                                }
                            }
                        }
                        if info.is_struct_variant() {
                            let fields: Vec<_> = labels
                                .iter()
                                .zip(args)
                                .enumerate()
                                .map(|(i, (l, a))| {
                                    let id = self.rb.ident(l.as_deref().unwrap_or("_"), self.sp(a.pattern.span));
                                    (id, if info.is_boxed(i) && !is_plain_binding(&a.pattern, binding) { boxed(self, a, info.payload_types.get(i).and_then(Option::as_ref)) } else { sub(self, a, info.payload_types.get(i).and_then(Option::as_ref)) })
                                })
                                .collect();
                            self.rb.pat_struct(path, fields, sp)
                        } else {
                            let ps: ThinVec<_> = args.iter().enumerate().map(|(i, a)| {
                                let t = info.payload_types.get(i).and_then(Option::as_ref);
                                if info.is_boxed(i) && !is_plain_binding(&a.pattern, binding) { *boxed(self, a, t) } else { *sub(self, a, t) }
                            })
                            .collect();
                            self.rb.pat_tuple_struct(path, ps, sp)
                        }
                    }
                }
            }
        }
    }
}

/// Is `p` a plain name binding (`let x`, or `x` under `let`)? An `indirect` payload (`Box<T>`) bound
/// to a name is rebound to a `T` by `Unref`, so the binding has the payload type (#148's program);
/// any other sub-pattern still sees the `Box`.
fn is_plain_binding(p: &Pattern, binding: Option<bool>) -> bool {
    match &p.kind {
        PatternKind::Binding { inner, .. } => matches!(inner.kind, PatternKind::Ident(_)),
        PatternKind::Ident(_) => binding.is_some(),
        _ => false,
    }
}

pub enum CaseTarget {
    /// Option/Result variant: (global path, has payload)
    Builtin(&'static [&'static str], bool),
    Crate { enum_name: String, info: crate::index::CaseInfo },
}

impl<'a> Lcx<'a> {
    /// Find which enum a `.case` / `Type.case` refers to. `expected_enum` comes from the
    /// type environment; `"Optional"`/`"Result"` select the builtin cases.
    pub fn resolve_case_target(&mut self, ty: Option<&[PathSegment]>, case: &Ident, expected_enum: Option<&str>) -> Option<CaseTarget> {
        let builtin = |name: &str| -> Option<CaseTarget> {
            Some(match name {
                "some" => CaseTarget::Builtin(&["std", "option", "Option", "Some"], true),
                "none" => CaseTarget::Builtin(&["std", "option", "Option", "None"], false),
                "success" => CaseTarget::Builtin(&["std", "result", "Result", "Ok"], true),
                "failure" => CaseTarget::Builtin(&["std", "result", "Result", "Err"], true),
                // Swift `FloatingPointSign` (`x.sign == .minus`), when no enum of the program has the case
                "plus" => CaseTarget::Builtin(&["rustyswift_rt", "FloatingPointSign", "plus"], false),
                "minus" => CaseTarget::Builtin(&["rustyswift_rt", "FloatingPointSign", "minus"], false),
                _ => return None,
            })
        };
        // Swift `FloatingPointRoundingRule` (`switch rule { case .down: … }`), when the type is known
        let rounding = |name: &str| -> Option<CaseTarget> {
            Some(match name {
                "up" => CaseTarget::Builtin(&["rustyswift_rt", "FloatingPointRoundingRule", "up"], false),
                "down" => CaseTarget::Builtin(&["rustyswift_rt", "FloatingPointRoundingRule", "down"], false),
                "toNearestOrEven" => CaseTarget::Builtin(&["rustyswift_rt", "FloatingPointRoundingRule", "toNearestOrEven"], false),
                "toNearestOrAwayFromZero" => CaseTarget::Builtin(&["rustyswift_rt", "FloatingPointRoundingRule", "toNearestOrAwayFromZero"], false),
                "towardZero" => CaseTarget::Builtin(&["rustyswift_rt", "FloatingPointRoundingRule", "towardZero"], false),
                "awayFromZero" => CaseTarget::Builtin(&["rustyswift_rt", "FloatingPointRoundingRule", "awayFromZero"], false),
                _ => return None,
            })
        };
        let rounding_ty = |n: &str| n == "FloatingPointRoundingRule" && !self.ix.types.contains(n);
        if let Some(segs) = ty {
            let tname = segs.last().map(|s| s.name.name.as_str()).unwrap_or("");
            if (tname == "Optional" || tname == "Result" || (tname == "FloatingPointSign" && !self.ix.types.contains(tname)))
                && let Some(t) = builtin(&case.name) {
                    return Some(t);
                }
            if rounding_ty(tname)
                && let Some(t) = rounding(&case.name)
            {
                return Some(t);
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
            if let Some((path, payload)) = super::stream::stream_case(e, &case.name) {
                return Some(CaseTarget::Builtin(path, payload));
            }
            if matches!(e, "Optional" | "Result")
                && let Some(t) = builtin(&case.name)
            {
                return Some(t);
            }
            if rounding_ty(e)
                && let Some(t) = rounding(&case.name)
            {
                return Some(t);
            }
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
            // (Swift's words: the member is looked up in the type the context names)
            _ => match expected_enum {
                Some(e) => self.err(case.span, format!("type `{e}` has no member `{}`", case.name)),
                None => self.err(case.span, format!("cannot infer contextual base in reference to member `{}`", case.name)),
            },
        }
        None
    }

    /// `Enum::case` path (handles `Self`).
    pub fn case_path(&mut self, enum_name: &str, case: &Ident) -> r::Path {
        let csp = self.sp(case.span);
        self.rb.path(&[enum_name, &case.name], csp)
    }
}

/// `T` for a subject known to be `T?`.
fn optional_inner(cx: &Lcx<'_>, t: Option<&Type>) -> Option<Type> {
    match cx.norm_ty(t?).kind {
        TypeKind::Optional(i) => Some(*i),
        _ => None,
    }
}

/// `T` (`i` = 0) or `E` (`i` = 1) for a subject known to be the standard `Result<T, E>`.
fn result_part(cx: &Lcx<'_>, t: Option<&Type>, i: usize) -> Option<Type> {
    if cx.ix.types.contains("Result") {
        return None;
    }
    match cx.norm_ty(t?).kind {
        TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == "Result" && segs[0].generic_args.len() == 2 => segs[0].generic_args.get(i).cloned(),
        _ => None,
    }
}
