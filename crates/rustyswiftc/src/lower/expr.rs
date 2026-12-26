//! Expressions.

use rustc_ast as r;
use rustc_ast::token::TokenKind;
use thin_vec::{ThinVec, thin_vec};
use rustyswift_syntax::ast::*;

use super::item::is_void;
use super::ty::{TyPos, builtin_type, is_primitive_numeric};
use super::tyenv::{Recv, has_float_literal, infer_ty, is_arith, is_comparison, is_infer, is_literalish, is_shift};
use super::{BreakKind, Breakable, FnCtx, Lcx};
use crate::index::{FuncInfo, mangle};
use crate::rb::PExpr;

/// The error slot of a call with a throwing closure (`try_closure_shape`).
const TRY_SLOT: &str = "__ts_try";

/// The `try_closures` mark of a throwing closure passed to an algorithm's throwing twin
/// (`rethrows_twin`): lowered as a throwing closure, with no adapter.
const RETHROWS_SHAPE: &str = "rethrows";

/// The standard library's `rethrows` algorithms that have a throwing twin in the core
/// (`stdlib/Rethrows.swift`, `ts_rethrows_<name>`): the name, the labels of the arguments (the
/// closure's may also be a trailing closure's, unlabeled), and which argument is the closure.
const RETHROWS_TWINS: &[(&str, &[Option<&str>], usize)] = &[
    ("sorted", &[Some("by")], 0),
    ("sort", &[Some("by")], 0),
    ("min", &[Some("by")], 0),
    ("max", &[Some("by")], 0),
    ("reduce", &[None, None], 1),
    ("reduce", &[Some("into"), None], 1),
    ("count", &[Some("where")], 0),
    ("flatMap", &[None], 0),
    ("drop", &[Some("while")], 0),
    ("prefix", &[Some("while")], 0),
    ("split", &[Some("whereSeparator")], 0),
    ("split", &[Some("maxSplits"), Some("whereSeparator")], 1),
    ("split", &[Some("omittingEmptySubsequences"), Some("whereSeparator")], 1),
    ("split", &[Some("maxSplits"), Some("omittingEmptySubsequences"), Some("whereSeparator")], 2),
    ("last", &[Some("where")], 0),
    ("lastIndex", &[Some("where")], 0),
    ("elementsEqual", &[None, Some("by")], 1),
    ("starts", &[Some("with"), Some("by")], 1),
    ("lexicographicallyPrecedes", &[None, Some("by")], 1),
    ("partition", &[Some("by")], 0),
];

/// Swift method names that collide with inherent Rust std methods of a different shape.
/// Filled from the runtime crate's rename table.
pub const METHOD_RENAMES: &[(&str, &str)] = &[
    ("append", "ts_append"),
    ("count", "ts_count"),
    ("contains", "ts_contains"),
    ("first", "ts_first"),
    ("last", "ts_last"),
    ("map", "ts_map"),
    ("filter", "ts_filter"),
    ("reduce", "ts_reduce"),
    ("min", "ts_min"),
    ("max", "ts_max"),
    ("sort", "ts_sort"),
    ("keys", "ts_keys"),
    ("values", "ts_values"),
    ("capacity", "ts_capacity"),
    ("remove", "ts_remove"),
    ("union", "ts_union"),
    ("intersection", "ts_intersection"),
];

/// std types whose associated functions take text as `&str` or `AsRef<Path>`/`AsRef<OsStr>`:
/// a string literal passed to one is a `&str` (`Path.new("data")`, #427).
const STD_STR_OWNERS: &[&str] = &["Path", "PathBuf", "OsStr", "OsString", "Command", "File", "CString"];

/// Swift default arguments in the runtime become overloads by arity: (method, argc) → name.
pub const ARITY_RENAMES: &[(&str, usize, &str)] = &[
    ("dropFirst", 1, "ts_dropFirst_1"),
    ("dropLast", 1, "ts_dropLast_1"),
    ("removeFirst", 1, "ts_removeFirst_1"),
    ("removeLast", 1, "ts_removeLast_1"),
    ("rounded", 1, "ts_rounded_1"),
    ("round", 0, "ts_round"),
    ("round", 1, "ts_round_1"),
    ("insert", 1, "ts_insert"),
];
pub const FREE_ARITY_RENAMES: &[(&str, usize, &str)] =
    &[
        ("min", 3, "ts_min_3"),
        ("min", 4, "ts_min_4"),
        ("max", 3, "ts_max_3"),
        ("max", 4, "ts_max_4"),
    ];

/// Swift's `FloatingPointRoundingRule` cases (`x.rounded(.down)`).
const ROUNDING_RULES: &[&str] = &["up", "down", "toNearestOrEven", "toNearestOrAwayFromZero", "towardZero", "awayFromZero"];
/// `OptionSet` methods whose arguments are options of the receiver's type (#153).
const OPTION_SET_METHODS: &[&str] = &[
    "contains", "insert", "remove", "update", "union", "intersection", "symmetricDifference", "subtracting", "isSubset",
    "isSuperset", "isDisjoint", "formUnion", "formIntersection", "formSymmetricDifference", "subtract",
];

/// `FloatingPoint` methods whose number arguments have the receiver's type.
const FLOAT_ARG_METHODS: &[&str] = &["truncatingRemainder", "formTruncatingRemainder", "remainder", "formRemainder", "addingProduct", "advanced", "distance", "isEqual", "isLess", "isLessThanOrEqualTo"];

/// `BinaryInteger` methods whose number arguments have the receiver's type.
const INT_ARG_METHODS: &[&str] = &["isMultiple", "quotientAndRemainder", "distance"];

/// Standard-library methods whose closure receives one element at a time.
const ELEMENT_CLOSURE_METHODS: &[&str] = &[
    "map", "compactMap", "flatMap", "filter", "forEach", "first", "contains", "allSatisfy", "firstIndex", "lastIndex", "last",
    "removeAll", "count", "drop", "prefix", "mapValues", "compactMapValues", "partition",
];

/// The parameter types of a closure passed to the standard-library method `base` of an Array
/// whose element type is `e` (see `Lcx::closure_param_hint`).
/// A closure with one parameter: one written, or `$0` and no other `$n` (in nested closures too).
fn closure_takes_one(c: &Closure) -> bool {
    match &c.params {
        Some(ps) => ps.len() == 1,
        None => {
            let (mut zero, mut other) = (false, false);
            super::class::walk_block(&c.body, &mut |x| {
                if let ExprKind::Dollar(n, _) = &x.kind {
                    if *n == 0 { zero = true } else { other = true }
                }
                true
            });
            zero && !other
        }
    }
}

fn class_elem_closure_params(base: &str, e: &Type) -> Vec<Option<Type>> {
    match base {
        "sorted" | "sort" | "min" | "max" => vec![Some(e.clone()), Some(e.clone())],
        "reduce" => vec![None, Some(e.clone())],
        _ if ELEMENT_CLOSURE_METHODS.contains(&base) => vec![Some(e.clone())],
        _ => Vec::new(),
    }
}

/// How a type is referenced in expression position (`Point(...)`, `Int.max`, `Shape.circle`).
#[derive(Clone, Debug)]
pub enum TypeRef {
    /// crate struct/enum/protocol/alias, generic parameter, or unknown capitalized name
    Named(String, Vec<Type>),
    /// Swift builtin type (`Int`, `String`, `Array` …)
    Builtin(String, Vec<Type>),
    SelfType,
}

/// What a call's name is looked up against.
#[derive(Clone, Debug)]
pub enum Callee {
    /// `f(…)`
    Free,
    /// `T.f(…)` / `T(…)` (static methods and initializers of `T`)
    Static(String),
    /// `x.f(…)`: the receiver's kind and, when known, its type
    Method(Recv, Option<Type>),
}

impl<'a> Lcx<'a> {
    pub fn expr(&mut self, e: &Expr) -> PExpr {
        self.expr_with(e, None)
    }

    /// Lower with an expected type: enables Optional promotion and `.case` resolution.
    pub fn expr_expect(&mut self, e: &Expr, expected: Option<&Type>) -> PExpr {
        let v = self.expr_with(e, expected);
        self.copy_self_value(e, v)
    }

    /// Lower a value for an `impl Fn` slot (parameter, return value): closures stay unboxed.
    /// Is `t` an `async` function type? Outside a parameter list one is always stored as a
    /// shared closure, `Rc<dyn Fn(A) -> AsyncFnFuture<R>>` (`ty.rs`), never as `impl AsyncFn`.
    pub fn is_async_fn_type(&self, t: &Type) -> bool {
        matches!(&self.norm_cow(t).kind, TypeKind::Function { effects, .. } if effects.is_async)
    }

    pub fn expr_unboxed(&mut self, e: &Expr, expected: Option<&Type>) -> PExpr {
        self.unboxed_fn = true;
        let v = self.expr_with(e, expected);
        self.copy_self_value(e, v)
    }

    /// The subject of `switch` / `if case`: `self` behind a `&self` receiver stays the reference,
    /// so patterns bind by match ergonomics instead of moving payloads out of `*self`.
    /// `match_subject` for a subject matched against `pats`: a value whose patterns look inside an
    /// `indirect` payload (an `Rc`) and bind names there is matched through a reference, as a
    /// name cannot be moved out of an `Rc`; those bindings are copies (`Unref`).
    pub fn match_subject_for(&mut self, e: &Expr, pats: &[&Pattern]) -> PExpr {
        let v = self.match_subject(e);
        if self.last_subject_by_value && pats.iter().any(|p| self.binds_inside_rc(p, false)) {
            for p in pats {
                self.mark_owned_binds(p);
            }
            let sp = v.span;
            return self.rb.addr_of(false, v, sp);
        }
        v
    }

    /// Does `p` bind a name inside an `indirect` payload stored in an `Rc` (beneath a deref
    /// pattern)? `inside`: `p` is already beneath one.
    pub(super) fn binds_inside_rc(&self, p: &Pattern, inside: bool) -> bool {
        match &p.kind {
            PatternKind::Ident(_) => inside,
            PatternKind::Binding { inner, .. } => self.binds_inside_rc(inner, inside),
            PatternKind::Tuple(ps) => ps.iter().any(|q| self.binds_inside_rc(q, inside)),
            PatternKind::OptionalSome(q) | PatternKind::Typed(q, _) | PatternKind::Cast(q, _) => self.binds_inside_rc(q, inside),
            PatternKind::EnumCase { case, payload: Some(args), .. } => {
                let infos: Vec<&crate::index::CaseInfo> = self
                    .ix
                    .cases_by_name
                    .get(&case.name)
                    .into_iter()
                    .flatten()
                    .filter_map(|en| self.ix.case_in(en, &case.name).map(|(_, i)| i))
                    .collect();
                args.iter().enumerate().any(|(i, a)| {
                    let plain = matches!(&a.pattern.kind, PatternKind::Wildcard | PatternKind::Ident(_))
                        || matches!(&a.pattern.kind, PatternKind::Binding { inner, .. } if matches!(inner.kind, PatternKind::Ident(_)));
                    let deref = !plain && infos.iter().any(|info| info.rc && info.is_boxed(i));
                    self.binds_inside_rc(&a.pattern, inside || deref)
                })
            }
            _ => false,
        }
    }

    /// The bindings of `p` are copies made from references (`Owned`).
    pub(super) fn mark_owned_binds(&mut self, p: &Pattern) {
        for (id, _) in bound_idents_mut(p, false) {
            self.owned_binds.insert(id.span.lo);
        }
    }

    pub fn match_subject(&mut self, e: &Expr) -> PExpr {
        self.last_subject_by_value = false;
        if matches!(e.kind, ExprKind::SelfValue) && self.fns.last().is_some_and(|f| f.self_ref) {
            return self.rb.expr_ident("self", self.sp(e.span));
        }
        // a `borrowing` parameter is a `&T`: match through the reference, so payload bindings
        // are borrows (`(*t)` would move them out)
        if let ExprKind::Ident(id, g) = &e.kind
            && g.is_empty()
            && self.fns.last().is_some_and(|f| f.borrow_params.contains(&id.name) && f.deref_names.contains(&id.name))
        {
            return self.rb.expr_ident(&id.name, self.sp(e.span));
        }
        // an owned variable used again after the `switch` is matched in place (`match &s`); its
        // bindings borrow, and each is copied where it is moved (`liveness.rs`)
        if self.implicit_copies && matches!(e.kind, ExprKind::Ident(..)) && self.borrowed_fors.contains(&e.span) {
            let p = self.place(e, false);
            let psp = p.span;
            return self.rb.addr_of(false, p, psp);
        }
        // `switch (state, input)` in a method: a stored property of `self` in a tuple subject is
        // matched through a reference (`(&self.state, input)`), as `switch state` matches the
        // place, instead of being moved out of `self` (#141)
        if let ExprKind::Tuple(args) = &e.kind
            && args.iter().all(|a| a.label.is_none())
            && args.iter().any(|a| self.is_self_property(&a.value))
        {
            let sp = self.sp(e.span);
            let vs: ThinVec<PExpr> = args
                .iter()
                .map(|a| {
                    if self.is_self_property(&a.value) {
                        let p = self.place(&a.value, false);
                        let psp = p.span;
                        self.rb.addr_of(false, p, psp)
                    } else {
                        self.match_subject(&a.value)
                    }
                })
                .collect();
            return self.rb.tuple(vs, sp);
        }
        // `switch (self, cmd)` with `cmd` a parameter passed by reference (`(*cmd)`): the tuple
        // holds a copy, as Swift's does, instead of moving out of the reference
        if let ExprKind::Tuple(args) = &e.kind
            && args.iter().all(|a| a.label.is_none())
            && args.iter().any(|a| matches!(&a.value.kind, ExprKind::Ident(id, g) if g.is_empty() && self.fns.last().is_some_and(|f| f.deref_names.contains(&id.name))))
        {
            let sp = self.sp(e.span);
            let vs: ThinVec<PExpr> = args
                .iter()
                .map(|a| {
                    let v = self.expr(&a.value);
                    match &a.value.kind {
                        ExprKind::Ident(id, g) if g.is_empty() && self.fns.last().is_some_and(|f| f.deref_names.contains(&id.name)) => {
                            let vsp = v.span;
                            self.rb.method(v, "clone", vsp, ThinVec::new(), vsp)
                        }
                        _ => v,
                    }
                })
                .collect();
            self.last_subject_by_value = true;
            return self.rb.tuple(vs, sp);
        }
        let v = self.expr(e);
        self.last_subject_by_value = true;
        v
    }

    /// `(m[i][j], m[j][i]) = (m[j][i], m[i][j])`: a tuple assignment with a target that is not a
    /// plain name (a subscript, a property) assigns each element from a temporary:
    /// `{ let (__t0, __t1) = rhs; m[i][j] = __t0; m[j][i] = __t1; }`.
    fn tuple_assign_split(&mut self, l: &Expr, rhs: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Tuple(targets) = &l.kind else { return None };
        if targets.iter().any(|t| t.label.is_some()) || targets.iter().all(|t| matches!(t.value.kind, ExprKind::Ident(..) | ExprKind::Discard)) {
            return None;
        }
        let elem_tys: Vec<Option<Type>> = match self.type_of(rhs).map(|t| self.norm_ty(&t).kind) {
            Some(TypeKind::Tuple(ts, _)) if ts.len() == targets.len() => ts.into_iter().map(Some).collect(),
            _ => vec![None; targets.len()],
        };
        let init = self.expr(rhs);
        let names: Vec<String> = targets.iter().map(|_| self.gensym("t")).collect();
        let scope = self.scope_save();
        let mut stmts = ThinVec::new();
        let pats: ThinVec<_> = names.iter().map(|n| *self.rb.pat_ident(n, false, sp)).collect();
        stmts.push(self.rb.local(self.rb.pat(r::PatKind::Tuple(pats), sp), None, Some(init), None, sp));
        for ((t, n), ty) in targets.iter().zip(&names).zip(elem_tys) {
            self.bind_var(n, ty);
            self.fcx().locals.insert(n.clone());
            if matches!(t.value.kind, ExprKind::Discard) {
                continue;
            }
            let span = t.value.span;
            let id = Expr { kind: ExprKind::Ident(rustyswift_syntax::ast::Ident { name: n.clone(), span }, vec![]), span };
            let a = Expr { kind: ExprKind::Assign(AssignOp::Assign, Box::new(t.value.clone()), Box::new(id)), span };
            let v = self.expr(&a);
            stmts.push(self.rb.semi(v));
        }
        self.scope_restore(scope);
        Some(self.rb.block_expr(self.rb.block(stmts, sp), None))
    }

    /// Is `e` a stored property of a value-type `self` behind the method's receiver (`state`
    /// through implicit `self`, or `self.state`)?
    fn is_self_property(&self, e: &Expr) -> bool {
        if !self.fns.last().is_some_and(|f| f.self_ref) || self.class_self().is_some() {
            return false;
        }
        match &e.kind {
            ExprKind::Ident(id, g) => g.is_empty() && self.implicit_member_of(id) == Some(crate::index::MemberKind::Field),
            ExprKind::Member(b, n) => matches!(b.kind, ExprKind::SelfValue) && self.is_field_access(b, &n.name),
            _ => false,
        }
    }

    /// `ts_sum` when the program's extension of a standard type or protocol declares a method
    /// `sum` (mangled), which Rust would otherwise resolve to a std method (#347).
    /// The lowered name of the text-type extension member `mangled` (base name `base`) that Swift
    /// calls on `recv`, when several text types' extensions declare it (`super::text_ext_pick`).
    pub fn text_ext_member(&self, recv: &Expr, base: &str, mangled: &str) -> Option<String> {
        if super::text_ext_owners(self.ix, base, mangled).len() < 2 {
            return None;
        }
        // (`self` in an `extension Substring` is a Substring; in an `extension StringProtocol`, the
        // protocol's member is the one it calls)
        let own = self.foreign_ext_depth == Some(self.self_types.len()) && matches!(recv.kind, ExprKind::SelfValue);
        let t = if own && !self.foreign_ext_text.is_empty() {
            return super::text_ext_pick(self.ix, &self.foreign_ext_text.clone(), base, mangled);
        } else if matches!(recv.kind, ExprKind::Str(_)) { "String" } else {
            let ty = self.type_of(recv)?;
            if self.is_type_named(&ty, "Substring") {
                "Substring"
            } else if self.is_type_named(&ty, "String") {
                "String"
            } else {
                return None;
            }
        };
        super::text_ext_pick(self.ix, t, base, mangled)
    }

    /// `arr.append(x)` when `extension Array: Container {}` forwards `append` to the runtime's:
    /// the forwarder's name (`builtin_witness_alias`), which is not ambiguous.
    pub(super) fn builtin_witness_name(&self, recv: &Expr, name: String) -> String {
        if self.builtin_witness_alias.is_empty() {
            return name;
        }
        let head = match &recv.kind {
            ExprKind::Str(_) => Some("String".to_string()),
            _ => self.type_of(recv).and_then(|t| match &self.norm_ty(&t).kind {
                TypeKind::Array(_) => Some("Array".to_string()),
                TypeKind::Dictionary(..) => Some("Dictionary".to_string()),
                TypeKind::Optional(_) => Some("Optional".to_string()),
                _ => crate::index::type_head_name(&self.norm_ty(&t)),
            }),
        };
        match head.and_then(|h| self.builtin_witness_alias.get(&(h, name.clone()))) {
            Some(a) => a.clone(),
            None => name,
        }
    }

    pub fn foreign_ext_member(&self, mangled: &str) -> Option<String> {
        if !super::STD_METHOD_NAMES.contains(&mangled) {
            return None;
        }
        let base = mangled.split("__").next().unwrap_or(mangled);
        let declared = self.ix.methods_by_base.get(base).is_some_and(|v| v.iter().any(|(o, f)| f.mangled == mangled && super::std_collision_name(self.ix, o, mangled).is_some()))
            || self.ix.type_members.iter().any(|(o, ms)| ms.contains_key(mangled) && super::std_collision_name(self.ix, o, mangled).is_some());
        declared.then(|| format!("ts_{mangled}"))
    }

    /// A result (`return e`, or a getter's single expression) that reads a stored property of a
    /// borrowed `self`: `{ name }` in `var title: String { name }`, a subscript `{ i == 0 ? a : b }`.
    /// The property cannot be moved out from behind the reference, so the result is a copy, as
    /// in Swift (#348). Returns the rewritten expression, or `None` when nothing is copied.
    pub fn copy_self_result(&self, e: &Expr) -> Option<Expr> {
        let wrap = |e: &Expr| Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(e.clone())), span: e.span };
        // `self` in an `extension Sequence` is already a copy (`SeqCopy`, `ts_to_array`, #384)
        if self.sequence_self && matches!(e.kind, ExprKind::SelfValue) {
            return None;
        }
        match &e.kind {
            ExprKind::Paren(x) => self.copy_self_result(x).map(|x| Expr { kind: ExprKind::Paren(Box::new(x)), span: e.span }),
            ExprKind::Ternary(c, a, b) => {
                let (ra, rb) = (self.copy_self_result(a), self.copy_self_result(b));
                if ra.is_none() && rb.is_none() {
                    return None;
                }
                let a = ra.unwrap_or_else(|| (**a).clone());
                let b = rb.unwrap_or_else(|| (**b).clone());
                Some(Expr { kind: ExprKind::Ternary(c.clone(), Box::new(a), Box::new(b)), span: e.span })
            }
            // `if c { a } else { b }`, `switch k { case …: a … }` as the result: each branch's value
            ExprKind::If(i) => {
                let then_block = self.copy_self_tail(&i.then_block.stmts).map(|stmts| Block { stmts, ..i.then_block.clone() });
                let else_branch = match &i.else_branch {
                    Some(ElseBranch::If(x)) => self.copy_self_result(x).map(|x| ElseBranch::If(Box::new(x))),
                    Some(ElseBranch::Block(b)) => self.copy_self_tail(&b.stmts).map(|stmts| ElseBranch::Block(Block { stmts, ..b.clone() })),
                    None => None,
                };
                if then_block.is_none() && else_branch.is_none() {
                    return None;
                }
                let x = IfExpr {
                    conds: i.conds.clone(),
                    then_block: then_block.unwrap_or_else(|| i.then_block.clone()),
                    else_branch: else_branch.or_else(|| i.else_branch.clone()),
                };
                Some(Expr { kind: ExprKind::If(Box::new(x)), span: e.span })
            }
            ExprKind::Switch(sw) => {
                let cases: Vec<Option<Vec<Stmt>>> = sw.cases.iter().map(|c| self.copy_self_tail(&c.body)).collect();
                if cases.iter().all(Option::is_none) {
                    return None;
                }
                let cases = sw.cases.iter().zip(cases).map(|(c, b)| SwitchCase { body: b.unwrap_or_else(|| c.body.clone()), ..c.clone() }).collect();
                Some(Expr { kind: ExprKind::Switch(Box::new(SwitchExpr { subject: sw.subject.clone(), cases })), span: e.span })
            }
            _ if self.is_self_property_path(e)
                && self.type_of(e).is_some_and(|t| self.non_copy(&t) || type_is_generic(&self.norm_cow(&t), self)) =>
            {
                Some(wrap(e))
            }
            _ => None,
        }
    }

    /// A branch of an `if`/`switch` expression whose value (its last statement) is copied.
    fn copy_self_tail(&self, stmts: &[Stmt]) -> Option<Vec<Stmt>> {
        let Some(Stmt { kind: StmtKind::Expr(last), span }) = stmts.last() else { return None };
        let x = self.copy_self_result(last)?;
        let mut out = stmts[..stmts.len() - 1].to_vec();
        out.push(Stmt { kind: StmtKind::Expr(x), span: *span });
        Some(out)
    }

    /// `name`, `self.name` or `self.inner.name`: a stored property of a borrowed value-type `self`.
    fn is_self_property_path(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Member(b, n) if !matches!(b.kind, ExprKind::SelfValue) => {
                self.is_self_property_path(b) && self.is_field_access(b, &n.name)
            }
            _ => self.is_self_property(e),
        }
    }

    /// `bag.append(x)`, `bag.insert(x, at: i)`, `bag.append(contentsOf: xs)` on the program's own
    /// collection type: a path call of the runtime trait,
    /// `::rustyswift_rt::RangeReplaceableCollection::ts_append(&mut bag, x)`, with each element
    /// argument typed by the collection's `Element` (its subscript's result).
    fn user_collection_element_call(&mut self, base: &Expr, name: &Ident, args: &[Arg], sp: rustc_span::Span) -> Option<PExpr> {
        let Some(Recv::Crate(owner)) = self.type_of(base).map(|t| self.recv_of(&t)) else { return None };
        if self.ix.methods_by_base.get(&name.name).is_some_and(|v| v.iter().any(|(o, _)| o == &owner))
            || args.iter().any(|a| matches!(a.value.kind, ExprKind::Closure(_)))
        {
            return None;
        }
        let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        let key = rename_method(&mangle(&name.name, &labels)).to_string();
        // the argument positions that are elements (`E`) or sequences of elements (`S`)
        let shape: &[u8] = match key.as_str() {
            "ts_append" | "ts_contains" | "firstIndex__of" | "lastIndex__of" => b"E",
            "insert___at" => b"E-",
            "append__contentsOf" => b"S",
            "insert__contentsOf_at" => b"S-",
            _ => return None,
        };
        let tr = super::user_collection_trait(self.ix, &owner, &key)?;
        let elem = self.ix.subscripts.get(&owner)?.iter().find(|s| s.params.len() == 1 && s.generics.is_empty())?.ret.clone();
        let seq = Type { kind: TypeKind::Array(Box::new(elem.clone())), span: elem.span };
        let mutable = tr == "MutableCollection" || tr == "RangeReplaceableCollection";
        let b = self.place(base, mutable);
        let mut a = thin_vec![self.rb.addr_of(mutable, b, sp)];
        for (arg, k) in args.iter().zip(shape) {
            let t = match k {
                b'E' => Some(&elem),
                b'S' => Some(&seq),
                _ => None,
            };
            a.push(self.expr_with(&arg.value, t));
        }
        Some(self.rb.call_global(&["rustyswift_rt", tr, &key], a, sp))
    }

    /// `self` used as a whole value (`let c = self`, `return self`, an argument) behind a
    /// `&self` receiver is a copy, as in Swift: `(*self).clone()`.
    fn copy_self_value(&mut self, e: &Expr, v: PExpr) -> PExpr {
        // `--implicit-copies` decided already (`copies.rs`)
        if self.implicit_copies && self.moves.contains_key(&e.span) {
            return v;
        }
        // (in an `extension Sequence`, `self` as a value is already a copy, #372)
        if matches!(e.kind, ExprKind::SelfValue) && self.fns.last().is_some_and(|f| f.self_ref) && self.class_self().is_none() && !self.sequence_self {
            let sp = v.span;
            return self.rb.method(v, "clone", sp, ThinVec::new(), sp);
        }
        v
    }

    pub fn expr_with(&mut self, e: &Expr, expected: Option<&Type>) -> PExpr {
        self.check_private(e);
        let outer = self.copied.take();
        let mark = self.self_cast.len();
        let v = self.depth_guarded(e, |l| l.expr_with_unguarded(e, expected));
        let cast_inside = self.self_cast[mark..].contains(&e.span);
        self.self_cast.truncate(mark);
        let v = if cast_inside {
            self.self_cast.push(e.span);
            v
        } else {
            let (v, cast) = self.covariant_self_result(e, v);
            if cast {
                self.self_cast.push(e.span);
            }
            v
        };
        // the lowering of `e` lowered `e` itself again, and copied it there (`Promote::new(x.clone())`)
        let copied_inside = self.copied == Some(e.span);
        self.copied = outer;
        // implicit copies: a move followed by a use is a copy (`copies.rs`)
        if self.implicit_copies
            && !copied_inside
            && matches!(e.kind, ExprKind::Ident(..) | ExprKind::Member(..) | ExprKind::SelfValue | ExprKind::Dollar(..))
            && self.implicit_copy(e, expected.is_some_and(|t| matches!(t.kind, TypeKind::Function { .. })))
            && !is_clone(&v)
            && !self.borrowed_args.contains(&e.span)
        {
            self.copied = Some(e.span);
            // a copy of a parameter whose borrow is being inferred: it is owned (`copies.rs`)
            if let Some(o) = self.moves.get(&e.span).and_then(|m| m.origin) {
                self.param_copies.insert(o);
            }
            self.note_moved_copy(e);
            let sp = v.span;
            return self.rb.method(v, "clone", sp, ThinVec::new(), sp);
        }
        v
    }

    /// Run a recursive lowering step one level deeper; past `MAX_EXPR_DEPTH`, report (once)
    /// and lower `e` as an error instead (#84).
    fn depth_guarded(&mut self, e: &Expr, f: impl FnOnce(&mut Self) -> PExpr) -> PExpr {
        if self.depth_guard.expr >= super::tyenv::MAX_EXPR_DEPTH {
            if !std::mem::replace(&mut self.depth_guard.reported, true) {
                self.err(e.span, "expression is too complex: nested too deeply to compile");
            }
            return self.rb.err_expr(self.sp(e.span));
        }
        self.depth_guard.expr += 1;
        let v = f(self);
        self.depth_guard.expr -= 1;
        v
    }

    fn expr_with_unguarded(&mut self, e: &Expr, expected: Option<&Type>) -> PExpr {
        if let Some(v) = self.expr_hooks_early(e, expected) {
            return v;
        }
        self.check_actor_access(e);
        self.check_global_isolation(e);
        self.record_send(e);
        // `super.m(…)`, `super.p` (`hier.rs`)
        if let Some(v) = self.super_member(e, expected) {
            return v;
        }
        let unboxed = std::mem::take(&mut self.unboxed_fn);
        let sp = self.sp(e.span);
        let norm = expected.map(|t| self.norm_ty(t));
        let expected = norm.as_ref();
        if let Some(v) = self.expr_hooks_late(e, expected, unboxed, sp) {
            return v;
        }
        self.expr_kind(e, expected, unboxed, sp)
    }

    /// Split out of `expr_with_unguarded` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn expr_hooks_early(&mut self, e: &Expr, expected: Option<&Type>) -> Option<PExpr> {
        // `C.self` for a generic `T.Type` of a class without subclasses: `T` is the class's
        // reference (`Metatype<Rc<C>>`), the type that conforms to the generic's protocols
        if let Some(v) = self.class_metatype_arg(e, expected) {
            return Some(v);
        }
        // `value() + 1` with `value` overloaded by result type (`overload.rs`)
        if let Some(b) = self.disambiguate_by_operand(e, expected) {
            return Some(self.expr_with_unguarded(&b, expected));
        }
        // `any P.Type` (`exist_meta.rs`): `S.self` as one, and its members
        if !self.existential_protos.is_empty() {
            if let Some(v) = self.existential_meta_coerce(e, expected) {
                return Some(v);
            }
            if let Some(v) = self.existential_meta_member(e, expected) {
                return Some(v);
            }
            if let Some(v) = self.existential_self_static(e) {
                return Some(v);
            }
        }
        // `s.kind` with a static `kind`: Swift's error
        if (!self.ix.protocols.is_empty() || !self.ix.structs.is_empty() || !self.ix.enums.is_empty())
            && let Some(d) = self.static_member_on_instance(e) {
                self.diags.push(d);
                return Some(self.rb.err_expr(self.sp(e.span)));
            }
        // `t.make()` on a metatype value `t: T.Type`: `T.make()`
        if let Some(r) = self.metatype_value_member(e) {
            // (`{ let _ = &t; T.make() }`: `t` is still used)
            let base = match &e.kind {
                ExprKind::Call(c, _) => match &c.kind {
                    ExprKind::Member(b, _) => b,
                    _ => unreachable!(),
                },
                ExprKind::Member(b, _) => b,
                _ => unreachable!(),
            };
            let sp = self.sp(e.span);
            let v = if is_place_like(base) { self.place(base, false) } else { self.expr(base) };
            let st = self.rb.local(self.rb.pat_wild(sp), None, Some(self.rb.addr_of(false, v, sp)), None, sp);
            let r = self.expr_with_unguarded(&r, expected);
            return Some(self.rb.block_expr(self.rb.block(thin_vec![st, self.rb.tail(r)], sp), None));
        }
        // threaded mode: an awaited call or access isolated to a global actor runs on the main
        // thread (`isolation.rs`, `global_actor_hop`)
        if self.threads.is_some() && self.hop_spans.insert((e.span.lo, e.span.hi)) {
            let hop = self.global_actor_hop(e);
            let v = self.expr_with_unguarded(e, expected);
            self.hop_spans.remove(&(e.span.lo, e.span.hi));
            if let Some((actor, is_async)) = hop {
                let sp = self.sp(e.span);
                return Some(self.on_global_actor(&actor, is_async, v, sp));
            }
            return Some(v);
        }
        // threaded mode: an awaited synchronous access to an actor's state takes the actor's
        // turn (`actor.rs`)
        if self.threads.is_some()
            && let Some(v) = self.with_actor_turn(e, expected)
        {
            return Some(v);
        }
        // `W(wrappedValue: "zz")` where a `W<String?>` is expected: the type arguments come from
        // the context, as in `W<String?>(wrappedValue: "zz")`, so the argument is promoted
        if let Some(call) = self.construction_from_context(e, expected) {
            return Some(self.expr_with_unguarded(&call, expected));
        }
        // `a <> b` with a static operator function: `V.__op_lt_gt(a, b)`
        if let Some(call) = self.operator_member_call(e) {
            return Some(self.expr_with_unguarded(&call, expected));
        }
        if let Some(call) = self.operator_inout_args(e) {
            return Some(self.expr_with_unguarded(&call, expected));
        }
        // `String.init` (`Character.init`, `Array.init`…) as a function value: `{ String($0) }`
        if let ExprKind::Member(base, name) = &e.kind
            && name.name == "init"
            && let ExprKind::Ident(t, g) = &base.kind
            && g.is_empty()
            && matches!(t.name.as_str(), "String" | "Character" | "Substring" | "Array" | "Set")
            && !self.ix.types.contains(&t.name)
        {
            let sp = e.span;
            let d = Expr { kind: ExprKind::Dollar(0, sp), span: sp };
            let call = Expr { kind: ExprKind::Call(base.clone(), vec![Arg { label: None, value: d, span: sp }]), span: sp };
            let c = Closure {
                key_path: None,
                global_actor: None,
                sendable: false,
                captures: vec![],
                params: None,
                effects: Effects::default(),
                ret: None,
                body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(call), span: sp }], span: sp },
            };
            return Some(self.expr_with_unguarded(&Expr { kind: ExprKind::Closure(Box::new(c)), span: sp }, expected));
        }
        // a custom operator that no function implements
        if let ExprKind::Call(callee, _) = &e.kind
            && let ExprKind::Ident(id, _) = &callee.kind
            && let Some((op, fixity)) = id.name.strip_prefix("__op").and(rustyswift_syntax::token::operator_of_fn_name(&id.name))
            && !self.operator_implemented(&id.name)
            && !self.fns.last().is_some_and(|f| f.locals.contains(&id.name))
        {
            let kind = match fixity {
                rustyswift_syntax::token::Fixity::Prefix => "prefix ",
                rustyswift_syntax::token::Fixity::Postfix => "postfix ",
                rustyswift_syntax::token::Fixity::Binary => "",
            };
            self.err_with_note(
                id.span,
                format!("no {kind}operator function `{op}` is declared"),
                format!("declare it, as in `infix operator {op}` and `func {op} (lhs: T, rhs: T) -> T`, or put whitespace between operators that follow each other (`a + -b`)"),
            );
            return Some(self.rb.err_expr(self.sp(e.span)));
        }
        // a lifted nested function as a value (`return fib`): a closure that calls it with its
        // captures, `{ fib($0) }` (which owns them when it escapes)
        if let ExprKind::Ident(id, g) = &e.kind
            && g.is_empty()
            && let Some(arity) = self.fns.iter().rev().find_map(|f| f.lifted_fns.get(&id.name)).map(|l| l.arity)
            && !self.fns.last().is_some_and(|f| f.locals.contains(&id.name))
        {
            let probe: Vec<Arg> = (0..arity).map(|_| Arg { label: None, value: Expr { kind: ExprKind::Nil, span: e.span }, span: e.span }).collect();
            if matches!(self.lifted_call(id, &probe), Some(super::lifted::LiftedCall::Call(..))) {
                // stored as a Swift closure value (`Rc<dyn Fn>`) while it changes what it
                // captures (an `FnMut`): shared through `ts_shared_fn<N>`, as a closure
                // variable is (`let f: (Int) -> Int = { …; return fib }()`)
                let mutates = self.fns.iter().rev().find_map(|f| f.lifted_fns.get(&id.name)).is_some_and(|l| l.caps.iter().any(|(_, m)| *m == ParamMode::Inout));
                if mutates
                    && !self.unboxed_fn
                    && let Some(TypeKind::Function { params, effects, .. }) = expected.map(|t| self.norm_ty(t).kind)
                    && !effects.is_async
                    && !effects.sendable
                    && params.len() <= 6
                {
                    self.closure_escaping = true;
                    let v = self.expr_with_unguarded(&call_wrapper(e, arity), None);
                    self.closure_escaping = false;
                    let sp = self.sp(e.span);
                    return Some(self.rb.call_global(&["rustyswift_rt", &format!("ts_shared_fn{}", params.len())], thin_vec![v], sp));
                }
                return Some(self.expr_with_unguarded(&call_wrapper(e, arity), expected));
            }
        }
        // a call of a function overloaded by parameter type: the overload its arguments choose (#266)
        if let ExprKind::Call(callee, args) = &e.kind
            && let Some(r) = self.resolve_overload(callee, args, e.span, expected)
        {
            return Some(match r {
                Ok(call) => self.expr_with_unguarded(&call, expected),
                Err(d) => {
                    self.diags.push(d);
                    let sp = self.sp(e.span);
                    self.rb.err_expr(sp)
                }
            });
        }
        if let ExprKind::Ident(id, _) = &e.kind
            && let Some(d) = self.overloaded_reference(id)
        {
            self.diags.push(d);
            let sp = self.sp(e.span);
            return Some(self.rb.err_expr(sp));
        }
        None
    }

    /// Split out of `expr_with_unguarded` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn expr_hooks_late(&mut self, e: &Expr, expected: Option<&Type>, unboxed: bool, sp: rustc_span::Span) -> Option<PExpr> {
        // `let m: Money = 5` with `Money: ExpressibleByIntegerLiteral`: `Money(integerLiteral: 5)`
        if let Some(t) = expected
            && let Some(call) = self.literal_init(e, t)
        {
            return Some(self.expr_with_unguarded(&call, expected));
        }
        // `let y: Double? = Optional(2)`: the wrapped value typed as the expected payload
        if let Some(Type { kind: TypeKind::Optional(inner), .. }) = expected
            && let ExprKind::Call(callee, args) = &e.kind
            && let ExprKind::Ident(id, g) = &callee.kind
            && id.name == "Optional"
            && g.is_empty()
            && let [a] = &args[..]
            && a.label.is_none()
        {
            let inner = (**inner).clone();
            let v = self.expr_with(&a.value, Some(&inner));
            return Some(self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![v], sp));
        }
        if !matches!(e.kind, ExprKind::OptionalChain(_)) && chain_spine_has_optional(e) && !self.chain_tops.contains(&(e.span.lo, e.span.hi)) {
            return Some(self.optional_chain(e, sp));
        }
        if let ExprKind::Assign(_, l, _) = &e.kind
            && chain_spine_has_optional(l)
            && !self.chain_tops.contains(&(e.span.lo, e.span.hi))
        {
            return Some(self.optional_chain(e, sp));
        }
        // a change below a property with a setter: get, change, set (#366)
        if let Some(v) = self.writeback_mutation(e, expected) {
            return Some(v);
        }
        // a key path as a value, `x[keyPath: kp]` (`key_path.rs`)
        if let Some(v) = self.key_path_hook(e, expected) {
            return Some(v);
        }
        if let Some(t) = expected
            && let Some(v) = self.class_upcast(e, t, sp)
        {
            return Some(v);
        }
        // a sequence of values where one of `Any` is expected (`any Sequence`, `any Collection`,
        // `any IteratorProtocol` erase their elements): each element boxed
        if let Some(t) = expected
            && let Some(v) = self.any_elements_coerce(e, t, sp)
        {
            return Some(v);
        }
        // a sequence where `any Sequence<T>` (an `AnySequence<T>`) is expected: `AnySequence::new(v)`;
        // a collection that is not an Array where `any Collection<T>` (an Array) is: a copy of its
        // elements, `ts_array(&v)` (`erased_std_sequence`)
        if let Some(t) = expected
            && !matches!(e.kind, ExprKind::Ternary(..))
            && let Some(to_array) = match &self.norm_cow(t).kind {
                TypeKind::Array(_) => Some(true),
                // (written `any Sequence<T>`: an `AnySequence` another value's type gave, as for
                // `zip([AnySequence(xs)], [[1]])`, converts nothing)
                // (with its element: a bare `AnySequence` another value's type gave, as for
                // `zip([AnySequence(xs)], [[1]])`, converts nothing)
                TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == "AnySequence" && !segs[0].generic_args.is_empty() && !self.ix.types.contains("AnySequence") => Some(false),
                _ => None,
            }
            && let vt = self.type_of(e).map(|vt| self.norm_ty(&vt)).unwrap_or_else(|| Type { kind: TypeKind::Infer, span: e.span })
            && match (&vt.kind, to_array) {
                // (`AnySequence::new` takes any sequence, an `AnySequence` too)
                (_, false) => {
                    crate::index::type_head_name(&vt).is_none_or(|n| n != "AnySequence")
                        && !self.is_text_value(e)
                        && (matches!(vt.kind, TypeKind::Array(_)) || self.known_collection(e).is_some() || (matches!(vt.kind, TypeKind::Infer) && matches!(e.kind, ExprKind::Call(..))))
                }
                (TypeKind::Path(_), true) => crate::index::type_head_name(&vt).is_some_and(|n| {
                    (matches!(n.as_str(), "Set" | "Range" | "ClosedRange") && !self.ix.types.contains(&n))
                        || super::is_runtime_slice(self.ix, &n)
                        || super::user_collection_trait(self.ix, &n, "ts_count").is_some()
                }),
                _ => false,
            }
        {
            let v = self.expr_with(e, None);
            return Some(if to_array {
                let r = self.rb.addr_of(false, v, sp);
                self.rb.call_global(&["rustyswift_rt", "ts_array"], thin_vec![r], sp)
            } else {
                self.rb.call_global(&["rustyswift_rt", "AnySequence", "new"], thin_vec![v], sp)
            });
        }
        // a value where an `Any` is expected: boxed (`dyn_cast.rs`)
        if let Some(v) = self.any_value_coerce(e, expected, sp) {
            return Some(v);
        }
        // a value where an `any Hashable` is expected (`assoc_exist.rs`)
        if let Some(v) = self.std_eq_coerce(e, expected, sp) {
            return Some(v);
        }
        // an `any Q` where `any P` of a protocol it refines is expected (`assoc_exist.rs`)
        if let Some(v) = self.pat_upcast(e, expected, sp) {
            return Some(v);
        }
        // an `any P<Int>` where `any P` is expected: erased (`assoc_exist.rs`)
        if let Some(t) = expected
            && let Some((pn, targs)) = self.pat_of(&self.norm_cow(t))
            && targs.is_empty()
            && let Some(vt) = self.type_of(e)
            && let Some((vn, vargs)) = self.pat_of(&self.norm_cow(&vt))
            && vn == pn
            && !vargs.is_empty()
        {
            let v = if is_place_like(e) { self.place(e, false) } else { self.expr(e) };
            // (a class-constrained one's: the same object, through another reference)
            let v = if self.pat_exist.get(&pn).is_some_and(|i| i.class) {
                let r_ = self.rb.addr_of(false, v, sp);
                self.rb.call_global(&["std", "rc", "Rc", "clone"], thin_vec![r_], sp)
            } else {
                v
            };
            return Some(self.rb.method(v, "__ts_dyn_erase", sp, ThinVec::new(), sp));
        }
        // a concrete value where `any P` is expected: `(Box::new(v) as Box<dyn P>)` (#63, #52)
        // (`c ? A() : B()`: each branch is converted, by the ternary's lowering)
        if let Some(t @ Type { kind: TypeKind::Any(_), .. }) = expected
            && !matches!(e.kind, ExprKind::Ternary(..))
            && self.type_of(e).is_some_and(|vt| !matches!(self.norm_cow(&vt).kind, TypeKind::Any(_) | TypeKind::Infer))
        {
            let t = t.clone();
            let v = self.expr_with(e, None);
            // `any Error`: `SwiftError::new(v)` (a class object as a `ClassError`)
            if self.is_error_existential(&t) {
                let v = self.class_error_value(e, v, sp);
                return Some(self.rb.call_global(&["rustyswift_rt", "SwiftError", "new"], thin_vec![v], sp));
            }
            let b = self.rb.call_global(&["std", "boxed", "Box", "new"], thin_vec![v], sp);
            let ty = self.ty(&t, TyPos::Other);
            let c = self.rb.cast(b, ty, sp);
            return Some(self.rb.paren(c, sp));
        }
        // the standard library's `extension Sequence` passing its closure parameter on to another
        // of its algorithms (`split(whereSeparator:)` to `split(maxSplits:…)`): the closure moves
        // into it, so the call is not through `dyn` (#470)
        if unboxed
            && self.core_sequence_self
            && let Some(Type { kind: TypeKind::Function { .. }, .. }) = expected
            && let ExprKind::Ident(id, g) = &e.kind
            && g.is_empty()
            && self.fns.last().is_some_and(|f| f.fn_params.contains(&id.name))
        {
            return Some(self.rb.expr_ident(&id.name, sp));
        }
        // a function-typed parameter passed on to a crate function: lend it as
        // `(&mut f as &mut dyn FnMut(A) -> B)`, so it can be passed again (`apply(apply(xs, f), f)`,
        // #129) and a recursive function instantiates once
        if unboxed
            && let Some(Type { kind: TypeKind::Function { .. }, .. }) = expected
            && let Some(v) = self.lend_fn_param(e, true, sp)
        {
            return Some(v);
        }
        // a Rust closure value (`impl FnMut`) stored where Swift stores a closure (`Rc<dyn Fn>`)
        if !unboxed
            && let Some(Type { kind: TypeKind::Function { params, effects, .. }, .. }) = expected
            && params.len() <= 6
            && self.impl_fn_value(e)
        {
            let n = params.len();
            // (an `@escaping` async parameter is an `impl AsyncFn`, shared as an `Rc` of a
            // closure returning a boxed future)
            if effects.is_async {
                let v = self.expr_with(e, None);
                return Some(self.rb.call_global(&["rustyswift_rt", &format!("ts_shared_async_fn{n}")], thin_vec![v], sp));
            }
            // a `@Sendable` one is shared as an `Arc` (`ts_send_fn<N>`)
            let send = if effects.sendable { "send" } else { "shared" };
            // a call keeps the expected type (it infers a generic callee's type parameters); a
            // parameter or local moves in as it is
            let v = if matches!(e.kind, ExprKind::Call(..)) { self.expr_unboxed(e, expected) } else { self.expr_with(e, None) };
            return Some(self.rb.call_global(&["rustyswift_rt", &format!("ts_{send}_fn{n}")], thin_vec![v], sp));
        }
        // a stored `@Sendable` closure (an `Arc`) where a closure that is not `@Sendable` is
        // stored (an `Rc`): `ts_unsend_fn<N>(f)`, a closure that calls it
        if !unboxed
            && let Some(Type { kind: TypeKind::Function { params, effects, .. }, .. }) = expected
            && !effects.sendable
            && !effects.is_async
            && params.len() <= 6
            && !matches!(e.kind, ExprKind::Closure(_))
            && !self.impl_fn_value(e)
            && let Some(own) = self.type_of(e).filter(|t| matches!(&self.norm_cow(t).kind, TypeKind::Function { effects, .. } if super::sendable::is_send_fn(effects)))
        {
            let v = self.expr_with(e, Some(&own));
            return Some(self.rb.call_global(&["rustyswift_rt", &format!("ts_unsend_fn{}", params.len())], thin_vec![v], sp));
        }
        // a stored closure named where another is stored (`[inc, double]`, `let g: (Int) -> Int = inc`):
        // a second reference to it, as Swift closures are reference values (#163)
        if !unboxed
            && let Some(Type { kind: TypeKind::Function { .. }, .. }) = expected
            && let ExprKind::Ident(id, g) = &e.kind
            && g.is_empty()
            && self.fns.last().is_some_and(|f| f.locals.contains(&id.name) || f.vars.contains_key(&id.name))
            && !self.impl_fn_value(e)
            && self.type_of(e).is_some_and(|t| matches!(self.norm_cow(&t).kind, TypeKind::Function { .. }))
        {
            let v = self.expr_with(e, None);
            let r_ = self.rb.addr_of(false, v, sp);
            return Some(self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r_], sp));
        }
        // a stored async closure that a call returns, passed for an async parameter
        // (`apply(makeStep())`): `ts_async_fn_ref<N>(v)`, a plain closure that calls it
        if unboxed
            && let Some(TypeKind::Function { params, effects, .. }) = expected.map(|t| self.norm_ty(t).kind)
            && effects.is_async
            && params.len() <= 6
            && !matches!(e.kind, ExprKind::Closure(_) | ExprKind::Ident(..) | ExprKind::Member(..) | ExprKind::Subscript(..) | ExprKind::Dollar(..))
            && self.type_of(e).is_some_and(|t| self.is_async_fn_type(&t))
        {
            let n = params.len();
            let v = self.expr_with(e, None);
            return Some(self.rb.call_global(&["rustyswift_rt", &format!("ts_async_fn_ref{n}")], thin_vec![v], sp));
        }
        if unboxed && let Some(w) = self.fn_value_wrapper(e, expected) {
            self.unboxed_fn = true;
            return Some(self.expr_with(&w, expected));
        }
        // a method of a value stored as a function (`let f: (Int) -> Int = s.apply`): the
        // closure `{ s.apply($0) }`
        if !unboxed
            && matches!(e.kind, ExprKind::Member(..))
            && matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { .. }))
            && !self.type_of(e).is_some_and(|t| matches!(self.norm_ty(&t).kind, TypeKind::Function { .. }))
            && let Some(mut w) = self.fn_value_wrapper(e, expected)
        {
            // (Swift's method value holds a copy of its receiver: `{ [s] in s.apply($0) }`)
            if let ExprKind::Member(b, _) = &e.kind
                && let ExprKind::Ident(id, g) = &b.kind
                && g.is_empty()
                && let ExprKind::Closure(c) = &mut w.kind
            {
                c.captures.push(Capture { ownership: None, name: id.clone() });
            }
            return Some(self.expr_with(&w, expected));
        }
        if let Some(Type { kind: TypeKind::Optional(inner), .. }) = expected
            && (promotable(e, self) && !self.type_of(e).is_some_and(|t| matches!(self.norm_cow(&t).kind, TypeKind::Optional(_))) || self.type_of(e).is_some_and(|t| !matches!(t.kind, TypeKind::Optional(_))) && !matches!(e.kind, ExprKind::Nil | ExprKind::ImplicitMember(_)))
        {
            // a literal, constructor, or a value the type environment knows is not optional
            let v = self.expr_with(e, Some(inner));
            return Some(self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![v], sp));
        }
        if let Some(Type { kind: TypeKind::Optional(_), .. }) = expected
            && needs_promote(e)
            && self.type_of(e).is_none()
        {
            // value of unknown optionality flowing into `T?`: let rustc's method resolution decide
            let v = self.expr_with(e, None);
            let w = self.rb.call_global(&["rustyswift_rt", "Promote", "new"], thin_vec![v], sp);
            return Some(self.rb.method(w, "ts_promote", sp, ThinVec::new(), sp));
        }
        None
    }

    /// Split out of `expr_with_unguarded` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn expr_kind(&mut self, e: &Expr, expected: Option<&Type>, unboxed: bool, sp: rustc_span::Span) -> PExpr {
        match &e.kind {
            ExprKind::Member(..) if let Some(r) = self.dyn_member_rewrite(e) => self.dyn_member_value(&r, expected, unboxed, sp),
            ExprKind::Int(t) => self.int_lit(t, expected, sp),
            // `#vec(1, 2)`, `#line` (#427)
            ExprKind::Call(callee, args) if let ExprKind::Macro(m) = &callee.kind => self.rust_macro_call(m, args, callee.span, sp),
            ExprKind::Macro(_) => self.expr_kind_macro(e, expected, sp),
            ExprKind::CasePattern(_) => self.stray_case_pattern(e.span, sp),
            ExprKind::Specialize(..) => self.expr_kind_specialize(e, sp),
            ExprKind::Float(..) if let Some(v) = self.expr_kind_float(e, expected, sp) => v,
            ExprKind::Float(_) => self.float_lit(e, expected, sp),
            ExprKind::Str(_) => self.expr_kind_str(e, expected, sp),
            ExprKind::Char(c) => self.character_value(&c.to_string(), e.span, sp),
            ExprKind::Bool(b) => self.rb.bool_lit(*b, sp),
            ExprKind::Nil => self.rb.expr_global(&["std", "option", "Option", "None"], sp),
            // `let pick: (Int, Int) -> Int = max`: the standard `max`/`min` as a stored closure,
            // `{ max($0, $1) }`
            ExprKind::Ident(id, g)
                if !unboxed
                    && g.is_empty()
                    && matches!(id.name.as_str(), "max" | "min")
                    && !self.ix.funcs_by_base.contains_key(&id.name)
                    && !self.fns.iter().any(|f| f.locals.contains(&id.name) || f.vars.contains_key(&id.name))
                    && matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { params, .. }) if params.len() == 2) => self.expr_kind_ident(e, expected),
            ExprKind::Ident(id, gargs) if gargs.is_empty() && self.fns.last().is_some_and(|f| f.clone_caps.contains(&id.name)) => self.ident_clone_capture(e, sp),
            ExprKind::Ident(id, gargs) => self.ident_expr(id, gargs, sp),
            ExprKind::SelfValue => self.expr_kind_self_value(e, sp),
            ExprKind::Super => self.expr_kind_super(e, sp),
            ExprKind::SelfType => self.rb.expr_ident("Self", sp),
            ExprKind::Dollar(_, _) => self.expr_kind_dollar(e, sp),
            ExprKind::Discard => self.rb.expr(r::ExprKind::Underscore, sp),
            ExprKind::ImplicitMember(_) => self.expr_kind_implicit_member(e, expected, sp),
            // `CommandLine.arguments`: the program's arguments, the program's path first
            ExprKind::Member(base, name)
                if matches!(&base.kind, ExprKind::Ident(id, g) if id.name == "CommandLine" && g.is_empty())
                    && !self.ix.types.contains("CommandLine")
                    && matches!(name.name.as_str(), "arguments" | "argc") => self.expr_kind_member(e, sp),
            // Foundation's string properties (`s.capitalized`), as for its methods below
            ExprKind::Member(..) if let Some(v) = self.foundation_string_property_fix(e, sp) => v,
            ExprKind::Member(base, name) => self.member(base, name, sp),
            // a class's `lazy var` (`lazy_props.rs`): its storage is initialized in its cell,
            // `self.__lazy·x.read("C.__lazy·x", |__l| __l.ts_lazy_get(init))`, not in a copy
            ExprKind::Call(..) if let Some(v) = self.expr_kind_call(e, sp) => v,
            // Foundation's string methods were removed (#427): name the Rust replacement
            ExprKind::Call(..) if let Some(v) = self.foundation_string_method_fix(e, sp) => v,
            // `T(x)` for a generic numeric `T` (`T: FloatingPoint`): a numeric conversion, as for
            // `Double(x)`
            ExprKind::Call(..) if let Some(v) = self.generic_numeric_conversion(e, sp) => v,
            // a `lazy var`'s storage (`crate::lazy_props`): empty, or set by an assignment
            ExprKind::Call(callee, args) if matches!(&callee.kind, ExprKind::Ident(id, _) if id.name == crate::lazy_props::STORAGE) => self.lazy_storage_call(e, sp),
            ExprKind::Call(..) if let Some(v) = self.init_refs_call(e, expected) => v,
            // the standard library's `makeIterator()` of `self` (a loop over another sequence
            // in step with it): its elements by value, `SwiftElements::ts_elems(self)` (#470)
            ExprKind::Call(callee, args)
                if self.core_sequence_self
                    && args.is_empty()
                    && match &callee.kind {
                        ExprKind::Ident(id, targs) => id.name == "makeIterator" && targs.is_empty(),
                        ExprKind::Member(b, id) => id.name == "makeIterator" && matches!(b.kind, ExprKind::SelfValue),
                        _ => false,
                    } =>
            {
                let s = self.rb.expr_ident("self", sp);
                self.rb.call_global(&["rustyswift_rt", "SwiftElements", "ts_elems"], thin_vec![s], sp)
            }
            // and of a sequence parameter (`SeqOf`, owned): its elements, by value
            // (`IntoIterator::into_iter(other)`)
            ExprKind::Call(callee, args)
                if self.core_sequence_self
                    && args.is_empty()
                    && let ExprKind::Member(b, id) = &callee.kind
                    && id.name == "makeIterator"
                    && matches!(b.kind, ExprKind::Ident(..))
                    && self.type_of(b).is_some_and(|t| matches!(&t.kind, TypeKind::Path(segs) if segs.len() == 1
                        && segs[0].generic_args.is_empty()
                        && self.seq_elem_subst.iter().any(|(n, _)| *n == segs[0].name.name))) =>
            {
                let v = self.expr(b);
                self.rb.call_global(&["std", "iter", "IntoIterator", "into_iter"], thin_vec![v], sp)
            }
            // `try xs.sorted { try key($0) < key($1) }`: the algorithm's throwing twin in the
            // core, `ts_rethrows_sorted(by:)` (`stdlib/Rethrows.swift`), with the closure as a
            // throwing one
            ExprKind::Call(..) if let Some(v) = self.rethrows_twin_call(e, expected, sp) => v,
            // `xs.sorted { try key($0) < key($1) }` with no `try`: the call throws as Swift's
            // `rethrows` one does, so it needs one (as Swift says)
            ExprKind::Call(callee, args)
                if !self.fns.last().is_some_and(|f| f.any_try > 0)
                    && (self.rethrows_twin_any(callee, args).is_some() || self.try_closure_shape_any(callee, args).is_some()) => self.try_closure_call(e, expected, sp),
            ExprKind::Call(_, _) => self.plain_call(e, expected, sp),
            ExprKind::Subscript(base, args) => self.subscript_get(base, args, sp),
            ExprKind::ForceUnwrap(_) => self.expr_kind_force_unwrap(e, sp),
            ExprKind::OptionalChain(_) => self.expr_kind_optional_chain(e, sp),
            ExprKind::Unary(..) if let Some(v) = self.expr_kind_unary(e, sp) => v,
            ExprKind::Unary(_, _) => self.unary_op(e, expected, sp),
            ExprKind::Binary(op, l, r_) => self.binary(*op, l, r_, expected, sp),
            ExprKind::Assign(op, l, rhs) if let Some(l2) = self.dyn_member_rewrite(l) => self.dyn_member_assign(e, *op, l2, rhs, expected, unboxed, sp),
            ExprKind::Assign(AssignOp::Assign, l, rhs) if let Some(v) = self.tuple_assign_split(l, rhs, sp) => v,
            ExprKind::Assign(_, l, _) if self.task_local_assign(l) => self.rb.err_expr(sp),
            ExprKind::Assign(AssignOp::Assign, l, rhs) if let Some(v) = self.stream_assign(l, rhs, sp) => v,
            // `xs[i] &+= 1` on a subscript of the program's: `xs[i] = xs[i] &+ 1`
            ExprKind::Assign(op @ (AssignOp::WrapAdd | AssignOp::WrapSub | AssignOp::WrapMul), l, rhs) if let ExprKind::Subscript(sb, sa) = &l.kind && self.user_subscript(sb, sa).is_some() => self.wrapping_subscript_assign(e, *op, l, rhs, expected, unboxed, sp),
            ExprKind::Assign(op, l, rhs) if let Some(v) = self.generic_subscript_assign(*op, l, rhs, sp) => v,
            ExprKind::Assign(..) if let Some(v) = self.expr_kind_assign(e, sp) => v,
            ExprKind::Assign(op, l, rhs) if let Some(v) = self.class_assign(*op, l, rhs, sp) => v,
            ExprKind::Assign(AssignOp::WrapAdd | AssignOp::WrapSub | AssignOp::WrapMul, _, _) => self.wrapping_assign(e, sp),
            ExprKind::Assign(AssignOp::Assign, l, rhs) if matches!(l.kind, ExprKind::Subscript(..)) => self.subscript_assign(e, sp),
            ExprKind::Assign(op, l, rhs)
                if matches!(&l.kind, ExprKind::Subscript(b, a) if self.user_subscript(b, a).is_some()) => self.user_subscript_assign(e, sp),
            ExprKind::Assign(op, l, rhs) if self.setter_target(l).is_some() || self.static_setter_target(l).is_some() || self.meta_setter(l).is_some() => self.setter_assign(e, sp),
            // `s.double = 5` on a get-only computed property: Swift's error
            ExprKind::Assign(..) if let Some(v) = self.get_only_assign(e, sp) => v,
            ExprKind::Assign(_, _, _) => self.plain_assign(e, sp),
            ExprKind::Ternary(_, _, _) => self.expr_kind_ternary(e, expected, sp),
            ExprKind::Cast(_, _, _) => self.expr_kind_cast(e, sp),
            ExprKind::InOut(_) => self.expr_kind_in_out(e, sp),
            ExprKind::Try(kind, inner) => self.try_expr(*kind, inner, expected, sp),
            ExprKind::Await(_) => self.expr_kind_await(e, expected),
            ExprKind::Ownership(_, _) => self.expr_kind_ownership(e, expected, sp),
            ExprKind::Tuple(_) => self.expr_kind_tuple(e, expected, sp),
            ExprKind::Paren(_) => self.expr_kind_paren(e, expected, unboxed, sp),
            ExprKind::Array(_) => self.expr_kind_array(e, expected, sp),
            ExprKind::Dictionary(_) => self.expr_kind_dictionary(e, expected, sp),
            // `sorted(by: <)` over class values: the operator of the class, as `{ $0 < $1 }`
            ExprKind::OperatorRef(..) if let Some(v) = self.expr_kind_operator_ref(e, expected) => v,
            // `["+": (+)]` as `[String: (Int, Int) -> Int]`: a stored closure, like `{ $0 + $1 }`
            ExprKind::OperatorRef(op)
                if !unboxed
                    && matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { params, .. }) if params.len() == 2)
                    && !matches!(op, BinOp::NilCoalesce | BinOp::RangeHalfOpen | BinOp::RangeClosed | BinOp::Identical | BinOp::NotIdentical) => self.operator_ref_closure(e, expected),
            ExprKind::OperatorRef(_) => self.operator_ref(e, sp),
            ExprKind::Closure(_) => self.expr_kind_closure(e, expected, unboxed, sp),
            ExprKind::If(i) => self.if_expr(i, true, expected, sp),
            ExprKind::Switch(s) => self.switch(s, true, expected, None, sp),
            ExprKind::Range(_, _, _) => self.expr_kind_range(e, expected, sp),
            ExprKind::Error => self.rb.err_expr(sp),
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_macro(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Macro(m) = &e.kind else { unreachable!() };
        match self.pound_literal(m, e.span, sp) {
            Some(lit) => self.expr_with(&lit, expected),
            None => self.rb.err_expr(sp),
    }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_specialize(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Specialize(..) = &e.kind else { unreachable!() };
        match self.specialized_crate_path(e, sp) {
            Some((p, _)) => self.rb.expr_path(p),
            None => self.rb.err_expr(sp),
    }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_float(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Float(t) = &e.kind else { return None };
        if let Some(et) = expected.filter(|et| self.generic_numeric(et) == Some(true)) {
            return Some({
                let lit = self.rb.float(t, Some("f64"), sp);
                self.generic_literal("ts_float_literal", et, lit, sp)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn float_lit(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Float(t) = &e.kind else { unreachable!() };
        let suffix = expected.and_then(|t| self.numeric_of(t)).filter(|s| s.starts_with('f'));
        self.rb.float(t, suffix, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_str(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Str(parts) = &e.kind else { unreachable!() };
        // `let c: Character = "a"`: Swift types a double-quoted literal from context
        if expected.is_some_and(|t| self.is_type_named(t, "Character"))
            && let Some(text) = self.str_literal_text(e)
        {
            return self.character_value(&text, e.span, sp);
        }
        // `let sc: Unicode.Scalar = "A"`: a `char` literal
        if expected.is_some_and(|t| self.is_unicode_scalar(t))
            && let Some(text) = self.str_literal_text(e)
        {
            let mut cs = text.chars();
            if let (Some(c), None) = (cs.next(), cs.next()) {
                return self.rb.char_lit(c, sp);
            }
            self.err(e.span, "a `Unicode.Scalar` literal must be exactly one Unicode scalar");
            return self.rb.err_expr(sp);
        }
        self.string(parts, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_ident(&mut self, e: &Expr, expected: Option<&Type>) -> PExpr {
        let ExprKind::Ident(id, g) = &e.kind else { unreachable!() };
        let s = e.span;
        let arg = |i| Arg { label: None, value: Expr { kind: ExprKind::Dollar(i, s), span: s }, span: s };
        let call = Expr { kind: ExprKind::Call(Box::new(e.clone()), vec![arg(0), arg(1)]), span: s };
        let c = Closure { key_path: None, global_actor: None, sendable: false, captures: vec![], params: None, effects: Default::default(), ret: None, body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(call), span: s }], span: s } };
        self.expr_with(&Expr { kind: ExprKind::Closure(Box::new(c)), span: s }, expected)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn ident_clone_capture(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Ident(id, gargs) = &e.kind else { unreachable!() };
        let v = self.ident_expr(id, gargs, sp);
        let r = self.rb.addr_of(false, v, sp);
        self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_self_value(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::SelfValue = &e.kind else { unreachable!() };
        // in a type member of a class with a metatype: the metatype (`meta.rs`)
        if self.meta_self.is_some() {
            return self.meta_value(&super::meta::MetaRecv::Meta, sp);
        }
        if let Some(v) = self.class_self_expr(e.span, sp) {
            return v;
        }
        if let Some(v) = self.fns.last().and_then(|f| f.init_value.clone()) {
            return self.rb.expr_ident(&v, sp);
        }
        if self.fns.last().is_some_and(|f| f.init.is_some()) {
            self.err(e.span, "`self` can only be used to assign stored properties inside an `init` (rustyswift v0)");
        }
        // `self` as a value in an `extension Sequence` (`zip(self, xs)`, `f(self)`): a copy
        // of its elements, as an Array (#372)
        if self.sequence_self && self.fns.last().is_some_and(|f| f.self_ref) {
            let s = self.rb.expr_ident("self", sp);
            // in a member that returns `Self` (which requires `Self: SeqCopy`): a copy of it
            if self.fns.last().and_then(|f| f.ret.as_ref()).is_some_and(|t| matches!(t.kind, TypeKind::SelfType)) {
                return self.rb.call_global(&["rustyswift_rt", "SeqCopy", "ts_seq_copy"], thin_vec![s], sp);
            }
            // (the standard library's `self` is a receiver of any kind: `SwiftElements`)
            let (view, f) = if self.core_sequence_self { ("SwiftElements", "ts_element_array") } else { ("SequenceView", "ts_to_array") };
            return self.rb.call_global(&["rustyswift_rt", view, f], thin_vec![s], sp);
        }
        let v = self.rb.expr_ident("self", sp);
        if self.fns.last().is_some_and(|f| f.self_ref) {
            // the receiver is `&self` / `&mut self`: `self` the value is `*self`
            let d = self.rb.deref(v, sp);
            self.rb.paren(d, sp)
        } else {
            v
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_super(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Super = &e.kind else { unreachable!() };
        self.err(e.span, "'super' cannot be used as a value; use 'super.member'");
        self.rb.err_expr(sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_dollar(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Dollar(n, _) = &e.kind else { unreachable!() };
        // the closure the `$n` belongs to: the innermost one without written parameters
        let at = self.fns.iter().rposition(|f| !f.named_params).unwrap_or(self.fns.len() - 1);
        let f = &mut self.fns[at];
        f.dollar_max = Some(f.dollar_max.map_or(*n, |m| m.max(*n)));
        let name = format!("__dollar{n}");
        let deref = f.deref_names.contains(&name);
        let v = self.rb.expr_ident(&name, sp);
        if deref {
            let d = self.rb.deref(v, sp);
            self.rb.paren(d, sp)
        } else {
            v
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_implicit_member(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::ImplicitMember(name) = &e.kind else { unreachable!() };
        // `.pi * r`, `.max` against a numeric type: its constant
        if let Some(t) = expected.map(|t| self.norm_ty(t))
            && let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && !self.ix.types.contains(&seg.name.name)
            && let Some(c) = builtin_constant(&seg.name.name, &name.name)
        {
            return self.rb.expr_global(c, sp);
        }
        // `.zero` against a standard numeric type (`counts[k, default: .zero]`): its `0`
        if name.name == "zero"
            && let Some(t) = expected.map(|t| self.norm_ty(t))
            && let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && !self.ix.types.contains(&seg.name.name)
            && self.numeric_of(&t).is_some()
        {
            return self.expr_with(&Expr { kind: ExprKind::Int("0".into()), span: e.span }, expected);
        }
        // `.zero` where a generic `T: AdditiveArithmetic` is expected: `T.zero` (or an
        // associated type a protocol extension constrains, `where Value: AdditiveArithmetic`)
        if let Some(t) = expected.map(|t| self.norm_ty(t))
            && let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && seg.generic_args.is_empty()
            && (self.is_generic_name(&seg.name.name) || self.assoc_bounds.iter().any(|(a, _)| *a == seg.name.name))
        {
            let ty = Expr { kind: ExprKind::Ident(seg.name.clone(), vec![]), span: e.span.shrink_to_lo() };
            let m = Expr { kind: ExprKind::Member(Box::new(ty), name.clone()), span: e.span };
            return self.expr_with(&m, expected);
        }
        if let Some(v) = self.implicit_static(expected, name, None, e.span) {
            return v;
        }
        let ee = self.expect_enum(expected, &name.name);
        self.enum_case_value(None, name, None, ee.as_deref(), sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_member(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Member(base, name) = &e.kind else { unreachable!() };
        let args = self.rb.call_global(&["rustyswift_rt", "ts_command_line_arguments"], ThinVec::new(), sp);
        if name.name == "argc" {
            let n = self.rb.method(args, "len", sp, ThinVec::new(), sp);
            self.rb.cast(n, self.rb.ty_name("i32", sp), sp)
        } else {
            args
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn foundation_string_property_fix(&mut self, e: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Member(base, name) = &e.kind else { return None };
        if let Some(fix) = foundation_string_property(&name.name)
            && !self.ix.methods_by_base.contains_key(&name.name)
            && !self.ix.is_stored_field(&name.name)
            && self.type_of(base).is_some_and(|t| self.is_type_named(&t, "String") || self.is_type_named(&t, "Substring")) {
            return Some({
                self.err_with_note(name.span, format!("`{}` is Foundation and is not available", name.name), fix);
                self.rb.err_expr(sp)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_call(&mut self, e: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Call(callee, args) = &e.kind else { return None };
        if let ExprKind::Member(store, m) = &callee.kind
            && m.name == "ts_lazy_get"
            && let ExprKind::Member(obj, pname) = &store.kind
            && pname.name.starts_with(crate::lazy_props::STORAGE_PREFIX)
            && let [a] = args.as_slice()
            && let Some((class, prop)) = self.class_prop_of(obj, &pname.name)
            && !class.is_empty() {
            return Some({
                let nsp = self.sp(pname.span);
                let recv = self.class_recv(obj);
                let field = self.class_field(recv, &class, &prop.name, nsp, sp);
                let init = self.expr(&a.value);
                let body = self.rb.method(self.rb.expr_ident("__l", sp), "ts_lazy_get", sp, thin_vec![init], sp);
                let param = self.rb.param(self.rb.pat_ident("__l", false, sp), self.rb.ty_infer(sp), sp);
                let f = self.rb.closure(thin_vec![param], None, body, false, sp);
                let at = self.rb.str_lit(&format!("{class}.{}", prop.name), sp);
                self.rb.method(field, "read", sp, thin_vec![at, f], sp)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn foundation_string_method_fix(&mut self, e: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Call(callee, args) = &e.kind else { return None };
        if let ExprKind::Member(base, name) = &callee.kind
            && let Some(fix) = foundation_string_method(&name.name, args)
            && !self.ix.methods_by_base.contains_key(&name.name)
            // (a receiver known to be something else keeps its own method: a Rust type's `range(of:)`)
            && self.type_of(base).is_none_or(|t| self.is_type_named(&t, "String") || self.is_type_named(&t, "Substring")) {
            return Some({
                self.err_with_note(name.span, format!("`{}` is Foundation and is not available", foundation_signature(&name.name, args)), fix);
                self.rb.err_expr(sp)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn generic_numeric_conversion(&mut self, e: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Call(callee, args) = &e.kind else { return None };
        if let ExprKind::Ident(id, g) = &callee.kind
            && g.is_empty()
            && let [a] = args.as_slice()
            && a.label.is_none()
            && self.is_generic_name(&id.name)
            && self.generic_numeric(&crate::index::named_type(&id.name)).is_some() {
            return Some({
                let t = crate::index::named_type(&id.name);
                if let Some(c) = self.generic_int_convert(&t, &a.value, false, sp) {
                    return Some(c);
                }
                let v = self.expr(&a.value);
                let ty = self.ty(&t, TyPos::Other);
                let infer = self.rb.ty_infer(sp);
                let mut path = self.rb.global_path(&["rustyswift_rt", "ts_convert"], sp);
                path.segments.last_mut().unwrap().args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
                    span: sp,
                    args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty)), r::AngleBracketedArg::Arg(r::GenericArg::Type(infer))],
                })));
                self.rb.call(self.rb.expr_path(path), thin_vec![v], sp)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn lazy_storage_call(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Call(callee, args) = &e.kind else { unreachable!() };
        let f = if args.is_empty() { "ts_new" } else { "ts_with" };
        let path = self.rb.global_path(&["rustyswift_rt", "LazyVar", f], sp);
        let args: ThinVec<_> = args.iter().map(|a| self.expr(&a.value)).collect();
        self.rb.call(self.rb.expr_path(path), args, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn init_refs_call(&mut self, e: &Expr, expected: Option<&Type>) -> Option<PExpr> {
        let ExprKind::Call(callee, args) = &e.kind else { return None };
        if let Some(args) = init_refs_as_closures(callee, args) {
            return Some({
                let call = Expr { kind: ExprKind::Call(callee.clone(), args), span: e.span };
                self.expr_with(&call, expected)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn rethrows_twin_call(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Call(callee, args) = &e.kind else { return None };
        if let Some((twin, twin_args, body_lo)) = self.rethrows_twin(callee, args) {
            return Some({
                if let Some(lo) = body_lo {
                    self.try_closures.insert(lo, RETHROWS_SHAPE);
                }
                let call = Expr { kind: ExprKind::Call(Box::new(twin), twin_args), span: e.span };
                let v = self.expr_with(&call, expected);
                if let Some(lo) = body_lo {
                    self.try_closures.remove(&lo);
                }
                // (the call is a known throwing one to the enclosing `try`, so its error is
                // taken here: `try xs.min { … }!`)
                if self.in_known_try() { self.apply_try_inner(v, sp) } else { v }
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn try_closure_call(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Call(callee, args) = &e.kind else { unreachable!() };
        let name = match &callee.kind {
            ExprKind::Member(_, n) => n.name.clone(),
            _ => String::new(),
        };
        self.diags.push(
            rustyswift_syntax::Diagnostic::error(self.tsp(sp), "call can throw but is not marked with 'try'")
                .with_note(format!("call is to 'rethrows' method `{name}`, but its closure argument can throw: write `try` before the call")),
        );
        let t = Expr { kind: ExprKind::Try(TryKind::Plain, Box::new(e.clone())), span: e.span };
        self.expr_with(&t, expected)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn plain_call(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Call(callee, args) = &e.kind else { unreachable!() };
        // `try xs.map { try f($0) }`: the closure returns a `Result`, adapted to what the
        // method expects; the first error stops the calls and is the call's error
        let try_shape = self.try_closure_shape(callee, args);
        if let Some((body_lo, shape)) = try_shape {
            self.try_closures.insert(body_lo, shape);
        }
        self.arg_preludes.push(vec![]);
        let c = self.call(callee, args, expected, sp);
        let pre = self.arg_preludes.pop().unwrap_or_default();
        let c = self.with_arg_prelude(pre, c, sp);
        match try_shape {
            Some((body_lo, shape)) if !self.try_closures.contains_key(&body_lo) => {
                let slot = self.rb.pat_ident(TRY_SLOT, false, sp);
                let param = self.rb.param(slot, self.rb.ty_infer(sp), sp);
                let f = self.rb.closure(thin_vec![param], None, c, false, sp);
                let mut v = self.rb.call_global(&["rustyswift_rt", "ts_try_run"], thin_vec![f], sp);
                if shape == "ts_try_val" {
                    let unwrap = self.rb.expr_global(&["rustyswift_rt", "ts_try_unwrap_all"], sp);
                    v = self.rb.method(v, "map", sp, thin_vec![unwrap], sp);
                } else if shape == "ts_try_val_opt" {
                    let flatten = self.rb.expr_global(&["std", "option", "Option", "flatten"], sp);
                    v = self.rb.method(v, "map", sp, thin_vec![flatten], sp);
                }
                if self.fns.last().is_some_and(|f| f.known_try > 0) {
                    v = self.apply_try_inner(v, sp);
                }
                v
            }
            Some((body_lo, _)) => {
                // (the closure was not lowered as one: leave it to the normal error)
                self.try_closures.remove(&body_lo);
                c
            }
            None => c,
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_force_unwrap(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::ForceUnwrap(inner) = &e.kind else { unreachable!() };
        let i = self.expr(inner);
        self.rb.method(i, "unwrap", sp.shrink_to_hi(), ThinVec::new(), sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_optional_chain(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::OptionalChain(inner) = &e.kind else { unreachable!() };
        // `a?` inside a chain: the unwrapped value, or leave the chain with `nil`
        let Some((label, mutable)) = self.chain_labels.last().cloned() else {
            self.err(e.span, "`?` must be followed by a member access, call or subscript");
            return self.rb.err_expr(sp);
        };
        let v = self.gensym("v");
        // an inner chain (`a?.b?.c`) leaves through the same label
        self.chain_tops.push((inner.span.lo, inner.span.hi));
        let subject = match &inner.kind {
            // `d[k]?.x = v`: the entry, borrowed mutably if present (#135)
            ExprKind::Subscript(b, args) if mutable && args.len() == 1 && default_arg(args).is_none() && self.key_type(b).is_some() => {
                let kt = self.key_type(b);
                let k = self.expr_with(&args[0].value, kt.as_ref());
                let kr = self.rb.addr_of(false, k, sp);
                let m = self.place(b, true);
                self.rb.method(m, "get_mut", sp, thin_vec![kr], sp)
            }
            _ => {
                let s = if mutable { self.place(inner, true) } else { self.expr(inner) };
                self.rb.addr_of(mutable, s, sp)
            }
        };
        self.chain_tops.pop();
        let some = self.rb.pat_some(self.rb.pat_ident(&v, false, sp), sp);
        let none = self.rb.pat_path(self.rb.global_path(&["std", "option", "Option", "None"], sp));
        let nonev = self.rb.expr_global(&["std", "option", "Option", "None"], sp);
        let brk = self.rb.break_(Some(&label), Some(nonev), sp);
        let arms = thin_vec![self.rb.arm(some, None, self.rb.expr_ident(&v, sp), sp), self.rb.arm(none, None, brk, sp)];
        self.rb.match_(subject, arms, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_unary(&mut self, e: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Unary(op, inner) = &e.kind else { return None };
        if *op != UnOp::Plus
            && let Some(v) = self.class_operator_call(
    match op {
    UnOp::Neg => "-",
    UnOp::Not => "!",
    _ => "~",
    },
    true,
    &[&**inner],
    sp,
    ) {
            return Some({
                v
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn unary_op(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Unary(op, inner) = &e.kind else { unreachable!() };
        let i = self.expr_with(inner, expected);
        let i = if is_place_like(inner) && !(self.implicit_copies && is_clone(&i)) && self.has_user_op(inner, if *op == UnOp::Neg { "-" } else { "!" }) { self.rb.method(i, "clone", sp, ThinVec::new(), sp) } else { i };
        match op {
            UnOp::Neg => self.rb.unary(r::UnOp::Neg, i, sp),
            UnOp::Not | UnOp::BitNot => self.rb.unary(r::UnOp::Not, i, sp),
            UnOp::Plus => i,
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_assign(&mut self, e: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Assign(op, l, rhs) = &e.kind else { return None };
        if let Some(t) = compound_op_text(*op)
            && let Some(v) = self.class_operator_call(t, false, &[&**l, &**rhs], sp) {
            return Some({
                v
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn wrapping_assign(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Assign(op @ (AssignOp::WrapAdd | AssignOp::WrapSub | AssignOp::WrapMul), l, rhs) = &e.kind else { unreachable!() };
        // `a &+= b` → `::rustyswift_rt::ts_wrapping_add_assign(&mut a, b)`
        let lt = self.type_of(l);
        let v = self.expr_with(rhs, lt.as_ref());
        let lhs = self.place(l, true);
        let lm = self.rb.addr_of(true, lhs, sp);
        let f = match op {
            AssignOp::WrapAdd => "ts_wrapping_add_assign",
            AssignOp::WrapSub => "ts_wrapping_sub_assign",
            _ => "ts_wrapping_mul_assign",
        };
        self.rb.call_global(&["rustyswift_rt", f], thin_vec![lm, v], sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn subscript_assign(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Assign(AssignOp::Assign, l, rhs) = &e.kind else { unreachable!() };
        let ExprKind::Subscript(base, args) = &l.kind else { unreachable!() };
        if let Some(d) = default_arg(args)
            && self.user_subscript(base, args).is_none()
        {
            // `d[k, default: v] = x`
            let p = self.subscript_default_place(base, &args[0].value, d, sp);
            let v = self.expr(rhs);
            return self.rb.assign(p, v, sp);
        }
        // `grid[grid.count - 1][0] = v`: the inner index first (#136)
        if inner_subscript_index(base) {
            let mut st = ThinVec::new();
            let l2 = self.hoist_indices(l, &mut st);
            let a = mk_expr(ExprKind::Assign(AssignOp::Assign, Box::new(l2), rhs.clone()), e.span);
            let v = self.expr(&a);
            st.push(self.rb.tail(v));
            return self.rb.block_expr(self.rb.block(st, sp), None);
        }
        let et = self.type_of(l).unwrap_or_else(infer_ty);
        let roots = place_roots(base);
        let reads = expr_mentions(rhs, &roots) || args.iter().any(|a| expr_mentions(&a.value, &roots));
        let mut st = ThinVec::new();
        let idx = self.index_arg_of(base, args, sp);
        let v = self.expr_with(rhs, Some(&et));
        // `a[1] = a[0]`: index and value first, then the mutable borrow
        // `items[p.sku] = p`: the key reads the value that the assignment moves; Swift
        // evaluates the index first (#150)
        let key_reads_value = is_place_like(rhs) && args.iter().any(|a| expr_mentions(&a.value, &place_roots(rhs)));
        let (idx, v) = if reads {
            (self.hoist(idx, &mut st, sp), self.hoist(v, &mut st, sp))
        } else if key_reads_value {
            (self.hoist(idx, &mut st, sp), v)
        } else {
            (idx, v)
        };
        let bm = self.subscript_recv(base, true, sp);
        let set = self.rb.call_global(&["rustyswift_rt", "SubscriptSet", "ts_set"], thin_vec![bm, idx, v], sp);
        if st.is_empty() {
            return set;
        }
        st.push(self.rb.tail(set));
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    #[inline(never)]
    fn dyn_member_value(&mut self, r: &Expr, expected: Option<&Type>, unboxed: bool, sp: rustc_span::Span) -> PExpr {
        self.expr_kind(r, expected, unboxed, sp)
    }

    /// `x.name op= v` for a dynamic member: its subscript (`l2`) assigned.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn dyn_member_assign(&mut self, e: &Expr, op: AssignOp, l2: Expr, rhs: &Expr, expected: Option<&Type>, unboxed: bool, sp: rustc_span::Span) -> PExpr {
        // (`pick().volume += 1`: the receiver once, for the getter and the setter; and
        // `items[next()].level += 1`: its indices once)
        if op != AssignOp::Assign
            && let ExprKind::Subscript(b, args) = &l2.kind
        {
            let mut st = ThinVec::new();
            let h = if is_place_like(b) {
                self.hoist_indices(b, &mut st)
            } else {
                let bt = self.type_of(b);
                let bv = self.expr(b);
                self.hoist_value(bv, bt, &mut st, b.span)
            };
            let l3 = Expr { kind: ExprKind::Subscript(Box::new(h), args.clone()), span: l2.span };
            let a = Expr { kind: ExprKind::Assign(op, Box::new(l3), Box::new(rhs.clone())), span: e.span };
            let v = self.expr_kind(&a, expected, unboxed, sp);
            st.push(self.rb.tail(v));
            return self.rb.block_expr(self.rb.block(st, sp), None);
        }
        let a = Expr { kind: ExprKind::Assign(op, Box::new(l2), Box::new(rhs.clone())), span: e.span };
        self.expr_kind(&a, expected, unboxed, sp)
    }

    /// `xs[i] &+= 1` on a subscript of the program's: `xs[i] = xs[i] &+ 1`.
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn wrapping_subscript_assign(&mut self, e: &Expr, op: AssignOp, l: &Expr, rhs: &Expr, expected: Option<&Type>, unboxed: bool, sp: rustc_span::Span) -> PExpr {
        let bop = match op {
            AssignOp::WrapAdd => BinOp::WrapAdd,
            AssignOp::WrapSub => BinOp::WrapSub,
            _ => BinOp::WrapMul,
        };
        // (the indices once, for the read and the write: `g[next()] &+= 5`)
        let mut st = ThinVec::new();
        let l = self.hoist_indices(l, &mut st);
        let v = Expr { kind: ExprKind::Binary(bop, Box::new(l.clone()), Box::new(rhs.clone())), span: e.span };
        let a = Expr { kind: ExprKind::Assign(AssignOp::Assign, Box::new(l), Box::new(v)), span: e.span };
        let v = self.expr_kind(&a, expected, unboxed, sp);
        if st.is_empty() {
            return v;
        }
        st.push(self.rb.semi(v));
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn user_subscript_assign(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Assign(op, l, rhs) = &e.kind else { unreachable!() };
        // `m[i] += v` on a crate subscript: `{ let __i = i; let mut __v = m.get(__i); __v += v; m.set(__i, __v) }`
        let ExprKind::Subscript(base, args) = &l.kind else { unreachable!() };
        let idx = self.index_arg_of(base, args, sp);
        let (ni, nv) = (self.gensym("i"), self.gensym("v"));
        let mut st = ThinVec::new();
        st.push(self.rb.local(self.rb.pat_ident(&ni, false, sp), None, Some(idx), None, sp));
        let br = self.subscript_recv(base, false, sp);
        let iv = self.rb.method(self.rb.expr_ident(&ni, sp), "clone", sp, ThinVec::new(), sp);
        let get = self.rb.call_global(&["rustyswift_rt", "SubscriptGet", "ts_get"], thin_vec![br, iv], sp);
        st.push(self.rb.local(self.rb.pat_ident(&nv, true, sp), None, Some(get), None, sp));
        // (the change as Swift's own `__v += v`: `[Int] += [Int]`, `String += String`)
        let et = self.type_of(l);
        self.fcx().locals.insert(nv.clone());
        self.bind_var(&nv, et);
        let cur = Expr { kind: ExprKind::Ident(Ident { name: nv.clone(), span: l.span }, vec![]), span: l.span };
        let change = self.expr(&Expr { kind: ExprKind::Assign(*op, Box::new(cur), rhs.clone()), span: e.span });
        st.push(self.rb.semi(change));
        let bmr = self.subscript_recv(base, true, sp);
        let set = self.rb.call_global(&["rustyswift_rt", "SubscriptSet", "ts_set"], thin_vec![bmr, self.rb.expr_ident(&ni, sp), self.rb.expr_ident(&nv, sp)], sp);
        st.push(self.rb.semi(set));
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn setter_assign(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Assign(op, l, rhs) = &e.kind else { unreachable!() };
        // a property with a setter or observers: `base.ts_set_x(v)`;
        // `base.x op= v` → `{ let mut __v = base.x; __v op= v; base.ts_set_x(__v) }`
        // (a `static` one: `T::ts_set_x(v)`)
        let meta_name = match &l.kind {
            ExprKind::Member(_, n) | ExprKind::Ident(n, _) => Some(n.clone()),
            _ => None,
        };
        let (base, name, owner) = match self.static_setter_target(l) {
            Some((owner, name)) => (Expr { kind: ExprKind::SelfType, span: name.span }, name, Some(owner)),
            // `t.x = v` with `t: Base.Type` (`meta.rs`)
            None if let Some(n) = meta_name.filter(|_| self.meta_setter(l).is_some()) => (Expr { kind: ExprKind::SelfType, span: n.span }, n, Some(String::new())),
            None => {
                let (b, n) = self.setter_target(l).expect("setter");
                (b, n, None)
            }
        };
        let lt = self.type_of(l).unwrap_or_else(infer_ty);
        // through a class-constrained protocol value (`a.balance -= x` with `a: any
        // Account`, `balance -= x` in its extension): the object's `&self` setter
        let by_ref = owner.is_none() && self.class_protocol_receiver(&base, &name.name);
        let setter = if by_ref { format!("__ts_set_ref_{}", name.name) } else { format!("ts_set_{}", name.name) };
        let nsp = self.sp(name.span);
        // of a class with a metatype: its setter, through the metatype (`meta.rs`)
        let meta_set = owner.as_ref().and_then(|_| self.meta_setter(l));
        let set = |this: &mut Self, v: PExpr| match &owner {
            Some(_) if let Some((callee, recv)) = &meta_set => {
                let r_ = this.meta_recv_expr(recv, nsp);
                this.rb.call(callee.clone(), thin_vec![r_, v], sp)
            }
            Some(o) => {
                let f = this.rb.expr_path(this.rb.path(&[o.as_str(), setter.as_str()], nsp));
                this.rb.call(f, thin_vec![v], sp)
            }
            None => {
                let b = this.place(&base, !by_ref);
                this.rb.method(b, &setter, nsp, thin_vec![v], sp)
            }
        };
        if *op == AssignOp::Assign {
            let v = self.expr_with(rhs, Some(&lt));
            return set(self, v);
        }
        let nv = self.gensym("v");
        let cur = self.expr(l);
        let cur = self.rb.method(cur, "clone", sp, ThinVec::new(), sp);
        let mut st = thin_vec![self.rb.local(self.rb.pat_ident(&nv, true, sp), None, Some(cur), None, sp)];
        let text = *op == AssignOp::Add && (self.is_type_named(&lt, "String") || self.is_string_operand(rhs) && self.maybe_text(&lt));
        let list = *op == AssignOp::Add && matches!(self.norm_cow(&lt).kind, TypeKind::Array(_));
        if list {
            // `xs += ys` → `ts_concat_assign(&mut __v, ys)`
            let v = self.concat_operand(rhs, Some(&lt));
            let m = self.rb.addr_of(true, self.rb.expr_ident(&nv, sp), sp);
            st.push(self.rb.semi(self.rb.call_global(&["rustyswift_rt", "ts_concat_assign"], thin_vec![m, v], sp)));
        } else {
            let v = match self.str_literal_text(rhs) {
                Some(t) if text => self.rb.str_lit(&t, self.sp(rhs.span)),
                // `s += t` → `s += &t` (`String: AddAssign<&str>`)
                _ if text => {
                    let v = self.expr(rhs);
                    let vsp = v.span;
                    self.rb.addr_of(false, v, vsp)
                }
                _ => self.expr_with(rhs, Some(&lt)),
            };
            st.push(self.rb.semi(self.rb.assign_op(assign_op(*op), sp, self.rb.expr_ident(&nv, sp), v, sp)));
        }
        let v = self.rb.expr_ident(&nv, sp);
        let call = set(self, v);
        st.push(self.rb.semi(call));
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn get_only_assign(&mut self, e: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Assign(_, l, _) = &e.kind else { return None };
        if (self.is_value_property(l) || self.is_requirement_property(l))
            && self.setter_target(l).is_none()
            && let ExprKind::Member(_, n) | ExprKind::Ident(n, _) = &l.kind {
            return Some({
                if self.is_requirement_property(l) {
                    self.err(n.span, format!("assigning the protocol requirement '{}' through a generic or `any` value is not supported in rustyswift yet", n.name));
                } else {
                    self.err(n.span, format!("cannot assign to property: '{}' is a get-only property", n.name));
                }
                self.rb.err_expr(sp)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn plain_assign(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Assign(op, l, rhs) = &e.kind else { unreachable!() };
        // the target's type (when known) is the value's expected type: literal typing,
        // Optional promotion (`best = 5` into an `Int?`); `a?.b = v` stores into `b` itself
        let lt = if chain_spine_has_optional(l) { self.type_of_plain(l) } else { self.type_of(l) };
        if *op == AssignOp::Add && (lt.as_ref().is_some_and(|t| matches!(self.norm_cow(t).kind, TypeKind::Array(_))) || self.is_array_operand(rhs)) {
            // `xs += ys` → `::rustyswift_rt::ts_concat_assign(&mut xs, ys)`
            // `grid[0] += grid[1]`: Swift reads the right side before the inout access
            // to the target begins, so a right side that reads the target is bound first (#335)
            let mut pre = ThinVec::new();
            let v = self.concat_operand(rhs, lt.as_ref());
            let v = if expr_mentions(rhs, &self.target_roots(l)) { self.hoist_owned(v, cmp_place(rhs), &mut pre, sp) } else { v };
            let lhs = if matches!(l.kind, ExprKind::Call(..)) {
                // `cell.borrow_mut() += [4]`: through the reference the call returns (#441)
                let c = self.expr(l);
                let d = self.rb.deref(c, sp);
                self.rb.paren(d, sp)
            } else {
                self.place(l, true)
            };
            let lsp = lhs.span;
            let lm = self.rb.addr_of(true, lhs, lsp);
            let call = self.rb.call_global(&["rustyswift_rt", "ts_concat_assign"], thin_vec![lm, v], sp);
            if pre.is_empty() {
                return call;
            }
            pre.push(self.rb.tail(call));
            return self.rb.block_expr(self.rb.block(pre, sp), None);
        }
        // `a[i()] += v()`: Swift evaluates the index before the value, but Rust evaluates a
        // primitive compound assignment's right side first, so the index is bound first (#105)
        let mut pre = ThinVec::new();
        let lhs = match &l.kind {
            // `grid[grid.count - 1][0] += 1`: the inner index first (#136)
            ExprKind::Subscript(b, args) if default_arg(args).is_none() && inner_subscript_index(b) => {
                let l2 = self.hoist_indices(l, &mut pre);
                self.place(&l2, true)
            }
            ExprKind::Subscript(base, args)
                if *op != AssignOp::Assign && default_arg(args).is_none() && args.len() == 1 && !is_simple_index(&args[0].value) =>
            {
                let idx = self.index_arg_of(base, args, sp);
                let idx = self.hoist(idx, &mut pre, sp);
                let b = self.place(base, true);
                let bm = self.rb.addr_of(true, b, sp);
                let call = self.rb.call_global(&["rustyswift_rt", "Subscript", "ts_at_mut"], thin_vec![bm, idx], sp);
                let d = self.rb.deref(call, sp);
                self.rb.paren(d, sp)
            }
            // `runs[runs.count - 1].count += 1`: the index of a subscript inside the target
            // is evaluated before the mutable access begins (#136)
            ExprKind::Member(..) if inner_subscript_index(l) => {
                let l2 = self.hoist_indices(l, &mut pre);
                self.place(&l2, true)
            }
            // `counts.entry(k).or_insert(0) += 1`: a call is not a place, so assigning to
            // one assigns through the reference it returns (#441)
            ExprKind::Call(..) => {
                let c = self.expr(l);
                let d = self.rb.deref(c, sp);
                self.rb.paren(d, sp)
            }
            _ => self.place(l, true),
        };
        let mut rhs_by_ref = false;
        let rhs_v = match op {
            AssignOp::Shl | AssignOp::Shr => self.expr(rhs),
            // (also when only the value is known to be text: `s.value += "!"` on a generic `T`)
            AssignOp::Add
                if lt.as_ref().is_some_and(|t| self.is_type_named(t, "String"))
                    || self.is_string_operand(rhs) && lt.as_ref().is_none_or(|t| self.maybe_text(t)) =>
            {
                // `s += t` → `s += &t` (`String: AddAssign<&str>`)
                match self.str_literal_text(rhs) {
                    Some(t) => self.rb.str_lit(&t, self.sp(rhs.span)),
                    None if let Some(v) = self.appended_element(l, rhs, &mut pre, sp) => v,
                    None => {
                        // a local other than the target is borrowed in place, not copied
                        let local = self.implicit_copies && matches!(&rhs.kind, ExprKind::Ident(id, g) if g.is_empty() && self.implicit_member_of(id).is_none())
                            && place_root_name(rhs) != place_root_name(l);
                        let v = if local { self.place(rhs, false) } else { self.expr(rhs) };
                        let vsp = v.span;
                        rhs_by_ref = true;
                        self.rb.addr_of(false, v, vsp)
                    }
                }
            }
            AssignOp::Assign => self.expr_with(rhs, Some(&lt.unwrap_or_else(infer_ty))),
            _ => {
                let ctx = lt.filter(|t| !matches!(t.kind, TypeKind::Optional(_))).unwrap_or_else(infer_ty);
                self.expr_with(rhs, Some(&ctx))
            }
        };
        let rhs_v = if *op != AssignOp::Assign && is_place_like(rhs) && !(self.implicit_copies && is_clone(&rhs_v)) && self.has_user_op(rhs, "") { self.rb.method(rhs_v, "clone", sp, ThinVec::new(), sp) } else { rhs_v };
        // `ws[0] += ws[1]`, `s += s`: an overloaded compound assignment takes `&mut` of the
        // target before evaluating its right side, but Swift reads the right side before
        // the inout access begins; a right side that reads the target is bound first (#335).
        // The target's own indices were bound before it, so the order stays Swift's.
        // So is one that reads what the target's key moves (`d[o.name, default: .zero] +=
        // o.total`, `o.total` computed): the key was taken as the last use of `o`.
        let key_roots: Vec<String> = match &l.kind {
            ExprKind::Subscript(_, args) => args.iter().filter_map(|a| place_root(&a.value)).collect(),
            _ => vec![],
        };
        let rhs_v = if *op != AssignOp::Assign && (expr_mentions(rhs, &self.target_roots(l)) || !key_roots.is_empty() && expr_mentions(rhs, &key_roots)) {
            self.hoist_owned(rhs_v, rhs_by_ref, &mut pre, sp)
        } else {
            rhs_v
        };
        let v = match op {
            AssignOp::Assign => self.rb.assign(lhs, rhs_v, sp),
            op => self.rb.assign_op(assign_op(*op), sp, lhs, rhs_v, sp),
        };
        if pre.is_empty() {
            return v;
        }
        pre.push(self.rb.tail(v));
        self.rb.block_expr(self.rb.block(pre, sp), None)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_ternary(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Ternary(c, t, f) = &e.kind else { unreachable!() };
        // `c ? x : nil` with no optional context: the other branch is promoted
        let opt_ctx = match (expected.map(|t| &t.kind), &t.kind, &f.kind) {
            (Some(TypeKind::Optional(_)), ..) => None,
            (_, ExprKind::Nil, ExprKind::Nil) => None,
            (_, ExprKind::Nil, _) => Some(self.type_of(f)),
            (_, _, ExprKind::Nil) => Some(self.type_of(t)),
            _ => None,
        };
        let opt_ty = opt_ctx.map(|other| match other.map(|o| self.norm_ty(&o)) {
            Some(o) if matches!(o.kind, TypeKind::Optional(_)) => o,
            Some(o) => Type { kind: TypeKind::Optional(Box::new(o)), span: e.span },
            None => Type { kind: TypeKind::Optional(Box::new(infer_ty())), span: e.span },
        });
        // `c ? "." : ch` with `ch: Character`: the string literal is a `Character` (#209)
        let char_ty = match (expected, &t.kind, &f.kind) {
            (None, ExprKind::Str(_), _) => self.character_branch(f),
            (None, _, ExprKind::Str(_)) => self.character_branch(t),
            _ => None,
        };
        // `c ? 0 : x / 2.0`: a literal branch takes the other branch's numeric type (#263)
        let num_ty = match (expected, is_literalish(t), is_literalish(f)) {
            (None, true, false) => self.type_of(f),
            (None, false, true) => self.type_of(t),
            _ => None,
        }
        .filter(|o| self.numeric_of(o).is_some());
        // `c ? Dog() : Cat()`: both branches upcast to the common superclass
        let join_ty = if expected.is_none() { self.class_join_of(&[t, f]).map(|j| crate::index::named_type(&j)) } else { None };
        // `c ? Toggle.self : Button.self`: both upcast to the common superclass's metatype
        let join_ty = join_ty.or_else(|| if expected.is_none() { self.metatype_join(t, f) } else { None });
        // `c ? node : kids.first` with no context: the whole is optional, the other branch wrapped
        let mixed_opt = if expected.is_none() && opt_ty.is_none() {
            self.type_of(e).filter(|t| matches!(t.kind, TypeKind::Optional(_)))
        } else {
            None
        };
        let expected = opt_ty.as_ref().or(char_ty.as_ref()).or(num_ty.as_ref()).or(join_ty.as_ref()).or(expected).or(mixed_opt.as_ref());
        let c = self.expr(c);
        let t = self.expr_with(t, expected);
        let f = self.expr_with(f, expected);
        let tb = self.rb.block_of_expr(t);
        let fb = self.rb.block_of_expr(f);
        let fe = self.rb.block_expr(fb, None);
        self.rb.if_(c, tb, Some(fe), sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_cast(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Cast(inner, kind, ty) = &e.kind else { unreachable!() };
        match kind {
            // `x as Any`: Swift code writes it to print an optional without a warning; the
            // value is unchanged (rustyswift has no `Any` box)
            CastKind::As if super::tyenv::is_bare_any(ty) && !self.ix.types.contains("Any") => self.expr(inner),
            CastKind::As => {
                // `[1, 2] as [UInt8]`, `[:] as [String: Int]`: a collection literal is typed by
                // the annotation, with no conversion (Rust's `as` only converts primitives)
                if matches!(inner.kind, ExprKind::Array(_) | ExprKind::Dictionary(_)) {
                    return self.expr_with(inner, Some(ty));
                }
                // `dog as Animal`: an upcast to a class with subclasses (a downcast is an error)
                if let Some(c) = self.class_of_type(ty).filter(|c| self.is_dispatch_class(c))
                    && self.class_of_expr(inner).is_some()
                {
                    return self.dispatch_cast(inner, CastKind::As, &c, ty, sp);
                }
                // `players as [Entity]`: each element upcast
                if let Some(v) = self.hier_array_upcast(inner, ty, true, sp).or_else(|| self.hier_upcast(inner, ty, sp)) {
                    return v;
                }
                // `obj as AnyObject`, `obj as any P` (class-constrained): `class_upcast`
                if self.is_class_existential(ty)
                    && let Some(v) = self.class_upcast(inner, ty, sp)
                {
                    return v;
                }
                // `value() as Int` with `value` overloaded by result type: the coercion
                // chooses the overload, and the call already has the type
                if self.chosen_by_result(inner, ty) {
                    return self.expr_with(inner, Some(ty));
                }
                // `one() as Double` with `func one<T: Numeric>() -> T`: the coercion binds the
                // generic result (Swift's `as` converts no numbers)
                // (and `curry(+) as (Int) -> (Int) -> Int`: a function type binds the generics)
                if let ExprKind::Call(c, _) = &inner.kind
                    && let ExprKind::Ident(id, _) = &c.kind
                    && (matches!(ty.kind, TypeKind::Function { .. })
                        || self.type_of(inner).is_none()
                            && self.ix.funcs_by_base.get(&id.name).is_some_and(|fs| fs.iter().all(|f| f.ret.as_ref().is_some_and(|r| matches!(&r.kind, TypeKind::Path(segs) if segs.len() == 1 && f.generics.contains(&segs[0].name.name))))))
                {
                    // `{ let __v: f64 = one(); __v }`
                    let v = self.expr_with(inner, Some(ty));
                    let t = self.ty(ty, TyPos::Other);
                    let tmp = self.gensym("as");
                    let local = self.rb.local(self.rb.pat_ident(&tmp, false, sp), Some(t), Some(v), None, sp);
                    let b = self.rb.block(thin_vec![local, self.rb.tail(self.rb.expr_ident(&tmp, sp))], sp);
                    return self.rb.block_expr(b, None);
                }
                // `"1.2" as Version` of a program type that a literal expresses
                // (`ExpressibleByStringLiteral`): the literal's value of that type, no conversion
                if (is_literalish(inner) || matches!(inner.kind, ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Char(_))) && matches!(self.recv_of(ty), Recv::Crate(_)) {
                    return self.expr_with(inner, Some(ty));
                }
                // `5 as UInt8` types the literal; anything else is an explicit `as` conversion
                let i = if is_literalish(inner) { self.expr_with(inner, Some(ty)) } else { self.expr(inner) };
                let t = self.ty(ty, TyPos::Other);
                let p = self.rb.paren(i, sp);
                self.rb.cast(p, t, sp)
            }
            _ if let Some(v) = self.class_cast(inner, *kind, ty, sp) => v,
            _ if let Some(v) = self.error_downcast(inner, *kind, ty, sp) => v,
            _ if let Some(v) = self.existential_downcast(inner, *kind, ty, sp) => v,
            _ if let Some(v) = self.array_downcast(inner, *kind, ty, sp) => v,
            _ if let Some(v) = self.dyn_cast(inner, *kind, ty, sp) => v,
            _ => {
                self.dyn_cast_error(inner, ty, e.span);
                self.rb.err_expr(sp)
            }
    }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_in_out(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::InOut(inner) = &e.kind else { unreachable!() };
        let p = self.place(inner, true);
        self.rb.addr_of(true, p, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_await(&mut self, e: &Expr, expected: Option<&Type>) -> PExpr {
        let ExprKind::Await(inner) = &e.kind else { unreachable!() };
        // `await` covers its whole operand: each async call inside gets `.await`
        if let ExprKind::Try(..) = &inner.kind {
            self.err(inner.span, "'try' must precede 'await'");
        }
        self.fcx().await_depth += 1;
        let v = self.expr_with(inner, expected);
        self.fcx().await_depth -= 1;
        v
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_ownership(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Ownership(op, inner) = &e.kind else { unreachable!() };
        match op {
            // a global (#220) is not a local binding: Swift rejects consuming it
            OwnershipOp::Consume
                if let ExprKind::Ident(id, g) = &inner.kind
                    && g.is_empty()
                    && self.global_cell(&id.name).is_some() =>
            {
                self.err(inner.span, "'consume' can only be applied to a local binding ('let', 'var', or parameter)");
                self.rb.err_expr(sp)
            }
            // `consume x` ends `x`'s lifetime: `{ x }` moves out of the place even where
            // Rust would only read it (`_ = consume x`, `let _ = consume x`, #110)
            OwnershipOp::Consume if is_place_like(inner) => {
                let v = self.expr_with(inner, expected);
                let b = self.rb.block(thin_vec![self.rb.tail(v)], sp);
                self.rb.block_expr(b, None)
            }
            OwnershipOp::Consume => self.expr_with(inner, expected),
            OwnershipOp::Copy => {
                if self.implicit_copies && self.last_copies.contains(&e.span) {
                    let text = path_text_of(inner);
                    self.note_unneeded_copy(e.span, inner, format!("{text} is not used after this, so it can move instead"));
                }
                let i = self.expr(inner);
                // (a copy already: an implicit copy of `inner`)
                if self.implicit_copies && is_clone(&i) {
                    return i;
                }
                self.rb.method(i, "clone", sp, ThinVec::new(), sp)
            }
            OwnershipOp::Borrow => {
                let i = self.place(inner, false);
                self.rb.addr_of(false, i, sp)
            }
    }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_tuple(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Tuple(args) = &e.kind else { unreachable!() };
        let tys = match expected.map(|t| &t.kind) {
            Some(TypeKind::Tuple(ts, _)) if ts.len() == args.len() => ts.iter().map(Some).collect(),
            Some(TypeKind::Infer) => vec![expected; args.len()],
            _ => vec![None; args.len()],
        };
        let es: ThinVec<_> = args.iter().zip(tys).map(|(a, t)| self.expr_with(&a.value, t)).collect();
        self.rb.tuple(es, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_paren(&mut self, e: &Expr, expected: Option<&Type>, unboxed: bool, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Paren(inner) = &e.kind else { unreachable!() };
        self.unboxed_fn = unboxed;
        let i = self.expr_with(inner, expected);
        self.rb.paren(i, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_array(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Array(elems) = &e.kind else { unreachable!() };
        // `[.read, .write]` as an `OptionSet`: the union of its elements (#153)
        if self.option_set_type(expected).is_some() {
            let es: ThinVec<_> = elems.iter().map(|x| self.expr_with(x, expected)).collect();
            let arr = self.rb.array(es, sp);
            return self.rb.call_global(&["rustyswift_rt", "SwiftOptionSet", "ts_from_elems"], thin_vec![arr], sp);
        }
        let et = match expected.map(|t| &t.kind) {
            Some(TypeKind::Array(t)) => Some(&**t),
            Some(TypeKind::Path(segs)) if segs.len() == 1 && segs[0].name.name == "Set" && segs[0].generic_args.len() == 1 => Some(&segs[0].generic_args[0]),
            Some(TypeKind::Infer) => expected,
            _ => None,
        };
        // without context, an array literal's elements share one type: `[1, x]` with
        // `x: UInt8` is `[UInt8]`, `[1, 2.5]` is `[Double]`
        if et.is_none() && !self.check_class_join(elems, e.span) {
            return self.rb.err_expr(sp);
        }
        let inferred = if et.is_none() { self.type_of(e) } else { None };
        let et = match (et, inferred.as_ref().map(|t| &t.kind)) {
            (None, Some(TypeKind::Array(t))) => Some(&**t),
            (et, _) => et,
        };
        // an element type that names nothing here (a callee's own type parameter: `[T]`
        // in `f([1.5, 2])` for `f<T>(_: [T])`): the literal's own element type
        let unknown = |t: &Type| matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].generic_args.is_empty() && {
            let n = &s[0].name.name;
            !self.ix.types.contains(n) && !self.is_generic_name(n) && super::ty::builtin_type(n).is_none() && !self.ix.protocols.contains_key(n) && !self.ix.typealiases.contains(n) && super::ty::builtin_protocol(n).is_none() && !matches!(n.as_str(), "Any" | "AnyObject" | "Self")
        });
        let own = if et.is_some_and(unknown) { self.type_of(e) } else { None };
        let et = match own.as_ref().map(|t| &t.kind) {
            Some(TypeKind::Array(t)) => Some(&**t),
            _ => et,
        };
        // an annotated `Set<T>` (or a Dictionary, for `[]`) builds that collection
        let coll: &[&str] = match expected.map(|t| &t.kind) {
            Some(TypeKind::Path(segs)) if segs.len() == 1 && segs[0].name.name == "Set" => &["std", "collections", "HashSet"],
            Some(TypeKind::Dictionary(..)) if elems.is_empty() => &["std", "collections", "HashMap"],
            _ => &["std", "vec", "Vec"],
        };
        if elems.is_empty() {
            let path: Vec<&str> = coll.iter().copied().chain(["new"]).collect();
            return self.rb.call_global(&path, ThinVec::new(), sp);
        }
        let es: ThinVec<_> = elems.iter().map(|x| self.expr_with(x, et)).collect();
        let arr = self.rb.array(es, sp);
        let path: Vec<&str> = coll.iter().copied().chain(["from"]).collect();
        self.rb.call_global(&path, thin_vec![arr], sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_dictionary(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Dictionary(pairs) = &e.kind else { unreachable!() };
        let (kt, vt) = match expected.map(|t| &t.kind) {
            Some(TypeKind::Dictionary(k, v)) => (Some(&**k), Some(&**v)),
            Some(TypeKind::Infer) => (expected, expected),
            _ => (None, None),
        };
        if pairs.is_empty() {
            return self.rb.call_global(&["std", "collections", "HashMap", "new"], ThinVec::new(), sp);
        }
        let es: ThinVec<_> = pairs
            .iter()
            .map(|(k, v)| {
                let psp = self.sp(k.span.to(v.span));
                let k = self.expr_with(k, kt);
                let v = self.expr_with(v, vt);
                self.rb.tuple(thin_vec![k, v], psp)
            })
            .collect();
        let arr = self.rb.array(es, sp);
        self.rb.call_global(&["std", "collections", "HashMap", "from"], thin_vec![arr], sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_operator_ref(&mut self, e: &Expr, expected: Option<&Type>) -> Option<PExpr> {
        let ExprKind::OperatorRef(op) = &e.kind else { return None };
        if (is_arith(*op) || is_shift(*op) || *op == BinOp::Lt)
            && let Some(TypeKind::Function { params, .. }) = expected.map(|t| self.norm_ty(t).kind)
            && params.iter().any(|p| self.class_of_type(p).is_some()) {
            return Some({
                self.expr_with(&operator_closure(*op, e.span), expected)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn operator_ref_closure(&mut self, e: &Expr, expected: Option<&Type>) -> PExpr {
        let ExprKind::OperatorRef(op) = &e.kind else { unreachable!() };
        self.expr_with(&operator_closure(*op, e.span), expected)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn operator_ref(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let ExprKind::OperatorRef(op) = &e.kind else { unreachable!() };
        // `+` as a function value → `|a, b| a + b` (parameter types from the callee)
        let a = self.rb.expr_ident("__lhs", sp);
        let b = self.rb.expr_ident("__rhs", sp);
        let body = match op {
            // operators lowered as runtime calls or special forms (`&+`, `??`, `...`, `===`)
            // `xs.reduce(0, &+)`: the runtime's overflow function (#317)
            BinOp::WrapAdd | BinOp::WrapSub | BinOp::WrapMul | BinOp::MaskShl | BinOp::MaskShr => {
                self.rb.call_global(&["rustyswift_rt", overflow_fn(*op)], thin_vec![a, b], sp)
            }
            // operators lowered as special forms (`??`, `...`, `===`)
            BinOp::NilCoalesce | BinOp::RangeHalfOpen | BinOp::RangeClosed | BinOp::Identical | BinOp::NotIdentical => {
                self.err_with_note(e.span, "this operator cannot be used as a function value in rustyswift", "wrap it in a closure, e.g. `{ $0 ?? $1 }`");
                return self.rb.err_expr(sp);
            }
            _ => self.rb.binary(bin_op(*op), sp, a, b, sp),
        };
        let params = thin_vec![
            self.rb.param(self.rb.pat_ident("__lhs", false, sp), self.rb.ty_infer(sp), sp),
            self.rb.param(self.rb.pat_ident("__rhs", false, sp), self.rb.ty_infer(sp), sp)
        ];
        self.rb.closure(params, None, body, false, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_closure(&mut self, e: &Expr, expected: Option<&Type>, unboxed: bool, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Closure(c) = &e.kind else { unreachable!() };
        // a closure stored in a function-typed variable, field, element or payload is a
        // `Rc<dyn Fn>`: box it, with its parameter types spelled out
        let boxed = !unboxed && matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { .. }));
        let v = self.closure(c, expected, boxed, sp);
        if !boxed {
            return v;
        }
        // a stored async closure: `ts_shared_async_fn<N>(async move |a| body)`, an `Rc`
        // of a closure returning a boxed future (`ty.rs`)
        if let Some(TypeKind::Function { params, effects, .. }) = expected.map(|t| &t.kind)
            && effects.is_async
        {
            return self.rb.call_global(&["rustyswift_rt", &format!("ts_shared_async_fn{}", params.len())], thin_vec![v], sp);
        }
        // a `@Sendable` one is an `Arc<dyn Fn + SwiftSendable>` (stage 2 of
        // docs/design/proposals/multithreaded-concurrency.md)
        let sendable = matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { effects, .. }) if effects.sendable);
        let reference: &[&str] = if sendable { &["std", "sync", "Arc", "new"] } else { &["std", "rc", "Rc", "new"] };
        let b = self.rb.call_global(reference, thin_vec![v], sp);
        let t = self.ty(expected.expect("function type"), TyPos::Other);
        let c = self.rb.cast(b, t, sp);
        self.rb.paren(c, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn expr_kind_range(&mut self, e: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Range(lo, hi, closed) = &e.kind else { unreachable!() };
        let ends: Vec<&Expr> = lo.iter().chain(hi.iter()).map(|b| &**b).collect();
        let bound = self.range_bound_of(expected);
        let ctx = self.operand_ctx(&ends, bound.as_ref());
        let lo = lo.as_ref().map(|x| self.expr_with(x, ctx.as_ref()));
        let hi = hi.as_ref().map(|x| self.expr_with(x, ctx.as_ref()));
        self.rb.range(lo, hi, *closed, sp)
    }

    // ───────────────────────────────────────────── literal typing

    /// Is `t` `Unicode.Scalar` (or its alias `UnicodeScalar`)?
    fn is_unicode_scalar(&self, t: &Type) -> bool {
        match &self.norm_cow(t).kind {
            TypeKind::Path(segs) => match segs.as_slice() {
                [a] => a.name.name == "UnicodeScalar" && !self.ix.types.contains("UnicodeScalar"),
                [a, b] => a.name.name == "Unicode" && b.name.name == "Scalar" && !self.ix.types.contains("Unicode"),
                _ => false,
            },
            _ => false,
        }
    }

    /// A `Character` literal: `::rustyswift_rt::Character::from_char('x')` for one scalar (a const
    /// fn), `::rustyswift_rt::Character::from("e\u{301}")` for a longer cluster (it traps unless the
    /// text is exactly one extended grapheme cluster).
    pub fn character_value(&mut self, text: &str, span: rustyswift_syntax::Span, sp: rustc_span::Span) -> PExpr {
        let mut cs = text.chars();
        match (cs.next(), cs.next()) {
            (Some(c), None) => {
                let lit = self.rb.char_lit(c, sp);
                self.rb.call_global(&["rustyswift_rt", "Character", "from_char"], thin_vec![lit], sp)
            }
            (None, _) => {
                self.err(span, "cannot convert an empty string literal to `Character`");
                self.rb.err_expr(sp)
            }
            _ => {
                let lit = self.rb.str_lit(text, sp);
                self.rb.call_global(&["rustyswift_rt", "Character", "from"], thin_vec![lit], sp)
            }
        }
    }

    /// The numeric protocol a generic parameter `t` conforms to, if any: `Some(true)` for a
    /// floating-point one (`T: FloatingPoint`), `Some(false)` for another (`T: Numeric`).
    pub(super) fn generic_numeric(&self, t: &Type) -> Option<bool> {
        const FLOAT: [&str; 2] = ["FloatingPoint", "BinaryFloatingPoint"];
        const OTHER: [&str; 7] = ["AdditiveArithmetic", "Numeric", "SignedNumeric", "BinaryInteger", "FixedWidthInteger", "SignedInteger", "UnsignedInteger"];
        let builtin = |p: &&str| self.is_std_protocol(p) && self.generic_conforms(t, p);
        if FLOAT.iter().any(builtin) {
            return Some(true);
        }
        OTHER.iter().any(builtin).then_some(false)
    }

    /// A generic parameter (or `Self`) constrained to one of Swift's integer protocols, which
    /// convert from any integer (`T(exactly:)`, `ts_int_convert`).
    pub(super) fn generic_integer(&self, t: &Type) -> bool {
        const INT: [&str; 4] = ["BinaryInteger", "FixedWidthInteger", "SignedInteger", "UnsignedInteger"];
        INT.iter().any(|p| self.is_std_protocol(p) && self.generic_conforms(t, p))
    }

    /// `U(x)` between integers where `U` or `x`'s type is a generic integer (`numericCast`):
    /// `::rustyswift_rt::ts_int_convert::<U, _>(x)`, which needs no `ConvertFrom` pair. `None`
    /// when the conversion is not one (a concrete pair, an `Int` into a generic `U`, which the
    /// protocol's `ConvertFrom<i64>` covers unless `from_int`, or a non-integer).
    fn generic_int_convert(&mut self, target: &Type, arg: &Expr, from_int: bool, sp: rustc_span::Span) -> Option<PExpr> {
        let is_int = |n: &str| super::tyenv::numeric_rust(n).is_some_and(|r| r.starts_with(['i', 'u']));
        let target_generic = self.generic_integer(target);
        let target_int = target_generic || matches!(&target.kind, TypeKind::Path(s) if s.len() == 1 && is_int(&s[0].name.name));
        if !target_int || is_literalish(arg) {
            return None;
        }
        let src = self.type_of(arg).map(|t| self.norm_ty(&t))?;
        let src_ok = self.generic_integer(&src)
            || (target_generic && matches!(&src.kind, TypeKind::Path(s) if s.len() == 1 && is_int(&s[0].name.name) && (from_int || super::tyenv::numeric_rust(&s[0].name.name) != Some("i64"))));
        if !src_ok {
            return None;
        }
        let v = self.expr(arg);
        let ty = self.ty(target, TyPos::Other);
        let infer = self.rb.ty_infer(sp);
        let mut path = self.rb.global_path(&["rustyswift_rt", "ts_int_convert"], sp);
        path.segments.last_mut().unwrap().args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
            span: sp,
            args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty)), r::AngleBracketedArg::Arg(r::GenericArg::Type(infer))],
        })));
        Some(self.rb.call(self.rb.expr_path(path), thin_vec![v], sp))
    }

    /// A literal of a generic numeric type: `::rustyswift_rt::ts_int_literal::<T>(5)`.
    fn generic_literal(&mut self, f: &str, t: &Type, lit: PExpr, sp: rustc_span::Span) -> PExpr {
        let mut path = self.rb.global_path(&["rustyswift_rt", f], sp);
        let ty = self.ty(t, TyPos::Other);
        if let Some(seg) = path.segments.last_mut() {
            seg.args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: sp, args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty))] })));
        }
        self.rb.call(self.rb.expr_path(path), thin_vec![lit], sp)
    }

    /// An integer literal against its expected type:
    /// - a numeric type → that type's suffix (`Double`/`Float` → a float literal);
    /// - `Infer` (rustc knows the context, we don't) or a non-numeric type → unsuffixed;
    /// - no context → `i64` (Swift's `Int`; rustc would fall back to `i32`).
    fn int_lit(&mut self, text: &str, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let Some(t) = expected else {
            return self.rb.int(text, Some("i64"), sp);
        };
        // `T: Numeric`: Swift's `ExpressibleByIntegerLiteral`
        if self.generic_numeric(t).is_some() {
            let lit = self.rb.int(text, Some("i128"), sp);
            return self.generic_literal("ts_int_literal", t, lit, sp);
        }
        match self.numeric_of(t) {
            Some(f @ ("f64" | "f32")) => {
                let v = parse_int_literal(text).map_or_else(|| text.to_string(), |v| v.to_string());
                self.rb.float(&format!("{v}.0"), Some(f), sp)
            }
            Some(i) => self.rb.int(text, Some(i), sp),
            // a generic parameter (`Box<T>(41)`): Swift's default literal type, `Int`
            None if matches!(&t.kind, TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && !self.ix.types.contains(&segs[0].name.name) && builtin_type(&segs[0].name.name).is_none()) => {
                self.rb.int(text, Some("i64"), sp)
            }
            None => self.rb.int(text, None, sp),
        }
    }

    /// The expected type shared by sibling operands (binary operators, range bounds, `min`/`max`
    /// arguments): the first non-literal operand whose type is known, else `outer` when it
    /// is numeric. A literal-only group is `Int` (`Double` with a float literal in it, so
    /// `2.5 * 2` works). If some operand's type is unknown to us, `Infer`: rustc unifies the
    /// literal with it.
    /// The bound type of an expected `Range<T>` / `ClosedRange<T>`: `Double.random(in: 0..<1)`
    /// gives the literal ends their type.
    fn range_bound_of(&self, expected: Option<&Type>) -> Option<Type> {
        expected.and_then(|t| match &self.norm_cow(t).kind {
            TypeKind::Path(segs) if segs.len() == 1 && matches!(segs[0].name.name.as_str(), "Range" | "ClosedRange") && segs[0].generic_args.len() == 1 => {
                Some(segs[0].generic_args[0].clone())
            }
            _ => None,
        })
    }

    pub fn operand_ctx(&self, ops: &[&Expr], outer: Option<&Type>) -> Option<Type> {
        if let Some(t) = ops.iter().filter(|e| !is_literalish(e)).find_map(|e| self.type_of(e)) {
            return Some(t);
        }
        if let Some(t) = outer.filter(|t| is_infer(Some(t)) || self.numeric_of(t).is_some()) {
            return Some(t.clone());
        }
        if ops.iter().all(|e| is_literalish(e)) {
            return ops.iter().any(|e| has_float_literal(e)).then(|| crate::index::named_type("Double"));
        }
        Some(infer_ty())
    }

    /// The enum a `.case` is resolved against, from the expected type. `.none`/`.some` against
    /// an Optional are always `Optional`'s, even when a crate enum has a case of that name.
    /// The `OptionSet` struct `expected` names, if any (#153).
    pub fn option_set_type(&self, expected: Option<&Type>) -> Option<String> {
        let t = self.norm_cow(expected?);
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let name = if seg.name.name == "Self" { self.self_type_name()? } else { seg.name.name.clone() };
        self.ix.conformances.get(&name).is_some_and(|c| c.iter().any(|p| p == "OptionSet")).then_some(name)
    }

    /// `.read` / `.make(…)` against a struct or class type: its static property or method, as
    /// Swift resolves implicit members on any type, not only on enums (#153).
    fn implicit_static(&mut self, expected: Option<&Type>, name: &Ident, args: Option<&[Arg]>, span: rustyswift_syntax::Span) -> Option<Box<r::Expr>> {
        let owner = self.expect_enum(expected, &name.name)?;
        let owner = if owner == "Self" { self.self_type_name()? } else { owner };
        // (an enum's own case is its case; a `static let`/`static func` of an enum is a member:
        // `let m: Mode = .normal`)
        if self.ix.enums.get(&owner).is_some_and(|cs| cs.iter().any(|(c, _)| *c == name.name)) {
            return None;
        }
        let kind = self.ix.type_members.get(&owner)?.get(&name.name)?;
        let ok = match args {
            None => matches!(kind, crate::index::MemberKind::StaticVar),
            Some(_) => matches!(kind, crate::index::MemberKind::StaticMethod),
        };
        if !ok {
            return None;
        }
        let base = Expr { kind: ExprKind::Ident(Ident { name: owner, span: name.span }, vec![]), span: name.span };
        let member = Expr { kind: ExprKind::Member(Box::new(base), name.clone()), span };
        Some(match args {
            None => self.expr(&member),
            Some(a) => {
                let call = Expr { kind: ExprKind::Call(Box::new(member), a.to_vec()), span };
                self.expr_with(&call, expected)
            }
        })
    }

    pub fn expect_enum(&self, expected: Option<&Type>, case: &str) -> Option<String> {
        let t = self.norm_cow(expected?);
        // a stream's `YieldResult`, `Termination`, `BufferingPolicy` (`stream.rs`)
        if let Some((part, throwing, _)) = self.stream_part(&t) {
            use super::stream::{POLICY, StreamPart, TERMINATION, THROWING_TERMINATION, YIELD_RESULT};
            return match part {
                StreamPart::YieldResult => Some(YIELD_RESULT.into()),
                StreamPart::Termination => Some(if throwing { THROWING_TERMINATION } else { TERMINATION }.into()),
                StreamPart::Policy => Some(POLICY.into()),
                _ => None,
            };
        }
        match &t.kind {
            TypeKind::Optional(_) if matches!(case, "none" | "some") => Some("Optional".into()),
            TypeKind::Optional(inner) => self.expect_enum(Some(inner), case),
            TypeKind::Path(segs) if segs.len() == 1 => Some(segs[0].name.name.clone()),
            _ => None,
        }
    }

    // ───────────────────────────────────────────── names, members, places

    /// Swift's implicit `self`: an unqualified name that is not a local but is a member
    /// of the enclosing type.
    /// `serde_json.to_string`, `std.cmp.max`: an expression that is a path into a crate (one passed
    /// with `--extern`, or `std`, `core`, `alloc`) whose first name is not shadowed by a local, a
    /// member or a declaration of the module.
    pub fn crate_path(&self, e: &Expr) -> Option<Vec<Ident>> {
        match &e.kind {
            ExprKind::Ident(id, g) if g.is_empty() => {
                let n = id.name.as_str();
                let is_crate = matches!(n, "std" | "core" | "alloc") || self.is_extern_crate(n);
                let shadowed = self.fns.iter().any(|f| f.locals.contains(n) || f.deref_names.contains(n))
                    || self.ix.types.contains(n)
                    || self.ix.funcs_by_base.contains_key(n)
                    || self.globals.contains_key(n)
                    || self.global_cells.contains_key(n)
                    || self.implicit_member(n).is_some();
                // `fs.read_to_string(p)` after `import std.fs`: the module by its full path (#427)
                if !is_crate
                    && !shadowed
                    && let Some(full) = self.ix.imported_modules.get(n)
                {
                    return Some(full.iter().map(|s| Ident { name: s.clone(), span: id.span }).collect());
                }
                (is_crate && !shadowed).then(|| vec![id.clone()])
            }
            ExprKind::Member(b, n) => {
                let mut p = self.crate_path(b)?;
                p.push(n.clone());
                Some(p)
            }
            _ => None,
        }
    }

    /// `std.collections.BTreeMap<String, Int>`, `mpsc.channel<Int>`: the crate path with the
    /// generic arguments on its last name (a turbofish), and whether that name is a type's
    /// (capitalized); `None`, with an error, for a base that is not a path into a crate (#442).
    fn specialized_crate_path(&mut self, e: &Expr, sp: rustc_span::Span) -> Option<(r::Path, bool)> {
        let ExprKind::Specialize(b, gargs) = &e.kind else { return None };
        let Some(path) = self.crate_path(b).filter(|p| p.len() >= 2) else {
            self.err(e.span, "generic arguments after a dotted name are supported on a Rust path (`std.collections.BTreeMap<String, Int>`); import the type, or annotate the variable's type");
            return None;
        };
        let args: ThinVec<_> = gargs.iter().map(|t| self.ty(t, TyPos::Other)).collect();
        let mut segments = ThinVec::with_capacity(path.len() + 1);
        segments.push(r::PathSegment::path_root(sp.shrink_to_lo()));
        let last = path.len() - 1;
        for (i, id) in path.iter().enumerate() {
            let isp = self.sp(id.span);
            segments.push(self.rb.segment(&id.name, isp, (i == last).then(|| args.clone())));
        }
        let is_type = path[last].name.chars().next().is_some_and(|c| c.is_uppercase());
        Some((self.rb.path_from_segments(segments, sp), is_type))
    }

    /// `x.pointee`, Swift's name for the value a pointer refers to, on a value that is not of a
    /// type of the program or a generic one (checked only when the program declares a
    /// `pointee`): Rust's `*x`, through `Deref`/`DerefMut` (#441).
    pub fn is_deref_pointee(&self, base: &Expr, name: &Ident) -> bool {
        name.name == "pointee"
            && self.type_ref_of(base).is_none()
            && self.crate_path(base).is_none()
            && (!self.ix.type_members.values().any(|m| m.contains_key("pointee"))
                || match self.type_of(base).map(|t| self.recv_of(&t)) {
                    // a type of the program, a generic parameter or an existential
                    Some(Recv::Crate(_) | Recv::Unknown) => false,
                    Some(Recv::Builtin(_)) | None => true,
                })
    }

    /// `::serde_json::to_string`
    fn crate_path_expr(&self, path: &[Ident], sp: rustc_span::Span) -> PExpr {
        let mut segments = ThinVec::with_capacity(path.len() + 1);
        segments.push(r::PathSegment::path_root(sp.shrink_to_lo()));
        segments.extend(path.iter().map(|id| r::PathSegment::from_ident(self.rb.ident(&id.name, self.sp(id.span)))));
        self.rb.expr_path(self.rb.path_from_segments(segments, sp))
    }

    /// The arguments of a call to a Rust function of another crate. Rust has no argument labels;
    /// a string literal is a `&str` (`serde_json.from_str("{}")`), as the function most likely
    /// takes one.
    pub fn crate_fn_args(&mut self, args: &[Arg], escaping: bool, fname: &str) -> ThinVec<PExpr> {
        let mut out = ThinVec::new();
        for a in args {
            if let Some(l) = &a.label {
                self.err(l.span, format!("functions of Rust crates take no argument labels; remove `{}:`", l.name));
            }
            if let Some(text) = self.str_literal_text(&a.value) {
                out.push(self.rb.str_lit(&text, self.sp(a.value.span)));
            } else if is_int_literal(&a.value) && STD_INT_PARAM_FNS.contains(&fname) {
                // `sync_channel(4)`, `std.process.exit(0)`: a std function whose integer
                // parameter is not `Int`; rustc gives the literal that type (`usize`, `i32`, #440)
                out.push(self.expr_with(&a.value, Some(&infer_ty())));
            } else if escaping && matches!(a.value.kind, ExprKind::Closure(_)) {
                self.closure_escaping = true;
                let v = self.expr(&a.value);
                self.closure_escaping = false;
                out.push(v);
            } else if self.borrow_args.contains(&a.value.span) {
                // rustc said this value must be a borrow (`std.path.Path.new(name)`,
                // `serde_json.to_string(point)`, a second lowering, `main.rs`); `name.clone()`
                // from implicit copies needs no copy (#427)
                let v = self.expr(&a.value);
                let v = match &v.kind {
                    r::ExprKind::MethodCall(m) if m.seg.ident.name.as_str() == "clone" && m.args.is_empty() => m.receiver.clone(),
                    _ => v,
                };
                let v = self.lend_arg(a.value.span, v);
                out.push(v);
            } else {
                // a value for rustc to confirm as a borrow: a `String` as a `&str`, `&String` or
                // `&S: AsRef<…>`, any other value as a `&T` (#427)
                if a.label.is_none()
                    && !matches!(a.value.kind, ExprKind::Ownership(..) | ExprKind::InOut(_) | ExprKind::Closure(_))
                {
                    self.borrow_candidates.insert(a.value.span);
                }
                out.push(self.expr(&a.value));
            }
        }
        out
    }

    /// `implicit_member` for a written name: one with a module qualifier (`Swift.min`) is not a
    /// member (#265)
    pub fn implicit_member_of(&self, id: &Ident) -> Option<crate::index::MemberKind> {
        if self.qualified.contains(&id.span.lo) {
            return None;
        }
        self.implicit_member(&id.name)
    }

    pub fn implicit_member(&self, name: &str) -> Option<crate::index::MemberKind> {
        let f = self.fns.last()?;
        if f.locals.contains(name) || f.deref_names.contains(name) {
            return None;
        }
        let ty = self.self_types.last()?;
        use crate::index::MemberKind as K;
        // members of the type, or of a protocol it (or the extended protocol) inherits (#70)
        let found = self.ix.owners_for(ty).iter().find_map(|o| self.ix.type_members.get(o).and_then(|m| m.get(name)).copied());
        // a static member a class inherits: `n += 1` in a subclass's static method is
        // `Base.n += 1` (`implicit_base`), the superclass's own storage
        let found = found.or_else(|| {
            self.ix
                .hierarchy
                .ancestors(ty)
                .into_iter()
                .find_map(|a| self.ix.type_members.get(&a).and_then(|m| m.get(name)).copied())
                .filter(|k| matches!(k, K::StaticVar | K::StaticMethod))
        });
        let Some(kind) = found else {
            // in an extension of a standard type (`extension String { … uppercased() … }`), a
            // name that is nothing else is one of the type's own members (#43)
            let foreign = !self.ix.types.contains(ty) && !self.ix.protocols.contains_key(ty);
            // so is one of the standard protocol algorithms in the program's own sequence or
            // collection type (`map { … }` in `struct Countdown: Sequence`, #359)
            let std_seq = self.ix.conformances.get(ty).is_some_and(|ps| {
                ps.iter().any(|p| (p == "Sequence" || super::is_collection_protocol(p)) && !self.ix.protocols.contains_key(p))
            });
            // (`std`, `core` and `alloc` are the crates: `std.intrinsics.ctpop(self)`; so is the
            // runtime, in the standard library: `rustyswift_rt.errors.ts_try_stopped()`)
            let unresolved = !self.ix.funcs_by_base.contains_key(name)
                && !matches!(name, "std" | "core" | "alloc")
                && (name != "rustyswift_rt" || self.with_core)
                && !self.ix.types.contains(name)
                && !self.is_generic_name(name)
                && !name.starts_with(|c: char| c.is_uppercase())
                && !SWIFT_FREE_FUNCTIONS.contains(&name)
                && !self.globals.contains_key(name)
                && !self.global_cells.contains_key(name);
            return ((foreign || std_seq) && unresolved && !f.is_static).then_some(K::Computed);
        };
        match kind {
            K::Field | K::Computed | K::Method if f.is_static => None,
            k => Some(k),
        }
    }

    /// A bare `name` in a `static func` that names an instance member of the type (and nothing
    /// else in scope): Swift's "instance member 'x' cannot be used on type 'T'" (#327).
    fn instance_in_static(&mut self, id: &Ident) -> bool {
        let name = id.name.as_str();
        let Some(f) = self.fns.last() else { return false };
        if !f.is_static || f.locals.contains(name) || f.deref_names.contains(name) || self.qualified.contains(&id.span.lo) {
            return false;
        }
        let Some(ty) = self.self_types.last().cloned() else { return false };
        use crate::index::MemberKind as K;
        let found = self.ix.owners_for(&ty).iter().find_map(|o| self.ix.type_members.get(o).and_then(|m| m.get(name)).copied());
        if !matches!(found, Some(K::Field | K::Computed | K::Method))
            || self.ix.funcs_by_base.contains_key(name)
            || self.globals.contains_key(name)
            || self.global_cells.contains_key(name)
            || self.fns.iter().any(|f| f.local_fn_rets.contains_key(name))
        {
            return false;
        }
        self.err(id.span, format!("instance member '{name}' cannot be used on type '{ty}'"));
        true
    }

    fn implicit_base(&self, kind: crate::index::MemberKind, name: &str, span: rustyswift_syntax::Span) -> Expr {
        use crate::index::MemberKind as K;
        let k = match kind {
            // a static member inherited from a superclass: `Base.make()`
            K::StaticMethod | K::StaticVar
                if let Some(c) = self.self_types.last()
                    && !(self.meta_self.is_some() && self.static_cell(c, name).is_none() && self.ix.hierarchy.ancestors(c).iter().all(|a| self.static_cell(a, name).is_none()))
                    && !self.ix.type_members.get(c).is_some_and(|m| m.contains_key(name))
                    && let Some(a) = self.ix.hierarchy.ancestors(c).into_iter().find(|a| self.ix.type_members.get(a).is_some_and(|m| m.contains_key(name))) =>
            {
                ExprKind::Ident(Ident { name: a, span: span.shrink_to_lo() }, vec![])
            }
            K::StaticMethod | K::StaticVar => ExprKind::SelfType,
            _ => ExprKind::SelfValue,
        };
        Expr { kind: k, span: span.shrink_to_lo() }
    }

    fn ident_expr(&mut self, id: &Ident, gargs: &[Type], sp: rustc_span::Span) -> PExpr {
        if gargs.is_empty()
            && let Some(names) = self.fns.iter().rev().find_map(|f| f.nested_outer_generics.get(&id.name)).cloned()
            && self.fns.last().is_none_or(|f| !f.vars.contains_key(&id.name))
        {
            let gargs: Vec<Type> = names.iter().map(|n| crate::index::named_type(n)).collect();
            return self.ident_expr(id, &gargs, sp);
        }
        if gargs.is_empty()
            && let Some(v) = self.async_let_use(id, sp)
        {
            return v;
        }
        let name = id.name.as_str();
        // `Lib.name`: the library's global, whatever local or member shares its name
        if gargs.is_empty() && self.qualified_extern_cell(id) {
            let m = self.cell_member(id);
            return self.expr(&m);
        }
        // a class init's parameter moved into a property: read the property
        if gargs.is_empty()
            && let Some(p) = self.fns.last().and_then(|f| f.init_moved.get(name)).cloned()
        {
            let m = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: id.span.shrink_to_lo() }), Ident { name: p, span: id.span }), span: id.span };
            return self.expr(&m);
        }
        // a lifted function's argument for a box: a new reference to it (`lifted.rs`)
        if let Some(n) = name.strip_prefix(super::boxes::BOX_RC_PREFIX) {
            let r = self.rb.addr_of(false, self.rb.expr_ident(n, sp), sp);
            return self.rb.call_global(&["std", "rc", "Rc", "clone"], thin_vec![r], sp);
        }
        // a variable an escaping closure shares: a read of its box (`boxes.rs`)
        if gargs.is_empty() && self.boxed_var(name).is_some() {
            let m = self.box_member(id);
            return self.expr(&m);
        }
        // `[weak x]` / `[unowned x]` captures read through the reference
        if gargs.is_empty() && self.fns.last().is_some_and(|f| f.ref_captures.contains_key(name)) {
            let v = self.rb.expr_ident(name, sp);
            return self.rb.method(v, "get", sp, ThinVec::new(), sp);
        }
        if gargs.is_empty()
            && let Some(k) = self.implicit_member(name)
        {
            let base = self.implicit_base(k, &id.name, id.span);
            return self.member(&base, id, sp);
        }
        if gargs.is_empty() && self.instance_in_static(id) {
            return self.rb.expr_ident(name, sp);
        }
        if gargs.is_empty() && self.fns.last().is_some_and(|f| f.deref_names.contains(name)) {
            let i = self.rb.expr_ident(name, sp);
            let d = self.rb.deref(i, sp);
            return self.rb.paren(d, sp);
        }
        // a global cell (#220): a class-property read of `__tsG.x`
        if gargs.is_empty() && self.global_cell(name).is_some() {
            let m = self.cell_member(id);
            return self.expr(&m);
        }
        if gargs.is_empty() && self.is_global(name) {
            return self.global_use(name, sp);
        }
        if let Some(t) = self.type_ref_of_ident(id, gargs) {
            return self.type_ref_expr(&t, sp);
        }
        // a program's function named like a std trait's method, as a value: `ts_clone`
        // (`index::RESERVED_METHOD_NAMES`)
        let mangled = crate::index::mangle(name, &[]);
        let name = if mangled != name && self.var_type(name).is_none() && self.ix.candidates(name, false).iter().any(|f| f.owner.is_empty() && f.mangled == mangled) {
            mangled.as_str()
        } else {
            name
        };
        let args: ThinVec<_> = gargs.iter().map(|t| self.ty(t, TyPos::Other)).collect();
        let seg = self.rb.segment(name, self.sp(id.span), Some(args));
        self.rb.expr_path(self.rb.path_from_segments(thin_vec![seg], sp))
    }

    /// Path expression for a type used as a value (`Int` → `i64`), e.g. as a static-call base.
    fn type_ref_path(&mut self, t: &TypeRef, sp: rustc_span::Span) -> r::Path {
        match t {
            TypeRef::SelfType => self.rb.path(&["Self"], sp),
            TypeRef::Named(n, args) | TypeRef::Builtin(n, args) => {
                let seg = PathSegment { name: Ident { name: n.clone(), span: rustyswift_syntax::Span::DUMMY }, generic_args: args.clone() };
                let mut p = self.type_path(&[seg], sp);
                // in expression position generic args need turbofish – rustc_ast stores them the same way
                for s in p.segments.iter_mut() {
                    s.ident.span = sp;
                }
                p
            }
        }
    }

    fn type_ref_expr(&mut self, t: &TypeRef, sp: rustc_span::Span) -> PExpr {
        let p = self.type_ref_path(t, sp);
        self.rb.expr_path(p)
    }

    /// Is this identifier a type name in expression position?
    pub fn type_ref_of_ident(&self, id: &Ident, gargs: &[Type]) -> Option<TypeRef> {
        let n = &id.name;
        if self.fns.last().is_some_and(|f| f.deref_names.contains(n)) {
            return None;
        }
        // Swift `ContiguousArray` is an Array here (`Vec`, contiguous either way)
        if n == "ContiguousArray" && !self.ix.types.contains(n) {
            return Some(TypeRef::Builtin("Array".into(), gargs.to_vec()));
        }
        if builtin_type(n).is_some() && !self.ix.types.contains(n) {
            return Some(TypeRef::Builtin(n.clone(), gargs.to_vec()));
        }
        if self.ix.types.contains(n) || self.is_generic_name(n) || n.chars().next().is_some_and(|c| c.is_uppercase()) {
            return Some(TypeRef::Named(n.clone(), gargs.to_vec()));
        }
        None
    }

    pub fn type_ref_of(&self, e: &Expr) -> Option<TypeRef> {
        match &e.kind {
            ExprKind::Ident(id, gargs) => self.type_ref_of_ident(id, gargs),
            ExprKind::SelfType => Some(TypeRef::SelfType),
            // `String.UnicodeScalarView`: the scalars, as an Array (as the runtime's
            // `unicodeScalars` is)
            ExprKind::Member(b, n)
                if n.name == "UnicodeScalarView"
                    && let ExprKind::Ident(id, g) = &b.kind
                    && matches!(id.name.as_str(), "String" | "Substring")
                    && g.is_empty()
                    && !self.ix.types.contains(&id.name) =>
            {
                Some(TypeRef::Builtin("Array".into(), vec![crate::index::named_type("UnicodeScalar")]))
            }
            // nested standard types: `Unicode.Scalar` is `UnicodeScalar` (`char`), `Unicode.UTF8`
            // is the runtime's `UTF8` codec
            ExprKind::Member(b, n)
                if let ExprKind::Ident(id, g) = &b.kind
                    && id.name == "Unicode"
                    && g.is_empty()
                    && !self.ix.types.contains("Unicode")
                    && !self.fns.last().is_some_and(|f| f.locals.contains("Unicode")) =>
            {
                match n.name.as_str() {
                    "Scalar" => Some(TypeRef::Builtin("UnicodeScalar".into(), vec![])),
                    "UTF8" | "UTF16" | "UTF32" => Some(TypeRef::Named(n.name.clone(), vec![])),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub fn type_ref_name(&self, t: &TypeRef) -> String {
        match t {
            TypeRef::Named(n, _) | TypeRef::Builtin(n, _) => n.clone(),
            TypeRef::SelfType => self.self_type_name().unwrap_or_else(|| "Self".into()),
        }
    }

    fn member(&mut self, base: &Expr, name: &Ident, sp: rustc_span::Span) -> PExpr {
        if let Some(v) = self.member_hooks_early(base, name, sp) {
            return v;
        }
        let nsp = self.sp(name.span);
        if let Some(v) = self.member_hooks_late(base, name, sp, nsp) {
            return v;
        }
        let is_field = self.is_field_access(base, &name.name);
        // `ring.count`, `ring.first`: a collection protocol's property on the program's own
        // collection type (#330)
        if !is_field
            && let Some(tr) = self.opaque_collection_trait(base, rename_method(&name.name)).or_else(|| {
                let Some(Recv::Crate(owner)) = self.type_of(base).map(|t| self.recv_of(&t)) else { return None };
                if !self.ix.methods_on(&owner, &name.name).is_empty() || self.ix.member_types.get(&owner).is_some_and(|m| m.contains_key(&name.name)) {
                    return None;
                }
                super::user_collection_trait(self.ix, &owner, rename_method(&name.name))
            })
        {
            let b = self.place(base, false);
            let r = self.rb.addr_of(false, b, sp);
            return self.rb.call_global(&["rustyswift_rt", tr, rename_method(&name.name)], thin_vec![r], sp);
        }
        // `object.lazy` of a class's object that is a sequence: `ClassSeq(Rc::clone(&object)).lazy()` (#359)
        if !is_field && name.name == "lazy" && self.class_sequence_kind(base) == Some("ClassSeq") {
            let b = self.place(base, false);
            let r_ = self.rb.addr_of(false, b, sp);
            let rc = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r_], sp);
            let w = self.rb.call_global(&["rustyswift_rt", "ClassSeq"], thin_vec![rc], sp);
            return self.rb.method(w, "lazy", nsp, ThinVec::new(), sp);
        }
        // `s.underestimatedCount` of a generic `S: Sequence`, or in an `extension Sequence`: the
        // standard library's property, through the view's receiver kind, `SeqRef(&s)` or
        // `ViewRef(&*self)` (as the algorithms are called, #470)
        if !is_field && name.name == "underestimatedCount" && !self.ix.computed.contains(&name.name) {
            let wrapper = if matches!(base.kind, ExprKind::SelfValue) {
                (self.sequence_self && !self.core_sequence_self).then_some("ViewRef")
            } else {
                (self.is_generic_sequence_value(base) && self.known_collection(base) == Some(false) && self.is_generic_value(base)).then_some("SeqRef")
            };
            if let Some(w) = wrapper {
                let b = self.recv_value(base);
                let r_ = self.rb.addr_of(false, b, sp);
                let v = self.rb.call_global(&["rustyswift_rt", w], thin_vec![r_], sp);
                return self.rb.method(v, &name.name, nsp, ThinVec::new(), sp);
            }
        }
        let b = self.recv_value(base);
        if is_field {
            self.rb.field(b, &name.name, nsp, sp)
        } else {
            // computed property / zero-argument accessor (`n.abs` of an `extension Int`, #347)
            let own = matches!(self.type_of(base).map(|t| self.recv_of(&t)), Some(Recv::Crate(_)));
            let renamed = self.receiver_slot(base, &name.name).or_else(|| if own { None } else { self.foreign_ext_member(&name.name) });
            // (a computed property named like a std trait's method: `ts_hash`, as declared)
            let program = own
                || (self.ix.computed.contains(&name.name)
                    && match self.type_of(base).map(|t| self.recv_of(&t)) {
                        // (an extension's computed property of a standard type)
                        Some(Recv::Builtin(n)) => self.ix.computed_on.contains(&(n, name.name.clone())),
                        _ => true,
                    });
            let reserved = program.then(|| crate::index::mangle(&name.name, &[])).filter(|m| *m != name.name);
            // (`sub.shout` of an `extension Substring` beside an `extension StringProtocol`)
            let renamed = renamed.or_else(|| self.text_ext_member(base, &name.name, &crate::index::mangle(&name.name, &[])));
            let mname = renamed.as_deref().or(reserved.as_deref()).unwrap_or(rename_method(&name.name));
            self.rb.method(b, mname, nsp, ThinVec::new(), sp)
        }
    }

    /// Split out of `member` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn member_hooks_early(&mut self, base: &Expr, name: &Ident, sp: rustc_span::Span) -> Option<PExpr> {
        if let Some(v) = self.task_member(base, name, sp) {
            return Some(v);
        }
        // a computed type property (or `.self`) of a class with a metatype (`meta.rs`)
        if let Some(v) = self.meta_type_read(base, name, sp) {
            return Some(v);
        }
        // `node.description` on a class hierarchy: the class trait's member, by its path, since
        // the runtime's `SwiftDescription::description` applies to the object too
        // (not `super.description`: that is the superclass's own body, `hier.rs`)
        if matches!(name.name.as_str(), "description" | "debugDescription")
            && !self.super_call
            && let Some(c) = self.class_of_expr(base)
            && self.ix.types.contains(&c)
            && let Some(root) = std::iter::once(c.clone())
                .chain(self.ix.hierarchy.ancestors(&c))
                .filter(|k| self.is_dispatch_class(k) && self.ix.type_members.get(k).is_some_and(|m| m.contains_key(&name.name)))
                .last()
        {
            let v = if is_place_like(base) { self.place(base, false) } else { self.expr(base) };
            let d = self.rb.deref(v, sp);
            let r_ = self.rb.addr_of(false, d, sp);
            let p = self.rb.path(&[&format!("{root}__Class"), &name.name], sp);
            return Some(self.rb.call(self.rb.expr_path(p), thin_vec![r_], sp));
        }
        // `s.utf8.count`: counted in place, without building the view's array
        if name.name == "count"
            && let ExprKind::Member(text, view) = &base.kind
            && matches!(view.name.as_str(), "utf8" | "utf16" | "unicodeScalars")
            && self.type_of(text).is_some_and(|t| self.is_type_named(&t, "String"))
        {
            let t = if is_place_like(text) { self.place(text, false) } else { self.expr(text) };
            return Some(self.rb.method(t, &format!("ts_{}_count", view.name), self.sp(name.span), ThinVec::new(), sp));
        }
        // `r.isEmpty` on a `Range`/`ClosedRange`: a comparison of the bounds, so a generic
        // `Bound: Comparable` (`extension Range where Bound: Comparable`) needs no iteration
        if name.name == "isEmpty"
            && let Some(TypeKind::Path(segs)) = self.type_of(base).map(|t| self.norm_ty(&t).kind)
            && let [seg] = segs.as_slice()
            && matches!(seg.name.name.as_str(), "Range" | "ClosedRange")
        {
            let r_ = if is_place_like(base) { self.place(base, false) } else { self.expr(base) };
            let r_ = self.rb.addr_of(false, r_, sp);
            return Some(self.rb.call_global(&["rustyswift_rt", "ts_range_is_empty"], thin_vec![r_], sp));
        }
        None
    }

    /// Split out of `member` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn member_hooks_late(&mut self, base: &Expr, name: &Ident, sp: rustc_span::Span, nsp: rustc_span::Span) -> Option<PExpr> {
        // `std.collections.BTreeMap<String, Int>.new` (#442)
        if matches!(base.kind, ExprKind::Specialize(..)) {
            let Some((mut p, _)) = self.specialized_crate_path(base, self.sp(base.span)) else {
                return Some(self.rb.err_expr(sp));
            };
            p.segments.push(r::PathSegment::from_ident(self.rb.ident(&name.name, nsp)));
            return Some(self.rb.expr_path(p));
        }
        // `guard.pointee`: the value behind a `Deref` value, read in place (#441)
        if self.is_deref_pointee(base, name) {
            let b = if is_place_like(base) { self.place(base, false) } else { self.expr(base) };
            let d = self.rb.deref(b, sp);
            return Some(self.rb.paren(d, sp));
        }
        // `std.f64.consts.PI`, `serde_json.Value.Null`: an item of a crate, by its path
        if let Some(mut path) = self.crate_path(base) {
            path.push(name.clone());
            return Some(self.crate_path_expr(&path, sp));
        }
        // `[Int].self`, `[String: Int].self`: a metatype value
        if name.name == "self"
            && matches!(base.kind, ExprKind::Array(_) | ExprKind::Dictionary(_))
            && let Some(t) = type_of_type_expr(base)
        {
            let ty = self.ty(&t, TyPos::Other);
            let mut path = self.rb.global_path(&["rustyswift_rt", "ts_metatype"], sp);
            path.segments.last_mut().unwrap().args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: sp, args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty))] })));
            return Some(self.rb.call(self.rb.expr_path(path), ThinVec::new(), sp));
        }
        // `Int?.none`, `Optional<Int>.none`: `Option::<i64>::None`
        if name.name == "none"
            && let Some(t) = optional_type_expr(self.ix, base)
        {
            let ty = self.ty(&t, TyPos::Other);
            let mut path = self.rb.global_path(&["std", "option", "Option", "None"], sp);
            let n = path.segments.len();
            path.segments[n - 2].args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: sp, args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty))] })));
            return Some(self.rb.expr_path(path));
        }
        // `T.Stride.zero`: the zero of an associated type of a generic parameter,
        // `<T::Stride as ::rustyswift_rt::AdditiveArithmetic>::zero()`
        if name.name == "zero"
            && let ExprKind::Member(b, a) = &base.kind
            && let ExprKind::Ident(t, g) = &b.kind
            && g.is_empty()
            && self.is_generic_assoc(&t.name, &a.name)
        {
            let seg = |n: &Ident| PathSegment { name: n.clone(), generic_args: vec![] };
            let at = Type { kind: TypeKind::Path(vec![seg(t), seg(a)]), span: base.span };
            let ty = self.ty(&at, super::ty::TyPos::Other);
            let tr = self.rb.global_path(&["rustyswift_rt", "AdditiveArithmetic"], sp);
            let f = self.rb.expr_qpath(ty, tr, "zero", sp);
            return Some(self.rb.call(f, ThinVec::new(), sp));
        }
        // `Value.zero` of an associated type a protocol extension constrains
        // (`extension Store where Value: AdditiveArithmetic`): `<Self::Value as …>::zero()`
        if name.name == "zero"
            && let ExprKind::Ident(t, g) = &base.kind
            && g.is_empty()
            && !self.is_generic_name(&t.name)
            && self.assoc_bounds.iter().any(|(a, _)| *a == t.name)
            && self.var_type(&t.name).is_none()
        {
            let ty = self.ty(&crate::index::named_type(&t.name), super::ty::TyPos::Other);
            let tr = self.rb.global_path(&["rustyswift_rt", "AdditiveArithmetic"], sp);
            let f = self.rb.expr_qpath(ty, tr, "zero", sp);
            return Some(self.rb.call(f, ThinVec::new(), sp));
        }
        // static member / enum case on a type
        if let Some(t) = self.type_ref_of(base) {
            // a `static var`: a global cell (#241)
            if let Some(field) = self.static_cell(&self.type_ref_name(&t), &name.name) {
                let m = self.cell_member(&Ident { name: field.clone(), span: name.span });
                let v = self.expr(&m);
                // a task-local: the running task's binding, else the cell's value (`task_local.rs`)
                return Some(if self.task_locals.contains_key(&field) { self.task_local_read(&field, v, sp) } else { v });
            }
            // `Trace.$id` other than in `Trace.$id.withValue(…)`
            if name.name.starts_with('$')
                && let Some(v) = self.task_local_projection_value(&Expr { kind: ExprKind::Member(Box::new(base.clone()), name.clone()), span: name.span }, sp)
            {
                return Some(v);
            }
            // `UTF8.self`: a metatype argument is the type's (unit) value; the runtime's codecs
            // (`UTF8`, `UTF16`, `UTF32`) are unit structs
            if name.name == "self" {
                // the runtime's codecs are unit values (`String(decoding: b, as: UTF8.self)`)
                if matches!(&t, TypeRef::Builtin(n, _) | TypeRef::Named(n, _) if matches!(n.as_str(), "UTF8" | "UTF16" | "UTF32") && !self.ix.types.contains(n)) {
                    return Some(self.type_ref_expr(&t, sp));
                }
                // `Self.self` in a protocol extension: `Self` is not known to be printable
                if matches!(t, TypeRef::SelfType) && self.self_type_name().is_some_and(|n| self.ix.protocols.contains_key(&n)) {
                    let ty = self.rb.ty_name("Self", sp);
                    let mut path = self.rb.global_path(&["rustyswift_rt", "ts_erased_metatype"], sp);
                    path.segments.last_mut().unwrap().args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: sp, args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty))] })));
                    return Some(self.rb.call(self.rb.expr_path(path), ThinVec::new(), sp));
                }
                // `Int.self`, `T.self`: a metatype value, `Metatype::<T>::new()`
                let tp = self.type_ref_path(&t, sp);
                let ty = self.rb.ty_path(tp);
                let mut path = self.rb.global_path(&["rustyswift_rt", "ts_metatype"], sp);
                path.segments.last_mut().unwrap().args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs { span: sp, args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty))] })));
                return Some(self.rb.call(self.rb.expr_path(path), ThinVec::new(), sp));
            }
            let tname = self.type_ref_name(&t);
            if self.ix.enums.contains_key(&tname) && self.ix.case_in(&tname, &name.name).is_some() {
                let ga = match &t { TypeRef::Named(_, g) => g.clone(), _ => vec![] };
                let segs = vec![PathSegment { name: Ident { name: tname.clone(), span: base.span }, generic_args: ga }];
                return Some(self.enum_case_value(Some(&segs), name, None, None, sp));
            }
            // `Int.init` as a function value (`strings.compactMap(Int.init)`): a closure over
            // the conversion, failable for text as `Int(text)` is
            if let TypeRef::Builtin(b, _) = &t
                && name.name == "init"
                && is_primitive_numeric(b)
            {
                let arg = self.rb.expr_ident("__x", sp);
                let tp = self.type_ref_path(&t, sp);
                let ty = self.rb.ty_path(tp);
                let infer = self.rb.ty_infer(sp);
                let mut path = self.rb.global_path(&["rustyswift_rt", "ts_convert"], sp);
                path.segments.last_mut().unwrap().args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
                    span: sp,
                    args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty)), r::AngleBracketedArg::Arg(r::GenericArg::Type(infer))],
                })));
                let f = self.rb.expr_path(path);
                let body = self.rb.call(f, thin_vec![arg], sp);
                let param = self.rb.param(self.rb.pat_ident("__x", false, sp), self.rb.ty_infer(sp), sp);
                return Some(self.rb.closure(thin_vec![param], None, body, false, sp));
            }
            if let TypeRef::Builtin(b, _) = &t
                && let Some(c) = builtin_constant(b, &name.name)
            {
                return Some(self.rb.expr_global(c, sp));
            }
            // `T.zero`, `T.max`, `Self.pi` on a generic parameter of a numeric protocol (or
            // `Self` in `extension BinaryInteger`): the runtime trait's static function
            let generic_numeric = match &t {
                TypeRef::Named(n, g) if g.is_empty() && self.is_generic_name(n) => Some(n.clone()),
                TypeRef::SelfType if self.is_generic_name("Self") => Some("Self".to_string()),
                _ => None,
            }
            .is_some_and(|n| self.generic_numeric(&crate::index::named_type(&n)).is_some());
            let is_call = name.name == "allCases"
                || generic_numeric
                // (a computed property of that type, or of another, unless the type has its own
                // stored `static let` of that name)
                || self.ix.computed_on.contains(&(tname.clone(), name.name.clone()))
                || (self.ix.computed.contains(&name.name) && !self.ix.member_types.get(&tname).is_some_and(|m| m.contains_key(&name.name)))
                || matches!(t, TypeRef::Builtin(..))
                || self.ix.lazy_statics.contains(&(tname.clone(), name.name.clone()));
            // (a computed `static var` named like a std trait's method: `ts_eq`, as declared)
            let reserved = (is_call && !matches!(t, TypeRef::Builtin(..))).then(|| crate::index::mangle(&name.name, &[])).filter(|m| *m != name.name);
            let mname = match &reserved {
                Some(m) => m.as_str(),
                None if is_call => rename_method(&name.name),
                None => name.name.as_str(),
            };
            let mut p = self.type_ref_path(&t, sp);
            p.segments.push(r::PathSegment::from_ident(self.rb.ident(mname, nsp)));
            p.span = sp;
            let path = self.rb.expr_path(p);
            return Some(if is_call { self.rb.call(path, ThinVec::new(), sp) } else { path });
        }
        // labeled tuple element: `pair.first` → `pair.0`
        if let ExprKind::Ident(id, _) = &base.kind
            && let Some(i) = self.fns.last().and_then(|f| f.tuple_labels.get(&id.name)).and_then(|ls| ls.iter().position(|l| l.as_deref() == Some(name.name.as_str())))
        {
            let b = self.expr(base);
            return Some(self.rb.field(b, &i.to_string(), nsp, sp));
        }
        // a value whose type is a labeled tuple (`func f() -> (min: Int, max: Int)`, `[(key: K, value: V)]`)
        if name.name.parse::<usize>().is_err()
            && let Some(t) = self.type_of(base)
            && let TypeKind::Tuple(_, ls) = &self.norm_cow(&t).kind
            && let Some(i) = ls.iter().position(|l| l.as_deref() == Some(name.name.as_str()))
        {
            let b = self.recv_value(base);
            return Some(self.rb.field(b, &i.to_string(), nsp, sp));
        }
        // `self.x` inside an init → field local
        if let ExprKind::SelfValue = base.kind
            && let Some(init) = self.fns.last().and_then(|f| f.init.as_ref())
            && init.fields.contains(&name.name)
        {
            let local = self.rb.expr_ident(&format!("__self_{}", name.name), sp);
            // a class init reads a copy, so the local can still initialize the object
            if self.fns.last().is_some_and(|f| f.class_init.is_some()) {
                let r = self.rb.addr_of(false, local, sp);
                return Some(self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp));
            }
            return Some(local);
        }
        // class properties (`class.rs`)
        if let Some(p) = self.class_subst_place(name, sp) {
            return Some(p);
        }
        if let Some((c, p)) = self.class_prop_of(base, &name.name) {
            return Some(self.class_prop_read(base, &c, &p, name, sp));
        }
        if let Some(v) = self.class_read_projection(base, name, sp) {
            return Some(v);
        }
        // `x.description` with `x: T`, `T: CustomStringConvertible` (`Display`):
        // `ToString::to_string(&x)` (#306)
        if name.name == "description"
            && let Some(t) = self.type_of(base)
            && self.generic_conforms(&t, "CustomStringConvertible")
        {
            let b = self.place(base, false);
            let r = self.rb.addr_of(false, b, sp);
            return Some(self.rb.call_global(&["std", "string", "ToString", "to_string"], thin_vec![r], sp));
        }
        None
    }

    /// Is `t` a known type that is neither the program's nor a Swift core one: a std or crate type
    /// (`BTreeMap<String, Int>`, `std.collections.VecDeque<Int>`, `mpsc.Receiver<Job>`).
    pub fn is_foreign_type(&self, t: &Type) -> bool {
        let t = self.norm_cow(t);
        let TypeKind::Path(segs) = &t.kind else { return false };
        let n = &segs[0].name.name;
        if segs.len() > 1 {
            return matches!(n.as_str(), "std" | "core" | "alloc") || self.ix.imported_modules.contains_key(n) || self.is_extern_crate(n);
        }
        // (Swift types the runtime provides without a `builtin_type` entry)
        const SWIFT_TYPES: &[&str] = &["Self", "Error", "Never", "Void", "Any", "AnyObject", "Task", "TaskGroup", "ThrowingTaskGroup", "AsyncStream", "AsyncThrowingStream", "CheckedContinuation", "UnsafeContinuation", "Unicode", "StaticString", "LazySequence"];
        !self.is_generic_name(n) && !self.ix.types.contains(n) && !self.ix.protocols.contains_key(n) && builtin_type(n).is_none() && !SWIFT_TYPES.contains(&n.as_str())
    }

    /// Is `t` a generic parameter (or `some P`) constrained to `proto`, directly or through a
    /// crate protocol that inherits it?
    pub fn generic_conforms(&self, t: &Type, proto: &str) -> bool {
        let protos: Vec<String> = match &t.kind {
            TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() && self.is_generic_name(&segs[0].name.name) => {
                self.generic_protocols(&segs[0].name.name)
            }
            TypeKind::Some(ps) => ps.iter().filter_map(crate::index::type_head_name).collect(),
            // a generic parameter's associated type that a function's where-clause constrains
            // (`where T.Magnitude: BinaryInteger`)
            TypeKind::Path(segs)
                if segs.len() == 2
                    && segs.iter().all(|s| s.generic_args.is_empty())
                    && self.is_generic_name(&segs[0].name.name)
                    && !self.generic_assoc_protocols(&segs[0].name.name, &segs[1].name.name).is_empty() =>
            {
                self.generic_assoc_protocols(&segs[0].name.name, &segs[1].name.name)
            }
            // an associated type that a protocol extension's where-clause constrains
            // (`extension Container where Item: Numeric`)
            TypeKind::Path(segs)
                if !self.assoc_bounds.is_empty()
                    && segs.last().is_some_and(|s| s.generic_args.is_empty())
                    && (segs.len() == 1 || (segs.len() == 2 && segs[0].name.name == "Self")) =>
            {
                let n = &segs[segs.len() - 1].name.name;
                self.assoc_bounds.iter().filter(|(a, _)| a == n).flat_map(|(_, ps)| ps.iter().cloned()).collect()
            }
            _ => return false,
        };
        protos.iter().any(|p| p == proto || (self.ix.protocols.contains_key(p) && self.ix.owners_for(p).iter().any(|o| o == proto)))
    }

    /// `x.name` (no call): a stored-field access, or a computed property / zero-argument
    /// accessor call? Decided by the receiver's type when the type environment knows it;
    /// otherwise by the crate-wide field-name table.
    pub(super) fn is_field_access(&self, base: &Expr, name: &str) -> bool {
        if name.chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
        // a generic parameter, a protocol (`Self` in a protocol extension) or an existential has
        // no stored fields: a property there is a requirement, reached through its getter
        if let Some(t) = self.type_of(base) {
            match &self.norm_cow(&t).kind {
                TypeKind::Path(segs) if segs.len() == 1 && (self.is_generic_name(&segs[0].name.name) || self.ix.protocols.contains_key(&segs[0].name.name)) => return false,
                // (nor does an associated type: `item.id` where `Item: Identifiable`)
                TypeKind::Path(segs) if self.is_assoc_projection(segs) => return false,
                TypeKind::Any(_) | TypeKind::Some(_) => return false,
                _ => {}
            }
        }
        // a value of a Rust type has Rust's methods, called with parentheses: a member read
        // without them is one of its public fields (`out.status` of a `std.process.Output`)
        if self.type_of(base).is_some_and(|t| self.is_rust_path_type(&self.norm_ty(&t))) {
            return true;
        }
        match self.type_of(base).map(|t| self.recv_of(&t)) {
            Some(Recv::Crate(n)) => self.ix.structs.get(&n).is_some_and(|s| s.fields.iter().any(|(f, _)| f == name)),
            Some(Recv::Builtin(_)) => false,
            _ => self.ix.is_stored_field(name) && !self.builtin_looking(base),
        }
    }

    /// Lower an expression used as a place (assignment target, `&x`, subscripts).
    pub fn place(&mut self, e: &Expr, mutable: bool) -> PExpr {
        self.check_private(e);
        // a place is borrowed, never copied (`ts_set(&xs)`, not `ts_set(&xs.clone())`)
        let fresh = self.implicit_copies && self.borrowed_args.insert(e.span);
        let v = self.depth_guarded(e, |l| l.place_unguarded(e, mutable));
        if fresh {
            self.borrowed_args.remove(&e.span);
        }
        v
    }

    fn place_unguarded(&mut self, e: &Expr, mutable: bool) -> PExpr {
        if let Some(r) = self.dyn_member_rewrite(e) {
            // (read: the getter's value; a program's subscript is no runtime `Subscript`)
            return if mutable { self.place_unguarded(&r, mutable) } else { self.expr(&r) };
        }
        let sp = self.sp(e.span);
        // `x[keyPath: kp]` is the getter's value (a change below it is written back, `writeback.rs`)
        if super::key_path::key_path_subscript(e).is_some() {
            if mutable && !self.type_of(e).is_some_and(|t| self.is_class_ref(&t)) {
                self.err(e.span, "changing a value through a key path here is not supported in rustyswift; read it into a `var`, change that, and assign it back");
            }
            return self.expr(e);
        }
        match &e.kind {
            ExprKind::Subscript(base, args) => {
                // (not a program type's own `subscript(_:default:)`)
                if let Some(d) = default_arg(args)
                    && self.user_subscript(base, args).is_none()
                {
                    return self.subscript_default_place(base, &args[0].value, d, sp);
                }
                // a class's subscript returns a value (a class has no `Subscript` impl to borrow
                // through): `Q()[0][1]` subscripts what `Q()[0]` returned. A class reference it
                // returns is a place to mutate through as well (#403).
                if self.user_subscript(base, args).is_some()
                    && self.type_of(base).is_some_and(|t| self.is_class_ref(&t))
                    && (!mutable || self.type_of(e).is_some_and(|t| self.is_class_ref(&t)))
                {
                    return self.subscript_get(base, args, sp);
                }
                // `(0..<7)[2..<4]` / `r[i]` of a `Range<Int>` computes its value: no element to borrow
                if !mutable
                    && (is_range_expr(base)
                        || self.type_of(base).is_some_and(|t| matches!(&self.norm_ty(&t).kind, TypeKind::Path(p) if p.len() == 1 && p[0].name.name == "Range")))
                {
                    return self.subscript_get(base, args, sp);
                }
                // `ring[a..<b]` of the program's own collection is a new `Slice` value, not a place
                // (and so is an element of a `Slice`)
                if !mutable
                    && (self.collection_slice_type(base, args).is_some()
                        || matches!(self.type_of(base).map(|t| self.recv_of(&t)), Some(Recv::Crate(o)) if super::is_runtime_slice(self.ix, &o)))
                {
                    return self.subscript_get(base, args, sp);
                }
                // `s[i..<j]` of a String is a new Substring value (`Double(s[i..<j])`)
                if !mutable
                    && args.len() == 1
                    && self.type_of(base).is_some_and(|t| self.is_type_named(&t, "String") || self.is_type_named(&t, "Substring"))
                    && (matches!(args[0].value.kind, ExprKind::Range(..) | ExprKind::Binary(BinOp::RangeHalfOpen | BinOp::RangeClosed, ..))
                        || self.type_of(e).is_some_and(|t| self.is_type_named(&t, "Substring")))
                {
                    return self.subscript_get(base, args, sp);
                }
                let idx = self.index_arg_of(base, args, sp);
                let b = self.place(base, mutable);
                let rb = self.rb.addr_of(mutable, b, sp);
                let f = if mutable { "ts_at_mut" } else { "ts_at" };
                // `rows[rows.count - 1].append(x)`: the index is computed before `&mut rows` is
                // taken, as in Swift: `(*{ let __i = …; ts_at_mut(&mut rows, __i) })` (#264)
                let computed = mutable && args.len() == 1 && !matches!(args[0].value.kind, ExprKind::Int(_) | ExprKind::Ident(..));
                let call = if computed {
                    let mut st = ThinVec::new();
                    let i = self.hoist(idx, &mut st, sp);
                    let c = self.rb.call_global(&["rustyswift_rt", "Subscript", f], thin_vec![rb, i], sp);
                    st.push(self.rb.tail(c));
                    self.rb.block_expr(self.rb.block(st, sp), None)
                } else {
                    self.rb.call_global(&["rustyswift_rt", "Subscript", f], thin_vec![rb, idx], sp)
                };
                let d = self.rb.deref(call, sp);
                self.rb.paren(d, sp)
            }
            // `guard.pointee += 1`, `counts.entry(k).or_insert(0).pointee += 1`: the value a
            // `Deref`/`DerefMut` value refers to (#441)
            ExprKind::Member(base, name) if self.is_deref_pointee(base, name) => {
                let b = self.place(base, mutable);
                let d = self.rb.deref(b, sp);
                self.rb.paren(d, sp)
            }
            ExprKind::Member(base, name) if self.type_ref_of(base).is_none() => {
                if let Some(p) = self.class_subst_place(name, sp) {
                    return p;
                }
                if self.class_prop_of(base, &name.name).is_some() {
                    return self.expr(e);
                }
                if let ExprKind::SelfValue = base.kind
                    && let Some(init) = self.fns.last().and_then(|f| f.init.as_ref())
                    && init.fields.contains(&name.name)
                {
                    return self.rb.expr_ident(&format!("__self_{}", name.name), sp);
                }
                // a labeled tuple element (`g.dijkstra(from: a).dist[k]`): `.0`, not a crate field
                if name.name.parse::<usize>().is_err()
                    && let Some(t) = self.type_of(base)
                    && let TypeKind::Tuple(_, ls) = &self.norm_cow(&t).kind
                    && let Some(i) = ls.iter().position(|l| l.as_deref() == Some(name.name.as_str()))
                {
                    let b = self.place(base, mutable);
                    return self.rb.field(b, &i.to_string(), self.sp(name.span), sp);
                }
                if self.is_field_access(base, &name.name) {
                    let b = self.place(base, mutable);
                    self.rb.field(b, &name.name, self.sp(name.span), sp)
                } else {
                    if mutable && (self.is_value_property(e) || self.is_requirement_property(e)) {
                        self.writeback_unsupported(e, name);
                    }
                    self.expr(e)
                }
            }
            ExprKind::Paren(inner) => {
                let i = self.place(inner, mutable);
                self.rb.paren(i, sp)
            }
            // a boxed variable (`boxes.rs`): as a class property, `__tsBox.x`
            ExprKind::Ident(id, ga) if ga.is_empty() && self.boxed_var(&id.name).is_some() => {
                let m = self.box_member(id);
                self.place(&m, mutable)
            }
            // a global cell (#220): as a class property, `__tsG.x`
            ExprKind::Ident(id, ga) if ga.is_empty() && (self.global_cell(&id.name).is_some() || self.qualified_extern_cell(id)) => {
                let m = self.cell_member(id);
                self.place(&m, mutable)
            }
            // `value = v` in an init: the implicit `self.value` is the field's local, assigned in
            // place (not the copy a class init reads)
            ExprKind::Ident(id, ga)
                if ga.is_empty()
                    && self.implicit_member_of(id).is_some()
                    && self.fns.last().and_then(|f| f.init.as_ref()).is_some_and(|i| i.fields.contains(&id.name)) =>
            {
                self.rb.expr_ident(&format!("__self_{}", id.name), sp)
            }
            // a computed property of `self` (`items.append(x)` in a method): a getter's value
            ExprKind::Ident(id, ga) if mutable && ga.is_empty() && self.is_value_property(e) => {
                self.writeback_unsupported(e, id);
                self.expr(e)
            }
            // `a?` inside a chain is a reference to the payload: `counter? += 1` assigns through it
            ExprKind::OptionalChain(_) => {
                let v = self.expr(e);
                let d = self.rb.deref(v, sp);
                self.rb.paren(d, sp)
            }
            // `opt!` of a class reference as a place: borrowed, not moved out of the optional
            ExprKind::ForceUnwrap(inner) if !mutable && self.is_class_recv(e) => {
                let r = self.class_recv(e);
                let d = self.rb.deref(r, sp);
                self.rb.paren(d, sp)
            }
            // `d[k]!` as a place: the dictionary's `ts_at`/`ts_at_mut`, which trap on a missing key
            ExprKind::ForceUnwrap(inner)
                if let ExprKind::Subscript(b, args) = &inner.kind
                    && args.len() == 1
                    && self.key_type(b).is_some() =>
            {
                self.place(inner, mutable)
            }
            // `opt!` of a stored optional as a place: `(*opt.as_ref().unwrap())`, borrowed (or
            // `as_mut` for a mutation) instead of moved out of the optional (#108)
            ExprKind::ForceUnwrap(inner) if is_place_like(inner) => {
                let p = self.place(inner, mutable);
                let r = self.rb.method(p, if mutable { "as_mut" } else { "as_ref" }, sp, ThinVec::new(), sp);
                let u = self.rb.method(r, "unwrap", sp.shrink_to_hi(), ThinVec::new(), sp);
                let d = self.rb.deref(u, sp);
                self.rb.paren(d, sp)
            }
            _ => self.expr(e),
        }
    }

    /// The index of `base[i]`: an Array index is `Int`; a Dictionary key has the key type.
    fn index_arg_of(&mut self, base: &Expr, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        // a crate type's own `subscript`: its parameter types; several indices form a tuple
        if let Some(info) = self.user_subscript(base, args) {
            let mut vs: ThinVec<PExpr> = ThinVec::new();
            for (a, p) in args.iter().zip(&info.params) {
                let pl = p.label.as_ref().map(|l| l.name.as_str());
                if a.label.as_ref().map(|l| l.name.as_str()) != pl {
                    let want = pl.map_or("no label".to_string(), |l| format!("label `{l}:`"));
                    self.err(a.span, format!("expected {want} for this subscript index"));
                }
                vs.push(self.expr_expect(&a.value, Some(&p.ty)));
            }
            return if vs.len() == 1 { vs.pop().expect("one") } else { self.rb.tuple(vs, sp) };
        }
        if args.len() != 1 || args[0].label.is_some() {
            let s = args.first().map_or(self.tsp(sp), |a| a.span);
            self.err(s, "subscripts take exactly one unlabeled index (or `key, default: value`)");
            return self.rb.err_expr(sp);
        }
        let kt = self.key_type(base);
        let v = self.expr_with(&args[0].value, kt.as_ref());
        // a standard subscript does not consume its index (`d[key]`, `s[range]`)
        self.foreign_copy(&args[0].value, v)
    }

    /// The crate `subscript` that `base[…]` with `argc` indices uses, when `base`'s type is known.
    pub fn user_subscript(&self, base: &Expr, args: &[Arg]) -> Option<crate::index::SubscriptInfo> {
        let labels: Vec<Option<&str>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.as_str())).collect();
        let t = self.type_of(base)?;
        match self.recv_of(&t) {
            Recv::Crate(n) => self.ix.subscript_on(&n, &labels).cloned(),
            // `m[r, c]` on `m: X` with `X: Matrix`, `some Matrix` or `any Matrix`: the
            // protocol's subscript requirement (#235)
            _ => self.static_protocols(&t, "subscript")?.iter().find_map(|p| self.ix.subscript_on(p, &labels).cloned()),
        }
    }

    pub(super) fn key_type(&self, base: &Expr) -> Option<Type> {
        match self.type_of(base).map(|t| self.norm_ty(&t).kind) {
            Some(TypeKind::Dictionary(k, _)) => Some(*k),
            _ => None,
        }
    }

    /// A value with no context: integer literals are `Int` (i64).
    fn index_value(&mut self, e: &Expr) -> PExpr {
        if let ExprKind::Member(b, n) = &e.kind
            && matches!(b.kind, ExprKind::SelfValue)
            && self.fns.last().is_some_and(|f| f.class_init.is_some() && f.init.as_ref().is_some_and(|i| i.fields.contains(&n.name)))
        {
            return self.place(e, false);
        }
        // `workers.append(…)` in a class init: the property's local, not a copy of it (#444)
        if let ExprKind::Ident(n, g) = &e.kind
            && g.is_empty()
            && self.implicit_member_of(n) == Some(crate::index::MemberKind::Field)
            && self.fns.last().is_some_and(|f| f.class_init.is_some() && f.init.as_ref().is_some_and(|i| i.fields.contains(&n.name)))
        {
            return self.place(e, false);
        }
        if self.is_class_recv(e) {
            return self.class_recv(e);
        }
        // the receiver `self` in an `extension Sequence` is the sequence itself, not a copy (#372)
        if self.sequence_self && matches!(e.kind, ExprKind::SelfValue) && self.fns.last().is_some_and(|f| f.self_ref) {
            let sp = self.sp(e.span);
            let d = self.rb.deref(self.rb.expr_ident("self", sp), sp);
            return self.rb.paren(d, sp);
        }
        self.expr(e)
    }

    /// The receiver of a member access or method call. `opt!` of a stored optional is read in
    /// place (`(*opt.as_ref().unwrap())`), so `best!.items.count` does not move `best` out (#151).
    /// `d[k]!` already reads a copy (`ts_get`).
    fn recv_value(&mut self, base: &Expr) -> PExpr {
        if let ExprKind::ForceUnwrap(inner) = &base.kind
            && is_place_like(inner)
            && !through_subscript(inner)
            && !self.is_class_recv(base)
        {
            return self.place(base, false);
        }
        self.index_value(base)
    }

    /// `e` is a stored property of a class whose type is a Rust type, not one of Swift's core
    /// types or a type of the program (`let rx: std.sync.mpsc.Receiver<Int>`), read as the receiver
    /// of method `method` that does not consume it (not `into_…`): (object, property name, class,
    /// property) (#444).
    pub(super) fn rust_class_prop(&self, e: &Expr, method: &str) -> Option<(Expr, Ident, String, crate::index::ClassProp)> {
        if method.starts_with("into") {
            return None;
        }
        let (pbase, pname) = self.as_member_pub(e)?;
        if self.class_subst.iter().any(|(s, _)| *s == pname.span) {
            return None;
        }
        let (class, prop) = self.class_prop_of(&pbase, &pname.name)?;
        if class.is_empty() {
            return None;
        }
        let t = self.norm_ty(prop.ty.as_ref()?);
        let rust = match &t.kind {
            TypeKind::Path(segs) => {
                let n = segs[0].name.name.as_str();
                (segs.len() > 1 && !self.ix.types.contains(n) && !self.is_generic_name(n))
                    || (segs.len() == 1 && builtin_type(n).is_none() && !self.ix.types.contains(n) && !self.is_generic_name(n) && !self.ix.external.contains(n))
            }
            _ => false,
        };
        rust.then_some((pbase, pname, class, prop))
    }

    /// rvalue `a[i]` → `::rustyswift_rt::SubscriptGet::ts_get(&a, i)` (a copy, like Swift)
    fn subscript_get(&mut self, base: &Expr, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        // `line[bytes: at...]`: a range of byte offsets (`UInt`, from `find`), sliced by bytes;
        // a plain integer range counts characters (#445, #440)
        if let [a] = args
            && a.label.as_ref().is_some_and(|l| l.name == "bytes")
            && !self.ix.subscripts.values().flatten().any(|s| s.params.first().and_then(|p| p.label.as_ref()).is_some_and(|l| l.name == "bytes"))
        {
            let b = self.place(base, false);
            let br = self.rb.addr_of(false, b, sp);
            let range = Type {
                kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Range".into(), span: a.value.span }, generic_args: vec![crate::index::named_type("UInt")] }]),
                span: a.value.span,
            };
            let r_ = self.expr_with(&a.value, Some(&range));
            return self.rb.call_global(&["rustyswift_rt", "ts_byte_slice"], thin_vec![br, r_], sp);
        }
        if let Some(d) = default_arg(args)
            && self.user_subscript(base, args).is_none()
        {
            let kt = self.key_type(base);
            let b = self.place(base, false);
            let br = self.rb.addr_of(false, b, sp);
            let k = self.expr_with(&args[0].value, kt.as_ref());
            // reading `d[k, default: v]` does not consume `k`, like `d[k]` (#259)
            let k = self.foreign_copy(&args[0].value, k);
            // the default is a value of the dictionary (`dist[n, default: .max]`)
            let vt = self.type_of(base).map(|t| self.norm_ty(&t)).and_then(|t| match t.kind {
                TypeKind::Dictionary(_, v) => Some(*v),
                _ => None,
            });
            let dv = self.expr_with(d, vt.as_ref());
            return self.rb.call_global(&["rustyswift_rt", "SubscriptDefault", "ts_get_default"], thin_vec![br, k, dv], sp);
        }
        if let Some(info) = self.user_subscript(base, args).filter(|i| i.direct) {
            let a = self.generic_subscript_args(&info, args);
            let b = self.place(base, false);
            return self.rb.method(b, &subscript_accessor(&info, "get"), sp, a, sp);
        }
        // `self[i]` in an `extension Sequence`: a sequence has no subscripts (#372)
        if self.sequence_self && matches!(base.kind, ExprKind::SelfValue) {
            self.err_with_note(base.span, "value of type 'Self' has no subscripts", "`Self` is any `Sequence`; extend `Collection` (or `Array`) to use subscripts");
            return self.rb.err_expr(sp);
        }
        // `slice[i]` and `slice[a..<b]` of a `Slice` of the program's own collection
        if args.len() == 1
            && args[0].label.is_none()
            && let Some(Recv::Crate(o)) = self.type_of(base).map(|t| self.recv_of(&t))
            && super::is_runtime_slice(self.ix, &o)
        {
            let ranged = is_range_expr(&args[0].value);
            let a = self.expr(&args[0].value);
            let br = self.subscript_recv(base, false, sp);
            return if ranged {
                self.rb.call_global(&["rustyswift_rt", "Slice", "ts_sub"], thin_vec![br, a], sp)
            } else {
                self.rb.call_global(&["rustyswift_rt", "Collection", "ts_subscript"], thin_vec![br, a], sp)
            };
        }
        // `c[i]` on a generic collection: `::rustyswift_rt::Collection::ts_subscript(&c, i)` (#330)
        if args.len() == 1 && args[0].label.is_none() && self.is_generic_collection(base) {
            // `self[i..<j]`: its `SubSequence`, a `Slice` (`::rustyswift_rt::ts_slice(self, i..j)`)
            if is_range_expr(&args[0].value) {
                let r = self.expr(&args[0].value);
                let br = if matches!(base.kind, ExprKind::SelfValue) { self.rb.expr_ident("self", sp) } else { self.subscript_recv(base, false, sp) };
                return self.rb.call_global(&["rustyswift_rt", "ts_slice"], thin_vec![br, r], sp);
            }
            let idx = self.expr(&args[0].value);
            let br = if matches!(base.kind, ExprKind::SelfValue) { self.rb.expr_ident("self", sp) } else { self.subscript_recv(base, false, sp) };
            return self.rb.call_global(&["rustyswift_rt", "Collection", "ts_subscript"], thin_vec![br, idx], sp);
        }
        let idx = self.index_arg_of(base, args, sp);
        let br = self.subscript_recv(base, false, sp);
        self.rb.call_global(&["rustyswift_rt", "SubscriptGet", "ts_get"], thin_vec![br, idx], sp)
    }

    /// `d[k, default: v]` as a place → `(*::rustyswift_rt::SubscriptDefault::ts_at_default(&mut d, k, v))`
    fn subscript_default_place(&mut self, base: &Expr, key: &Expr, default: &Expr, sp: rustc_span::Span) -> PExpr {
        let kt = self.key_type(base);
        let b = self.place(base, true);
        let bm = self.rb.addr_of(true, b, sp);
        let k = self.expr_with(key, kt.as_ref());
        // `counts[k, default: 0] += 1.5` on `[K: Double]`: the default is a value of the dictionary
        let vt = self.type_of(base).map(|t| self.norm_ty(&t)).and_then(|t| match t.kind {
            TypeKind::Dictionary(_, v) => Some(*v),
            _ => None,
        });
        let dv = self.expr_with(default, vt.as_ref());
        let c = self.rb.call_global(&["rustyswift_rt", "SubscriptDefault", "ts_at_default"], thin_vec![bm, k, dv], sp);
        let d = self.rb.deref(c, sp);
        self.rb.paren(d, sp)
    }

    // ───────────────────────────────────────────── operators

    fn binary(&mut self, op: BinOp, l: &Expr, r_: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        if let Some(v) = self.binary_hooks(op, l, r_, expected, sp) {
            return v;
        }
        // (the operator itself, without the whitespace around it: an error points at it, as
        // Swift's does)
        let gap = l.span.shrink_to_hi().to(r_.span.shrink_to_lo());
        let gap = match self.sess.source_map().span_to_snippet(self.sp(gap)) {
            Ok(text) if !text.trim().is_empty() => {
                let lead = (text.len() - text.trim_start().len()) as u32;
                let trail = (text.len() - text.trim_end().len()) as u32;
                rustyswift_syntax::Span::new(gap.lo + lead, gap.hi - trail)
            }
            _ => gap,
        };
        let op_sp = self.sp(gap);
        // x == nil / x != nil
        if matches!(op, BinOp::Eq | BinOp::Ne) {
            let (subject, nil) = match (&l.kind, &r_.kind) {
                (_, ExprKind::Nil) => (Some(l), true),
                (ExprKind::Nil, _) => (Some(r_), true),
                _ => (None, false),
            };
            if let (Some(s), true) = (subject, nil) {
                let s = self.expr(s);
                let m = if op == BinOp::Eq { "is_none" } else { "is_some" };
                return self.rb.method(s, m, op_sp, ThinVec::new(), sp);
            }
        }
        match op {
            // `a ?? b` with an optional `b` is optional too: `a.or_else(|| b)`
            BinOp::NilCoalesce if let Some(v) = self.binary_op_nil_coalesce(op, l, r_, sp, op_sp) => v,
            BinOp::NilCoalesce => self.binary_op_nil_coalesce_default(op, l, r_, expected, sp, op_sp),
            BinOp::WrapAdd | BinOp::WrapSub | BinOp::WrapMul | BinOp::MaskShl | BinOp::MaskShr => self.binary_op_wrap_add(op, l, r_, expected, sp),
            BinOp::RangeHalfOpen | BinOp::RangeClosed => self.binary_op_range_half_open(op, l, r_, expected, sp),
            BinOp::Add if self.is_array_operand(l) || self.is_array_operand(r_) => self.binary_op_add(op, l, r_, expected, sp),
            BinOp::Add if (self.is_string_operand(l) || self.is_string_operand(r_)) && !self.program_type_operand(l) && !self.program_type_operand(r_) => self.binary_op_string_concat(op, l, r_, sp, op_sp),
            _ => self.binary_op_other(op, l, r_, expected, sp, op_sp),
        }
    }

    /// Split out of `binary` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn binary_hooks(&mut self, op: BinOp, l: &Expr, r_: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> Option<PExpr> {
        // an operator function on a class
        if (is_arith(op) || is_shift(op) || op == BinOp::Lt)
            && let Some(v) = self.class_operator_call(binop_text(op), false, &[l, r_], sp)
        {
            return Some(v);
        }
        if matches!(op, BinOp::Identical | BinOp::NotIdentical) {
            return Some(self.class_identity(op, l, r_, sp));
        }
        // `k * v` through a protocol's mixed-operand requirement (before a `String` `+`'s
        // concatenation: `static func + (lhs: String, rhs: Self) -> Self`)
        if let Some(v) = self.lhs_mixed_operator(op, l, r_, sp) {
            return Some(v);
        }
        // `pattern ~= value`: a range pattern contains the value (`::rustyswift_rt::ts_pattern_match`);
        // any other pattern is compared with `==`, as Swift's `~=` for `Equatable` does
        if op == BinOp::PatternMatch {
            let is_range = |e: &Expr| match &e.kind {
                ExprKind::Range(..) | ExprKind::Binary(BinOp::RangeHalfOpen | BinOp::RangeClosed, ..) => true,
                ExprKind::Paren(x) => matches!(x.kind, ExprKind::Range(..) | ExprKind::Binary(BinOp::RangeHalfOpen | BinOp::RangeClosed, ..)),
                _ => false,
            };
            let range_typed = self.type_of(l).is_some_and(|t| matches!(&self.norm_cow(&t).kind, TypeKind::Path(segs) if segs.len() == 1 && matches!(segs[0].name.name.as_str(), "Range" | "ClosedRange")));
            if !is_range(l) && !range_typed {
                return Some(self.binary(BinOp::Eq, l, r_, expected, sp));
            }
            let ends: Vec<&Expr> = match &l.kind {
                ExprKind::Paren(x) => match &x.kind {
                    ExprKind::Binary(_, a, b) => vec![&**a, &**b, r_],
                    _ => vec![r_],
                },
                ExprKind::Binary(_, a, b) => vec![&**a, &**b, r_],
                _ => vec![r_],
            };
            let ctx = self.operand_ctx(&ends, None);
            let range_ctx = ctx.clone().map(|t| Type {
                kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Range".into(), span: l.span }, generic_args: vec![t] }]),
                span: l.span,
            });
            let p = self.expr_with(l, range_ctx.as_ref());
            let v = self.expr_with(r_, ctx.as_ref());
            let (psp, vsp) = (p.span, v.span);
            let p = self.rb.addr_of(false, p, psp);
            let v = self.rb.addr_of(false, v, vsp);
            return Some(self.rb.call_global(&["rustyswift_rt", "ts_pattern_match"], thin_vec![p, v], sp));
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn binary_op_nil_coalesce(&mut self, op: BinOp, l: &Expr, r_: &Expr, sp: rustc_span::Span, op_sp: rustc_span::Span) -> Option<PExpr> {
        let BinOp::NilCoalesce = op else { return None };
        if let Some(lt) = self.type_of(l).map(|t| self.norm_ty(&t))
            && matches!(&lt.kind, TypeKind::Optional(i) if !matches!(i.kind, TypeKind::Optional(_)))
            && (matches!(r_.kind, ExprKind::Nil) || self.type_of(r_).is_some_and(|t| matches!(self.norm_cow(&t).kind, TypeKind::Optional(_)))) {
            return Some({
                let a = self.expr(l);
                let b = self.expr_with(r_, Some(&lt));
                let bsp = b.span;
                let clo = self.rb.closure(ThinVec::new(), None, b, false, bsp);
                self.rb.method(a, "or_else", op_sp, thin_vec![clo], sp)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn binary_op_nil_coalesce_default(&mut self, op: BinOp, l: &Expr, r_: &Expr, expected: Option<&Type>, sp: rustc_span::Span, op_sp: rustc_span::Span) -> PExpr {
        let BinOp::NilCoalesce = op else { unreachable!() };
        let inner = expected.filter(|t| !is_infer(Some(t))).cloned().or_else(|| match self.type_of(l).map(|t| t.kind) {
            Some(TypeKind::Optional(i)) => Some(*i),
            _ => None,
        });
        let a = self.expr(l);
        let b = self.expr_with(r_, inner.as_ref());
        let bsp = b.span;
        let clo = self.rb.closure(ThinVec::new(), None, b, false, bsp);
        self.rb.method(a, "unwrap_or_else", op_sp, thin_vec![clo], sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn binary_op_wrap_add(&mut self, op: BinOp, l: &Expr, r_: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let (BinOp::WrapAdd | BinOp::WrapSub | BinOp::WrapMul | BinOp::MaskShl | BinOp::MaskShr) = op else { unreachable!() };
        // overflow operators: `::rustyswift_rt::ts_wrapping_add(a, b)`, `ts_masking_shl`, …
        let ctx = self.operand_ctx(&[l, r_], expected);
        let a = self.expr_with(l, ctx.as_ref());
        let b = self.expr_with(r_, ctx.as_ref());
        self.rb.call_global(&["rustyswift_rt", overflow_fn(op)], thin_vec![a, b], sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn binary_op_range_half_open(&mut self, op: BinOp, l: &Expr, r_: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let (BinOp::RangeHalfOpen | BinOp::RangeClosed) = op else { unreachable!() };
        let bound = self.range_bound_of(expected);
        let ctx = self.operand_ctx(&[l, r_], bound.as_ref());
        let a = self.expr_with(l, ctx.as_ref());
        let b = self.expr_with(r_, ctx.as_ref());
        self.rb.range(Some(a), Some(b), op == BinOp::RangeClosed, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    pub(super) fn binary_op_add(&mut self, op: BinOp, l: &Expr, r_: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let BinOp::Add = op else { unreachable!() };
        // Array concatenation: `::rustyswift_rt::ts_concat(a, b)`; a named operand is
        // borrowed (and copied by the runtime), as Swift's `+` does not consume it.
        // An expected array type (`let all: [Vehicle] = bikes + cars`) types both operands,
        // which upcast their elements to it.
        let expected_array = expected.filter(|t| matches!(self.norm_ty(t).kind, TypeKind::Array(_))).cloned();
        let el = expected_array.or_else(|| [l, r_].iter().find_map(|e| match self.type_of(e).map(|t| self.norm_ty(&t).kind) {
            Some(TypeKind::Array(el)) => Some(Type { kind: TypeKind::Array(el), span: e.span }),
            _ => None,
        }));
        let a = self.concat_operand(l, el.as_ref());
        let b = self.concat_operand(r_, el.as_ref());
        self.rb.call_global(&["rustyswift_rt", "ts_concat"], thin_vec![a, b], sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn binary_op_string_concat(&mut self, op: BinOp, l: &Expr, r_: &Expr, sp: rustc_span::Span, op_sp: rustc_span::Span) -> PExpr {
        let BinOp::Add = op else { unreachable!() };
        // String concatenation: `String + &str`. Like Swift's, it does not consume its
        // operands: a left operand that names a value (or a `$0`) is copied first.
        let a = if cmp_place(l) {
            let p = self.place(l, false);
            let psp = p.span;
            self.rb.method(p, "clone", psp, ThinVec::new(), psp)
        } else {
            self.expr(l)
        };
        let b = match self.str_literal_text(r_) {
            Some(t) => self.rb.str_lit(&t, self.sp(r_.span)),
            None => {
                // borrowed in place, not copied
                let v = if self.implicit_copies && plain_place(r_) { self.place(r_, false) } else { self.expr(r_) };
                let vsp = v.span;
                // a `String` as `&str` explicitly (`s.as_str()`): a program's own `+` on
                // `String` (`impl Add<Tag> for String`) leaves `String + &String` no coercion
                if self.type_of(r_).is_some_and(|t| self.is_type_named(&t, "String")) {
                    self.rb.method(v, "as_str", vsp, ThinVec::new(), vsp)
                } else {
                    self.rb.addr_of(false, v, vsp)
                }
            }
        };
        self.rb.binary(bin_op(op), op_sp, a, b, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn binary_op_other(&mut self, op: BinOp, l: &Expr, r_: &Expr, expected: Option<&Type>, sp: rustc_span::Span, op_sp: rustc_span::Span) -> PExpr {
        let (lc, rc, user) = match self.binary_operands(op, l, r_, expected, sp, op_sp) {
            Ok(v) => v,
            Err(v) => return v,
        };
        let a = self.expr_with(l, lc.as_ref());
        let b = self.expr_with(r_, rc.as_ref());
        let (a, b) = if user {
            // (`$0 * $0` in a closure too, #144)
            let named = |e: &Expr| is_place_like(e) || matches!(e.kind, ExprKind::Dollar(..));
            // (an implicit copy made it a copy already)
            let a = if named(l) && !(self.implicit_copies && is_clone(&a)) { self.rb.method(a, "clone", op_sp, ThinVec::new(), op_sp) } else { a };
            let b = if named(r_) && !(self.implicit_copies && is_clone(&b)) { self.rb.method(b, "clone", op_sp, ThinVec::new(), op_sp) } else { b };
            (a, b)
        } else {
            (a, b)
        };
        if is_comparison(op) {
            let a = self.plain_operand(l, a);
            let b = self.plain_operand(r_, b);
            return self.compare(op, a, b, op_sp, sp);
        }
        self.rb.binary(bin_op(op), op_sp, a, b, sp)
    }

    /// `k * v` with a generic `v: V` whose protocol requires
    /// `static func * (lhs: Double, rhs: Self) -> Self`: a supertrait `TsLMul<f64>` the call goes
    /// through (`op_lhs.rs`), as Rust finds no `f64: Mul<V>` for a type parameter. `k` is typed
    /// as that operand (a literal `1.0` too), not as `V`.
    #[inline(never)]
    fn lhs_mixed_operator(&mut self, op: BinOp, l: &Expr, r_: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let (t, sym) = match op {
            BinOp::Add => ("TsLAdd", "+"),
            BinOp::Sub => ("TsLSub", "-"),
            BinOp::Mul => ("TsLMul", "*"),
            BinOp::Div => ("TsLDiv", "/"),
            BinOp::Rem => ("TsLRem", "%"),
            _ => return None,
        };
        // (`Self` in a protocol's extension: `k * self`)
        let proto_self = |this: &Self, e: &Expr| {
            this.self_types.last().is_some_and(|p| this.ix.protocols.contains_key(p))
                && (matches!(e.kind, ExprKind::SelfValue)
                    || this.type_of(e).is_some_and(|t| matches!(&t.kind, TypeKind::SelfType) || matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Self")))
        };
        // (or an operand whose type is not known there, `xs.reduce(.zero, +)`, beside a
        // left operand of the requirement's type: the runtime's trait holds for any `L * R`)
        let in_proto = self.self_types.last().is_some_and(|p| self.ix.protocols.contains_key(p));
        let self_rhs = proto_self(self, r_) || (in_proto && !is_literalish(r_) && self.type_of(r_).is_none() && self.type_of(l).is_some());
        if !(self_rhs || self.is_generic_value(r_)) || self.is_generic_value(l) || proto_self(self, l) {
            return None;
        }
        let (g, protos) = if self_rhs {
            ("Self".to_string(), vec![self.self_types.last().cloned().unwrap_or_default()])
        } else {
            let rt = self.type_of(r_)?;
            let TypeKind::Path(segs) = &self.norm_cow(&rt).kind else { return None };
            let g = segs.first()?.name.name.clone();
            let ps = self.generic_protocols(&g);
            (g, ps)
        };
        // every such requirement of the operator, across the bounds and what they refine
        let mut cands: Vec<Type> = vec![];
        for p in protos {
            let Some(ix) = self.protocol_index(&p) else { continue };
            for o in ix.owners_for(&p) {
                if let Some(i) = ix.protocols.get(&o) {
                    cands.extend(i.lhs_ops.iter().filter(|(s, _)| s == sym).map(|(_, t)| t.clone()));
                }
            }
        }
        // the one for the left operand's type (`(Int, Self)` beside `(Double, Self)`); a
        // literal is typed by the requirement its kind fits
        let head = |t: &Type| crate::index::type_head_name(&self.norm_ty(t));
        let want = if is_literalish(l) {
            Some(if has_float_literal(l) { "Double".to_string() } else { "Int".to_string() })
        } else {
            self.type_of(l).and_then(|t| head(&t))
        };
        let pick = cands.iter().find(|t| want.is_some() && head(t) == want);
        let lhs_ty = match pick {
            Some(t) => t.clone(),
            // (an integer literal fits a floating-point requirement too)
            None if is_literalish(l) && !has_float_literal(l) => cands.iter().find(|t| head(t).as_deref() == Some("Double")).or(cands.first())?.clone(),
            None if want.is_none() => cands.first()?.clone(),
            None => return None,
        };
        // (an operand of the generic's own type uses Rust's operator: `a * b`)
        if self.is_generic_value(l) || self.type_of(l).is_some_and(|t| matches!(&self.norm_cow(&t).kind, TypeKind::Path(s) if s.first().is_some_and(|s| s.name.name == g))) {
            return None;
        }
        let a = self.expr_with(l, Some(&lhs_ty));
        let self_ty = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Self".into(), span: r_.span }, generic_args: vec![] }]), span: r_.span };
        let b = if self_rhs { self.expr_with(r_, Some(&self_ty)) } else { self.expr(r_) };
        let b = if is_place_like(r_) { self.rb.method(b, "clone", sp, ThinVec::new(), sp) } else { b };
        // `<V as ::rustyswift_rt::TsLMul<_>>::ts_l(k, v)`: the right operand's type picks the impl
        let rty = if g == "Self" { self.rb.ty_name("Self", sp) } else { self.ty(&Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: g.clone(), span: r_.span }, generic_args: vec![] }]), span: r_.span }, TyPos::Other) };
        let lty = self.ty(&lhs_ty, TyPos::Other);
        let mut tp = self.rb.global_path(&["rustyswift_rt"], sp);
        tp.segments.push(self.rb.segment(t, sp, Some(thin_vec![lty])));
        let f = self.rb.expr_qpath(rty, tp, "ts_l", sp);
        Some(self.rb.call(f, thin_vec![a, b], sp))
    }

    /// A `map` call's closure whose result is literals (`{ $0 ? "#" : "." }`): its result type is
    /// `el` (`closure_ret_hints`), as Swift types the literals from the context.
    fn hint_literal_map(&mut self, args: &[Arg], el: &Type) {
        let [a] = args else { return };
        let ExprKind::Closure(c) = &a.value.kind else { return };
        if c.ret.is_some() {
            return;
        }
        let [Stmt { kind: StmtKind::Expr(e) | StmtKind::Return(Some(e)), .. }] = c.body.stmts.as_slice() else { return };
        fn literal(e: &Expr) -> bool {
            match &e.kind {
                ExprKind::Str(parts) => parts.iter().all(|p| matches!(p, StrPart::Lit(_))),
                ExprKind::Int(_) | ExprKind::Float(_) => true,
                ExprKind::Ternary(_, a, b) => literal(a) && literal(b),
                ExprKind::Paren(x) => literal(x),
                // (a nested `map` of literals: `(0..<n).map { i in (0..<n).map { $0 == i ? 1 : 0 } }`)
                ExprKind::Call(f, args) => {
                    matches!(&f.kind, ExprKind::Member(_, m) if m.name == "map")
                        && matches!(args.as_slice(), [Arg { value: Expr { kind: ExprKind::Closure(c), .. }, .. }]
                            if c.ret.is_none() && matches!(c.body.stmts.as_slice(), [Stmt { kind: StmtKind::Expr(e) | StmtKind::Return(Some(e)), .. }] if literal(e)))
                }
                _ => false,
            }
        }
        if literal(e) {
            self.closure_ret_hints.insert((c.body.span.lo, c.body.span.hi), el.clone());
        }
    }

    /// An operand naming a loop variable over a borrowed collection (`ref_binds`):
    /// `(*::rustyswift_rt::CmpOperand(&p).ts_operand())`, the `T` whether `p` is a `T` or a
    /// `&T` (`for p in ps { if p == target … }`, `type(of: p)`, with `ps` borrowed).
    fn plain_operand(&mut self, e: &Expr, v: PExpr) -> PExpr {
        let ExprKind::Ident(id, _) = &e.kind else { return v };
        if !self.fns.last().is_some_and(|f| f.ref_binds.contains(&id.name)) {
            return v;
        }
        let vsp = v.span;
        let r = self.rb.addr_of(false, v, vsp);
        let w = self.rb.call_global(&["rustyswift_rt", "CmpOperand"], thin_vec![r], vsp);
        let m = self.rb.method(w, "ts_operand", vsp, ThinVec::new(), vsp);
        let d = self.rb.unary(r::UnOp::Deref, m, vsp);
        self.rb.paren(d, vsp)
    }

    /// Split out of `binary_op_other` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn binary_operands(&mut self, op: BinOp, l: &Expr, r_: &Expr, expected: Option<&Type>, sp: rustc_span::Span, op_sp: rustc_span::Span) -> Result<(Option<Type>, Option<Type>, bool), PExpr> {
        // operands share one numeric type (Swift has no mixed arithmetic); a shift's
        // amount is independent of the shifted value
        let (lc, rc) = if is_shift(op) {
            let lc = self.operand_ctx(&[l], expected);
            (lc, if is_literalish(r_) { None } else { Some(infer_ty()) })
        } else if is_arith(op) {
            let c = self.operand_ctx(&[l, r_], expected);
            (c.clone(), c)
        } else if is_comparison(op) {
            // `dog == animal` (`dog < animal`): Swift compares them as the nearest common
            // superclass, which has the `==` (`<`); each operand is lent as a new reference of that class, so
            // neither is consumed
            if matches!(op, BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Gt | BinOp::Le | BinOp::Ge)
                && let Some(j) = self.class_join_of(&[l, r_])
                && self.is_dispatch_class(&j)
            {
                let a = self.expr(l);
                let a = self.rb.method(a, &format!("__self_{j}"), op_sp, ThinVec::new(), op_sp);
                let b = self.expr(r_);
                let b = self.rb.method(b, &format!("__self_{j}"), op_sp, ThinVec::new(), op_sp);
                return Err(self.compare(op, a, b, op_sp, sp));
            }
            // `opt == 3`, `c == prev` with `prev: Character?`: the non-optional side is
            // promoted to the optional type (Swift compares `T?` with `T` that way)
            let opt = |t: Option<Type>| t.map(|t| self.norm_ty(&t)).filter(|t| matches!(t.kind, TypeKind::Optional(_)));
            match (opt(self.chained_type(l)), opt(self.chained_type(r_))) {
                // `opt == name`: the named side is promoted from a copy; the comparison
                // does not consume it (#256)
                (Some(_), None) if is_place_like(r_) => {
                    let a = self.expr(l);
                    let b = self.expr(r_);
                    let b = self.rb.method(b, "clone", op_sp, ThinVec::new(), op_sp);
                    let b = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![b], sp);
                    return Err(self.compare(op, a, b, op_sp, sp));
                }
                (None, Some(_)) if is_place_like(l) => {
                    let a = self.expr(l);
                    let a = self.rb.method(a, "clone", op_sp, ThinVec::new(), op_sp);
                    let a = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![a], sp);
                    let b = self.expr(r_);
                    return Err(self.compare(op, a, b, op_sp, sp));
                }
                (Some(o), None) | (None, Some(o)) => (Some(o.clone()), Some(o)),
                _ => {
                    let c = self.operand_ctx(&[l, r_], None);
                    (c.clone(), c)
                }
            }
        } else {
            (None, None)
        };
        // a user operator function takes its operands by value; like Swift's, the
        // operator does not consume named operands, so they are copied
        let user = is_arith(op) && [l, r_].iter().any(|e| self.has_user_op(e, binop_text(op)));
        // the operator function's parameter types type literal operands (`v * 3`)
        let (lc, rc) = match user.then(|| self.user_op_params(l, r_, binop_text(op))).flatten() {
            Some((pl, pr)) => (Some(pl), Some(pr)),
            None => (lc, rc),
        };
        // `let c: V = xs.reduce(.zero) { … } * 0.5`: an operand of no known type, and the expected
        // type declares one such operator, `(V, Double) -> V`: its parameter types type the
        // operands
        let (lc, rc) = match expected {
            Some(t) if !user && is_arith(op) && [l, r_].iter().any(|e| self.type_of(e).is_none()) => match self.recv_of(t) {
                Recv::Crate(o) => {
                    // (in terms of the expected type's arguments: `V<Double>`'s `T` is `Double`;
                    // a parameter of the type left unbound gives no hint)
                    let map = self.owner_subst(&self.norm_ty(t), |_| true);
                    let generics: Vec<String> = self.ix.structs.get(&o).map(|i| i.generic_params.iter().filter(|g| !map.contains_key(*g)).cloned().collect()).unwrap_or_default();
                    let fs: Vec<(Type, Type)> = self
                        .ix
                        .methods_on(&o, binop_text(op))
                        .iter()
                        .filter(|f| f.param_types.len() == 2 && f.generics.is_empty())
                        .map(|f| (super::tyenv::subst(&f.param_types[0], &map, None), super::tyenv::subst(&f.param_types[1], &map, None)))
                        .collect();
                    match <[_; 1]>::try_from(fs) {
                        Ok([(a, b)]) if !crate::index::mentions_any(&a, &generics) && !crate::index::mentions_any(&b, &generics) => (Some(a), Some(b)),
                        _ => (lc, rc),
                    }
                }
                _ => (lc, rc),
            },
            _ => (lc, rc),
        };
        // `($0.team, $0.n) < ($1.team, $1.n)`: Swift compares copies; the elements that are
        // places on both sides are compared through borrows instead of moved out (#137)
        if is_comparison(op)
            && let (ExprKind::Tuple(xs), ExprKind::Tuple(ys)) = (&l.kind, &r_.kind)
            && xs.len() == ys.len()
            && xs.iter().zip(ys).any(|(x, y)| cmp_place(&x.value) && cmp_place(&y.value))
        {
            let (mut ta, mut tb) = (ThinVec::new(), ThinVec::new());
            for (x, y) in xs.iter().zip(ys) {
                let c = self.operand_ctx(&[&x.value, &y.value], None);
                let (vx, vy) = (self.expr_with(&x.value, c.as_ref()), self.expr_with(&y.value, c.as_ref()));
                if cmp_place(&x.value) && cmp_place(&y.value) {
                    let (sx, sy) = (vx.span, vy.span);
                    ta.push(self.rb.addr_of(false, vx, sx));
                    tb.push(self.rb.addr_of(false, vy, sy));
                } else {
                    ta.push(vx);
                    tb.push(vy);
                }
            }
            let (lsp, rsp) = (self.sp(l.span), self.sp(r_.span));
            let (a, b) = (self.rb.tuple(ta, lsp), self.rb.tuple(tb, rsp));
            return Err(self.compare(op, a, b, op_sp, sp));
        }
        Ok((lc, rc, user))
    }

    /// Is `e` a value of a generic collection (`c` with `C: Collection`, or `self` in an
    /// `extension Collection`)? Its subscript and `for … in` go through `::rustyswift_rt::Collection` (#330).
    pub fn is_generic_collection(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::SelfValue => self.collection_self || self.sequence_self,
            ExprKind::Paren(x) => self.is_generic_collection(x),
            _ if self.type_of(e).is_some_and(|t| self.opaque_collection(&t)) => true,
            _ => self.type_of(e).is_some_and(|t| match &self.norm_cow(&t).kind {
                TypeKind::Path(segs) if segs.len() == 1 && self.is_generic_name(&segs[0].name.name) => {
                    self.generic_protocols(&segs[0].name.name).iter().any(|p| super::is_collection_protocol(p))
                }
                _ => false,
            }),
        }
    }

    /// Is `e` statically a collection (an Array, a String, a range, a Set, a Dictionary, the
    /// program's own collection, a generic collection: `Some(true)`) or a sequence that is not one
    /// (`AnySequence`, a lazy or zipped sequence, the program's own sequence, a generic sequence:
    /// `Some(false)`)? `None` when its type is not known (#372).
    pub fn known_collection(&self, e: &Expr) -> Option<bool> {
        if matches!(e.kind, ExprKind::SelfValue) && (self.collection_self || self.sequence_self) {
            return Some(self.collection_self);
        }
        let t = self.type_of(e)?;
        match &self.norm_cow(&t).kind {
            TypeKind::Array(_) | TypeKind::Dictionary(..) => Some(true),
            // an opaque result, `some Sequence<Int>`
            TypeKind::Some(_) if self.opaque_sequence(&t) => Some(false),
            TypeKind::Some(_) if self.opaque_collection(&t) => Some(true),
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = segs[0].name.name.as_str();
                let coll = |ps: &[String]| ps.iter().any(|p| super::is_collection_protocol(p));
                if self.is_generic_name(n) {
                    Some(coll(&self.generic_protocols(n)))
                } else if self.ix.types.contains(n) {
                    Some(self.ix.conformances.get(n).is_some_and(|ps| coll(ps)))
                } else if matches!(n, "String" | "Substring" | "Set" | "ArraySlice" | "Range" | "ClosedRange") {
                    Some(true)
                } else if matches!(n, "AnySequence" | "AnyIterator" | "UnfoldSequence" | "StrideTo" | "StrideThrough" | "Zip2Sequence" | "EnumeratedSequence" | "PartialRangeFrom")
                    || n.starts_with("Lazy")
                {
                    Some(false)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// Is `e` a value of a type parameter constrained to Swift's `Sequence` (`s` with `S: Sequence`)?
    fn is_generic_sequence_value(&self, e: &Expr) -> bool {
        !self.ix.protocols.contains_key("Sequence")
            && self.type_of(e).is_some_and(|t| {
                self.opaque_sequence(&t)
                    || matches!(&self.norm_cow(&t).kind, TypeKind::Path(segs) if segs.len() == 1
                        && self.is_generic_name(&segs[0].name.name)
                        && self.generic_protocols(&segs[0].name.name).iter().any(|p| p == "Sequence"))
            })
    }

    /// Is `e` a value of one of the function's type parameters (`s` with `S: Sequence`), or of
    /// an opaque `some Sequence` result?
    fn is_generic_value(&self, e: &Expr) -> bool {
        !matches!(e.kind, ExprKind::SelfValue)
            && self.type_of(e).is_some_and(|t| {
                self.opaque_sequence(&t) || matches!(&self.norm_cow(&t).kind, TypeKind::Path(segs) if segs.len() == 1 && self.is_generic_name(&segs[0].name.name))
            })
    }

    /// `some Sequence` / `some Sequence<Int>`: an opaque function result, a Rust `impl Sequence`
    /// that the standard library's algorithms reach through `SeqRef`, as a generic `S: Sequence`'s.
    /// A type parameter constrained to Swift's `Sequence` or a collection protocol only, or an
    /// opaque `some Sequence<T>` / `some Collection<T>`.
    fn std_sequence_type(&self, t: &Type) -> bool {
        if self.opaque_sequence(t) || self.opaque_collection(t) {
            return true;
        }
        let std = |p: &String| (p == "Sequence" || super::is_collection_protocol(p)) && !self.ix.protocols.contains_key(p);
        matches!(&self.norm_cow(t).kind, TypeKind::Path(segs) if segs.len() == 1
            && self.is_generic_name(&segs[0].name.name)
            && { let ps = self.generic_protocols(&segs[0].name.name); !ps.is_empty() && ps.iter().all(std) })
    }

    /// `some Collection<T>` (or a refinement of it): an opaque function result.
    pub fn opaque_collection(&self, t: &Type) -> bool {
        matches!(&self.norm_cow(t).kind, TypeKind::Some(ps) if ps.len() == 1
            && crate::index::type_head_name(&ps[0]).is_some_and(|n| super::is_collection_protocol(&n) && !self.ix.protocols.contains_key(&n)))
    }

    /// The element type of an opaque `some Collection<T>`: `T`.
    fn opaque_collection_elem(&self, t: &Type) -> Option<Type> {
        match &self.norm_cow(t).kind {
            TypeKind::Some(ps) if ps.len() == 1 && self.opaque_collection(t) => match &ps[0].kind {
                TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.len() == 1 => Some(segs[0].generic_args[0].clone()),
                _ => None,
            },
            _ => None,
        }
    }

    /// The runtime collection trait providing `method` (a lowered name) on `base`, a value of an
    /// opaque `some Collection<T>` result: reached by path, as the traits are not in the prelude.
    fn opaque_collection_trait(&self, base: &Expr, method: &str) -> Option<&'static str> {
        if !self.type_of(base).is_some_and(|t| self.opaque_collection(&t)) {
            return None;
        }
        super::collection_method_trait(method)
    }

    fn opaque_sequence(&self, t: &Type) -> bool {
        matches!(&self.norm_cow(t).kind, TypeKind::Some(ps) if ps.len() == 1 && crate::index::type_head_name(&ps[0]).as_deref() == Some("Sequence"))
    }

    /// `for x in borrow ring` over the program's own collection type (#330): iterated by its
    /// indices through `::rustyswift_rt::Collection`, so the loop leaves it usable.
    pub fn borrowed_user_collection<'e>(&self, e: &'e Expr) -> Option<&'e Expr> {
        let ExprKind::Ownership(OwnershipOp::Borrow, x) = &e.kind else { return None };
        let Some(Recv::Crate(owner)) = self.type_of(x).map(|t| self.recv_of(&t)) else { return None };
        super::user_collection_trait(self.ix, &owner, "ts_count").map(|_| &**x)
    }

    /// `::rustyswift_rt::Collection::ts_elems(&c)`: a generic collection's elements, by value.
    pub fn collection_elems(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        // `for x in self` in an `extension Sequence`: `::rustyswift_rt::SequenceView::ts_elems(self)` (#372)
        if matches!(e.kind, ExprKind::SelfValue) && self.sequence_self {
            let s = self.rb.expr_ident("self", sp);
            // (the standard library's: `::rustyswift_rt::SwiftElements::ts_elems(self)`, #470)
            let view = if self.core_sequence_self { "SwiftElements" } else { "SequenceView" };
            return self.rb.call_global(&["rustyswift_rt", view, "ts_elems"], thin_vec![s], sp);
        }
        let b = if matches!(e.kind, ExprKind::SelfValue) { self.rb.expr_ident("self", sp) } else {
            let p = self.place(e, false);
            let psp = p.span;
            self.rb.addr_of(false, p, psp)
        };
        self.rb.call_global(&["rustyswift_rt", "Collection", "ts_elems"], thin_vec![b], sp)
    }

    /// The sequence of a `for` loop (or of `Array(s)`): `::rustyswift_rt::ForIn::new(e).ts_iter()`.
    /// A String yields its `Character`s; anything else keeps Rust's `IntoIterator`.
    pub fn for_in_iter(&mut self, e: PExpr) -> PExpr {
        let sp = e.span;
        let w = self.rb.call_global(&["rustyswift_rt", "ForIn", "new"], thin_vec![e], sp);
        self.rb.method(w, "ts_iter", sp, ThinVec::new(), sp)
    }

    /// Swift's comparison operators: `a == b` → `::rustyswift_rt::Cmp(&a, &b).ts_eq()` (`ts_ne`,
    /// `ts_lt`, …). Text operands compare by canonical equivalence; anything else falls back to
    /// exactly `PartialEq`/`PartialOrd` (see `docs/DESIGN.md`, "Unicode strings").
    pub fn compare(&mut self, op: BinOp, a: PExpr, b: PExpr, op_sp: rustc_span::Span, sp: rustc_span::Span) -> PExpr {
        let m = match op {
            BinOp::Eq => "ts_eq",
            BinOp::Ne => "ts_ne",
            BinOp::Lt => "ts_lt",
            BinOp::Le => "ts_le",
            BinOp::Gt => "ts_gt",
            _ => "ts_ge",
        };
        let (asp, bsp) = (a.span, b.span);
        let ar = self.rb.addr_of(false, a, asp);
        let br = self.rb.addr_of(false, b, bsp);
        let c = self.rb.call_global(&["rustyswift_rt", "Cmp"], thin_vec![ar, br], sp);
        self.rb.method(c, m, op_sp, ThinVec::new(), sp)
    }

    /// An Array operand of `+`: an array literal, or a value known to be an Array.
    pub(super) fn is_array_operand(&self, e: &Expr) -> bool {
        // a known type decides (memoized, so a long `a + b + …` chain is not walked at every link)
        if let Some(t) = self.type_of(e) {
            return matches!(self.norm_cow(&t).kind, TypeKind::Array(_));
        }
        matches!(e.kind, ExprKind::Array(_))
            || matches!(&e.kind, ExprKind::Binary(BinOp::Add, a, b) if self.is_array_operand(a) || self.is_array_operand(b))
            || matches!(&e.kind, ExprKind::Paren(i) if self.is_array_operand(i))
            || self.type_of(e).is_some_and(|t| matches!(self.norm_cow(&t).kind, TypeKind::Array(_)))
    }

    /// An operand of Array `+`/`+=`: a named value is borrowed (`&xs`), anything else is moved.
    fn concat_operand(&mut self, e: &Expr, ty: Option<&Type>) -> PExpr {
        // `animals += dogs`, `objects += boxes`: the elements upcast
        if let Some(t) = ty
            && let Some(v) = self.hier_array_upcast(e, t, false, self.sp(e.span))
        {
            return v;
        }
        if cmp_place(e) {
            let p = self.place(e, false);
            let psp = p.span;
            self.rb.addr_of(false, p, psp)
        } else {
            self.expr_with(e, ty)
        }
    }

    /// A `String` operand of `+`: a string literal, or a value the type environment knows is a `String`.
    /// Could a value of type `t` be a `String` (unknown, or a type parameter such as a generic
    /// class's `T`), so that `x += "!"` is text concatenation?
    fn maybe_text(&self, t: &Type) -> bool {
        match &self.norm_cow(t).kind {
            TypeKind::Infer => true,
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = &segs[0].name.name;
                n == "String" || !self.ix.types.contains(n) && builtin_type(n).is_none()
            }
            _ => false,
        }
    }

    /// An operand of one of the program's types (`"#" + tag` with a user
    /// `static func + (lhs: String, rhs: Tag) -> Tag`): not a `String` concatenation.
    #[inline(never)]
    fn program_type_operand(&self, e: &Expr) -> bool {
        self.type_of(e).and_then(|t| crate::index::type_head_name(&self.norm_ty(&t))).is_some_and(|n| n != "String" && n != "Substring" && self.ix.types.contains(&n))
    }

    fn is_string_operand(&self, e: &Expr) -> bool {
        matches!(e.kind, ExprKind::Str(_)) || self.type_of(e).is_some_and(|t| self.is_type_named(&t, "String") || self.is_type_named(&t, "Substring"))
    }

    /// A closure over one `Character` returning `Bool`, passed as a Rust `str`
    /// pattern: `{ $0.isNumber }`, `{ c in c == "," }`, `{ (c: Character) in … }` (not one over a
    /// `Unicode.Scalar`, which is Rust's `char` already) (#427)
    fn character_predicate(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Closure(c) => match &c.params {
                None => true,
                Some(ps) => matches!(ps.as_slice(), [p] if p.ty.as_ref().is_none_or(|t| self.is_type_named(t, "Character"))),
            },
            _ => false,
        }
    }

    // ───────────────────────────────────────────── strings & print

    fn string(&mut self, parts: &[StrPart], sp: rustc_span::Span) -> PExpr {
        if parts.iter().all(|p| matches!(p, StrPart::Lit(_))) {
            let s: String = parts.iter().map(|p| if let StrPart::Lit(s) = p { s.as_str() } else { "" }).collect();
            let lit = self.rb.str_lit(&s, sp);
            return self.to_string_call(lit, sp);
        }
        // { let mut __s = String::new(); __s.push_str(..); …; __s }
        let tmp = self.gensym("s");
        let mut stmts = ThinVec::new();
        let new = self.rb.call_global(&["std", "string", "String", "new"], ThinVec::new(), sp);
        stmts.push(self.rb.local(self.rb.pat_ident(&tmp, true, sp), None, Some(new), None, sp));
        for p in parts {
            let piece = match p {
                StrPart::Lit(s) => self.rb.str_lit(s, sp),
                StrPart::Interp(e) => {
                    let d = self.describe(e);
                    let dsp = d.span;
                    self.rb.addr_of(false, d, dsp)
                }
            };
            let psp = piece.span;
            let push = self.rb.method(self.rb.expr_ident(&tmp, sp), "push_str", psp, thin_vec![piece], psp);
            stmts.push(self.rb.semi(push));
        }
        stmts.push(self.rb.tail(self.rb.expr_ident(&tmp, sp)));
        self.rb.block_expr(self.rb.block(stmts, sp), None)
    }

    /// `(&::rustyswift_rt::Describe(&(e))).ts_describe()` – Display, else Debug.
    fn describe(&mut self, e: &Expr) -> PExpr {
        let sp = self.sp(e.span);
        if let Some((labels, wrap)) = self.tuple_labels_of(e) {
            return self.describe_labeled(e, &labels, wrap, sp);
        }
        if (self.describe_any && self.param_rooted(e)) || self.protocol_assoc_rooted(e) || self.opaque_assoc_rooted(e) {
            let v = self.expr(e);
            let r = self.rb.addr_of(false, v, sp);
            return self.rb.call_global(&["rustyswift_rt", "ts_describe_any"], thin_vec![r], sp);
        }
        self.note_describe_need(e);
        let v = self.expr(e);
        self.describe_value(v, sp)
    }

    /// `nodes as! [City]`, `as? [City]`, `is [City]` with `nodes: [any Node]` (or a superclass's
    /// Array): each element cast as its own `as!` / `as?` / `is` would be. `as?` gives `nil`
    /// unless every element casts.
    fn array_downcast(&mut self, inner: &Expr, kind: CastKind, ty: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        let TypeKind::Array(target) = &self.norm_cow(ty).kind else { return None };
        let target = (**target).clone();
        let src = self.type_of(inner).map(|t| self.norm_ty(&t))?;
        let TypeKind::Array(_) = src.kind else { return None };
        let at = ty.span;
        let el = Expr { kind: ExprKind::Cast(Box::new(Expr { kind: ExprKind::Dollar(0, at), span: at }), kind, target), span: at };
        let clo = Closure {
            key_path: None,
            global_actor: None,
            sendable: false,
            captures: vec![],
            params: None,
            effects: Default::default(),
            ret: None,
            body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(el), span: at }], span: at },
        };
        let method = if kind == CastKind::Is { "allSatisfy" } else { "map" };
        let call = Expr {
            kind: ExprKind::Call(
                Box::new(Expr { kind: ExprKind::Member(Box::new(inner.clone()), Ident { name: method.into(), span: at }), span: at }),
                vec![Arg { label: None, value: Expr { kind: ExprKind::Closure(Box::new(clo)), span: at }, span: at }],
            ),
            span: at,
        };
        let v = self.expr(&call);
        if kind != CastKind::AsOptional {
            return Some(v);
        }
        // `[T?]` → `Option<[T]>`
        let it = self.rb.call_global(&["std", "iter", "IntoIterator", "into_iter"], thin_vec![v], sp);
        let mut vec = self.rb.global_path(&["std", "vec"], sp);
        vec.segments.push(self.rb.segment("Vec", sp, Some(thin_vec![self.rb.ty_infer(sp)])));
        let mut opt = self.rb.global_path(&["std", "option"], sp);
        opt.segments.push(self.rb.segment("Option", sp, Some(thin_vec![self.rb.ty_path(vec)])));
        let opt = self.rb.ty_path(opt);
        let mut path = self.rb.global_path(&["std", "iter", "Iterator"], sp);
        path.segments.push(self.rb.segment("collect", sp, Some(thin_vec![opt])));
        Some(self.rb.call(self.rb.expr_path(path), thin_vec![it], sp))
    }

    /// `make().render(s)` with `make() -> some Renderer`: a requirement's result of an opaque
    /// receiver is an associated type known only to the compiler, printed through
    /// `ts_describe_any` (its concrete type's description).
    pub(super) fn opaque_assoc_rooted(&self, e: &Expr) -> bool {
        let recv = match &e.kind {
            ExprKind::Call(f, _) => match &f.kind {
                ExprKind::Member(r, _) => r,
                _ => return false,
            },
            ExprKind::Member(r, _) => r,
            ExprKind::Ident(id, _) => return self.fns.last().is_some_and(|f| f.opaque_assoc_locals.contains(&id.name)),
            _ => return false,
        };
        let Some(rt) = self.type_of(recv) else { return false };
        if !matches!(self.norm_cow(&rt).kind, TypeKind::Some(_)) {
            return false;
        }
        // (a result the requirement declares concretely, `-> String`, prints as usual)
        self.type_of(e).is_none_or(|t| super::key_path::has_infer(&t))
    }

    /// Is the type whose member is being lowered a struct or an enum (a value `self`)?
    fn value_self_type(&self) -> bool {
        self.self_types.last().is_some_and(|t| (self.ix.structs.contains_key(t) && !self.is_class(t)) || self.ix.enums.contains_key(t))
    }

    /// In a protocol's default member: is `e`'s type an associated type of the protocol (`id`
    /// with `associatedtype ID: Hashable`), or built from one? Its type is only known per
    /// conforming type, so it prints through `ts_describe_any`.
    fn protocol_assoc_rooted(&self, e: &Expr) -> bool {
        let Some(t) = self.type_of(e) else { return false };
        let names = self.self_assoc_names();
        if names.is_empty() {
            return false;
        }
        let mut own: crate::fx::HashMap<String, Vec<String>> = names.into_iter().map(|a| (a, vec![])).collect();
        own.insert("Self".into(), vec![]);
        let mut found = Vec::new();
        collect_param_rooted(&t, &own, &mut found);
        found.iter().any(|f| matches!(&f.kind, TypeKind::Path(segs) if segs.iter().any(|s| s.name.name != "Self")))
    }

    /// In a protocol's own members (its default implementations): the associated types of
    /// the protocol and of those it refines.
    fn self_assoc_names(&self) -> Vec<String> {
        let Some(p) = self.self_types.last() else { return vec![] };
        let Some(ix) = self.protocol_index(p) else { return vec![] };
        ix.owners_for(p).iter().filter_map(|o| ix.protocols.get(o)).flat_map(|i| i.assoc_types.iter().cloned()).collect()
    }

    /// Is `e`'s type rooted in a type parameter the enclosing function tracks for printing?
    fn param_rooted(&self, e: &Expr) -> bool {
        let Some((own, _)) = self.describe_needs.last() else {
            // (a conditional extension's members: a bare type parameter)
            return self.type_of(e).and_then(|t| crate::index::type_head_name(&t)).is_some_and(|n| self.is_generic_name(n.as_str()));
        };
        let Some(t) = self.type_of(e).or_else(|| self.assoc_member_type(e, own)) else { return false };
        let mut found = Vec::new();
        collect_param_rooted(&t, own, &mut found);
        !found.is_empty()
    }

    /// Swift prints any value; Rust needs a bound. When `e`'s type is a generic parameter of
    /// the function being lowered (`T`) or an associated type of one (`C.Item`) and carries
    /// no `CustomStringConvertible` constraint, record it so the function gets
    /// `where T: ::rustyswift_rt::SwiftDescription` (#216).
    pub(super) fn note_describe_need(&mut self, e: &Expr) {
        let Some((own, _)) = self.describe_needs.last() else { return };
        let t = match self.type_of(e) {
            Some(t) => t,
            None => match self.assoc_member_type(e, own) {
                Some(t) => t,
                None => return,
            },
        };
        let mut found = Vec::new();
        collect_param_rooted(&t, own, &mut found);
        let needs = &mut self.describe_needs.last_mut().unwrap().1;
        for t in found {
            if !needs.iter().any(|n| path_key(n) == path_key(&t)) {
                needs.push(t);
            }
        }
    }

    /// `c.item(at: i)` / `c.first` where `c: C` and `C: P`: the requirement's declared type,
    /// with `Item` / `Self.Item` (an associated type of `P`) read as `C.Item`.
    fn assoc_member_type(&self, e: &Expr, own: &crate::fx::HashMap<String, Vec<String>>) -> Option<Type> {
        let (base, name) = match &e.kind {
            ExprKind::Call(callee, _) => match &callee.kind {
                ExprKind::Member(b, n) => (b, n),
                _ => return None,
            },
            ExprKind::Member(b, n) => (b, n),
            _ => return None,
        };
        let bt = self.type_of(base)?;
        let TypeKind::Path(segs) = &bt.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let protos = own.get(&seg.name.name)?;
        for p in protos {
            let info = self.ix.protocols.get(p)?;
            let declared = match &e.kind {
                ExprKind::Call(_, args) => self.method_on(p, &name.name, args).and_then(|f| f.ret),
                _ => self.ix.property_type(p, &name.name).cloned(),
            };
            let Some(r) = declared else { continue };
            let assoc = match &r.kind {
                TypeKind::Path(ss) if ss.len() == 1 && info.assoc_types.contains(&ss[0].name.name) => ss[0].name.clone(),
                TypeKind::Path(ss) if ss.len() == 2 && ss[0].name.name == "Self" && info.assoc_types.contains(&ss[1].name.name) => ss[1].name.clone(),
                _ => continue,
            };
            let mk = |n: Ident| PathSegment { name: n, generic_args: vec![] };
            return Some(Type { kind: TypeKind::Path(vec![mk(seg.name.clone()), mk(assoc)]), span: e.span });
        }
        None
    }

    /// The element labels of `e` when its type is a labeled tuple of 2 to 6 elements, an array
    /// of them or an optional one, with the runtime wrapper that prints it (`labeled.rs`).
    fn tuple_labels_of(&self, e: &Expr) -> Option<(Vec<Option<String>>, &'static str)> {
        let t = self.norm_ty(&self.type_of(e)?);
        let labeled = |t: &Type| match &self.norm_cow(t).kind {
            TypeKind::Tuple(ts, ls) if ls.iter().any(Option::is_some) && (2..=6).contains(&ts.len()) => Some(ls.clone()),
            _ => None,
        };
        let seq = |t: &Type| match &self.norm_cow(t).kind {
            TypeKind::Array(el) => labeled(el),
            _ => None,
        };
        match &t.kind {
            TypeKind::Array(el) if let Some(ls) = seq(el) => Some((ls, "LabeledSeqSeq")),
            TypeKind::Dictionary(_, v) => seq(v).map(|ls| (ls, "LabeledMapSeq")),
            TypeKind::Array(el) => labeled(el).map(|ls| (ls, "LabeledSeq")),
            TypeKind::Optional(el) => labeled(el).map(|ls| (ls, "LabeledOpt")),
            _ => labeled(&t).map(|ls| (ls, "Labeled")),
        }
    }

    /// `{ use ::rustyswift_rt::labeled::*; (&Labeled(&["a", "b"], &(e))).ts_labeled() }`:
    /// Swift prints a labeled tuple as `(a: 1, b: 2)`.
    fn describe_labeled(&mut self, e: &Expr, labels: &[Option<String>], wrap: &str, sp: rustc_span::Span) -> PExpr {
        let v = self.expr(e);
        let ls: ThinVec<PExpr> = labels.iter().map(|l| self.rb.str_lit(l.as_deref().unwrap_or(""), sp)).collect();
        let ls = self.rb.addr_of(false, self.rb.array(ls, sp), sp);
        let v = self.rb.addr_of(false, v, sp);
        let w = self.rb.call_global(&["rustyswift_rt", "labeled", wrap], thin_vec![ls, v], sp);
        let w = self.rb.paren(self.rb.addr_of(false, w, sp), sp);
        let call = self.rb.method(w, "ts_labeled", sp, ThinVec::new(), sp);
        let imp = self.rb.item_stmt(self.rb.use_glob(&["rustyswift_rt", "labeled"], sp));
        self.rb.block_expr(self.rb.block(thin_vec![imp, self.rb.tail(call)], sp), None)
    }

    fn describe_value(&mut self, v: PExpr, sp: rustc_span::Span) -> PExpr {
        let r = self.rb.addr_of(false, v, sp);
        let d = self.rb.call_global(&["rustyswift_rt", "Describe"], thin_vec![r], sp);
        let dr = self.rb.addr_of(false, d, sp);
        let p = self.rb.paren(dr, sp);
        self.rb.method(p, "ts_describe", sp, ThinVec::new(), sp)
    }

    /// `debugPrint(x)`: like `print`, but each item is its `debugDescription`
    /// → `(&::rustyswift_rt::DebugDescribe(&x)).ts_debug_describe()`.
    fn debug_describe(&mut self, e: &Expr) -> PExpr {
        let sp = self.sp(e.span);
        if let Some((labels, wrap)) = self.tuple_labels_of(e) {
            return self.describe_labeled(e, &labels, wrap, sp);
        }
        let v = self.expr(e);
        let r = self.rb.addr_of(false, v, sp);
        let d = self.rb.call_global(&["rustyswift_rt", "DebugDescribe"], thin_vec![r], sp);
        let p = self.rb.paren(self.rb.addr_of(false, d, sp), sp);
        self.rb.method(p, "ts_debug_describe", sp, ThinVec::new(), sp)
    }

    /// `print(a, b, separator: ", ", terminator: "")`
    fn print(&mut self, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        self.print_with(args, false, sp)
    }

    fn print_with(&mut self, args: &[Arg], debug: bool, sp: rustc_span::Span) -> PExpr {
        let fname = if debug { "debugPrint" } else { "print" };
        let mut items = vec![];
        let mut sep: Option<&Expr> = None;
        let mut term: Option<&Expr> = None;
        for a in args {
            match a.label.as_ref().map(|l| l.name.as_str()) {
                None => items.push(&a.value),
                Some("separator") => sep = Some(&a.value),
                Some("terminator") => term = Some(&a.value),
                Some(other) => {
                    let lsp = a.label.as_ref().map(|l| l.span).unwrap_or(a.span);
                    self.err(lsp, format!("`{fname}` has no parameter labeled `{other}`"));
                }
            }
        }
        let tmp = self.gensym("p");
        let mut stmts = ThinVec::new();
        let new = self.rb.call_global(&["std", "string", "String", "new"], ThinVec::new(), sp);
        stmts.push(self.rb.local(self.rb.pat_ident(&tmp, true, sp), None, Some(new), None, sp));
        for (i, it) in items.iter().enumerate() {
            if i > 0 {
                let s = match sep {
                    Some(s) => {
                        let v = self.expr(s);
                        let vsp = v.span;
                        self.rb.addr_of(false, v, vsp)
                    }
                    None => self.rb.str_lit(" ", sp),
                };
                let push = self.rb.method(self.rb.expr_ident(&tmp, sp), "push_str", sp, thin_vec![s], sp);
                stmts.push(self.rb.semi(push));
            }
            let d = if debug { self.debug_describe(it) } else { self.describe(it) };
            let dsp = d.span;
            let r = self.rb.addr_of(false, d, dsp);
            let push = self.rb.method(self.rb.expr_ident(&tmp, sp), "push_str", dsp, thin_vec![r], dsp);
            stmts.push(self.rb.semi(push));
        }
        let mac = match term {
            None => {
                let tts = vec![self.rb.tok_str("{}", sp), self.rb.tok(TokenKind::Comma, sp), self.rb.tok_ident(&tmp, sp)];
                self.rb.mac_expr(&["std", "println"], tts, sp)
            }
            Some(t) => {
                let tv = self.expr(t);
                let ttmp = self.gensym("t");
                stmts.push(self.rb.local(self.rb.pat_ident(&ttmp, false, sp), None, Some(tv), None, sp));
                let tts = vec![
                    self.rb.tok_str("{}{}", sp),
                    self.rb.tok(TokenKind::Comma, sp),
                    self.rb.tok_ident(&tmp, sp),
                    self.rb.tok(TokenKind::Comma, sp),
                    self.rb.tok_ident(&ttmp, sp),
                ];
                self.rb.mac_expr(&["std", "print"], tts, sp)
            }
        };
        stmts.push(self.rb.semi(mac));
        self.rb.block_expr(self.rb.block(stmts, sp), None)
    }

    // ───────────────────────────────────────────── calls

    fn call(&mut self, callee: &Expr, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        if let ExprKind::Ident(id, g) = &callee.kind
            && g.is_empty()
            && let Some(names) = self.fns.iter().rev().find_map(|f| f.nested_outer_generics.get(&id.name)).cloned()
            && self.fns.last().is_none_or(|f| !f.vars.contains_key(&id.name))
        {
            let gargs: Vec<Type> = names.iter().map(|n| crate::index::named_type(n)).collect();
            let callee = Expr { kind: ExprKind::Ident(id.clone(), gargs), ..callee.clone() };
            return self.call(&callee, args, expected, sp);
        }
        if let Some(v) = self.call_hooks(callee, args, expected, sp) {
            return v;
        }
        self.call_kind(callee, args, expected, sp)
    }

    /// Split out of `call` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn call_hooks(&mut self, callee: &Expr, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> Option<PExpr> {
        // a member of an `any P` (with associated types) it cannot use (`assoc_exist.rs`)
        if let ExprKind::Member(base, name) = &callee.kind
            && self.pat_member_error(base, name, args)
        {
            return Some(self.rb.err_expr(sp));
        }
        // `let f: (Int) -> Int = { …; return localFunc }()`: a closure called at once returns
        // the function type expected of the call (a stored closure), as if it were written
        // `{ () -> (Int) -> Int in … }()`
        if let ExprKind::Closure(c) = &callee.kind
            && c.ret.is_none()
            && let Some(t) = expected
            && matches!(self.norm_ty(t).kind, TypeKind::Function { .. })
        {
            let mut c = (**c).clone();
            c.ret = Some(t.clone());
            let callee = Expr { kind: ExprKind::Closure(Box::new(c)), span: callee.span };
            return Some(self.call(&callee, args, expected, sp));
        }
        // `let q: PQ<String, Int> = PQ()`, where a default of `PQ` names its generic
        // parameters: the default's function needs them, so they are the expected type's
        if let ExprKind::Ident(id, g) = &callee.kind
            && g.is_empty()
            && self.defaults_name_generics(&id.name)
            && let Some(t) = expected.map(|t| self.norm_ty(t))
            && let TypeKind::Path(segs) = &t.kind
            && let [seg] = segs.as_slice()
            && seg.name.name == id.name
            && !seg.generic_args.is_empty()
        {
            let callee = Expr { kind: ExprKind::Ident(id.clone(), seg.generic_args.clone()), span: callee.span };
            return Some(self.call(&callee, args, expected, sp));
        }
        // `Node(key: k)` with a member `typealias Node = ListNode<Key, Value>`: its target's
        // initializer
        if let ExprKind::Ident(id, g) = &callee.kind
            && g.is_empty()
            && self.var_type(&id.name).is_none()
            && self.implicit_member(&id.name).is_none()
            && let Some(target) = self.own_member_alias(&id.name)
            && let Some(callee) = type_as_expr(&target, callee.span)
        {
            return Some(self.call(&callee, args, expected, sp));
        }
        if let Some(v) = self.task_call(callee, args, sp) {
            return Some(v);
        }

        if let Some(v) = self.stream_call(callee, args, sp) {
            return Some(v);
        }
        if let Some(v) = self.main_actor_run(callee, args, sp) {
            return Some(v);
        }
        if let Some(v) = self.task_local_call(callee, args, sp) {
            return Some(v);
        }
        if let Some(v) = self.init_delegation(callee, args, sp) {
            return Some(v);
        }
        // `reader.lines().enumerated()`: a Rust method's result, of no Swift type, may be an
        // iterator that cannot be copied (`io::Lines`); a Swift sequence keeps its
        // `enumerated()`, any other iterator is read once (`rustyswift_rt::Enumerating`)
        if let ExprKind::Member(b, n) = &callee.kind
            && n.name == "enumerated"
            && args.is_empty()
            && matches!(b.kind, ExprKind::Call(..))
            && self.type_of(b).is_none()
        {
            let bsp = self.sp(b.span);
            let v = self.expr(b);
            let w = self.rb.call_global(&["rustyswift_rt", "Enumerating", "new"], thin_vec![v], bsp);
            let w = self.rb.addr_of(false, w, bsp);
            return Some(self.rb.method(w, "ts_enumerated", self.sp(n.span), thin_vec![], sp));
        }
        // `e.copy()` on an `any P`, `copy` returning `Self` (`self_reqs.rs`)
        if let Some(v) = self.existential_self_call(callee, args, sp) {
            return Some(v);
        }
        // `s.same(b)`, a class-constrained protocol's requirement taking `Self` (`class_self.rs`)
        if let Some(v) = self.class_self_direct_call(callee, args, sp) {
            return Some(v);
        }
        // `f(&obj.p)`: one modify access to the class property for the call (`class.rs`)
        if let Some(v) = self.class_inout_call(callee, args, expected, sp) {
            return Some(v);
        }
        // `std.collections.BTreeMap<String, Int>()` is the type's `new()`; `mpsc.channel<Int>()`,
        // `std.collections.BTreeMap<String, Int>.new()`: the function, with a turbofish (#442)
        let specialized = match &callee.kind {
            ExprKind::Specialize(..) => Some((callee, None)),
            ExprKind::Member(b, n) if matches!(b.kind, ExprKind::Specialize(..)) => Some((&**b, Some(n))),
            _ => None,
        };
        if let Some((spec, member)) = specialized {
            let Some((mut p, is_type)) = self.specialized_crate_path(spec, self.sp(spec.span)) else {
                return Some(self.rb.err_expr(sp));
            };
            let csp = self.sp(callee.span);
            if let Some(n) = member {
                p.segments.push(r::PathSegment::from_ident(self.rb.ident(&n.name, self.sp(n.span))));
            } else if is_type && args.is_empty() {
                p.segments.push(r::PathSegment::from_ident(self.rb.ident("new", csp)));
            }
            let fname = p.segments.last().map(|s| s.ident.name.as_str().to_string()).unwrap_or_default();
            let lowered = self.crate_fn_args(args, false, &fname);
            return Some(self.rb.call(self.rb.expr_path(p), lowered, sp));
        }
        // `serde_json.to_string(x)`, `std.cmp.max(a, b)`: a function of a crate, by its path
        if let Some(mut path) = self.crate_path(callee).filter(|p| p.len() >= 2) {
            // `std.collections.BTreeMap()`: a Rust type called with no arguments is its `new()` (#442)
            if args.is_empty() && path.last().is_some_and(|n| n.name.chars().next().is_some_and(|c| c.is_uppercase())) {
                path.push(Ident { name: "new".into(), span: callee.span.shrink_to_hi() });
            }
            let f = self.crate_path_expr(&path, self.sp(callee.span));
            // `thread.spawn { … }`: the closure outlives the function, so it owns its captures,
            // as an `@escaping` closure does; a capture used afterwards is copied (#427)
            let names: Vec<&str> = path.iter().map(|i| i.name.as_str()).collect();
            let escaping = matches!(names.as_slice(), ["std", "thread", "spawn"]);
            let fname = path.last().map(|n| n.name.clone()).unwrap_or_default();
            let lowered = self.crate_fn_args(args, escaping, &fname);
            return Some(self.rb.call(f, lowered, sp));
        }
        // `File.open(path)` after `import std.fs.File`: an associated function of an imported Rust
        // type takes its arguments as a crate function does (moved at their last use, a string
        // literal as a `&str`)
        if let ExprKind::Member(b, n) = &callee.kind
            && let ExprKind::Ident(t, _) = &b.kind
            && self.is_imported_rust_type(b)
        {
            let csp = self.sp(callee.span);
            let path = self.rb.path(&[t.name.as_str(), n.name.as_str()], csp);
            let lowered = self.crate_fn_args(args, false, &n.name);
            return Some(self.rb.call(self.rb.expr_path(path), lowered, sp));
        }
        // `f(3)` on a value whose type declares `callAsFunction`: `f.callAsFunction(3)` (#154)
        if !matches!(callee.kind, ExprKind::Member(..) | ExprKind::SelfType)
            && self.type_ref_of(callee).is_none()
            && let Some(Recv::Crate(n)) = self.type_of(callee).map(|t| self.recv_of(&t))
            && self.ix.owners_for(&n).iter().any(|o| self.ix.type_members.get(o).is_some_and(|m| m.contains_key("callAsFunction")))
        {
            let name = Ident { name: "callAsFunction".into(), span: callee.span.shrink_to_hi() };
            let m = Expr { kind: ExprKind::Member(Box::new(callee.clone()), name), span: callee.span };
            return Some(self.call(&m, args, expected, sp));
        }
        // `listener.accepts(event)` with `var accepts: (Event) -> Bool` computed (or a protocol's
        // property requirement): the property's closure, called
        if let ExprKind::Member(b, n) = &callee.kind
            && !matches!(b.kind, ExprKind::Super)
            && self.type_ref_of(b).is_none()
            && let Some(bt) = self.type_of(b).map(|t| self.norm_ty(&t))
            && let Some(owner) = match self.recv_of(&bt) {
                Recv::Crate(o) => Some(o),
                _ => match &bt.kind {
                    TypeKind::Any(ps) => ps.first().and_then(crate::index::type_head_name),
                    _ => None,
                },
            }
            && self.ix.owners_for(&owner).iter().chain(std::iter::once(&owner)).any(|o| {
                self.ix.type_members.get(o).and_then(|m| m.get(&n.name)).is_some_and(|k| matches!(k, crate::index::MemberKind::Computed))
                    || self.ix.protocols.get(o).is_some_and(|p| p.properties.contains(&n.name))
            })
            && self.ix.owners_for(&owner).iter().chain(std::iter::once(&owner)).all(|o| {
                !self.ix.type_members.get(o).and_then(|m| m.get(&n.name)).is_some_and(|k| matches!(k, crate::index::MemberKind::Method))
            })
            && self
                .type_of(callee)
                .or_else(|| self.ix.property_type(&owner, &n.name).cloned())
                .is_some_and(|t| matches!(self.norm_cow(&t).kind, TypeKind::Function { .. }))
        {
            let p = Expr { kind: ExprKind::Paren(Box::new(callee.clone())), span: callee.span };
            return Some(self.call(&p, args, expected, sp));
        }
        // `let row: [Character] = Array(repeating: ".", count: n)`: the element type comes from
        // the expected Array type, as Swift infers it
        if let ExprKind::Ident(id, gargs) = &callee.kind
            && id.name == "Array"
            && gargs.is_empty()
            && !self.ix.types.contains("Array")
            && matches!(args, [a, c] if a.label.as_ref().is_some_and(|l| l.name == "repeating") && c.label.as_ref().is_some_and(|l| l.name == "count"))
            && let Some(TypeKind::Array(el)) = expected.map(|t| self.norm_ty(t).kind)
            && !matches!(el.kind, TypeKind::Infer)
        {
            return Some(self.construct(&TypeRef::Builtin("Array".into(), vec![*el]), args, callee.span, sp));
        }
        // `Unicode.Scalar(v)`: a nested standard type called as an initializer
        if matches!(callee.kind, ExprKind::Member(..))
            && let Some(t) = self.type_ref_of(callee)
        {
            return Some(self.construct(&t, args, callee.span, sp));
        }
        None
    }

    /// Split out of `call` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn call_kind(&mut self, callee: &Expr, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        match &callee.kind {
            ExprKind::Ident(id, gargs) if id.name == "print" && gargs.is_empty() && !self.ix.funcs_by_base.contains_key("print") => self.call_kind_ident(callee, args, sp),
            ExprKind::Ident(id, gargs) if id.name == "debugPrint" && gargs.is_empty() && !self.ix.funcs_by_base.contains_key("debugPrint") => self.call_debug_print(callee, args, sp),
            // `type(of: x)`: `::rustyswift_rt::ts_type_of(&x)`, which prints the type's name
            ExprKind::Ident(id, gargs)
                if id.name == "type"
                    && gargs.is_empty()
                    && !self.ix.funcs_by_base.contains_key("type")
                    && matches!(args, [a] if a.label.as_ref().is_some_and(|l| l.name == "of")) => self.call_type_of(callee, args, expected, sp),
            ExprKind::Ident(_, _) => self.call_ident(callee, args, expected, sp),
            ExprKind::SelfType => self.call_kind_self_type(callee, args, sp),
            // `.init(x: 1)` where a `P` is expected: `P(x: 1)`
            ExprKind::ImplicitMember(..) if let Some(v) = self.call_kind_implicit_member(callee, args, expected) => v,
            ExprKind::ImplicitMember(_) => self.call_implicit_member(callee, args, expected, sp),
            // `rule.1(x)`: a closure stored in a tuple element is called in place (#207)
            ExprKind::Member(base, name) if self.tuple_element_call(base, &name.name) => self.call_kind_member(callee, args, sp),
            ExprKind::Member(_, _) => self.method_call(callee, args, expected, sp),
            // `[Int]()`, `[String: Int]()`: empty collections
            // `[Int]()`, `[Int](seq)`, `[String: Int]()`: the sugared type is the callee
            ExprKind::Array(..) if let Some(v) = self.call_kind_array(callee, args, sp) => v,
            ExprKind::Dictionary(..) if let Some(v) = self.call_kind_dictionary(callee, args, sp) => v,
            _ => self.call_kind_other(callee, args, sp),
        }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_kind_ident(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        let ExprKind::Ident(id, gargs) = &callee.kind else { unreachable!() };
        self.print(args, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_debug_print(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        let ExprKind::Ident(id, gargs) = &callee.kind else { unreachable!() };
        self.print_with(args, true, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_type_of(&mut self, callee: &Expr, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Ident(id, gargs) = &callee.kind else { unreachable!() };
        // (`-> Any.Type`: a metatype written as a type keeps the static `Metatype<T>`)
        let expects_metatype = expected.is_some_and(|t| matches!(&t.kind, TypeKind::Path(segs) if segs.len() > 1 && segs.last().is_some_and(|s| s.name.name == "Type")));
        // `self` in a protocol extension: `Self` is not known to be printable, so the
        // name comes from Rust's (`ts_erased_type_of`)
        let erased = matches!(args[0].value.kind, ExprKind::SelfValue) && self.self_type_name().is_some_and(|n| self.ix.protocols.contains_key(&n));
        // a class reference: its dynamic class (`Puppy` in an `[Animal]`)
        let object = !erased && self.type_of(&args[0].value).is_some_and(|t| self.class_of_type(&t).is_some());
        // of a class with a metatype: the metatype, `ClassType(obj.__meta_C())` (`meta.rs`)
        if object
            && let Some(c) = self.type_of(&args[0].value).and_then(|t| self.class_of_type(&t)).filter(|c| self.is_meta_class(c))
        {
            let recv = self.object_recv(args[0].value.clone(), &c);
            return self.meta_value(&recv, sp);
        }
        // of an `any P` with static requirements: the value's own type's metatype, as
        // an `any P.Type` (`exist_meta.rs`)
        if !erased
            && !object
            && let Some(p) = self.type_of(&args[0].value).map(|t| self.norm_ty(&t)).and_then(|t| match &t.kind {
                TypeKind::Any(ps) if ps.len() == 1 => crate::index::type_head_name(&ps[0]),
                _ => self.plain_existential(&t),
            })
            && self.existential_protos.contains(&p)
            && self.clone_protos.contains(&p)
        {
            // (`&dyn P`, whether the value is the `Box<dyn P>` or a reference to it)
            let v = self.place(&args[0].value, false);
            let vsp = v.span;
            let r = self.rb.addr_of(false, v, vsp);
            let dynp = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(self.rb.path(&[&p], vsp), false)], vsp);
            let mut f = self.rb.global_path(&["rustyswift_rt", "unref"], vsp);
            f.segments.push(self.rb.segment("ts_box_ref", vsp, Some(thin_vec![dynp, self.rb.ty_infer(vsp)])));
            let obj = self.rb.call(self.rb.expr_path(f), thin_vec![r], vsp);
            let glue = format!("__TsClone_{p}");
            let m = format!("__ts_meta_{p}");
            return self.rb.call(self.rb.expr_path(self.rb.path(&[&glue, &m], sp)), thin_vec![obj], sp);
        }
        // of an `Any`: the boxed value's type (`SwiftAny::ts_type_name`); not where an
        // `Any.Type` is expected (the static metatype, `Metatype<Box<dyn SwiftAny>>`)
        if !erased
            && !object
            && !expects_metatype
            && self.type_of(&args[0].value).map(|t| self.norm_ty(&t)).is_some_and(|t| matches!(&t.kind, TypeKind::Path(segs) if matches!(segs.as_slice(), [s] if s.name.name == "Any" && s.generic_args.is_empty())))
            && !self.ix.types.contains("Any")
            && !self.is_generic_name("Any")
        {
            let vsp = self.sp(args[0].value.span);
            let dynp = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "SwiftAny"], vsp), false)], vsp);
            let obj = self.dyn_operand(&args[0].value, dynp);
            let name = self.rb.call(self.rb.expr_path(self.rb.global_path(&["rustyswift_rt", "SwiftAny", "ts_type_name"], sp)), thin_vec![obj], sp);
            return self.rb.call_global(&["rustyswift_rt", "ts_erased_type_named"], thin_vec![name], sp);
        }
        // of another `any P`: the name of the value's own type (`__ts_type_name_P`)
        if !erased
            && !object
            && let Some(p) = self.type_of(&args[0].value).map(|t| self.norm_ty(&t)).and_then(|t| match &t.kind {
                TypeKind::Any(ps) if ps.len() == 1 => crate::index::type_head_name(&ps[0]),
                _ => self.plain_existential(&t),
            })
            && self.clone_protos.contains(&p)
            && !expects_metatype
        {
            let vsp = self.sp(args[0].value.span);
            let dynp = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(self.rb.path(&[&p], vsp), false)], vsp);
            let obj = self.dyn_operand(&args[0].value, dynp);
            let glue = format!("__TsClone_{p}");
            let m = format!("__ts_type_name_{p}");
            let name = self.rb.call(self.rb.expr_path(self.rb.path(&[&glue, &m], sp)), thin_vec![obj], sp);
            return self.rb.call_global(&["rustyswift_rt", "ts_erased_type_named"], thin_vec![name], sp);
        }
        let v = self.place(&args[0].value, false);
        let v = self.plain_operand(&args[0].value, v);
        let vsp = v.span;
        let r = self.rb.addr_of(false, v, vsp);
        let f = if erased {
            "ts_erased_type_of"
        } else if object {
            "ts_object_type_of"
        } else {
            "ts_type_of"
        };
        self.rb.call_global(&["rustyswift_rt", f], thin_vec![r], sp)
    }

    /// `&dyn P` (or `&dyn SwiftAny`) of an existential operand: a `borrowing` parameter is one
    /// already; an owned or borrowed box goes through `ts_box_ref`.
    fn dyn_operand(&mut self, e: &Expr, dynp: Box<r::Ty>) -> PExpr {
        let vsp = self.sp(e.span);
        if let ExprKind::Ident(id, g) = &e.kind
            && g.is_empty()
            && self.fns.last().is_some_and(|f| f.borrow_params.contains(&id.name) && f.deref_names.contains(&id.name))
        {
            return self.rb.expr_ident(&id.name, vsp);
        }
        let v = self.place(e, false);
        let r = self.rb.addr_of(false, v, vsp);
        let mut f = self.rb.global_path(&["rustyswift_rt", "unref"], vsp);
        f.segments.push(self.rb.segment("ts_box_ref", vsp, Some(thin_vec![dynp, self.rb.ty_infer(vsp)])));
        self.rb.call(self.rb.expr_path(f), thin_vec![r], vsp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_ident(&mut self, callee: &Expr, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Ident(id, gargs) = &callee.kind else { unreachable!() };
        // a lifted nested function: its captures go along (`lifted.rs`)
        if gargs.is_empty() {
            match self.lifted_call(id, args) {
                Some(super::lifted::LiftedCall::Call(callee2, args2)) => {
                    let saved = self.lowering_lifted_call.replace(id.span);
                    let mut c = self.call(&callee2, &args2, expected, sp);
                    self.lowering_lifted_call = saved;
                    if self.fns.iter().rev().find_map(|f| f.lifted_fns.get(&id.name)).is_some_and(|l| l.with_self) {
                        self.add_self_arg(&mut c, &id.name);
                    }
                    return c;
                }
                Some(super::lifted::LiftedCall::Shadowed(n)) => {
                    self.err(
                        id.span,
                        format!("`{}` uses the outer `{n}`, which a local `{n}` shadows here; rustyswift passes it to the nested function by name, so rename one of them", id.name),
                    );
                    return self.rb.err_expr(sp);
                }
                None => {}
            }
        }
        if gargs.is_empty()
            && let Some(k) = self.implicit_member_of(id)
        {
            let base = self.implicit_base(k, &id.name, id.span);
            let callee2 = Expr { kind: ExprKind::Member(Box::new(base), id.clone()), span: callee.span };
            return self.call(&callee2, args, expected, sp);
        }
        if gargs.is_empty() && self.instance_in_static(id) {
            let f = self.rb.expr_ident(&id.name, sp);
            return self.rb.call(f, ThinVec::new(), sp);
        }
        if id.name == "ObjectIdentifier" && gargs.is_empty() && !self.ix.types.contains("ObjectIdentifier") {
            return self.object_identifier(args, sp);
        }
        if let Some(t) = self.type_ref_of_ident(id, gargs) {
            return self.construct(&t, args, callee.span, sp);
        }
        if self.fns.last().is_some_and(|f| f.deref_names.contains(&id.name) || f.locals.contains(&id.name))
            || (gargs.is_empty() && self.global_cell(&id.name).is_some())
        {
            // a function-typed local, parameter or global variable (#220)
            let ptys = match self.var_type(&id.name).map(|t| t.kind) {
                Some(TypeKind::Function { params, .. }) if params.len() == args.len() => params.into_iter().map(Some).collect(),
                _ => vec![Some(infer_ty()); args.len()],
            };
            let throws = self.in_known_try()
                && matches!(self.var_type(&id.name).map(|t| t.kind), Some(TypeKind::Function { effects, .. }) if effects.throws.is_some());
            let is_async = matches!(self.var_type(&id.name).map(|t| self.norm_ty(&t).kind), Some(TypeKind::Function { effects, .. }) if effects.is_async);
            let f = self.expr(callee);
            // a `borrowing` parameter (`(borrowing T, borrowing T) -> Bool`, the standard
            // library's comparators) is lent its argument, `&e`, never a copy
            let a: ThinVec<_> = args
                .iter()
                .zip(ptys)
                .map(|(a, t)| match t.as_ref().map(|t| &t.kind) {
                    Some(TypeKind::Path(s)) if s.len() == 1 && s[0].name.name == rustyswift_syntax::ast::BORROWING_TYPE => {
                        let asp = self.sp(a.value.span);
                        let p = self.place(&a.value, false);
                        self.rb.addr_of(false, p, asp)
                    }
                    _ => self.expr_with(&a.value, t.as_ref()),
                })
                .collect();
            // `f(f(x))` on an `impl FnMut` parameter: the inner call finishes first
            let names = vec![id.name.clone()];
            if args.iter().any(|a| expr_mentions(&a.value, &names)) {
                let mut st = ThinVec::new();
                let vals = a.into_iter().map(|v| self.hoist(v, &mut st, sp)).collect();
                let c = self.rb.call(f, vals, sp);
                let c = self.awaited(c, is_async, sp);
                let c = if throws { self.apply_try_inner(c, sp) } else { c };
                st.push(self.rb.tail(c));
                return self.rb.block_expr(self.rb.block(st, sp), None);
            }
            let c = self.rb.call(f, a, sp);
            let c = self.awaited(c, is_async, sp);
            return if throws { self.apply_try_inner(c, sp) } else { c };
        }
        self.generic_call_expected = expected.cloned();
        // a nested function (not in the index): its collection-literal arguments take its
        // parameters' types (a `Set` or a `Dictionary` from a literal), when those are fully
        // known or are a `Set` (an `Array` of its own `T` keeps the literal's element type)
        let mut retyped: Vec<(usize, Type, bool)> = vec![];
        if !self.ix.funcs_by_base.contains_key(&id.name)
            && !self.ix.core_funcs.contains_key(&id.name)
            && let Some(ps) = self.fns.iter().rev().find_map(|f| f.local_fn_params.get(&id.name)).cloned()
            && ps.len() == args.len()
        {
            for (i, (a, t)) in args.iter().zip(&ps).enumerate() {
                // a `borrowing` collection parameter is lent the literal (`&[1, 2]`)
                let (t, lent) = match &t.kind {
                    TypeKind::Path(s) if s.len() == 1 && s[0].name.name == rustyswift_syntax::ast::BORROWING_TYPE && s[0].generic_args.len() == 1 => (&s[0].generic_args[0], true),
                    _ => (t, false),
                };
                let set = matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Set");
                // (a plain collection parameter: not `borrowing`, `inout` or optional)
                let collection = set || matches!(t.kind, TypeKind::Array(_) | TypeKind::Dictionary(..));
                let literal = collection && match a.value.kind {
                    ExprKind::Array(..) => true,
                    ExprKind::Dictionary(..) => !set,
                    _ => false,
                };
                if literal && (set || !format!("{:?}", t.kind).contains("Infer")) {
                    retyped.push((i, t.clone(), lent));
                }
            }
        }
        // (those are lowered once, below: the call is resolved with a stand-in)
        let stand_in: Vec<Arg>;
        let resolve_with = if retyped.is_empty() {
            args
        } else {
            stand_in = args.iter().enumerate().map(|(i, a)| if retyped.iter().any(|(j, ..)| *j == i) { Arg { value: Expr { kind: ExprKind::Int("0".into()), ..a.value.clone() }, ..a.clone() } } else { a.clone() }).collect();
            &stand_in[..]
        };
        let (name, mut lowered, info) = self.resolve_args(&id.name, resolve_with, Callee::Free);
        self.recursive_closure_args(info.as_ref(), &mut lowered);
        if info.is_none() {
            self.label_mismatch(&id.name, args, &Callee::Free, sp);
        }
        if lowered.len() == args.len() {
            for (i, t, lent) in &retyped {
                let v = self.expr_with(&args[*i].value, Some(t));
                lowered[*i] = if *lent { self.rb.addr_of(false, v, sp) } else { v };
            }
        }
        // `zip(object, xs)` with a class's object that is a sequence (#359)
        // (the standard library's; a call with a `borrow` argument had its arguments
        // lowered for the core's declared parameters, which wrap them)
        if id.name == "zip"
            && !self.ix.funcs_by_base.contains_key("zip")
            && !args.iter().any(|a| matches!(a.value.kind, ExprKind::Ownership(OwnershipOp::Borrow, _)))
            && lowered.len() == args.len()
        {
            for (v, a) in lowered.iter_mut().zip(args) {
                // (and a String, #384)
                let w = if self.is_text_value(&a.value) { Some("ts_str_seq") } else { self.class_sequence_kind(&a.value).filter(|k| *k == "ClassSeq") };
                if let Some(w) = w {
                    let vsp = v.span;
                    let inner = std::mem::replace(v, self.rb.err_expr(vsp));
                    *v = self.rb.call_global(&["rustyswift_rt", w], thin_vec![inner], vsp);
                }
            }
        }
        self.generic_call_expected = None;
        let name = if self.ix.funcs.contains_key(&name) {
            name
        } else {
            FREE_ARITY_RENAMES.iter().find(|(n, a, _)| *n == name && *a == args.len()).map_or(name, |(_, _, r)| r.to_string())
        };
        let rethrows = info.as_ref().is_some_and(|f| f.rethrows) && !self.fns.last().is_some_and(|f| f.any_try > 0);
        let throws = info.as_ref().is_some_and(|f| f.throws) && self.in_known_try();
        let targs: ThinVec<_> = gargs.iter().map(|t| self.ty(t, TyPos::Other)).collect();
        let seg = self.rb.segment(&name, self.sp(id.span), Some(targs));
        let f = self.rb.expr_path(self.rb.path_from_segments(thin_vec![seg], self.sp(id.span)));
        let c = self.rb.call(f, lowered, sp);
        // (a nested `async` function is not in the index)
        let local_async = info.is_none() && self.fns.iter().any(|f| f.local_async_fns.contains(&id.name));
        self.async_callees = if local_async {
            let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
            vec![(String::new(), crate::index::mangle(&id.name, &labels))]
        } else {
            info.iter().map(|f| (f.owner.clone(), f.mangled.clone())).collect()
        };
        let c = self.awaited(c, local_async || info.as_ref().is_some_and(|f| f.is_async), sp);
        if throws { self.apply_try_inner(c, sp) } else if rethrows { self.rb.method(c, "unwrap", sp, ThinVec::new(), sp) } else { c }
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_kind_self_type(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        let ExprKind::SelfType = &callee.kind else { unreachable!() };
        // `Self(…)` in a member of a class with a metatype: the dynamic class's
        // `required init` (`meta.rs`)
        if !self.ix.hierarchy.meta.is_empty()
            && let Some((x, recv)) = self.meta_base(callee)
            && let Some(v) = self.meta_init_call(&x, &recv, args, callee.span, sp)
        {
            return v;
        }
        self.construct(&TypeRef::SelfType, args, callee.span, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_kind_implicit_member(&mut self, callee: &Expr, args: &[Arg], expected: Option<&Type>) -> Option<PExpr> {
        let ExprKind::ImplicitMember(name) = &callee.kind else { return None };
        // `.init()` returning `Self` (a protocol extension's `static func make() -> Self`): `Self()`
        if name.name == "init"
            && expected.is_some_and(|t| {
                matches!(t.kind, TypeKind::SelfType)
                    || matches!(&t.kind, TypeKind::Path(segs) if segs.len() == 1 && self.ix.protocols.contains_key(&segs[0].name.name) && self.self_type_name().as_deref() == Some(segs[0].name.name.as_str()))
            })
        {
            let call = Expr { kind: ExprKind::Call(Box::new(Expr { kind: ExprKind::SelfType, span: name.span }), args.to_vec()), span: callee.span };
            return Some(self.expr_with(&call, expected));
        }
        if name.name == "init"
            && let Some(t) = expected.map(|t| self.norm_ty(t))
            && let Some(ty_expr) = type_as_expr(match &t.kind {
            TypeKind::Optional(inner) => inner,
            _ => &t,
            }, name.span) {
            return Some({
                let call = Expr { kind: ExprKind::Call(Box::new(ty_expr), args.to_vec()), span: callee.span };
                self.expr_with(&call, expected)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_implicit_member(&mut self, callee: &Expr, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::ImplicitMember(name) = &callee.kind else { unreachable!() };
        // `.failure(NetError.timeout)` against `Result<T, any Error>`: the payload is lowered
        // against the expected type, so it is boxed (#130)
        if let Some((ok, err)) = expected.and_then(|t| self.result_args(t))
            && let Some(v) = self.result_case(name, args, &ok, &err, None, sp)
        {
            return v;
        }
        if let Some(v) = self.implicit_static(expected, name, Some(args), callee.span) {
            return v;
        }
        let ee = self.expect_enum(expected, &name.name);
        self.enum_case_value(None, name, Some(args), ee.as_deref(), sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_kind_member(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        let ExprKind::Member(base, name) = &callee.kind else { unreachable!() };
        let f = self.place(callee, false);
        let f = self.rb.paren(f, sp);
        let a = args.iter().map(|a| self.expr_with(&a.value, Some(&infer_ty()))).collect();
        self.rb.call(f, a, sp)
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn method_call(&mut self, callee: &Expr, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let ExprKind::Member(base, name) = &callee.kind else { unreachable!() };
        // `opt.map(-)`, `xs.map(-)`: the prefix `-` of a one-parameter function, `{ -$0 }`
        if matches!(name.name.as_str(), "map" | "compactMap" | "flatMap" | "forEach")
            && let [a] = args
            && a.label.is_none()
            && matches!(a.value.kind, ExprKind::OperatorRef(BinOp::Sub))
        {
            let span = a.value.span;
            let body = Expr { kind: ExprKind::Unary(UnOp::Neg, Box::new(Expr { kind: ExprKind::Dollar(0, span), span })), span };
            let c = Closure {
                key_path: None,
                global_actor: None,
                sendable: false,
                captures: vec![],
                params: None,
                effects: Effects::default(),
                ret: None,
                body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(body), span }], span },
            };
            let args = [Arg { value: Expr { kind: ExprKind::Closure(Box::new(c)), span }, ..a.clone() }];
            return self.method_call(callee, &args, expected, sp);
        }
        if let Some(v) = self.method_call_hooks(base, name, callee, args, expected, sp) {
            return v;
        }
        // `let cs: [Character] = xs.map { $0 ? "#" : "." }`: the literals take the element type
        if name.name == "map"
            && let Some(t) = expected.map(|t| self.norm_ty(t))
            && let TypeKind::Array(el) = &t.kind
            && !matches!(el.kind, TypeKind::Infer)
        {
            self.hint_literal_map(args, el);
        }
        let (recv, foreign_recv, mname, lowered, info, text_compare, ref_call, mutating) = self.method_call_resolve(base, name, args, expected, sp);
        let r = if mutating && (through_subscript(base) || through_unwrap(base)) {
            self.place(base, true)
        } else if let Some((pbase, pname, class, prop)) = self.rust_class_prop(base, &name.name)
            && prop.kind == crate::index::PropKind::Let
        {
            // a class's `let` property of a Rust type is borrowed in place:
            // `self.rx.try_recv()`, not a copy (#444)
            let bsp = self.sp(base.span);
            let recv = self.class_recv(&pbase);
            self.class_field(recv, &class, &prop.name, self.sp(pname.span), bsp)
        } else if info.is_none() && self.is_string_operand(base) {
            // a `String` receiver of a Rust method: a temporary rustc found is dropped
            // while still borrowed (`let t = "  x ".trim()` used later) is stored in a
            // hidden variable (`lend_string`, #427)
            let v = self.recv_value(base);
            if self.stmt_temps.is_none() {
                v
            } else if self.hoist_args.contains(&base.span) {
                self.lend_arg(base.span, v)
            } else {
                self.lent_temps.insert(base.span);
                v
            }
        } else {
            self.recv_value(base)
        };
        // `Optional.map`/`flatMap` consume their receiver: a variable, `self` or a stored
        // property (`a.map { $0.count }` in a method) is copied first, as Swift's is
        let r = if info.is_none()
            && matches!(name.name.as_str(), "map" | "flatMap")
            && (matches!(base.kind, ExprKind::SelfValue) || self.borrowable_place(base))
            // (a local at its last use is moved: liveness, `last_receivers`)
            && !matches!(&base.kind, ExprKind::Ident(id, _) if self.last_receivers.contains(&id.span))
            && let Some(TypeKind::Optional(e)) = self.type_of(base).map(|t| self.norm_ty(&t).kind)
            && self.copyable_by_clone(&self.norm_ty(&e))
            && !self.is_class_ref(&self.norm_ty(&e))
        {
            let rsp = r.span;
            self.rb.method(r, "clone", rsp, ThinVec::new(), rsp)
        } else {
            r
        };
        // the program's `extension Sequence` member (#372), or one of Swift's Sequence
        // algorithms (#384), on a value of a generic `S: Sequence`:
        // `::rustyswift_rt::SeqRef(&s).m()`
        let seq_member = match &info {
            Some(f) => f.owner == "Sequence" && !self.ix.protocols.contains_key("Sequence"),
            None => self.is_generic_sequence_value(base),
        };
        let seq_wrapped = seq_member && self.known_collection(base) == Some(false) && self.is_generic_value(base);
        let r = if seq_wrapped {
            let rsp = r.span;
            let b = self.rb.addr_of(false, r, rsp);
            self.rb.call_global(&["rustyswift_rt", "SeqRef"], thin_vec![b], rsp)
        } else {
            r
        };
        let twin_key = match &info {
            Some(f) => (f.owner == "Sequence" || super::is_collection_protocol(&f.owner)).then(|| f.mangled.clone()),
            None => Some(crate::index::mangle(&name.name, &args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect::<Vec<_>>())),
        };
        // a member both an `extension Sequence` and an `extension Collection` declare: Rust
        // picks the Collection one for a collection through the probe's impls, whatever the
        // receiver's type (#384); `self` in an `extension Sequence` has only the Sequence one
        let probe = !seq_wrapped
            && !(self.sequence_self && matches!(base.kind, ExprKind::SelfValue))
            && twin_key.as_ref().is_some_and(|k| super::twin_probe(self.ix, &name.name, k));
        let r = if probe {
            let rsp = r.span;
            let inner = self.rb.addr_of(false, r, rsp);
            let p = self.rb.call(self.rb.expr_path(self.rb.path(&["crate", "__TsTwinProbe"], rsp)), thin_vec![inner], rsp);
            let p = self.rb.addr_of(false, p, rsp);
            self.rb.paren(p, rsp)
        } else {
            r
        };
        let rethrows = info.as_ref().is_some_and(|f| f.rethrows) && !self.fns.last().is_some_and(|f| f.any_try > 0);
        let throws = match (&info, &recv) {
            (Some(f), _) => f.throws,
            (None, Recv::Unknown) => self.ix.throws(&mname, true),
            (None, _) => false,
        } && self.in_known_try();
        let is_async = match (&info, &recv) {
            (Some(f), _) => f.is_async,
            (None, Recv::Unknown) => self.ix.candidates(&mname, true).iter().any(|f| f.is_async),
            (None, _) => false,
        };
        let async_callees: Vec<super::async_rec::AsyncKey> = match (&info, &recv) {
            (Some(f), _) => vec![(f.owner.clone(), f.mangled.clone())],
            (None, Recv::Unknown) => self.ix.candidates(&mname, true).iter().filter(|f| f.is_async).map(|f| (f.owner.clone(), f.mangled.clone())).collect(),
            (None, _) => vec![],
        };
        let mname = match &info {
            Some(f) => super::shadowing_ext_name(self.ix, &f.owner, &f.base, &f.mangled)
                .or_else(|| super::std_collision_name(self.ix, &f.owner, &f.mangled))
                .unwrap_or_else(|| rename_method(&f.mangled).to_string()),
            None if foreign_recv && !self.ix.methods.contains_key(&mname) => mname.clone(),
            // (a Rust or standard type's `clone()`, though the program has a method of that name)
            None if (foreign_recv || matches!(recv, Recv::Builtin(_))) && let Some(b) = mname.strip_prefix("ts_").filter(|b| crate::index::RESERVED_METHOD_NAMES.contains(b)) => b.to_string(),
            None => match ARITY_RENAMES.iter().find(|(n, a, _)| *n == mname && *a == args.len()) {
                // `insert(x)` is the runtime's only on a known `Set` (a foreign Rust type
                // such as `BTreeSet` keeps its own `insert`)
                Some(("insert", _, _)) if recv != Recv::Builtin("Set".into()) => mname.clone(),
                // a crate method of the same name only shadows the runtime's for unknown receivers
                Some((_, _, r)) if recv != Recv::Unknown || !self.ix.methods.contains_key(&mname) => r.to_string(),
                // `(1...10).sum()` of the program's `extension Sequence` (#347)
                _ if !matches!(recv, Recv::Crate(_)) && let Some(n) = self.foreign_ext_member(&mname) => n,
                // `env.args().count()`: Swift's `count` is a property, so a call with no
                // arguments on a value of a Rust type is Rust's `Iterator::count` (#427)
                None if mname == "count" && args.is_empty() && recv == Recv::Unknown && !self.ix.methods.contains_key(&mname) => mname.clone(),
                _ => rename_method(&mname).to_string(),
            },
        };
        let mname = if text_compare { format!("ts_String_{mname}") } else { mname };
        let mname = self.builtin_witness_name(base, mname);
        // a slot a protocol adopted lower in the hierarchy also requires (#378)
        let mname = match info.as_ref().and_then(|f| self.receiver_slot(base, &f.mangled)) {
            Some(a) => a,
            None => mname,
        };
        // a member both the program's `extension Sequence` and `extension Collection`
        // declare that the probe cannot choose (`mutating`, or `Self` in its signature): the
        // Collection one on a collection and on a receiver of unknown type (#372)
        let mname = match twin_key {
            Some(k) if super::sequence_twin(self.ix, &name.name, &k) && !super::twin_probe(self.ix, &name.name, &k) && self.known_collection(base) == Some(false) => {
                format!("ts_seq_{mname}")
            }
            _ => mname,
        };
        // an element closure that was lent its element: the borrowing form (`element_ref.rs`)
        let mname = match super::element_ref::ref_method(&mname) {
            Some(r) if ref_call && info.is_none() => r.to_string(),
            _ => mname,
        };
        // a protocol-extension member another protocol's extension shadows: chosen by the
        // receiver's static type (#198)
        let key = info.as_ref().map_or_else(|| crate::index::mangle(&name.name, &args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect::<Vec<_>>()), |f| f.mangled.clone());
        // a member several text types' extensions declare: the receiver's static type's
        let mname = self.text_ext_member(base, &name.name, &key).unwrap_or(mname);
        let mname = match self.ext_dispatch(Some(base), &key, &name.name) {
            super::dispatch::ExtPick::Root => mname,
            super::dispatch::ExtPick::Named(n) => n,
            super::dispatch::ExtPick::Ambiguous => {
                self.err_with_note(name.span, format!("ambiguous use of '{}'", name.name), "add a type annotation to the receiver");
                mname
            }
        };
        // a collection protocol's algorithm on the program's own collection type (#330)
        if info.is_none()
            && let Some(tr) = self.opaque_collection_trait(base, &mname).or_else(|| match &recv {
                Recv::Crate(owner) => super::user_collection_trait(self.ix, owner, &mname),
                _ => None,
            })
        {
            let mutable = tr == "MutableCollection" || tr == "RangeReplaceableCollection";
            // (a mutating call's arguments are read first: `ring.swapAt(ring.startIndex, …)`
            // would borrow `ring` while it is borrowed mutably)
            let mut st = ThinVec::new();
            let lowered: Vec<PExpr> = if mutable && !lowered.is_empty() {
                lowered
                    .into_iter()
                    .map(|e| {
                        // (a closure keeps the signature the call gives it)
                        if matches!(e.kind, r::ExprKind::Closure(_) | r::ExprKind::Path(..) | r::ExprKind::Lit(_)) {
                            return e;
                        }
                        let n = self.gensym("__a");
                        st.push(self.rb.local(self.rb.pat_ident(&n, false, sp), None, Some(e), None, sp));
                        self.rb.expr_ident(&n, sp)
                    })
                    .collect()
            } else {
                lowered.into_iter().collect()
            };
            let b = self.place(base, mutable);
            let mut a = thin_vec![self.rb.addr_of(mutable, b, sp)];
            a.extend(lowered);
            let call = self.rb.call_global(&["rustyswift_rt", tr, &mname], a, sp);
            if st.is_empty() {
                return call;
            }
            st.push(self.rb.tail(call));
            return self.rb.block_expr(self.rb.block(st, sp), None);
        }
        // a Sequence algorithm on a generic `S: Sequence` or on `self` in an `extension
        // Sequence`, through the receiver kind of the view: `SeqRef(&s).ts_map(f)`,
        // `ViewRef(&*self).ts_map(f)` (#384, #470). The view's own members are named by
        // path (`SequenceView` is not in the prelude).
        // (the standard library's `self` is a receiver of the algorithms already)
        let view_self = info.is_none() && self.sequence_self && !self.core_sequence_self && matches!(base.kind, ExprKind::SelfValue);
        if info.is_none() && (seq_wrapped || view_self) {
            if SEQUENCE_VIEW_MEMBERS.contains(&mname.as_str()) {
                if seq_wrapped {
                    let mut a = thin_vec![self.rb.addr_of(false, r, sp)];
                    a.extend(lowered);
                    return self.rb.call_global(&["rustyswift_rt", "SequenceView", &mname], a, sp);
                }
            } else {
                let r = if view_self {
                    let rsp = r.span;
                    let b = self.rb.addr_of(false, r, rsp);
                    self.rb.call_global(&["rustyswift_rt", "ViewRef"], thin_vec![b], rsp)
                } else {
                    r
                };
                return self.rb.method(r, &mname, self.sp(name.span), lowered, sp);
            }
        }
        // `a.swapAt(0, a.count - 1)`: the arguments are evaluated before the
        // receiver's mutable borrow starts, as in Swift
        let roots = place_roots(base);
        let hoist: Vec<bool> = args.iter().map(|a| mutating && !matches!(a.value.kind, ExprKind::Closure(_)) && expr_mentions(&a.value, &roots)).collect();
        if hoist.contains(&true) && hoist.len() == lowered.len() {
            let mut st = ThinVec::new();
            let mut vals = ThinVec::new();
            for (v, h) in lowered.into_iter().zip(hoist) {
                vals.push(if h { self.hoist(v, &mut st, sp) } else { v });
            }
            let c = self.rb.method(r, &mname, self.sp(name.span), vals, sp);
            self.async_callees = async_callees;
            let c = self.awaited(c, is_async, sp);
            let c = if throws { self.apply_try_inner(c, sp) } else if rethrows { self.rb.method(c, "unwrap", sp, ThinVec::new(), sp) } else { c };
            st.push(self.rb.tail(c));
            return self.rb.block_expr(self.rb.block(st, sp), None);
        }
        let c = self.rb.method(r, &mname, self.sp(name.span), lowered, sp);
        self.async_callees = async_callees;
        let c = self.awaited(c, is_async, sp);
        if throws { self.apply_try_inner(c, sp) } else if rethrows { self.rb.method(c, "unwrap", sp, ThinVec::new(), sp) } else { c }
    }

    /// Split out of `method_call` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn method_call_resolve(&mut self, base: &Expr, name: &Ident, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> (Recv, bool, String, ThinVec<PExpr>, Option<FuncInfo>, bool, bool, bool) {
        // instance method: resolved against the receiver's type when it is known
        let recv_ty = self.type_of(base);
        let recv = recv_ty.as_ref().map_or(if self.builtin_looking(base) { Recv::Builtin(String::new()) } else { Recv::Unknown }, |t| self.recv_of(t));
        // a value of a std type that is not a core one (`BTreeMap`, `VecDeque`): its
        // methods are Rust's, not the runtime's Swift ones of the same name (#427)
        let foreign_recv = recv == Recv::Unknown && recv_ty.as_ref().is_some_and(|t| self.is_foreign_type(t));
        // `lines.reduce(.zero) { $0 + $1.price }` in a context of type `Money`: the
        // implicit member's type is the call's
        let implicit_init = name.name == "reduce"
            && args.len() == 2
            && args[0].label.is_none()
            && match &args[0].value.kind {
                ExprKind::ImplicitMember(_) => true,
                ExprKind::Call(c, _) => matches!(c.kind, ExprKind::ImplicitMember(_)),
                _ => false,
            };
        let ce = expected.filter(|t| implicit_init || self.numeric_of(t).is_some() || self.generic_numeric(t).is_some()).cloned();
        let saved = std::mem::replace(&mut self.call_expected, ce);
        self.ref_closure_call = false;
        self.method_recv_elem = if recv_ty.is_none() && args.iter().any(|a| matches!(a.value.kind, ExprKind::Closure(_) | ExprKind::OperatorRef(_))) {
            self.elem_type(base)
        } else {
            None
        };
        let (mname, mut lowered, info) = self.resolve_args(&name.name, args, Callee::Method(recv.clone(), recv_ty.clone()));
        self.recursive_closure_args(info.as_ref(), &mut lowered);
        self.method_recv_elem = None;
        // a String or Substring compared with another sequence of Characters:
        // `xs.elementsEqual("ab")`, `s.lexicographicallyPrecedes(t)`,
        // `s.starts(with: t, by: …)` (a String's own `starts(with:)` takes text as it is)
        if info.is_none()
            && matches!(name.name.as_str(), "elementsEqual" | "starts" | "lexicographicallyPrecedes")
            && !matches!(recv, Recv::Crate(_))
            && lowered.len() == args.len()
            && args.first().is_some_and(|a| self.is_text_value(&a.value))
            && !(name.name == "starts" && args.len() == 1 && self.is_text_value(base))
        {
            let vsp = lowered[0].span;
            let inner = std::mem::replace(&mut lowered[0], self.rb.err_expr(vsp));
            lowered[0] = self.rb.call_global(&["rustyswift_rt", "ts_str_seq"], thin_vec![inner], vsp);
        }
        // and a String's own `elementsEqual(_:)` and `lexicographicallyPrecedes(_:)`, of the
        // core's `extension String` (named as `shadowing_ext_name` names it there: the
        // core's `extension Sequence` has members of the same name)
        // (and its `starts(with:)` of a sequence that is not text, such as an Array of
        // Characters)
        let text_compare = info.is_none()
            && args.len() == 1
            && match (name.name.as_str(), args[0].label.as_ref().map(|l| l.name.as_str())) {
                ("elementsEqual" | "lexicographicallyPrecedes", None) => true,
                ("starts", Some("with")) => {
                    !self.is_text_value(&args[0].value)
                        && !matches!(args[0].value.kind, ExprKind::Str(_))
                        && !self.type_of(&args[0].value).is_some_and(|t| self.is_type_named(&t, "Character"))
                }
                _ => false,
            }
            && self.is_text_value(base);
        // `"ab".elementsEqual(["a", "b"])`: the literal's elements are Characters
        if text_compare
            && let ExprKind::Array(es) = &args[0].value.kind
            && !es.is_empty()
            && es.iter().all(|e| matches!(&e.kind, ExprKind::Str(parts) if parts.iter().all(|p| matches!(p, StrPart::Lit(_)))))
        {
            let chars = Type { kind: TypeKind::Array(Box::new(crate::index::named_type("Character"))), span: args[0].value.span };
            lowered[0] = self.expr_with(&args[0].value, Some(&chars));
        }
        // `kind()` on `self` in an `extension Sequence` is the extension's own member, not
        // one of an `extension Array` of the same name (#372)
        let info = match info {
            Some(f) if self.sequence_self && matches!(base.kind, ExprKind::SelfValue) && f.owner != "Sequence" => self
                .ix
                .methods_by_base
                .get(&f.base)
                .and_then(|v| v.iter().find(|(o, g)| o == "Sequence" && g.mangled == f.mangled))
                .map(|(_, g)| g.clone())
                .or(Some(f)),
            i => i,
        };
        let ref_call = std::mem::take(&mut self.ref_closure_call);
        if info.is_none() {
            self.label_mismatch(&name.name, args, &Callee::Method(recv.clone(), recv_ty), sp);
        }
        self.call_expected = saved;
        // a mutating call through a subscript (`a[i].append(x)`, `d[k, default: []].append(x)`)
        // mutates the element in place, not a copy read by `ts_get`
        let mutating = match (&info, &recv) {
            (Some(f), _) => f.mutating,
            (None, Recv::Crate(_)) => false,
            (None, _) => MUTATING_BUILTINS.contains(&name.name.as_str()),
        };
        if mutating {
            self.check_mutated_chain(base);
        }
        (recv, foreign_recv, mname, lowered, info, text_compare, ref_call, mutating)
    }

    /// Split out of `method_call` to keep that function's stack frame small: it is on the
    /// recursion of nested expressions, and a debug build gives every local of a function its own slot.
    #[inline(never)]
    fn method_call_hooks(&mut self, base: &Expr, name: &Ident, callee: &Expr, args: &[Arg], expected: Option<&Type>, sp: rustc_span::Span) -> Option<PExpr> {
        // `type(of: x).init(…)` of a class with no superclass and no subclass: its
        // dynamic type is its static one, so it constructs the class (`C(…)`)
        if name.name == "init"
            && let ExprKind::Call(f, fargs) = &base.kind
            && let ExprKind::Ident(id, g) = &f.kind
            && id.name == "type"
            && g.is_empty()
            && !self.ix.funcs_by_base.contains_key("type")
            && let [a] = fargs.as_slice()
            && a.label.as_ref().is_some_and(|l| l.name == "of")
            && let Some(c) = self.type_of(&a.value).and_then(|t| self.class_of_type(&t))
            && self.ix.hierarchy.kind(&c) == crate::inherit::ClassKind::Plain
        {
            let call = Expr { kind: ExprKind::Call(Box::new(Expr { kind: ExprKind::Ident(Ident { name: c, span: name.span }, vec![]), span: callee.span }), args.to_vec()), span: callee.span };
            return Some(self.expr(&call));
        }
        // a type member of a class with a metatype: through the metatype (`meta.rs`)
        if let Some(v) = self.meta_type_call(base, name, args, callee.span, sp) {
            return Some(v);
        }
        if let Some(t) = self.type_ref_of(base) {
            let tname = self.type_ref_name(&t);
            if self.ix.enums.contains_key(&tname) && self.ix.case_in(&tname, &name.name).is_some() {
                let ga = match &t { TypeRef::Named(_, g) => g.clone(), _ => vec![] };
                let segs = vec![PathSegment { name: Ident { name: tname, span: base.span }, generic_args: ga }];
                return Some(self.enum_case_value(Some(&segs), name, Some(args), None, sp));
            }
            if matches!(&t, TypeRef::Builtin(..)) && name.name == "init" {
                return Some(self.construct(&t, args, callee.span, sp));
            }
            // `T.init_ts…(…)`: a construction with the initializer overload resolution chose (#326)
            if is_init_overload(&name.name) {
                return Some(self.construct_with(&t, &name.name, args, callee.span, sp));
            }
            // `Result<Int, NetError>.success(99)` → `Result::<i64, NetError>::Ok(99)` (#130)
            if let TypeRef::Builtin(b, g) = &t
                && b == "Result"
                && let [ok, err] = g.as_slice()
                && let Some(v) = self.result_case(name, args, &ok.clone(), &err.clone(), Some(&t), sp)
            {
                return Some(v);
            }
            // static method
            self.static_owner_args = written_args(&t);
            let (mname, lowered, info) = self.resolve_args(&name.name, args, Callee::Static(tname.clone()));
            if info.is_none() {
                self.label_mismatch(&name.name, args, &Callee::Static(tname), sp);
            }
            let rethrows = info.as_ref().is_some_and(|f| f.rethrows) && !self.fns.last().is_some_and(|f| f.any_try > 0);
            let throws = info.as_ref().is_some_and(|f| f.throws) && self.in_known_try();
            let mname = rename_method(&mname).to_string();
            let mut p = self.type_ref_path(&t, self.sp(base.span));
            p.segments.push(r::PathSegment::from_ident(self.rb.ident(&mname, self.sp(name.span))));
            p.span = self.sp(callee.span);
            let c = self.rb.call(self.rb.expr_path(p), lowered, sp);
            self.async_callees = info.iter().map(|f| (f.owner.clone(), f.mangled.clone())).collect();
            let c = self.awaited(c, info.as_ref().is_some_and(|f| f.is_async), sp);
            return Some(if throws { self.apply_try_inner(c, sp) } else if rethrows { self.rb.method(c, "unwrap", sp, ThinVec::new(), sp) } else { c });
        }
        // `(lo...hi).contains(v)` compares bounds; it does not iterate, so the bound type
        // only needs to be `Comparable` (#145)
        if name.name == "contains"
            && args.len() == 1
            && args[0].label.is_none()
            // (a trailing closure is `contains(where:)`)
            && !matches!(args[0].value.kind, ExprKind::Closure(_))
            && let Some(TypeKind::Path(segs)) = self.type_of(base).map(|t| self.norm_ty(&t).kind)
            && let [seg] = segs.as_slice()
            && matches!(seg.name.name.as_str(), "Range" | "ClosedRange")
        {
            let el = seg.generic_args.first().cloned();
            let r_ = self.place(base, false);
            let r_ = self.rb.addr_of(false, r_, sp);
            let v = self.expr_with(&args[0].value, el.as_ref());
            let v = self.rb.addr_of(false, v, sp);
            return Some(self.rb.call_global(&["rustyswift_rt", "ts_range_contains"], thin_vec![r_, v], sp));
        }
        // `s.unicodeScalars.append(c)` mutates the string, not a copied view (#106)
        if let Some(v) = self.scalar_view_append(base, name, args, sp) {
            return Some(v);
        }
        // a function-typed stored property: `(s.op)(x)`
        if self.is_fn_field(base, &name.name) {
            let ptys = match self.type_of(callee).map(|t| t.kind) {
                Some(TypeKind::Function { params, .. }) if params.len() == args.len() => params.into_iter().map(Some).collect(),
                _ => vec![Some(infer_ty()); args.len()],
            };
            let f = self.place(callee, false);
            let f = self.rb.paren(f, self.sp(callee.span));
            let a = args.iter().zip(ptys).map(|(a, t)| self.expr_with(&a.value, t.as_ref())).collect();
            let c = self.rb.call(f, a, sp);
            // a stored async closure: `(s.op)(x).await`
            return Some(match self.type_of(callee).map(|t| self.norm_ty(&t).kind) {
                Some(TypeKind::Function { effects, .. }) if effects.is_async => {
                    let c = self.awaited(c, true, sp);
                    if effects.throws.is_some() && self.in_known_try() { self.apply_try_inner(c, sp) } else { c }
                }
                _ => c,
            });
        }
        // a mutating method on a class's stored property (`class.rs`)
        if let Some(v) = self.class_mutating_call(base, name, args, expected, sp) {
            return Some(v);
        }
        // `bag.append(1)` on the program's own collection: the element arguments are
        // typed by its `Element` (#330)
        if let Some(v) = self.user_collection_element_call(base, name, args, sp) {
            return Some(v);
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_kind_array(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Array(es) = &callee.kind else { return None };
        if es.len() == 1 && let Some(t) = type_of_type_expr(&es[0]) {
            return Some({
                self.construct(&TypeRef::Builtin("Array".into(), vec![t]), args, callee.span, sp)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_kind_dictionary(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Dictionary(ps) = &callee.kind else { return None };
        if ps.len() == 1 && let (Some(k), Some(v)) = (type_of_type_expr(&ps[0].0), type_of_type_expr(&ps[0].1)) {
            return Some({
                self.construct(&TypeRef::Builtin("Dictionary".into(), vec![k, v]), args, callee.span, sp)
            });
        }
        None
    }

    #[inline(never)]
    #[allow(unused_variables)]
    fn call_kind_other(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> PExpr {
        // `ops[i](x)` calls the element in place (a `Box<dyn Fn>` cannot be copied out);
        // `f!(x)` borrows the optional closure instead of moving it out (#108)
        let in_place = matches!(callee.kind, ExprKind::Subscript(..))
            || matches!(&callee.kind, ExprKind::ForceUnwrap(i) if is_place_like(i));
        // a stored async closure (`ops[i](x)`, `(f ?? g)(x)`): its future is awaited, and a
        // throwing one's `Result` propagates
        let callee_ty = self.type_of(callee).map(|t| self.norm_ty(&t).kind);
        let async_fn = match &callee_ty {
            Some(TypeKind::Function { effects, .. }) if effects.is_async => Some(effects.throws.is_some()),
            _ => None,
        };
        // (`handlers[k]?.forEach { $0(e) }` with `(Any) -> Void` elements: an argument for an
        // `Any` or `any P` parameter is boxed as one)
        let existential_params: Vec<Option<Type>> = match &callee_ty {
            Some(TypeKind::Function { params, .. }) => params
                .iter()
                .map(|p| (super::tyenv::is_bare_any(p) || matches!(self.norm_cow(p).kind, TypeKind::Any(_))).then(|| p.clone()))
                .collect(),
            _ => vec![],
        };
        let f = if in_place { self.place(callee, false) } else { self.expr(callee) };
        let a = args
            .iter()
            .enumerate()
            .map(|(i, a)| match existential_params.get(i).cloned().flatten() {
                Some(p) => self.expr_with(&a.value, Some(&p)),
                None => self.expr_with(&a.value, Some(&infer_ty())),
            })
            .collect();
        let c = self.rb.call(f, a, sp);
        match async_fn {
            Some(throws) => {
                let c = self.awaited(c, true, sp);
                if throws && self.in_known_try() { self.apply_try_inner(c, sp) } else { c }
            }
            None => c,
        }
    }

    /// `self.init(…)` in an initializer (#133): `__self_value = Self::init__labels(…)`. A failable
    /// delegate that fails ends this initializer with `nil`.
    fn init_delegation(&mut self, callee: &Expr, args: &[Arg], sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Member(b, n) = &callee.kind else { return None };
        if !(n.name == "init" || is_init_overload(&n.name)) || !matches!(b.kind, ExprKind::SelfValue) {
            return None;
        }
        let target = self.fns.last().and_then(|f| f.init_value.clone())?;
        let base = if n.name == "init" { "init" } else { n.name.as_str() };
        let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        let mangled = mangle(base, &labels);
        // in an extension of a standard type (`extension Int { init?(hex: String) {
        // self.init(hex, radix: 16) } }`): the standard initializer, as `Int(hex, radix: 16)`
        // reads, failable when that is
        let std_self = self.self_type_name().filter(|t| {
            n.name == "init"
                && super::ty::builtin_type(t).is_some()
                && !self.ix.types.contains(t)
                && !self.ix.inits.get(t).is_some_and(|fs| fs.iter().any(|f| f.mangled == mangled))
        });
        let (c, failable) = if let Some(t) = std_self {
            let call = Expr { kind: ExprKind::Call(Box::new(Expr { kind: ExprKind::Ident(Ident { name: t, span: callee.span }, vec![]), span: callee.span }), args.to_vec()), span: callee.span };
            let failable = matches!(self.type_of(&call).map(|t| self.norm_ty(&t).kind), Some(TypeKind::Optional(_)));
            (self.expr(&call), failable)
        } else {
            let c = self.construct_with(&TypeRef::SelfType, base, args, callee.span, sp);
            let failable = self
                .self_type_name()
                .and_then(|t| self.ix.inits.get(&t))
                .is_some_and(|fs| fs.iter().any(|f| f.mangled == mangled && f.failable));
            (c, failable)
        };
        let c = if failable {
            let v = self.gensym("init");
            let some = self.rb.pat_some(self.rb.pat_ident(&v, false, sp), sp);
            let none = self.rb.pat_path(self.rb.global_path(&["std", "option", "Option", "None"], sp));
            let nonev = self.rb.expr_global(&["std", "option", "Option", "None"], sp);
            let throws = self.fns.last().and_then(|f| f.init.as_ref()).is_some_and(|i| i.throws);
            let nonev = if throws { self.ok(nonev) } else { nonev };
            let ret = self.rb.expr(r::ExprKind::Ret(Some(nonev)), sp);
            let arms = thin_vec![self.rb.arm(some, None, self.rb.expr_ident(&v, sp), sp), self.rb.arm(none, None, ret, sp)];
            self.rb.match_(c, arms, sp)
        } else {
            c
        };
        Some(self.rb.assign(self.rb.expr_ident(&target, sp), c, sp))
    }

    /// `s.unicodeScalars.append(c)` → `s.push(c)`; `s.unicodeScalars.append(contentsOf: cs)` →
    /// `s.extend(cs)`, for a `String` receiver: the runtime's `unicodeScalars` is a copy (an Array).
    fn scalar_view_append(&mut self, base: &Expr, name: &Ident, args: &[Arg], sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Member(s, view) = &base.kind else { return None };
        if view.name != "unicodeScalars" || name.name != "append" || args.len() != 1 {
            return None;
        }
        if !self.type_of(s).is_some_and(|t| self.is_type_named(&t, "String")) {
            return None;
        }
        let method = match args[0].label.as_ref().map(|l| l.name.as_str()) {
            None => "push",
            Some("contentsOf") => "extend",
            Some(_) => return None,
        };
        let v = self.expr(&args[0].value);
        // (another string's `unicodeScalars` is a new Array already)
        let fresh = matches!(&args[0].value.kind, ExprKind::Member(_, n) if n.name == "unicodeScalars");
        let v = if fresh { v } else { self.foreign_copy(&args[0].value, v) };
        let p = self.place(s, true);
        Some(self.rb.method(p, method, self.sp(name.span), thin_vec![v], sp))
    }

    /// `let __hN = v;` into `st`; returns `__hN`.
    fn hoist(&mut self, v: PExpr, st: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) -> PExpr {
        let n = self.gensym("h");
        st.push(self.rb.local(self.rb.pat_ident(&n, false, sp), None, Some(v), None, sp));
        self.rb.expr_ident(&n, sp)
    }

    /// `s += words[i]` with `s` and `words` distinct locals and `words` an array of strings: the
    /// element is appended in place (`s += &*Subscript::ts_at(&words, __h)`) instead of being
    /// copied first. The index is hoisted, so it is evaluated before the access begins; `s` is a
    /// plain name, so evaluating it first changes nothing.
    fn appended_element(&mut self, l: &Expr, rhs: &Expr, pre: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) -> Option<PExpr> {
        let (ExprKind::Ident(target, _), ExprKind::Subscript(arr, args)) = (&l.kind, &rhs.kind) else { return None };
        let ExprKind::Ident(name, g) = &arr.kind else { return None };
        let [a] = args.as_slice() else { return None };
        if a.label.is_some() || !g.is_empty() || name.name == target.name {
            return None;
        }
        if !self.fns.last().is_some_and(|f| f.locals.contains(&name.name)) || self.is_global(&name.name) {
            return None;
        }
        let TypeKind::Array(el) = self.norm_ty(&self.type_of(arr)?).kind else { return None };
        if !self.is_type_named(&el, "String") || !self.type_of(&a.value).is_some_and(|t| self.is_type_named(&t, "Int")) {
            return None;
        }
        let idx = self.expr(&a.value);
        let idx = self.hoist(idx, pre, sp);
        let b = self.place(arr, false);
        let br = self.rb.addr_of(false, b, sp);
        let at = self.rb.call_global(&["rustyswift_rt", "Subscript", "ts_at"], thin_vec![br, idx], sp);
        let d = self.rb.deref(at, sp);
        Some(self.rb.addr_of(false, d, sp))
    }

    /// The names an assignment target's access borrows: just the variable for a place rooted at
    /// a local (`s`, `ws[0]`), else every name on the path and `self` ([`place_roots`]).
    fn target_roots(&self, l: &Expr) -> Vec<String> {
        if let Some(n) = place_root(l)
            && self.fns.last().is_some_and(|f| f.locals.contains(&n) || f.deref_names.contains(&n))
        {
            return vec![n];
        }
        place_roots(l)
    }

    /// Binds `v` to a fresh local before an access begins (#335). A borrow (`by_ref`: `v` is
    /// `&x`) is bound as a copy, `let __h = Clone::clone(&x)`, and `&__h` is returned, so nothing
    /// stays borrowed from the target.
    fn hoist_owned(&mut self, v: PExpr, by_ref: bool, st: &mut ThinVec<r::Stmt>, sp: rustc_span::Span) -> PExpr {
        if !by_ref {
            return self.hoist(v, st, sp);
        }
        let owned = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![v], sp);
        let h = self.hoist(owned, st, sp);
        self.rb.addr_of(false, h, sp)
    }

    /// `v` where a `[Any]`, an `AnySequence<Any>` or an `AnyIterator<Any>` is expected, from a
    /// sequence (or iterator) whose elements are not `Any`: its elements boxed, `ts_any`.
    fn any_elements_coerce(&mut self, e: &Expr, expected: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        let is_any = |t: &Type| matches!(&t.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Any" && s[0].generic_args.is_empty());
        if self.ix.types.contains("Any") || matches!(e.kind, ExprKind::Ternary(..)) {
            return None;
        }
        let want = self.norm_ty(expected);
        // (an Array literal: of `Any` elements itself)
        if let ExprKind::Array(_) = e.kind {
            let TypeKind::Path(segs) = &want.kind else { return None };
            if !(segs.len() == 1 && segs[0].name.name == "AnySequence" && segs[0].generic_args.first().is_some_and(is_any) && !self.ix.types.contains("AnySequence")) {
                return None;
            }
            let arr = Type { kind: TypeKind::Array(Box::new(segs[0].generic_args[0].clone())), span: e.span };
            let v = self.expr_with(e, Some(&arr));
            return Some(self.rb.call_global(&["rustyswift_rt", "AnySequence", "new"], thin_vec![v], sp));
        }
        let kind = match &want.kind {
            TypeKind::Array(x) if is_any(x) => 0,
            TypeKind::Path(segs) if segs.len() == 1 && let [x] = segs[0].generic_args.as_slice() && is_any(x) => match segs[0].name.name.as_str() {
                "AnySequence" if !self.ix.types.contains("AnySequence") => 1,
                "AnyIterator" if !self.ix.types.contains("AnyIterator") => 2,
                _ => return None,
            },
            _ => return None,
        };
        if kind == 2 {
            // (an iterator: an Array's `makeIterator()`, an `AnyIterator<T>`)
            let el = match &e.kind {
                ExprKind::Call(f, args) if args.is_empty() && let ExprKind::Member(base, m) = &f.kind && m.name == "makeIterator" => match self.type_of(base).map(|t| self.norm_ty(&t).kind) {
                    Some(TypeKind::Array(x)) => *x,
                    _ => return None,
                },
                _ => match self.type_of(e).map(|t| self.norm_ty(&t).kind) {
                    Some(TypeKind::Path(segs)) if segs.len() == 1 && segs[0].name.name == "AnyIterator" && segs[0].generic_args.len() == 1 && !self.ix.types.contains("AnyIterator") => segs[0].generic_args[0].clone(),
                    _ => return None,
                },
            };
            if is_any(&el) {
                return None;
            }
            let v = self.expr_with(e, None);
            let boxed = self.rb.expr_path(self.rb.global_path(&["rustyswift_rt", "ts_any"], sp));
            let mapped = self.rb.call_global(&["std", "iter", "Iterator", "map"], thin_vec![v, boxed], sp);
            return Some(self.rb.call_global(&["rustyswift_rt", "AnyIterator", "new"], thin_vec![mapped], sp));
        }
        let vt = self.norm_ty(&self.type_of(e)?);
        if matches!(vt.kind, TypeKind::Infer) || self.is_text_value(e) {
            return None;
        }
        let known = matches!(vt.kind, TypeKind::Array(_))
            || crate::index::type_head_name(&vt).is_some_and(|n| (matches!(n.as_str(), "Set" | "AnySequence") && !self.ix.types.contains(&n)));
        if !known && kind == 0 {
            return None;
        }
        let el = self.elem_type(e)?;
        if is_any(&el) || matches!(el.kind, TypeKind::Infer) {
            return None;
        }
        let v = self.expr_with(e, None);
        if kind == 1 {
            // (lazily, as the sequence is: each pass maps a fresh iterator of a copy)
            let src = "{ let __ts_s = __ts_v; ::rustyswift_rt::AnySequence::from_fn(move || ::std::iter::Iterator::map(::std::iter::IntoIterator::into_iter(::std::clone::Clone::clone(&__ts_s)), ::rustyswift_rt::ts_any)) }";
            let body = super::assoc_exist::parse_expr_src(self, src, sp)?;
            let arm = self.rb.arm(self.rb.pat_ident("__ts_v", false, sp), None, body, sp);
            return Some(self.rb.match_(v, thin_vec![arm], sp));
        }
        let r = self.rb.addr_of(false, v, sp);
        let arr = self.rb.call_global(&["rustyswift_rt", "ts_array"], thin_vec![r], sp);
        let it = self.rb.call_global(&["std", "iter", "IntoIterator", "into_iter"], thin_vec![arr], sp);
        let boxed = self.rb.expr_path(self.rb.global_path(&["rustyswift_rt", "ts_any"], sp));
        let mapped = self.rb.call_global(&["std", "iter", "Iterator", "map"], thin_vec![it, boxed], sp);
        let vec = self.rb.call_global(&["std", "vec", "Vec", "from_iter"], thin_vec![mapped], sp);
        Some(if kind == 0 { vec } else { self.rb.call_global(&["rustyswift_rt", "AnySequence", "new"], thin_vec![vec], sp) })
    }

    /// An assignment target that goes through a setter: `(base, property)`.
    /// Whether a property set through `base` goes through a class-constrained protocol: `base`
    /// is an `any P` (or `P?` unwrapped) of a protocol whose conformers are all classes, or
    /// `self` in such a protocol's extension. Its setter is the object's `__ts_set_ref_x(&self)`.
    pub(super) fn class_protocol_receiver(&self, base: &Expr, prop: &str) -> bool {
        let proto = if matches!(base.kind, ExprKind::SelfValue) {
            self.self_types.last().filter(|n| self.ix.class_protocols.contains(*n)).cloned()
        } else {
            self.type_of(base).map(|t| self.norm_ty(&t)).filter(|t| self.is_class_existential(t)).and_then(|t| {
                let inner = match t.kind {
                    TypeKind::Any(ps) if ps.len() == 1 => ps[0].clone(),
                    _ => t,
                };
                match inner.kind {
                    TypeKind::Path(segs) if segs.len() == 1 => Some(segs[0].name.name.clone()),
                    _ => None,
                }
            })
            // (a value of a generic type bound by a class-constrained protocol)
            .or_else(|| match self.type_of(base).map(|t| t.kind) {
                Some(TypeKind::Path(segs)) if segs.len() == 1 && self.is_generic_name(&segs[0].name.name) => self
                    .generic_protocols(&segs[0].name.name)
                    .into_iter()
                    .find(|p| self.ix.owners_for(p).iter().any(|o| self.ix.class_protocols.contains(o))),
                _ => None,
            })
        };
        // only a `{ get set }` requirement has the hidden setter (a computed property that a
        // protocol extension adds has its `ts_set_x` alone)
        let settable = |p: &str| self.ix.owners_for(p).iter().any(|o| self.ix.class_protocols.contains(o) && self.ix.protocols.get(o).is_some_and(|pi| pi.settable.contains(prop)));
        if proto.is_some_and(|p| self.ix.owners_for(&p).iter().any(|o| self.ix.protocols.get(o).is_some_and(|pi| pi.settable.contains(prop)))) {
            return true;
        }
        // a class that meets such a requirement: the reference's `&self` setter too (its `&mut
        // self` one is the protocol's, which a `let` cannot call)
        match self.type_of(base).map(|t| self.norm_ty(&t).kind) {
            Some(TypeKind::Path(segs)) if segs.len() == 1 && self.ix.classes.contains_key(&segs[0].name.name) => {
                let c = &segs[0].name.name;
                std::iter::once(c.clone()).chain(self.ix.hierarchy.ancestors(c)).any(|y| self.ix.conformances.get(&y).is_some_and(|ps| ps.iter().any(|p| settable(p))))
            }
            _ => false,
        }
    }

    /// `G(args)` of a generic type `G` with no type arguments written, where a `G<…, X?, …>` is
    /// expected: `G<…, X?, …>(args)`. (Only when an argument type is Optional: the others are
    /// inferred the same either way.)
    fn construction_from_context(&self, e: &Expr, expected: Option<&Type>) -> Option<Expr> {
        let ExprKind::Call(callee, args) = &e.kind else { return None };
        let ExprKind::Ident(t, g) = &callee.kind else { return None };
        if !g.is_empty() || self.fns.last().is_some_and(|f| f.locals.contains(&t.name)) {
            return None;
        }
        let n = match (self.ix.structs.get(&t.name), self.ix.classes.get(&t.name)) {
            (Some(s), _) => s.generic_params.len(),
            (None, Some(c)) => c.generic_params.len(),
            _ => return None,
        };
        let exp = self.norm_ty(expected?);
        let TypeKind::Path(segs) = &exp.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        if n == 0 || seg.name.name != t.name || seg.generic_args.len() != n || !seg.generic_args.iter().any(|a| matches!(a.kind, TypeKind::Optional(_))) {
            return None;
        }
        let c = Expr { kind: ExprKind::Ident(t.clone(), seg.generic_args.clone()), span: callee.span };
        Some(Expr { kind: ExprKind::Call(Box::new(c), args.clone()), span: e.span })
    }

    /// `T.s`, `Self.s` or (in a static member of the type or a subclass) a bare `s`, of a
    /// `static` computed property with a setter: (the type declaring it, the property).
    pub(super) fn static_setter_target(&self, l: &Expr) -> Option<(String, Ident)> {
        let (ty, name) = match &l.kind {
            ExprKind::Member(b, n) => match self.type_ref_of(b)? {
                TypeRef::Named(t, g) if g.is_empty() => (t, n.clone()),
                TypeRef::SelfType => (self.self_type_name()?, n.clone()),
                _ => return None,
            },
            ExprKind::Ident(id, g) if g.is_empty() && self.fns.last().is_some_and(|f| f.is_static) && self.implicit_member_of(id) == Some(crate::index::MemberKind::StaticVar) => {
                (self.self_type_name()?, id.clone())
            }
            _ => return None,
        };
        let owner = std::iter::once(ty.clone())
            .chain(self.ix.owners_for(&ty).iter().cloned())
            .chain(self.ix.hierarchy.ancestors(&ty))
            .find(|o| self.ix.static_setters.contains(&(o.clone(), name.name.clone())) && !self.ix.protocols.contains_key(o))?;
        Some((owner, name))
    }

    pub(super) fn setter_target(&self, l: &Expr) -> Option<(Expr, Ident)> {
        let (base, name) = match &l.kind {
            ExprKind::Member(b, n) => ((**b).clone(), n.clone()),
            ExprKind::Ident(id, g)
                if g.is_empty() && self.implicit_member_of(id).is_some_and(|k| !matches!(k, crate::index::MemberKind::StaticVar | crate::index::MemberKind::StaticMethod)) =>
            {
                (Expr { kind: ExprKind::SelfValue, span: id.span.shrink_to_lo() }, id.clone())
            }
            _ => return None,
        };
        if self.observing.as_deref() == Some(name.name.as_str()) && matches!(base.kind, ExprKind::SelfValue) {
            return None;
        }
        // (in an initializer, only once `self` is a value: phase 2, `init_phase2_start`)
        if matches!(base.kind, ExprKind::SelfValue) && self.fns.last().is_some_and(|f| f.init.is_some() && f.init_value.is_none()) {
            return None;
        }
        if self.type_ref_of(&base).is_some() {
            return None;
        }
        let ok = match self.type_of(&base).map(|t| self.recv_of(&t)) {
            // (a concrete type's own stored property witnessing a `{ get set }` requirement
            // stays a field: only the protocol itself, `Self` in its extension, goes through it)
            // (a type without its own property of the name uses its protocol extension's)
            Some(Recv::Crate(n)) => {
                let owners = self.ix.owners_for(&n);
                let own = owners.iter().any(|o| !self.ix.protocols.contains_key(o) && self.ix.member_types.get(o).is_some_and(|m| m.contains_key(&name.name)));
                owners.iter().any(|o| (o == &n || !self.ix.protocols.contains_key(o) || !own) && self.ix.setters.get(o).is_some_and(|s| s.contains(&name.name)))
            }
            Some(Recv::Builtin(_)) => false,
            _ => self.ix.setter_names.contains(&name.name),
        };
        ok.then_some((base, name))
    }

    /// Is `e` of a crate type that declares operator `op` (any operator when `op` is empty)?
    fn has_user_op(&self, e: &Expr, op: &str) -> bool {
        match self.type_of(e).map(|t| self.recv_of(&t)) {
            Some(Recv::Crate(o)) if op.is_empty() => self.ix.owners_for(&o).iter().any(|ow| self.ix.methods_by_base.iter().any(|(b, v)| super::item::is_operator_name(b) && v.iter().any(|(own, _)| own == ow))),
            Some(Recv::Crate(o)) => !self.ix.methods_on(&o, op).is_empty(),
            _ => false,
        }
    }

    /// The class whose operator `op` (with `arity` operands) applies to a value of class `c`:
    /// the nearest class of its chain that declares one, in the class or as a global function
    /// with an operand of the class.
    fn class_op_owner(&self, c: &str, op: &str, arity: usize) -> Option<String> {
        let declares = |k: &str| {
            self.ix.methods_by_base.get(op).is_some_and(|v| v.iter().any(|(o, f)| o == k && f.params.len() == arity))
                || self.ix.funcs_by_base.get(op).is_some_and(|v| {
                    v.iter().any(|f| f.params.len() == arity && f.param_types.iter().any(|t| crate::index::type_head_name(t).as_deref() == Some(k)))
                })
        };
        std::iter::once(c.to_string()).chain(self.ix.hierarchy.ancestors(c)).find(|k| declares(k))
    }

    /// The crate of the library that declares operator `op` (with `arity` operands) for its class
    /// `c`: in the class, or as a global function with an operand of the class. `None` when the
    /// operator is this crate's own (`func + (a: Lib.C, b: Int)` here).
    fn extern_op_crate(&self, c: &str, op: &str, arity: usize) -> Option<String> {
        self.extern_items.iter().zip(&self.extern_crates).find_map(|(it, k)| {
            let found = match &it.kind {
                ItemKind::Class(d) if d.name.name == c => {
                    d.members.iter().any(|m| matches!(&m.kind, ItemKind::Func(f) if f.name.name == op && f.params.len() == arity && m.mods.is_static))
                }
                ItemKind::Func(f) => f.name.name == op && f.params.len() == arity && f.params.iter().any(|p| crate::index::type_head_name(&p.ty).as_deref() == Some(c)),
                _ => false,
            };
            found.then(|| k.clone())
        })
    }

    /// A use of an operator function with a class operand (`a + b`, `-a`, `a += b`, and `a < b`
    /// for a class that is not `Comparable`): a call of the crate-local trait's method,
    /// `crate::__TsOp_add::add(a, b)`, which picks the overload by the operand types
    /// (`operator_fn`). An operand of a subclass is lent as a reference of the class that
    /// declares the operator (`dog.__self_Animal()`); a named operand is copied, as for any
    /// operator function. `None` when no operand is a class.
    pub fn class_operator_call(&mut self, op: &str, prefix: bool, operands: &[&Expr], sp: rustc_span::Span) -> Option<PExpr> {
        let (_, method, kind) = super::item::operator_trait(op, prefix)?;
        let classes: Vec<Option<String>> = operands.iter().map(|e| self.type_of(e).and_then(|t| self.class_of_type(&t))).collect();
        let first = classes.iter().flatten().next()?.clone();
        let arity = operands.len();
        let owner = self.class_op_owner(&first, op, arity);
        if kind == super::item::OpKind::Lt {
            // a `Comparable` class's `<` is its `PartialOrd`
            let comparable = |c: &str| self.ix.owners_for(c).iter().any(|o| o == "Comparable");
            if classes.iter().all(|c| c.is_some()) && owner.as_deref().is_none_or(comparable) {
                return None;
            }
        }
        let method = if kind == super::item::OpKind::Lt { "lt" } else { method };
        // a library's operator is its trait's: `::Lib::__TsOp_add::add(a, b)`
        let krate = owner.as_ref().filter(|o| self.ix.external.contains(*o)).and_then(|o| self.extern_op_crate(o, op, arity));
        if krate.is_none() {
            self.class_op_traits.insert(method.to_string(), kind);
        }
        // the operator function's parameter types type literal operands (`v * 3`)
        let mut ctx: Vec<Option<Type>> = match operands {
            [l, r_] => match self.user_op_params(l, r_, op) {
                Some((a, b)) => vec![Some(a), Some(b)],
                None => vec![None, None],
            },
            _ => vec![None],
        };
        // `3 * v` with `*` overloaded on (V, Double) and (Double, V): the overloads whose
        // other operands take the class say the literal's type
        if let [_, _] = operands
            && let Some(o) = &owner
        {
            let heads: Vec<Option<String>> = classes.iter().map(|c| c.as_ref().and(owner.clone())).collect();
            let cands: Vec<Vec<Type>> = self
                .ix
                .methods_on(o, op)
                .into_iter()
                .chain(self.ix.funcs_by_base.get(op).into_iter().flatten())
                .filter(|f| f.param_types.len() == 2)
                .map(|f| f.param_types.iter().map(|t| super::item::replace_self(t, &crate::index::named_type(o))).collect::<Vec<_>>())
                .filter(|ts| ts.iter().zip(&heads).all(|(t, h)| h.is_none() || crate::index::type_head_name(t) == *h))
                .collect();
            for i in 0..2 {
                if classes[i].is_none() && ctx[i].is_none() {
                    let ts: Vec<String> = cands.iter().map(|c| format!("{:?}", c[i].kind)).collect::<crate::fx::HashSet<_>>().into_iter().collect();
                    if ts.len() == 1 {
                        ctx[i] = cands.first().map(|c| c[i].clone());
                    }
                }
            }
        }
        let mut args = ThinVec::new();
        // `w.m += x` with `m` a class value stored in a class's property: get, apply, set, as for
        // a property with a setter (#366): `{ let __h = x; let mut __v = w.m.clone();
        // add_assign(&mut __v, __h); w.m = __v }`, the target's indices and the right side first
        let mut st = ThinVec::new();
        // (also a computed property of an object, `h.wallet.m += x`: its setter gets the result)
        let computed_target = matches!(&super::class::strip_parens(operands[0]).kind, ExprKind::Member(b, n) if self.computed_class_prop(b, &n.name));
        let stored = (kind == super::item::OpKind::Compound && (self.class_place_root(operands[0]).is_some() || computed_target)).then(|| self.hoist_indices(operands[0], &mut st));
        for (i, e) in operands.iter().enumerate() {
            let esp = self.sp(e.span);
            if i == 0 && kind == super::item::OpKind::Compound {
                if stored.is_some() {
                    continue;
                }
                let p = self.place(e, true);
                args.push(self.rb.addr_of(true, p, esp));
                continue;
            }
            // (a class operand is not upcast by its context: it is lent below)
            let c = if classes[i].is_some() { None } else { ctx.get(i).cloned().flatten() };
            let v = self.expr_with(e, c.as_ref());
            let up = classes[i].as_ref().and_then(|c| {
                let d = self.class_op_owner(c, op, arity)?;
                (d != *c && self.is_dispatch_class(&d)).then_some(d)
            });
            let v = match up {
                Some(d) => self.rb.method(v, &format!("__self_{d}"), esp, ThinVec::new(), esp),
                None if (is_place_like(e) || matches!(e.kind, ExprKind::Dollar(..))) && !(self.implicit_copies && is_clone(&v)) => self.rb.method(v, "clone", esp, ThinVec::new(), esp),
                None => v,
            };
            args.push(v);
        }
        let tr = format!("__TsOp_{method}");
        let callee = match &krate {
            Some(k) => self.rb.expr_path(self.rb.global_path(&[k, &tr, method], sp)),
            None => self.rb.expr_path(self.rb.path(&["crate", &tr, method], sp)),
        };
        let Some(target) = stored else {
            return Some(self.rb.call(callee, args, sp));
        };
        let rhs = args.pop().expect("the right side");
        let h = self.gensym("h");
        st.push(self.rb.local(self.rb.pat_ident(&h, false, sp), None, Some(rhs), None, sp));
        let v = self.writeback_get(&target, &mut st);
        let place = self.place(&v, true);
        let call = self.rb.call(callee, thin_vec![self.rb.addr_of(true, place, sp), self.rb.expr_ident(&h, sp)], sp);
        st.push(self.rb.semi(call));
        self.writeback_set(&target, &v, &mut st);
        Some(self.rb.block_expr(self.rb.block(st, sp), None))
    }

    /// Parameter types of the single binary operator function `op` declared by an operand's type.
    fn user_op_params(&self, l: &Expr, r: &Expr, op: &str) -> Option<(Type, Type)> {
        let mut found: Vec<(String, Type, Type)> = vec![];
        for e in [l, r] {
            let Some(t) = self.type_of(e) else { continue };
            if let Recv::Crate(o) = self.recv_of(&t) {
                // (a generic type's parameters as the operand binds them: `Vec2<Double> * 2`)
                let map = self.owner_subst(&self.norm_ty(&t), |_| true);
                for f in self.ix.methods_on(&o, op) {
                    if let [a, b] = f.param_types.as_slice()
                        && !found.iter().any(|(m, ..)| *m == f.mangled)
                    {
                        // (not the operator's own generic parameters)
                        let own: crate::fx::HashMap<String, Type> = map.iter().filter(|(k, _)| !f.generics.contains(k)).map(|(k, v)| (k.clone(), v.clone())).collect();
                        found.push((f.mangled.clone(), super::tyenv::subst(a, &own, None), super::tyenv::subst(b, &own, None)));
                    }
                }
            }
        }
        if found.len() == 1 { found.pop().map(|(_, a, b)| (a, b)) } else { None }
    }

    /// `e as? Click`, `e as! Click`, `e is Click` where `e: any Event` and `Click` is a concrete
    /// type (a struct, enum or class of the program, or a standard type such as `Int` that an
    /// extension makes conform): a downcast through the object's `Any` (`__ts_as_any_Event`, from
    /// the hidden copy trait every conformer of a copyable existential has). The result is a
    /// copy, as in Swift.
    fn existential_downcast(&mut self, inner: &Expr, kind: CastKind, ty: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        let target = self.norm_cow(ty);
        let tname = match &target.kind {
            TypeKind::Path(segs) => {
                let n = segs.last()?.name.name.clone();
                let concrete = self.ix.types.contains(&n) || builtin_type(&n).is_some() || matches!(n.as_str(), "Array" | "Dictionary" | "Set");
                // (or a type parameter, `$0 as? P` with `P: Plugin`: one `'static` type per call)
                let generic = segs.len() == 1 && self.is_generic_name(&n);
                if !(concrete || generic) || self.ix.protocols.contains_key(&n) || (self.is_generic_name(&n) && !generic) {
                    return None;
                }
                n
            }
            TypeKind::Array(_) => "Array".to_string(),
            TypeKind::Dictionary(..) => "Dictionary".to_string(),
            _ => return None,
        };
        let proto = match self.type_of(inner).map(|t| self.norm_ty(&t).kind) {
            Some(TypeKind::Any(ps)) if ps.len() == 1 => crate::index::type_head_name(&ps[0])?,
            Some(TypeKind::Path(segs)) if segs.len() == 1 && self.ix.protocols.contains_key(&segs[0].name.name) => segs[0].name.name.clone(),
            _ => return None,
        };
        if !self.clone_protos.contains(&proto) {
            return None;
        }
        let v = if is_place_like(inner) { self.place(inner, false) } else { self.expr(inner) };
        let any = self.rb.method(v, &format!("__ts_as_any_{proto}"), sp, ThinVec::new(), sp);
        let t = self.ty(&target, TyPos::Other);
        Some(match kind {
            CastKind::Is => self.rb.method_seg(any, self.rb.segment("is", sp, Some(thin_vec![t])), ThinVec::new(), sp),
            _ => {
                let r_ = self.rb.method_seg(any, self.rb.segment("downcast_ref", sp, Some(thin_vec![t])), ThinVec::new(), sp);
                let c = self.rb.method(r_, "cloned", sp, ThinVec::new(), sp);
                if kind == CastKind::AsForce {
                    let msg = self.rb.str_lit(&format!("Could not cast value to '{tname}'"), sp);
                    self.rb.method(c, "expect", sp, thin_vec![msg], sp)
                } else {
                    c
                }
            }
        })
    }

    /// `error as? MyError`, `as!`, `is` with `error: any Error` (a caught error, an `Error`
    /// variable or payload): the error it holds, downcast (`ts_err_ref` looks through a
    /// `SwiftError` that wraps another). The result is a copy, as in Swift.
    fn error_downcast(&mut self, inner: &Expr, kind: CastKind, ty: &Type, sp: rustc_span::Span) -> Option<PExpr> {
        if !self.type_of(inner).is_some_and(|t| self.is_error_existential(&t)) {
            return None;
        }
        let target = self.norm_ty(ty);
        let n = crate::index::type_head_name(&target)?;
        if self.ix.protocols.contains_key(n.as_str()) || self.class_of_type(&target).is_some() || self.is_generic_name(&n) {
            return None;
        }
        let v = if is_place_like(inner) { self.place(inner, false) } else { self.expr(inner) };
        let r_ = self.rb.addr_of(false, self.rb.deref(v, sp), sp);
        let e = self.rb.call_global(&["rustyswift_rt", "ts_err_ref"], thin_vec![r_], sp);
        let t = self.ty(&target, TyPos::Other);
        Some(match kind {
            CastKind::Is => self.rb.method_seg(e, self.rb.segment("is", sp, Some(thin_vec![t])), ThinVec::new(), sp),
            _ => {
                let d = self.rb.method_seg(e, self.rb.segment("downcast_ref", sp, Some(thin_vec![t])), ThinVec::new(), sp);
                let c = self.rb.method(d, "cloned", sp, ThinVec::new(), sp);
                if kind == CastKind::AsForce {
                    let msg = self.rb.str_lit(&format!("Could not cast value to '{n}'"), sp);
                    self.rb.method(c, "expect", sp, thin_vec![msg], sp)
                } else {
                    c
                }
            }
        })
    }

    /// Is `base.name` a stored property of function type (called as `(base.name)(…)`)?
    fn is_fn_field(&self, base: &Expr, name: &str) -> bool {
        if self.type_ref_of(base).is_some() || !self.is_field_access(base, name) {
            return false;
        }
        match self.type_of(base) {
            Some(bt) => matches!(self.member_type(&bt, name).map(|t| t.kind), Some(TypeKind::Function { .. })),
            None => {
                !self.ix.methods_by_base.contains_key(name)
                    && self.ix.structs.values().any(|s| s.fields.iter().any(|(f, t)| f == name && matches!(t.as_ref().map(|t| &t.kind), Some(TypeKind::Function { .. }))))
            }
        }
    }

    /// A call of a crate function or method whose arguments match none of its declarations by
    /// label or count: Swift's wording (`missing argument label 'x:' in call`) instead of the
    /// "cannot find function" rustc would give for the unmatched mangled name (#327).
    pub(super) fn label_mismatch(&mut self, base: &str, args: &[Arg], callee: &Callee, sp: rustc_span::Span) {
        let cands: Vec<FuncInfo> = match callee {
            Callee::Free => {
                if SWIFT_FREE_FUNCTIONS.contains(&base)
                    || self.ix.imported_items.contains(base)
                    || self.ix.methods_by_base.contains_key(base)
                    || self.fns.iter().any(|f| f.local_fn_rets.contains_key(base))
                {
                    return;
                }
                self.ix.candidates(base, false).into_iter().cloned().collect()
            }
            Callee::Static(owner) if owner != "Self" && base != "init" => self.ix.methods_on(owner, base).into_iter().filter(|f| f.is_static).cloned().collect(),
            Callee::Method(Recv::Crate(owner), _) if self.label_checked_owner(owner) => self.ix.methods_on(owner, base).into_iter().filter(|f| !f.is_static).cloned().collect(),
            _ => return,
        };
        if cands.is_empty() || cands.iter().any(|f| match_args(&f.params, args).is_some()) {
            return;
        }
        let span = self.tsp(sp);
        let sig = |f: &FuncInfo| format!("{base}({})", f.params.iter().map(|p| format!("{}:", p.label.as_ref().map_or("_", |l| l.name.as_str()))).collect::<String>());
        let [f] = cands.as_slice() else {
            let d = cands.iter().fold(rustyswift_syntax::Diagnostic::error(span, format!("no exact matches in call to `{base}`")), |d, f| d.with_note(format!("found candidate `{}`", sig(f))));
            self.diags.push(d);
            return;
        };
        let have: Vec<Option<&str>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.as_str())).collect();
        let want: Vec<Option<&str>> = f.params.iter().map(|p| p.label.as_ref().map(|l| l.name.as_str())).collect();
        let text = |ls: &[Option<&str>]| ls.iter().map(|l| format!("{}:", l.unwrap_or("_"))).collect::<String>();
        let plural = |n: usize, one: &str, many: &str| if n == 1 { one.to_string() } else { many.to_string() };
        // where Swift reports it: the argument list's `(` and `)` (a call written with them)
        let call = self.tsp(sp);
        let text_of = |sp: rustyswift_syntax::Span| self.sess.source_map().span_to_snippet(self.sp(sp)).unwrap_or_default();
        let open = args.first().and_then(|a| {
            let before = rustyswift_syntax::Span::new(call.lo, a.span.lo);
            text_of(before).trim_end().strip_suffix('(').map(|t| rustyswift_syntax::Span::new(call.lo + t.len() as u32, call.lo + t.len() as u32 + 1))
        });
        let close = text_of(call).ends_with(')').then(|| rustyswift_syntax::Span::new(call.hi - 1, call.hi));
        let mut at = span;
        let msg = if !f.params.iter().any(|p| p.variadic) && have.len() == want.len() {
            let diff: Vec<usize> = (0..have.len()).filter(|&i| have[i] != want[i]).collect();
            let picked = |ls: &[Option<&str>]| diff.iter().map(|&i| format!("{}:", ls[i].unwrap_or("_"))).collect::<String>();
            // (at the `(`; a lone argument that lacks its label, at the argument)
            at = open.unwrap_or(span);
            if diff.iter().all(|&i| have[i].is_none()) {
                if let [a] = args {
                    at = a.span;
                }
                format!("missing argument {} '{}' in call", plural(diff.len(), "label", "labels"), picked(&want))
            } else if diff.iter().all(|&i| want[i].is_none()) {
                format!("extraneous argument {} '{}' in call", plural(diff.len(), "label", "labels"), picked(&have))
            } else {
                format!("incorrect argument {} in call (have '{}', expected '{}')", plural(diff.len(), "label", "labels"), text(&have), text(&want))
            }
        } else {
            // match the arguments to the parameters in order, by label
            let mut ai = 0;
            let mut missing = vec![];
            let mut first_missing_at = None;
            for (pi, p) in f.params.iter().enumerate() {
                if have.get(ai).is_some_and(|l| *l == want[pi]) {
                    ai += 1;
                    while p.variadic && have.get(ai).is_some_and(|l| l.is_none()) {
                        ai += 1;
                    }
                } else if p.default.is_none() && !p.variadic {
                    // (Swift reports it where the first goes: before the next argument, or at the `)`)
                    if missing.is_empty() {
                        first_missing_at = args.get(ai).map(|a| a.span).or(close);
                    }
                    missing.push(want[pi].map_or(format!("#{}", pi + 1), |l| format!("'{l}'")));
                }
            }
            if ai == have.len() && !missing.is_empty() {
                at = first_missing_at.unwrap_or(span);
                format!("missing {} for {} {} in call", plural(missing.len(), "argument", "arguments"), plural(missing.len(), "parameter", "parameters"), missing.join(", "))
            } else if ai < have.len() && missing.is_empty() {
                at = args[ai].span;
                match &have[ai..] {
                    [Some(l)] => format!("extra argument '{l}' in call"),
                    [None] => "extra argument in call".to_string(),
                    extra => format!("extra arguments at positions {} in call", (ai..ai + extra.len()).map(|i| format!("#{}", i + 1)).collect::<Vec<_>>().join(", ")),
                }
            } else {
                format!("no exact matches in call to `{}`", sig(f))
            }
        };
        self.diags.push(rustyswift_syntax::Diagnostic::error(at, msg).with_note(format!("declared as `{}`", sig(f))));
    }

    /// Does a receiver of crate type `owner` see only its own methods (no standard-library
    /// protocol whose methods share a name with them)?
    fn label_checked_owner(&self, owner: &str) -> bool {
        self.ix.owners_for(owner).iter().all(|o| self.ix.types.contains(o) || self.ix.protocols.contains_key(o) || self.ix.classes.contains_key(o))
    }

    /// `construct` with the initializer named `base` (`init`, or an overload's `init_ts…`, #326).
    fn construct_with(&mut self, t: &TypeRef, base: &str, args: &[Arg], callee_span: rustyswift_syntax::Span, sp: rustc_span::Span) -> PExpr {
        let saved = std::mem::replace(&mut self.init_pick, (base != "init").then(|| base.to_string()));
        let v = self.construct(t, args, callee_span, sp);
        self.init_pick = saved;
        v
    }

    fn plain_args(&mut self, args: &[Arg]) -> ThinVec<PExpr> {
        args.iter().map(|a| self.expr(&a.value)).collect()
    }

    /// Resolve a call against the index: label matching, trailing closures, default
    /// arguments, parameter conventions. Returns the mangled name, the lowered args and the
    /// declaration it resolved to (`None`: not a crate function; a runtime or foreign one).
    ///
    /// Methods are looked up on the receiver's type when it is known (its own methods and
    /// those of protocols it conforms to). A builtin receiver only sees crate extensions of
    /// that builtin. An unknown receiver (generic, protocol-typed, not in the environment)
    /// sees every crate method with that name, as before.
    pub(super) fn resolve_args(&mut self, base: &str, args: &[Arg], callee: Callee) -> (String, ThinVec<PExpr>, Option<FuncInfo>) {
        // `Heap(xs, by: desc ? { $0 > $1 } : { $0 < $1 })`: one closure choosing between the two
        // bodies (`{ desc ? $0 > $1 : $0 < $1 }`), typed as any closure argument (two closure
        // literals would be two Rust types, and their parameters the callee's)
        let merged: Vec<Arg>;
        let args = if args.iter().any(|a| merge_closure_ternary(&a.value).is_some()) {
            merged = args.iter().map(|a| merge_closure_ternary(&a.value).map_or_else(|| a.clone(), |value| Arg { value, ..a.clone() })).collect();
            &merged[..]
        } else {
            args
        };
        let call_labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        // (every type's method of this name: only the ones the arguments can match are copied,
        // as the loop below takes the first of those; a large program has many same-named
        // methods, and copying them all for each call was quadratic)
        let all = |this: &Self| -> Vec<FuncInfo> {
            this.ix.methods_by_base.get(base).map(|v| v.iter().filter(|(_, f)| match_args(&f.params, args).is_some()).map(|(_, f)| f.clone()).collect()).unwrap_or_default()
        };
        let mut core_call = false;
        let mut cands: Vec<FuncInfo> = match &callee {
            Callee::Free => {
                let own: Vec<FuncInfo> = self.ix.candidates(base, false).into_iter().cloned().collect();
                // the standard library's RustySwift functions, which the program's own (and an
                // imported Rust item of the name) shadow
                if own.is_empty() && !self.ix.imported_items.contains(base) {
                    core_call = true;
                    self.ix.core_funcs.get(base).cloned().unwrap_or_default()
                } else {
                    own
                }
            }
            Callee::Static(owner) if owner == "Self" => all(self),
            // a class's own initializers (an inherited one is a forwarder with the superclass's
            // type arguments substituted: `init(value: Double)` in `class Num: Holder<Double>`)
            Callee::Static(owner) if base == "init" && self.ix.inits.get(owner).is_some_and(|v| !v.is_empty()) => self.ix.inits[owner].clone(),
            Callee::Static(owner) => self.ix.methods_on(owner, base).into_iter().cloned().collect(),
            Callee::Method(Recv::Crate(owner), _) => {
                let own: Vec<FuncInfo> = self.ix.methods_on(owner, base).into_iter().cloned().collect();
                if own.is_empty() { all(self) } else { own }
            }
            // a String's members include those of the program's `extension Collection` (#330) and `extension Sequence` (#372)
            Callee::Method(Recv::Builtin(owner), _) if owner == "String" || owner == "Substring" => ["String", "Sequence", "Collection", "BidirectionalCollection"]
                .iter()
                .filter(|o| **o == "String" || !self.ix.protocols.contains_key(**o))
                .flat_map(|o| self.ix.methods_on(if *o == "String" { owner } else { o }, base).into_iter().map(move |f| (*o, f)))
                .filter(|(o, f)| *o != "Sequence" || !self.ix.array_like_members.contains(&f.mangled))
                .map(|(_, f)| f.clone())
                .collect(),
            // an Array's, Set's or Dictionary's include those of the program's `extension Sequence`
            // and collection-protocol extensions
            Callee::Method(Recv::Builtin(owner), _) if matches!(owner.as_str(), "Array" | "Set" | "Dictionary") => {
                let own: Vec<FuncInfo> = self.ix.methods_on(owner, base).into_iter().cloned().collect();
                if own.is_empty() {
                    let protos: &[&str] = if owner == "Array" { &["Sequence", "Collection", "BidirectionalCollection", "RandomAccessCollection", "MutableCollection", "RangeReplaceableCollection"] } else { &["Sequence", "Collection"] };
                    // (the standard library's `@_arrayLike` members are an Array's only)
                    protos
                        .iter()
                        .filter(|o| !self.ix.protocols.contains_key(**o))
                        .flat_map(|o| self.ix.methods_on(o, base).into_iter().map(move |f| (*o, f)))
                        .filter(|(o, f)| owner == "Array" || *o != "Sequence" || !self.ix.array_like_members.contains(&f.mangled))
                        .map(|(_, f)| f.clone())
                        .collect()
                } else {
                    own
                }
            }
            // a number's include those of the program's extensions of the numeric protocols it
            // conforms to (`extension BinaryInteger`)
            Callee::Method(Recv::Builtin(owner), _) if is_primitive_numeric(owner) => {
                let own: Vec<FuncInfo> = self.ix.methods_on(owner, base).into_iter().cloned().collect();
                if own.is_empty() {
                    super::numeric_protocols_of(owner).iter().filter(|o| !self.ix.protocols.contains_key(**o)).flat_map(|o| self.ix.methods_on(o, base)).cloned().collect()
                } else {
                    own
                }
            }
            Callee::Method(Recv::Builtin(owner), _) => self.ix.methods_on(owner, base).into_iter().cloned().collect(),
            // a value of a generic `S: Sequence` (or collection), or an opaque `some Sequence<T>`:
            // only the program's extensions of those protocols, not another type's method of the
            // name (`Box.map`)
            Callee::Method(Recv::Unknown, Some(t)) if self.std_sequence_type(t) => ["Sequence", "Collection", "BidirectionalCollection", "RandomAccessCollection", "MutableCollection", "RangeReplaceableCollection"]
                .iter()
                .filter(|o| !self.ix.protocols.contains_key(**o))
                .flat_map(|o| self.ix.methods_on(o, base))
                .cloned()
                .collect(),
            Callee::Method(Recv::Unknown, _) => all(self),
        };
        // a number's `Self` (a parameter of an `extension BinaryInteger` member) is its type,
        // also for a generic `T: BinaryInteger`
        let recv_self = match &callee {
            Callee::Method(Recv::Builtin(o), Some(t)) if is_primitive_numeric(o) => Some(t.clone()),
            Callee::Method(_, Some(t)) if self.generic_numeric(t).is_some() => Some(t.clone()),
            _ => None,
        };
        // the receiver's type arguments, for parameters typed by its type parameters (#391):
        // `bx.put(4)` on a `Box<Double>` passes `4.0`
        let owner_map = self.receiver_type_args(base, &callee);
        // the initializer overload resolution chose (#326)
        if base == "init"
            && let Some(p) = self.init_pick.take()
        {
            cands.retain(|f| f.mangled == mangle(&p, &f.labels));
        }
        // exact label match first
        cands.sort_by_key(|f| f.labels != call_labels);
        let generic_expected = self.generic_call_expected.take();
        let text_recv = matches!(&callee, Callee::Method(Recv::Builtin(o), _) if o == "String" || o == "Substring");
        for f in &cands {
            if let Some(mapping) = match_args(&f.params, args) {
                // a function of the standard library's RustySwift part: its arguments are lowered
                // as a runtime function's were, unless its declaration changes how one is passed
                // (`borrow xs` for a sequence parameter)
                // (`borrow xs` for a sequence parameter, an `@autoclosure` parameter)
                if core_call
                    && mapping.iter().all(|m| matches!(m, ArgMap::Arg(_)))
                    && !args.iter().any(|a| matches!(a.value.kind, ExprKind::Ownership(OwnershipOp::Borrow, _)))
                    && !f.params.iter().any(|p| p.autoclosure)
                {
                    let lowered = match self.core_assoc_args(f, args, &mapping) {
                        Some(l) => l,
                        None => self.foreign_args(base, args, &callee),
                    };
                    return (f.mangled.clone(), lowered, Some(f.clone()));
                }
                // an argument for an `@autoclosure` parameter is a closure that evaluates it
                let wrapped: Vec<Arg>;
                let args: &[Arg] = if f.params.iter().any(|p| p.autoclosure) {
                    let mut w = args.to_vec();
                    for (p, m) in f.params.iter().zip(&mapping) {
                        if let (true, ArgMap::Arg(i)) = (p.autoclosure, m) {
                            w[*i].value = autoclosure(&args[*i].value);
                        }
                    }
                    wrapped = w;
                    &wrapped
                } else {
                    args
                };
                // (a method's parameter types may also mention its owner's type parameters, which the
                // receiver binds: only a free function's are bound from its arguments)
                let bind_args: &[Arg] = if matches!(callee, Callee::Free) { args } else { &[] };
                let gmap = self.generic_bindings(f, generic_expected.as_ref(), bind_args);
                let mut out = ThinVec::new();
                let mut bounds = f.generic_bounds.clone();
                // an initializer's arguments may be typed by its type's parameters (`init(s: S)` in
                // `struct W<S: Sequence>`)
                if let Callee::Static(owner) = &callee
                    && base == "init"
                    && let Some(info) = self.ix.structs.get(owner)
                {
                    bounds.extend(info.generic_bounds.iter().cloned());
                }
                let saved_bounds = std::mem::replace(&mut self.callee_bounds, bounds);
                let substituted: Vec<Param> = f
                    .params
                    .iter()
                    .map(|p| {
                        let keys: Vec<String> = owner_map.keys().filter(|k| !f.generics.contains(k)).cloned().collect();
                        if (keys.is_empty() || !super::tyenv::mentions(&p.ty, &keys)) && recv_self.is_none() {
                            return p.clone();
                        }
                        let map: crate::fx::HashMap<String, Type> = keys.iter().map(|k| (k.clone(), owner_map[k].clone())).collect();
                        Param { ty: super::tyenv::subst(&p.ty, &map, recv_self.as_ref()), ..p.clone() }
                    })
                    .collect();
                let inout_roots: Vec<String> = args.iter().filter_map(|a| match &a.value.kind {
                    ExprKind::InOut(b) => place_root_name(b),
                    _ => None,
                }).collect();
                let outer_roots = std::mem::replace(&mut self.call_inout_roots, inout_roots);
                let saved_ptys = std::mem::replace(&mut self.callee_param_types, substituted.iter().map(|p| p.ty.clone()).collect());
                for ((p, m), orig) in substituted.iter().zip(mapping).zip(&f.params) {
                    let single = if let ArgMap::Arg(i) = m { Some(i) } else { None };
                    let v = match m {
                        // a generic `C: Collection` (not a Rust sequence) passed for a
                        // `some Sequence<T>`: an Array of its elements, `ts_collection_array(&c)`
                        ArgMap::Arg(i) if self.collection_for_some_sequence(&args[i].value, orig) => {
                            let v = if is_place_like(&args[i].value) { self.place(&args[i].value, false) } else { self.expr(&args[i].value) };
                            let vsp = v.span;
                            let r = self.rb.addr_of(false, v, vsp);
                            self.rb.call_global(&["rustyswift_rt", "ts_collection_array"], thin_vec![r], vsp)
                        }
                        // a `Self` parameter of an `extension BinaryInteger` member, called on a
                        // generic `T: BinaryInteger`: the argument is a `T` (a literal too)
                        ArgMap::Arg(i)
                            if p.mode == ParamMode::Owned
                                && matches!(orig.ty.kind, TypeKind::SelfType)
                                && recv_self.as_ref().is_some_and(|t| self.generic_numeric(t).is_some()) =>
                        {
                            self.expr_with(&args[i].value, Some(&p.ty))
                        }
                        // a key path literal for a key path parameter: a `KeyPath` value, whose
                        // root is what the other arguments bind (`sorted(people, by: \.age)`)
                        ArgMap::Arg(i) if super::key_path::key_path_literal(&args[i].value).is_some() && self.key_path_type(&p.ty).is_some() => {
                            let mut full = gmap.clone();
                            for g in &f.generics {
                                full.entry(g.clone()).or_insert(Type { kind: TypeKind::Infer, span: rustyswift_syntax::Span::DUMMY });
                            }
                            let t = super::tyenv::subst(&self.norm_cow(&p.ty), &full, None);
                            self.expr_with(&args[i].value, Some(&t))
                        }
                        ArgMap::Arg(i) if matches!(args[i].value.kind, ExprKind::Closure(_)) && !gmap.is_empty() && p.mode == ParamMode::Owned => {
                            // type parameters the context does not bind stay for rustc to infer
                            let mut full = gmap.clone();
                            for g in &f.generics {
                                full.entry(g.clone()).or_insert(Type { kind: TypeKind::Infer, span: rustyswift_syntax::Span::DUMMY });
                            }
                            let t = super::tyenv::subst(&self.norm_cow(&p.ty), &full, None);
                            let open = match &t.kind {
                                TypeKind::Function { params, .. } => params.iter().any(|t| super::tyenv::names_any(t, &f.generics)),
                                _ => true,
                            };
                            if open {
                                self.arg_for_param(&args[i], p)
                            } else {
                                self.closure_escaping = p.escaping;
                                self.closure_annotate = true;
                                let v = self.expr_unboxed(&args[i].value, Some(&t));
                                self.closure_escaping = false;
                                self.closure_annotate = false;
                                v
                            }
                        }
                        // an `extension Collection` member's `Element` is a String's `Character` (#330)
                        ArgMap::Arg(i) if text_recv && !f.generics.iter().any(|g| g == "Element") && matches!(&p.ty.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == "Element" && s[0].generic_args.is_empty()) => {
                            let mut p = p.clone();
                            p.ty = Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: "Character".into(), span: p.ty.span }, generic_args: vec![] }]), span: p.ty.span };
                            self.arg_for_param(&args[i], &p)
                        }
                        // a collection literal for `[() throws -> T]`: its elements are typed by the
                        // parameter with the callee's own type parameters left for rustc to infer
                        // (they are not in scope at the call)
                        ArgMap::Arg(i)
                            if matches!(args[i].value.kind, ExprKind::Array(_) | ExprKind::Dictionary(_))
                                && p.mode != ParamMode::Inout
                                && !f.generics.is_empty()
                                && !type_is_generic(&p.ty, self)
                                && super::tyenv::mentions(&p.ty, &f.generics) =>
                        {
                            let mut full = gmap.clone();
                            // `[{ 1 }, { 2 }]` for `[() -> T]`: `T` is the closures' result
                            if let Some((elem, closure)) = self.literal_closure_elem(&self.norm_ty(&p.ty), &args[i].value)
                                && let TypeKind::Function { params, ret, .. } = &elem.kind
                                && let Some(rt) = {
                                    let mut open = gmap.clone();
                                    for g in &f.generics {
                                        open.entry(g.clone()).or_insert(super::tyenv::infer_ty());
                                    }
                                    let ps: Vec<Type> = params.iter().map(|t| super::tyenv::subst(t, &open, None)).collect();
                                    self.closure_result_type(closure, &ps)
                                }
                            {
                                for g in &f.generics {
                                    if !full.contains_key(g)
                                        && let Some(t) = super::item::bind_assoc(ret, &self.norm_ty(&rt), g)
                                        && !super::tyenv::mentions(&t, &f.generics)
                                    {
                                        full.insert(g.clone(), t);
                                    }
                                }
                            }
                            for g in &f.generics {
                                full.entry(g.clone()).or_insert(Type { kind: TypeKind::Infer, span: rustyswift_syntax::Span::DUMMY });
                            }
                            let mut p = p.clone();
                            p.ty = super::tyenv::subst(&self.resolve_assoc_paths(&self.norm_ty(&p.ty), &gmap), &full, None);
                            self.arg_for_param(&args[i], &p)
                        }
                        // `x: C.Element` with `C` bound to a String: a `Character` (#330)
                        ArgMap::Arg(i) if !gmap.is_empty() && super::tyenv::mentions(&p.ty, &f.generics) => {
                            let t = super::tyenv::subst(&self.resolve_assoc_paths(&self.norm_ty(&p.ty), &gmap), &gmap, None);
                            if super::tyenv::mentions(&t, &f.generics) || p.mode != ParamMode::Owned || has_assoc_path(&t) {
                                self.arg_for_param(&args[i], p)
                            } else {
                                let mut p = p.clone();
                                p.ty = t;
                                self.arg_for_param(&args[i], &p)
                            }
                        }
                        ArgMap::Arg(i) => self.arg_for_param(&args[i], p),
                        ArgMap::Default => {
                            let d = p.default.as_ref().expect("default");
                            // `as type: T.Type = T.self`: the metatype of the callee's own type
                            // parameter, which the call binds (`ts_metatype::<_>()`)
                            if let ExprKind::Member(b, n) = &d.kind
                                && n.name == "self"
                                && let ExprKind::Ident(t, g) = &b.kind
                                && g.is_empty()
                                && f.generics.contains(&t.name)
                            {
                                let dsp = self.sp(d.span);
                                let path = self.rb.global_path(&["rustyswift_rt", "ts_metatype"], dsp);
                                self.rb.call(self.rb.expr_path(path), ThinVec::new(), dsp)
                            } else {
                                let closed;
                                let d = if p.autoclosure {
                                    closed = autoclosure(d);
                                    &closed
                                } else {
                                    d
                                };
                                let v = self.expr_unboxed(d, Some(&p.ty));
                                // a `borrowing` parameter's default is a borrow of a temporary
                                if p.mode == ParamMode::Borrowing {
                                    let dsp = v.span;
                                    self.rb.addr_of(false, v, dsp)
                                } else {
                                    v
                                }
                            }
                        }
                        ArgMap::Variadic(idx) => {
                            // `sum(1, 2, 3)` → `sum(Vec::from([1, 2, 3]))`
                            let elem = match &p.ty.kind {
                                TypeKind::Array(e) if !type_is_generic(e, self) => {
                                    // (the callee's type parameters inside it, `((T) -> T)...`, are
                                    // the ones bound at the call, or left for rustc to infer)
                                    if !f.generics.is_empty() && super::tyenv::mentions(e, &f.generics) {
                                        let mut full = gmap.clone();
                                        for g in &f.generics {
                                            full.entry(g.clone()).or_insert(super::tyenv::infer_ty());
                                        }
                                        Some(super::tyenv::subst(e, &full, None))
                                    } else {
                                        Some((**e).clone())
                                    }
                                }
                                _ => None,
                            };
                            let asp = idx.first().map_or(self.sp(p.span), |&i| self.sp(args[i].span.to(args[*idx.last().unwrap()].span)));
                            if idx.is_empty() {
                                self.rb.call_global(&["std", "vec", "Vec", "new"], ThinVec::new(), asp)
                            } else {
                                let es: ThinVec<_> = idx.iter().map(|&i| self.expr_expect(&args[i].value, elem.as_ref())).collect();
                                let arr = self.rb.array(es, asp);
                                self.rb.call_global(&["std", "vec", "Vec", "from"], thin_vec![arr], asp)
                            }
                        }
                    };
                    let v = match single {
                        Some(i) => {
                            let bounds = self.callee_bounds.clone();
                            if self.check_nested_class_seq(&p.ty, &args[i].value, &bounds) {
                                v
                            } else {
                                self.wrap_class_seq_arg(v, &args[i], p)
                            }
                        }
                        None => v,
                    };
                    out.push(v);
                }
                self.call_inout_roots = outer_roots;
                self.callee_bounds = saved_bounds;
                self.callee_param_types = saved_ptys;
                self.hoist_inout_conflicts(&f.params, args, &mut out);
                return (f.mangled.clone(), out, Some(f.clone()));
            }
        }
        // a trailing closure to a standard-library method keeps its parameter's label
        // (`xs.sorted { … }` is `sorted(by:)`)
        let mut call_labels = call_labels;
        if !matches!(callee, Callee::Free)
            && args.last().is_some_and(|a| a.label.is_none() && matches!(a.value.kind, ExprKind::Closure(_)))
            && let Some(l) = trailing_closure_label(base, &call_labels[..call_labels.len() - 1])
        {
            *call_labels.last_mut().expect("closure") = Some(l.to_string());
        }
        let name = match callee {
            // `drop(tx)` with no `func drop(_:)` of the program is Rust's `drop`, which ends a
            // value early (a channel's sender, a lock's guard, #427)
            Callee::Free if base == "drop" && call_labels.iter().all(|l| l.is_none()) => base.to_string(),
            // `name.clone()` of a value of a Rust type: Rust's method, unless the program
            // declares one of that name (`index::RESERVED_METHOD_NAMES`)
            _ => match mangle(base, &call_labels) {
                m if m != base && call_labels.iter().all(|l| l.is_none()) && !self.ix.methods.contains_key(&m) => base.to_string(),
                m => m,
            },
        };
        let lowered = self.foreign_args(base, args, &callee);
        (name, lowered, None)
    }

    /// The type arguments of a call's receiver type, by the type's parameter names: a value of
    /// `Box<Double>` (`bx.put(4)`), or the type written at a static call or construction
    /// (`static_owner_args`). Empty when unknown or not fully known.
    fn receiver_type_args(&mut self, base: &str, callee: &Callee) -> crate::fx::HashMap<String, Type> {
        let written = self.static_owner_args.take();
        let owner = match callee {
            // an Array, Set or Dictionary: `Element` in the program's extension of it, or of
            // `Sequence` or a collection protocol (`d.counted(by: { $0.value })`)
            Callee::Method(Recv::Builtin(o), Some(t)) if matches!(o.as_str(), "Array" | "Set" | "Dictionary") => {
                let el = match self.norm_ty(t).kind {
                    TypeKind::Array(e) => Some(*e),
                    TypeKind::Dictionary(k, v) => Some(Type { kind: TypeKind::Tuple(vec![*k, *v], vec![Some("key".into()), Some("value".into())]), span: t.span }),
                    TypeKind::Path(segs) if o == "Set" => segs[0].generic_args.first().cloned(),
                    _ => None,
                };
                return el.filter(|e| !matches!(e.kind, TypeKind::Infer)).map(|e| [("Element".to_string(), e)].into_iter().collect()).unwrap_or_default();
            }
            Callee::Method(Recv::Crate(o), Some(t)) => match &self.norm_ty(t).kind {
                TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == *o => self.norm_ty(t),
                _ => return Default::default(),
            },
            Callee::Static(o) => {
                let args = written.unwrap_or_default().iter().map(|t| self.norm_ty(t)).collect();
                let mut t = crate::index::named_type(o);
                if let TypeKind::Path(segs) = &mut t.kind {
                    segs[0].generic_args = args;
                }
                t
            }
            _ => return Default::default(),
        };
        let TypeKind::Path(segs) = &owner.kind else { return Default::default() };
        let o = segs[0].name.name.clone();
        let own = self.ix.structs.get(&o).map_or(0, |i| i.generic_params.len());
        if !segs[0].generic_args.is_empty() && segs[0].generic_args.len() != own {
            return Default::default();
        }
        // a member a superclass declares takes the superclass's arguments: `n.put(3)` on a
        // `class Num: Holder<Double>`
        let map = self.owner_subst(&owner, |c| self.declares_method(c, base));
        if map.values().any(|t| matches!(t.kind, TypeKind::Infer)) {
            return Default::default();
        }
        map
    }

    /// Arguments of a call that is not a crate function (runtime, std or foreign crate).
    /// Integer literals take the element type where the runtime method is generic over it
    /// (`append`, `contains`, `reduce`'s initial value …); free generic helpers (`max(1, 2)`)
    /// default to `Int`; anything else is left for rustc to infer from the callee's signature.
    /// The arguments of a call of the core's generic function with a parameter typed by an
    /// associated type (`stride(from:to:by:)`'s `by stride: T.Stride`): `T` is the common
    /// numeric type of the arguments typed `T` (`stride(from: Int8(1), to: 5, by: 2)`: `Int8`),
    /// and an argument typed `T.Stride` has that type's `Stride` (`Int`). `None` where the
    /// arguments do not fix `T`, or for any other function.
    fn core_assoc_args(&mut self, f: &FuncInfo, args: &[Arg], mapping: &[ArgMap]) -> Option<ThinVec<PExpr>> {
        let rooted = |t: &Type, n: usize| matches!(&t.kind, TypeKind::Path(segs) if segs.len() == n && segs.iter().all(|s| s.generic_args.is_empty()) && f.generics.contains(&segs[0].name.name));
        if !f.params.iter().any(|p| rooted(&p.ty, 2)) || !f.params.iter().all(|p| rooted(&p.ty, 1) || rooted(&p.ty, 2)) {
            return None;
        }
        let arg = |i: usize| match mapping[i] {
            ArgMap::Arg(j) => Some(&args[j].value),
            _ => None,
        };
        let mut ctxs: Vec<Type> = vec![];
        for (i, p) in f.params.iter().enumerate() {
            let TypeKind::Path(segs) = &p.ty.kind else { return None };
            let g = &segs[0].name.name;
            let vals: Vec<&Expr> = f.params.iter().enumerate().filter(|(_, q)| rooted(&q.ty, 1) && matches!(&q.ty.kind, TypeKind::Path(s) if &s[0].name.name == g)).filter_map(|(k, _)| arg(k)).collect();
            let t = self.operand_ctx(&vals, None).filter(|t| self.numeric_of(t).is_some())?;
            ctxs.push(if segs.len() == 1 { t } else { self.assoc_of(&t, &segs[1].name.name)? });
            arg(i)?;
        }
        Some((0..f.params.len()).map(|i| self.expr_with(arg(i).expect("checked"), Some(&ctxs[i]))).collect())
    }

    fn foreign_args(&mut self, base: &str, args: &[Arg], callee: &Callee) -> ThinVec<PExpr> {
        let unknown_recv_elem = self.method_recv_elem.take();
        // `ps.sorted(by: <)` over class values whose `<` is an operator function: `{ $0 < $1 }`,
        // which calls the class's operator
        let rewritten: Vec<Arg>;
        let args = match callee {
            Callee::Method(_, Some(t))
                if let TypeKind::Array(e) = self.norm_ty(t).kind
                    && self.class_of_type(&e).is_some()
                    && args.iter().any(|a| matches!(a.value.kind, ExprKind::OperatorRef(op) if is_arith(op) || is_shift(op) || op == BinOp::Lt)) =>
            {
                rewritten = args
                    .iter()
                    .map(|a| match a.value.kind {
                        ExprKind::OperatorRef(op) if is_arith(op) || is_shift(op) || op == BinOp::Lt => Arg { value: operator_closure(op, a.value.span), ..a.clone() },
                        _ => a.clone(),
                    })
                    .collect();
                &rewritten[..]
            }
            _ => args,
        };
        let elem = match callee {
            // `reduce`'s initial value has the result's type when the call's context says it
            Callee::Method(..) if base == "reduce" && self.call_expected.is_some() => self.call_expected.take(),
            Callee::Method(_, Some(t)) => match self.norm_ty(t).kind {
                // `shapes.reduce(0) { $0 + $1.area() }`: an existential element never types the
                // initial value (#123)
                TypeKind::Array(e) if base == "reduce" && matches!(self.norm_ty(&e).kind, TypeKind::Any(_)) => None,
                TypeKind::Array(e) => Some(*e),
                // `xs.lazy.map(\.area).reduce(0, +)`: a lazy view's element
                _ if base == "reduce" && let Some(e) = super::tyenv::lazy_elem(&self.norm_ty(t)) => Some(e),
                // `seen.contains(.bold)` on a `Set<Style>`
                TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == "Set" && segs[0].generic_args.len() == 1 => {
                    Some(segs[0].generic_args[0].clone())
                }
                _ => None,
            },
            _ => None,
        };
        // `books.map { $0.title }`: the closure's parameters are class references
        let class_elem = match callee {
            // a Set of class objects: `flagged.map { $0.id }`
            Callee::Method(_, Some(t))
                if let TypeKind::Path(segs) = self.norm_ty(t).kind
                    && segs.len() == 1
                    && segs[0].name.name == "Set"
                    && let [e] = segs[0].generic_args.as_slice()
                    && self.class_of_type(e).is_some() =>
            {
                Some(e.clone())
            }
            // a dictionary's elements: `counts.sorted { $0.value > $1.value }` (not the value
            // closures of `mapValues` / `compactMapValues`)
            Callee::Method(_, Some(t))
                if let TypeKind::Dictionary(k, v) = self.norm_ty(t).kind
                    && (ELEMENT_CLOSURE_METHODS.contains(&base) || matches!(base, "sorted" | "min" | "max" | "reduce"))
                    && !matches!(base, "mapValues" | "compactMapValues") =>
            {
                Some(Type { kind: TypeKind::Tuple(vec![*k, *v], vec![Some("key".into()), Some("value".into())]), span: t.span })
            }
            Callee::Method(_, Some(t)) => match self.norm_ty(t).kind {
                // and labeled tuples: `rows.map { $0.name }`
                // and existentials: `animals.map { $0.intro() }` (#198)
                // (an unlabeled tuple too, when a part is an object or an existential:
                // `pairs.sort { $0.1.priority > $1.1.priority }`)
                TypeKind::Array(e)
                    if self.class_of_type(&e).is_some()
                        || matches!(&self.norm_cow(&e).kind, TypeKind::Tuple(_, ls) if !ls.is_empty())
                        || matches!(&self.norm_cow(&e).kind, TypeKind::Tuple(ts, _) if ts.iter().any(|t| self.class_of_type(t).is_some() || matches!(self.norm_cow(t).kind, TypeKind::Any(_))))
                        || matches!(self.norm_cow(&e).kind, TypeKind::Any(_))
                        // `[P]` of a class-constrained protocol `P`: `xs.sorted { $0.id < $1.id }`
                        || self.is_class_existential(&self.norm_cow(&e)) =>
                {
                    Some(*e)
                }
                _ => None,
            },
            _ => None,
        };
        let element_arg = |i: usize| match base {
            "append" | "contains" | "reduce" => i == 0,
            "insert" | "firstIndex" | "lastIndex" => i == 0 && args.len() <= 2,
            _ => false,
        };
        let free_ctx = match callee {
            Callee::Free if matches!(base, "sqrt" | "pow" | "floor" | "ceil") => Some(crate::index::named_type("Double")),
            Callee::Free => {
                let vals: Vec<&Expr> = args.iter().map(|a| &a.value).filter(|v| !matches!(v.kind, ExprKind::Closure(_))).collect();
                self.operand_ctx(&vals, None)
            }
            _ => None,
        };
        let mut out = ThinVec::new();
        // a function imported from a crate (`import serde_json.from_str`) most likely takes a
        // string literal as `&str`
        let imported = matches!(callee, Callee::Free) && self.ix.imported_items.contains(base) && !self.ix.funcs_by_base.contains_key(base);
        // `s.split(",")`, `s.replace("a", "b")`: a Rust `str` method that takes a pattern or a
        // `&str` gets a string literal as `&str` (#427)
        let imported = imported || (args.iter().all(|a| a.label.is_none()) && STR_PATTERN_METHODS.contains(&base)
            && match callee {
                Callee::Method(Recv::Builtin(t), _) if t == "String" => !self.ix.methods_by_base.get(base).is_some_and(|ms| ms.iter().any(|(o, _)| o == "String" || o == "StringProtocol")),
                // a `&str` the lowering does not type (`line.trim().split(",")`), when no type of the
                // program has a method of that name
                Callee::Method(Recv::Unknown, _) => !self.ix.methods_by_base.contains_key(base),
                Callee::Method(Recv::Builtin(t), _) if t.is_empty() => !self.ix.methods_by_base.contains_key(base),
                _ => false,
            });
        // `result.expect("message")`: Rust's `Option`/`Result::expect` takes a `&str`; so do the
        // constructors of std's path, OS-string, process and file types (`Path.new("data")`,
        // `File.open("notes.txt")`) (#427)
        let imported = imported
            || (base == "expect" && matches!(args, [a] if a.label.is_none()) && matches!(callee, Callee::Method(..)) && !self.ix.methods_by_base.contains_key(base))
            || matches!(callee, Callee::Static(o) if STD_STR_OWNERS.contains(&o.as_str()) && !self.ix.types.contains(o) && args.iter().all(|a| a.label.is_none()));
        // `s.split(sep)` with `sep: String`: a `str` pattern method also borrows a `String` (#427)
        let pattern_call = imported && STR_PATTERN_METHODS.contains(&base) && matches!(callee, Callee::Method(..));
        let mut ref_call = false;
        for (i, a) in args.iter().enumerate() {
            // rustc said this argument must be a borrow (a second lowering, `main.rs`), so a
            // literal is a `&str` too
            let told = self.borrow_args.contains(&a.value.span);
            if (imported || told) && let Some(text) = self.str_literal_text(&a.value) {
                // `trim_matches` needs a double-ended pattern, which a one-scalar `char` is
                let mut cs = text.chars();
                match (cs.next(), cs.next()) {
                    (Some(c), None) if base == "trim_matches" => out.push(self.rb.char_lit(c, self.sp(a.value.span))),
                    _ => out.push(self.rb.str_lit(&text, self.sp(a.value.span))),
                }
                continue;
            }
            // `animals.append(contentsOf: dogs)`, `objects.insert(contentsOf: boxes, at: 0)`: an
            // Array of a subclass, or of a class into one of a class existential, is upcast
            if let Callee::Method(_, Some(t)) = callee
                && matches!(base, "append" | "insert")
                && a.label.as_ref().is_some_and(|l| l.name == "contentsOf")
                && matches!(self.norm_ty(t).kind, TypeKind::Array(_))
                && let Some(v) = self.hier_array_upcast(&a.value, &t.clone(), false, self.sp(a.value.span))
            {
                out.push(v);
                continue;
            }
            let ctx = match callee {
                Callee::Free => free_ctx.clone(),
                // `perms.insert(.write)`, `perms.formUnion([.execute])`: an option set's set
                // algebra takes options of the receiver's type (#153)
                Callee::Method(_, Some(t)) if OPTION_SET_METHODS.contains(&base) && self.option_set_type(Some(t)).is_some() => Some(t.clone()),
                // (not the predicate of `ys.contains { $0 == nil }` over optionals, #217)
                Callee::Method(recv, _) if element_arg(i) && a.label.as_ref().is_none_or(|l| l.name == "of") && !(matches!(a.value.kind, ExprKind::Closure(_)) && matches!(base, "contains" | "firstIndex" | "lastIndex")) => match (&elem, recv) {
                    (Some(e), _) => Some(e.clone()),
                    // `word().contains("e")` on a `some Collection<Character>`: its element
                    (None, _) if let Callee::Method(_, Some(t)) = callee
                        && let Some(e) = self.opaque_collection_elem(t) =>
                    {
                        Some(e)
                    }
                    (None, Recv::Unknown) if base != "reduce" => Some(infer_ty()),
                    (None, _) => None,
                },
                // `x.truncatingRemainder(dividingBy: 2)`: a floating-point method's number
                // arguments have the receiver's type
                Callee::Method(_, Some(t)) if FLOAT_ARG_METHODS.contains(&base) && matches!(self.numeric_of(t), Some("f64" | "f32")) => Some(t.clone()),
                // `x.isMultiple(of: 2)` with `x: T`, `T: BinaryInteger` (or `Self` in
                // `extension BinaryInteger`): the literal is a `T`
                Callee::Method(_, Some(t))
                    if match self.generic_numeric(t) {
                        Some(true) => FLOAT_ARG_METHODS.contains(&base),
                        Some(false) => INT_ARG_METHODS.contains(&base),
                        None => false,
                    } =>
                {
                    Some(t.clone())
                }
                // `Double.random(in: 0..<1)`: a range of the type
                Callee::Static(owner) if base == "random" && a.label.as_ref().is_some_and(|l| l.name == "in") && is_primitive_numeric(owner) => {
                    let closed = matches!(&a.value.kind, ExprKind::Range(_, _, true) | ExprKind::Binary(BinOp::RangeClosed, ..));
                    let name = if closed { "ClosedRange" } else { "Range" };
                    Some(Type {
                        kind: TypeKind::Path(vec![PathSegment { name: Ident { name: name.into(), span: a.value.span }, generic_args: vec![crate::index::named_type(owner)] }]),
                        span: a.value.span,
                    })
                }
                _ => Some(infer_ty()),
            };
            // `steps.reduce({ $0 }) { acc, f in compose(acc, f) }` over stored closures: the
            // accumulator is a stored closure too, and so is what the combining closure returns (#163)
            let ctx = match (&elem, callee) {
                (Some(el), Callee::Method(..)) if base == "reduce" && args.len() == 2 && args[0].label.is_none() && matches!(self.norm_cow(el).kind, TypeKind::Function { .. }) => {
                    if i == 0 {
                        Some(el.clone())
                    } else {
                        Some(Type { kind: TypeKind::Function { params: vec![el.clone(), el.clone()], effects: Default::default(), ret: Box::new(el.clone()) }, span: el.span })
                    }
                }
                // `items.reduce(0) { $0 + $1.price }`: the initial value has the type the
                // combining closure returns (`Double`), not the element's
                (Some(el), Callee::Method(..))
                    if base == "reduce"
                        && i == 0
                        && args.len() == 2
                        && args[0].label.is_none()
                        && let ExprKind::Closure(c) = &args[1].value.kind
                        && let Some(r) = self.reduce_result_type(c, el)
                        && self.numeric_of(&r).is_some() =>
                {
                    Some(r)
                }
                // `shapes.reduce(0) { $0 + $1.area }` over `[any Shape]`: the closure's result
                // types the initial value, though the existential element does not (#123)
                (None, Callee::Method(_, Some(t)))
                    if base == "reduce"
                        && i == 0
                        && args.len() == 2
                        && args[0].label.is_none()
                        && let TypeKind::Array(el) = self.norm_ty(t).kind
                        && matches!(self.norm_cow(&el).kind, TypeKind::Any(_))
                        && let ExprKind::Closure(c) = &args[1].value.kind
                        && let Some(r) = self.reduce_result_type(c, &el)
                        && self.numeric_of(&r).is_some() =>
                {
                    Some(r)
                }
                // `xs.reduce(0, +)`: an operator combines two elements, so the initial value has
                // the element's type (a generic `T: Numeric` too)
                (Some(el), Callee::Method(..))
                    if base == "reduce" && i == 0 && args.len() == 2 && args[0].label.is_none() && matches!(args[1].value.kind, ExprKind::OperatorRef(_)) =>
                {
                    Some(el.clone())
                }
                _ => ctx,
            };
            // `x.rounded(.down)`: Swift's `FloatingPointRoundingRule`
            if matches!(base, "rounded" | "round")
                && let ExprKind::ImplicitMember(rule) = &a.value.kind
                && ROUNDING_RULES.contains(&rule.name.as_str())
                && !self.ix.cases_by_name.contains_key(&rule.name)
            {
                out.push(self.rb.expr_global(&["rustyswift_rt", "FloatingPointRoundingRule", &rule.name], self.sp(a.value.span)));
                continue;
            }
            // `reduce(into: acc) { $0 += $1 }`: the accumulator is `&mut U`
            self.closure_inout_first = base == "reduce" && i == 1 && args[0].label.as_ref().is_some_and(|l| l.name == "into") && matches!(a.value.kind, ExprKind::Closure(_));
            // `result.sort(by: areInIncreasingOrder)` in the standard library: its comparator
            // parameter (`(borrowing T, borrowing T) -> Bool`, already `&T`s) moves into the
            // algorithm, as the runtime's `sorted(by:)` passed its own (not `&mut f`, which LLVM
            // may leave a call through `<&mut F as FnMut>`)
            if matches!(callee, Callee::Method(..))
                && a.label.as_ref().is_some_and(|l| l.name == "by")
                && let ExprKind::Ident(id, g) = &a.value.kind
                && g.is_empty()
                && self.fns.last().is_some_and(|f| f.fn_params.contains(&id.name))
                && self.borrowing_fn_value(&a.value)
            {
                out.push(self.rb.expr_ident(&id.name, self.sp(a.value.span)));
                continue;
            }
            // `xs.sorted(by: byLength)` with a function value: the runtime passes `&T`
            if matches!(callee, Callee::Method(..))
                && matches!(base, "sorted" | "sort" | "min" | "max")
                && a.label.as_ref().is_some_and(|l| l.name == "by")
                && !matches!(a.value.kind, ExprKind::Closure(_) | ExprKind::OperatorRef(_))
                && !self.borrowing_fn_value(&a.value)
            {
                out.push(self.comparator_adapter(&a.value));
                continue;
            }
            // `xs.map(square)` with a stored function value: `xs.map { square($0) }`
            // a function-typed parameter passed to a standard-library method: `&mut f` (#129)
            // (not when it is stored: `handlers.append(h)` takes the closure value itself)
            // (not a two-parameter function over tuple elements, `zip(a, b).map(f)`: that is
            // `{ f($0, $1) }` below)
            if matches!(callee, Callee::Method(..))
                && !ctx.as_ref().is_some_and(|t| matches!(self.norm_cow(t).kind, TypeKind::Function { .. }))
                && !(ELEMENT_CLOSURE_METHODS.contains(&base)
                    && matches!(a.value.kind, ExprKind::Ident(..))
                    && matches!(self.type_of(&a.value).map(|t| t.kind), Some(TypeKind::Function { params, .. }) if params.len() >= 2))
                && let Some(v) = self.lend_fn_param(&a.value, false, self.sp(a.value.span))
            {
                out.push(v);
                continue;
            }
            // an element closure that only reads its element is lent each element (`element_ref.rs`)
            let lent = match callee {
                Callee::Method(Recv::Builtin(_), Some(t)) => self.element_ref_closure(base, args, i, Some(t)),
                _ => None,
            };
            let wrapped = if let Some(r) = &lent {
                ref_call = true;
                r.closure.clone()
            } else if matches!(callee, Callee::Method(..)) {
                // `zip(a, b).map(-)`, `pairs.map(combine)`: a two-parameter function over tuple
                // elements, as `{ combine($0, $1) }` (which destructures each tuple)
                match &a.value.kind {
                    ExprKind::OperatorRef(op)
                        if ELEMENT_CLOSURE_METHODS.contains(&base)
                            && !matches!(op, BinOp::NilCoalesce | BinOp::RangeHalfOpen | BinOp::RangeClosed | BinOp::Identical | BinOp::NotIdentical) =>
                    {
                        Some(operator_closure(*op, a.value.span))
                    }
                    // `names.reduce("", +)`: a string's `+` borrows its right operand
                    ExprKind::OperatorRef(BinOp::Add)
                        if base == "reduce" && i == 1 && args[0].label.is_none() && self.type_of(&args[0].value).is_some_and(|t| self.is_type_named(&t, "String")) =>
                    {
                        Some(operator_closure(BinOp::Add, a.value.span))
                    }
                    ExprKind::Ident(..)
                        if ELEMENT_CLOSURE_METHODS.contains(&base)
                            && matches!(self.type_of(&a.value).map(|t| t.kind), Some(TypeKind::Function { params, .. }) if params.len() >= 2) =>
                    {
                        let n = match self.type_of(&a.value).map(|t| t.kind) {
                            Some(TypeKind::Function { params, .. }) => params.len(),
                            _ => 2,
                        };
                        Some(call_wrapper(&a.value, n))
                    }
                    _ => self.fn_value_wrapper(&a.value, None),
                }
            } else {
                None
            };
            let value = wrapped.as_ref().unwrap_or(&a.value);
            self.closure_tuple_param = matches!(callee, Callee::Method(..)) && ELEMENT_CLOSURE_METHODS.contains(&base) && matches!(value.kind, ExprKind::Closure(_));
            // (also for elements of a crate value type: `path.map { $0 * $0 }` finds the type's
            // operator function, #144)
            // and for any other known element type: `["q"].map { $0 + $0 }` (#197)
            // (the receiver's element type: for `reduce`, `elem` may be the result's type)
            let recv_elem = match callee {
                Callee::Method(_, Some(t)) => match self.norm_ty(t).kind {
                    TypeKind::Array(e) => Some(*e),
                    // `try T(text: s).map { $0.v }`: an optional of a generic parameter
                    // (or of a protocol's associated type, in its default members: `parent.map { "\($0)" }`)
                    TypeKind::Optional(e)
                        if matches!(base, "map" | "flatMap")
                            && (matches!(&e.kind, TypeKind::Path(segs) if segs.len() == 1 && (self.is_generic_name(&segs[0].name.name) || self.self_assoc_names().contains(&segs[0].name.name)))
                                // or an existential: `xs.max { … }.map { $0.name }`
                                || matches!(&e.kind, TypeKind::Any(_))) =>
                    {
                        Some(*e)
                    }
                    // `w.map { $0.isLetter ? $0 : " " }`: a string's elements are `Character`s (#209)
                    _ if self.is_type_named(t, "String") => Some(crate::index::named_type("Character")),
                    // `orders.lazy.filter { $0.total > 15 }`: a lazy view's elements
                    _ if let Some(e) = super::tyenv::lazy_elem(&self.norm_cow(t)) => Some(e),
                    // `s.map { "\($0)" }` with `S: Sequence`: `S.Element` (#384)
                    // (and the program's own collections: `floor.firstIndex { $0?.item.sku == sku }`)
                    _ => self.generic_seq_elem(&self.norm_cow(t)).or_else(|| self.user_seq_elem(&self.norm_cow(t))),
                },
                Callee::Method(_, None) => unknown_recv_elem.clone(),
                _ => None,
            };
            // (and a generic parameter: `xs.map { $0.description }` with `T: CustomStringConvertible`, #306)
            let crate_elem = recv_elem.as_ref().filter(|e| {
                (!matches!(self.recv_of(e), Recv::Unknown)
                    || matches!(&e.kind, TypeKind::Path(segs) if (1..=2).contains(&segs.len()) && self.is_generic_name(&segs[0].name.name))
                    // an associated type a protocol extension constrains (`where Item: Numeric`)
                    || matches!(&e.kind, TypeKind::Path(segs) if segs.len() == 1 && (self.assoc_bounds.iter().any(|(a, _)| *a == segs[0].name.name) || self.self_assoc_names().contains(&segs[0].name.name)))
                    // stored closures: `fs.map { apply($0, to: 1) }`
                    || matches!(e.kind, TypeKind::Function { .. })
                    // metatypes of a class hierarchy: `types.map { $0.init() }` (#553)
                    || self.metatype_class(e).is_some()
                    // `Any`s: `bag.filter { $0 is Int }`
                    || self.is_any_value_type(e)
                    // existentials: `best.map { $0.name }` with `best: (any Animal)?`
                    || matches!(e.kind, TypeKind::Any(_)))
                    && self.class_of_type(e).is_none()
            });
            // `Dictionary(grouping: accounts, by: { $0.owner })`: the key closure takes an element
            let grouping_elem = match (callee, args) {
                (Callee::Static(owner), [g, _]) if owner == "Dictionary" && i == 1 && g.label.as_ref().is_some_and(|l| l.name == "grouping") => {
                    self.elem_type(&g.value).filter(|e| !matches!(self.recv_of(e), Recv::Unknown) || self.class_of_type(e).is_some() || matches!(e.kind, TypeKind::Any(_)))
                }
                _ => None,
            };
            self.closure_param_hint = match (class_elem.as_ref().or(crate_elem), &value.kind) {
                (Some(e), ExprKind::Closure(_)) => class_elem_closure_params(base, e),
                _ => match (&grouping_elem, &value.kind) {
                    (Some(e), ExprKind::Closure(_)) => vec![Some(e.clone())],
                    _ => Vec::new(),
                },
            };
            // `pairs.map { $0 + $1 }` over `(String, String)` pairs: each parameter takes one
            // component's type (a string's `+` borrows its right operand)
            // (`pairs.filter { $0.1 < .zero }`, one parameter: it is the whole tuple)
            if self.closure_tuple_param
                && self.closure_param_hint.is_empty()
                && let Some(el) = recv_elem.as_ref()
                && let TypeKind::Tuple(ts, _) = self.norm_ty(el).kind
                && ts.len() >= 2
            {
                self.closure_param_hint = match &value.kind {
                    ExprKind::Closure(c) if closure_takes_one(c) => vec![Some(self.norm_ty(el))],
                    _ => ts.into_iter().map(Some).collect(),
                };
            }
            // `groups.mapValues { $0.map(\.salary).reduce(0, +) }`: the closure takes a value
            if matches!(base, "mapValues" | "compactMapValues")
                && self.closure_param_hint.is_empty()
                && matches!(value.kind, ExprKind::Closure(_))
                && let Callee::Method(_, Some(t)) = callee
                && let TypeKind::Dictionary(_, v) = self.norm_ty(t).kind
            {
                self.closure_param_hint = vec![Some(*v)];
            }
            // `r.mapError { $0 as! MyError }`: the closure takes the failure
            if matches!(base, "mapError" | "flatMapError")
                && self.closure_param_hint.is_empty()
                && matches!(value.kind, ExprKind::Closure(_))
                && let Callee::Method(_, Some(t)) = callee
                && let TypeKind::Path(segs) = self.norm_ty(t).kind
                && let [seg] = segs.as_slice()
                && seg.name.name == "Result"
                && let [_, err] = seg.generic_args.as_slice()
            {
                self.closure_param_hint = vec![Some(err.clone())];
            }
            // `names.reduce("", +)`: the combining function over the initial value's type
            if base == "reduce"
                && i == 1
                && args[0].label.is_none()
                && self.closure_param_hint.first().is_none_or(|h| h.is_none())
                && matches!(value.kind, ExprKind::Closure(_))
                && let Some(t) = self.type_of(&args[0].value)
                && self.is_type_named(&t, "String")
            {
                // (keeping an element hint already there: a Dictionary's `(key:, value:)` pair)
                let el = self.closure_param_hint.get(1).cloned().flatten().or_else(|| recv_elem.clone());
                self.closure_param_hint = vec![Some(t.clone()), el];
            }
            // `xs.reduce(into: [String: Money]()) { acc, x in acc[k, default: .zero] += … }`: the
            // accumulator has the initial value's type
            if base == "reduce"
                && i == 1
                && args[0].label.as_ref().is_some_and(|l| l.name == "into")
                && self.closure_param_hint.first().is_none_or(|h| h.is_none())
                && matches!(value.kind, ExprKind::Closure(_))
                && let Some(t) = self.type_of(&args[0].value)
            {
                let el = self.closure_param_hint.get(1).cloned().flatten();
                self.closure_param_hint = vec![Some(self.norm_ty(&t)), el];
            }
            // the combining closure of a `reduce` over stored closures is passed as it is (#163)
            let fn_reduce = base == "reduce" && i == 1 && matches!(value.kind, ExprKind::Closure(_)) && ctx.as_ref().is_some_and(|t| matches!(t.kind, TypeKind::Function { .. }));
            // `s.find { $0.isNumber }`, `s.trim_matches { $0 == "," }`: a predicate over the
            // string's `Character`s is a Rust `str` pattern, `FnMut(char) -> bool` (#427) (not
            // the only argument of `split`, which is Swift's `split(whereSeparator:)`)
            let char_pred = pattern_call
                && i == 0
                && wrapped.is_none()
                && lent.is_none()
                && !(args.len() == 1 && trailing_closure_label(base, &[]).is_some())
                && self.character_predicate(&a.value);
            if char_pred {
                self.closure_param_hint = vec![Some(crate::index::named_type("Character"))];
            }
            self.closure_ref_param = lent.map(|r| r.param);
            // a comparator closure (`sorted { … }`): rustc gives it `&T`s
            self.closure_comparator = matches!(callee, Callee::Method(..))
                && matches!(base, "sorted" | "sort" | "min" | "max")
                && (a.label.as_ref().is_some_and(|l| l.name == "by") || (a.label.is_none() && i + 1 == args.len()))
                && matches!(value.kind, ExprKind::Closure(_));
            // `xs.forEach { f($0) }`: the closure returns `Void`, whatever `f` returns
            self.closure_void_ret = matches!(callee, Callee::Method(..)) && base == "forEach" && args.len() == 1 && matches!(value.kind, ExprKind::Closure(_));
            let v = if fn_reduce { self.expr_unboxed(value, ctx.as_ref()) } else { self.expr_with(value, ctx.as_ref()) };
            self.closure_void_ret = false;
            self.closure_comparator = false;
            self.closure_ref_param = None;
            self.closure_param_hint = Vec::new();
            let v = if char_pred {
                let sp = v.span;
                self.rb.call_global(&["rustyswift_rt", "char_pattern"], thin_vec![v], sp)
            } else {
                v
            };
            // `s.contains(x)` with `x: T` generic: the search only reads `x`, so lend it (#126)
            if matches!(callee, Callee::Method(..))
                && matches!(base, "contains" | "firstIndex" | "lastIndex")
                && element_arg(i)
                && matches!(a.value.kind, ExprKind::Ident(..))
                && self.type_of(&a.value).is_some_and(|t| type_is_generic(&t, self))
            {
                // (a borrowed `x`, `(*x).clone()`: the borrow needs no copy)
                let v = match &v.kind {
                    r::ExprKind::MethodCall(m) if m.seg.ident.name.as_str() == "clone" && m.args.is_empty() && is_deref(&m.receiver) => m.receiver.clone(),
                    _ => v,
                };
                let sp = v.span;
                out.push(self.rb.addr_of(false, v, sp));
                self.closure_inout_first = false;
                self.closure_tuple_param = false;
                continue;
            }
            // `s.contains(x)` and `s.remove(x)` on a Set (`contains` on an Array) with a
            // borrowed `x` (a `borrowing` parameter, or the element of `for x in borrow s` over
            // a sequence parameter): the runtime takes any `Borrow` of the element, so lend `x`
            // rather than copy it (docs/design/proposals/stdlib-in-rustyswift.md §5.2)
            if let Callee::Method(_, Some(t)) = callee
                && i == 0
                && args.len() == 1
                && a.label.is_none()
                && match &self.norm_cow(t).kind {
                    TypeKind::Array(_) => base == "contains",
                    TypeKind::Path(ps) => ps.len() == 1 && ps[0].name.name == "Set" && matches!(base, "contains" | "remove"),
                    _ => false,
                }
                && let Some(inner) = match &v.kind {
                    r::ExprKind::MethodCall(m) if m.seg.ident.name.as_str() == "clone" && m.args.is_empty() && is_deref(&m.receiver) => Some(m.receiver.clone()),
                    _ if is_deref(&v) && matches!(a.value.kind, ExprKind::Ident(..)) => Some(v.clone()),
                    _ => None,
                }
            {
                let sp = v.span;
                out.push(self.rb.addr_of(false, inner, sp));
                self.closure_inout_first = false;
                self.closure_tuple_param = false;
                continue;
            }
            // a value where the Rust callee takes a reference (rustc said so), or a `String` where
            // it takes a pattern: lend it (#427)
            let plain = !matches!(a.value.kind, ExprKind::Ownership(..) | ExprKind::InOut(_) | ExprKind::Closure(_));
            if plain && (told || pattern_call && self.is_string_operand(&a.value)) {
                // (`sep.clone()` from implicit copies: the borrow needs no copy)
                let v = match &v.kind {
                    r::ExprKind::MethodCall(m) if m.seg.ident.name.as_str() == "clone" && m.args.is_empty() => m.receiver.clone(),
                    _ => v,
                };
                // a variable may hold a reference already (an element of a Rust collection,
                // `for k in names.iter()`): that reference is passed on, not one to it
                let v = if matches!(a.value.kind, ExprKind::Ident(..)) && !self.hoist_args.contains(&a.value.span) {
                    let sp = v.span;
                    let r_ = self.rb.addr_of(false, v, sp);
                    let w = self.rb.call_global(&["rustyswift_rt", "Lent"], thin_vec![r_], sp);
                    let w = self.rb.addr_of(false, w, sp);
                    self.rb.method(w, "ts_lent", sp, thin_vec![], sp)
                } else {
                    self.lend_arg(a.value.span, v)
                };
                out.push(v);
                self.closure_inout_first = false;
                self.closure_tuple_param = false;
                continue;
            }
            // any other value, for rustc to confirm as a borrow (`seen.contains(path)`,
            // `std.str.from_utf8(bytes)`)
            if plain && a.label.is_none() {
                self.borrow_candidates.insert(a.value.span);
            }
            let v = self.foreign_copy(&a.value, v);
            out.push(v);
            self.closure_inout_first = false;
            self.closure_tuple_param = false;
        }
        self.ref_closure_call = ref_call;
        out
    }

    /// `&v` for an argument lent to a Rust callee (#427). A temporary rustc found is
    /// dropped while still borrowed (`let it = csv.split("\(sep)")` used later, `hoist_args`) is
    /// stored in a hidden variable declared before the statement, where it is evaluated:
    /// `let __lent1; let it = csv.split({ __lent1 = …; &__lent1 });`.
    fn lend_arg(&mut self, arg: rustyswift_syntax::Span, v: PExpr) -> PExpr {
        let sp = v.span;
        if self.stmt_temps.is_some() {
            self.lent_temps.insert(arg);
        }
        if self.hoist_args.contains(&arg) && self.stmt_temps.is_some() {
            let name = self.gensym("lent");
            if let Some(t) = self.stmt_temps.as_mut() {
                t.push(name.clone());
            }
            let set = self.rb.assign(self.rb.expr_ident(&name, sp), v, sp);
            let r = self.rb.addr_of(false, self.rb.expr_ident(&name, sp), sp);
            return self.rb.block_expr(self.rb.block(thin_vec![self.rb.semi(set), self.rb.tail(r)], sp), None);
        }
        self.rb.addr_of(false, v, sp)
    }

    /// The standard library never consumes its arguments: a named non-`Copy` value passed to a
    /// runtime or std function or method is copied (`seen.insert(w)`, `a.union(b)`), as in Swift.
    /// Crate functions keep rustyswift's move semantics.
    fn foreign_copy(&mut self, e: &Expr, v: PExpr) -> PExpr {
        // (`--implicit-copies` copied it already)
        if self.implicit_copies && is_clone(&v) {
            return v;
        }
        let named = match &e.kind {
            ExprKind::Ident(..) => true,
            // `E.a` is a new value (an enum case or a static), not a place to copy from (#271)
            ExprKind::Member(b, _) => is_place_like(b) && !matches!(b.kind, ExprKind::Subscript(..)) && self.type_ref_of(b).is_none(),
            _ => false,
        };
        // a value of a generic parameter type is copied too: `T` carries an implicit `Clone`
        // bound, and `out.append(x)` must leave `x` usable (#182)
        if named && !(self.implicit_copies && is_clone(&v)) && self.type_of(e).is_some_and(|t| self.non_copy(&t) || type_is_generic(&self.norm_cow(&t), self)) {
            let sp = v.span;
            return self.rb.method(v, "clone", sp, ThinVec::new(), sp);
        }
        v
    }

    /// Is `t` a value type that Rust moves (a `String`, a collection, a crate type)?
    pub(super) fn non_copy(&self, t: &Type) -> bool {
        match &self.norm_cow(t).kind {
            TypeKind::Array(_) | TypeKind::Dictionary(..) => true,
            TypeKind::Optional(i) => self.non_copy(i),
            TypeKind::Tuple(ts, _) => ts.iter().any(|t| self.non_copy(t)),
            TypeKind::Path(segs) if segs.len() == 1 => {
                let n = segs[0].name.name.as_str();
                matches!(n, "String" | "Set" | "Range" | "ClosedRange") || self.ix.types.contains(n)
            }
            _ => false,
        }
    }

    /// `reverse(&a, i + 1, a.count - 1)`: Swift evaluates every argument before the `inout`
    /// access starts; Rust takes `&mut a` first, so a later argument reading `a` conflicts. Such an
    /// argument is evaluated first, into a temporary (#213).
    fn hoist_inout_conflicts(&mut self, params: &[Param], args: &[Arg], out: &mut ThinVec<PExpr>) {
        let roots: Vec<String> = args.iter().filter_map(|a| match &a.value.kind {
            ExprKind::InOut(x) => place_root(x),
            _ => None,
        }).collect();
        if roots.is_empty() || out.len() != params.len() || self.arg_preludes.is_empty() {
            return;
        }
        let (params_n, args_n) = (params.len(), args.len());
        if params_n != args_n {
            return;
        }
        for (i, a) in args.iter().enumerate() {
            if params[i].mode == ParamMode::Inout || matches!(a.value.kind, ExprKind::Closure(_) | ExprKind::InOut(_)) {
                continue;
            }
            let mut reads = false;
            super::class::walk_expr(&a.value, &mut |e| {
                if let ExprKind::Ident(n, _) = &e.kind
                    && roots.contains(&n.name)
                {
                    reads = true;
                }
                true
            });
            if !reads {
                continue;
            }
            let name = format!("__arg{}_{}", self.arg_preludes.iter().map(|v| v.len()).sum::<usize>(), i);
            let sp = out[i].span;
            let v = std::mem::replace(&mut out[i], self.rb.expr_ident(&name, sp));
            self.arg_preludes.last_mut().unwrap().push((name, v));
        }
    }

    /// `match (v0, v1) { (__arg0, __arg1) => call }`: the hoisted arguments are evaluated before
    /// the call (and live as long as it does, like call arguments).
    fn with_arg_prelude(&mut self, pre: Vec<(String, PExpr)>, call: PExpr, sp: rustc_span::Span) -> PExpr {
        if pre.is_empty() {
            return call;
        }
        let (names, vals): (Vec<String>, ThinVec<PExpr>) = pre.into_iter().unzip();
        let pats: ThinVec<r::Pat> = names.iter().map(|n| *self.rb.pat_ident(n, false, sp)).collect();
        let pat = self.rb.pat(r::PatKind::Tuple(pats), sp);
        let scrut = self.rb.tuple(vals, sp);
        let arm = self.rb.arm(pat, None, call, sp);
        self.rb.match_(scrut, thin_vec![arm], sp)
    }

    /// A class's object for an `S: Sequence` (or `I: IteratorProtocol`) parameter: the runtime's
    /// `ClassSeq`/`ClassIter`, which Rust's traits can be implemented for (#359). `p` is the
    /// parameter as declared (before its type parameters are substituted).
    fn wrap_class_seq_arg(&mut self, v: PExpr, a: &Arg, p: &Param) -> PExpr {
        let Some(w) = self.class_seq_wrapper(&p.ty, &a.value) else { return v };
        let sp = v.span;
        if p.mode == ParamMode::Borrowing {
            // `&obj` → `&ClassSeq(Rc::clone(&obj))`
            let inner = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![v], sp);
            let w = self.rb.call_global(&["rustyswift_rt", w], thin_vec![inner], sp);
            self.rb.addr_of(false, w, sp)
        } else {
            self.rb.call_global(&["rustyswift_rt", w], thin_vec![v], sp)
        }
    }

    /// `ClassSeq` / `ClassIter` when `value` is an object of a class of the program that is a
    /// sequence (an iterator) and `ty` is a generic parameter of the callee constrained to
    /// `Sequence` (`IteratorProtocol`), or `some Sequence`.
    pub fn class_seq_wrapper(&self, ty: &Type, value: &Expr) -> Option<&'static str> {
        let protos: Vec<String> = match &ty.kind {
            TypeKind::Path(segs) if segs.len() == 1 && segs[0].generic_args.is_empty() => {
                self.callee_bounds.iter().find(|(n, _)| *n == segs[0].name.name).map(|(_, b)| b.clone())?
            }
            TypeKind::Some(ps) => ps.iter().filter_map(crate::index::type_head_name).collect(),
            _ => return None,
        };
        let want_seq = protos.iter().any(|p| p == "Sequence") && !self.ix.protocols.contains_key("Sequence");
        let want_iter = protos.iter().any(|p| p == "IteratorProtocol") && !self.ix.protocols.contains_key("IteratorProtocol");
        if !want_seq && !want_iter {
            return None;
        }
        // a String's Characters (#384)
        if want_seq && self.is_text_value(value) {
            return Some("ts_str_seq");
        }
        self.class_sequence_kind(value).filter(|k| if *k == "ClassSeq" { want_seq } else { want_iter })
    }

    /// Is `value` a `String` or `Substring` (the standard ones)?
    pub fn is_text_value(&self, value: &Expr) -> bool {
        self.type_of(value).is_some_and(|t| self.is_text_type(&t))
    }

    /// Is `t` Swift's `String` or `Substring`?
    pub fn is_text_type(&self, t: &Type) -> bool {
        matches!(&self.norm_cow(t).kind, TypeKind::Path(s) if s.len() == 1 && s[0].generic_args.is_empty()
            && matches!(s[0].name.name.as_str(), "String" | "Substring") && !self.ix.types.contains(&s[0].name.name))
    }

    /// `ClassSeq` when `value` is an object of a class of the program that is a sequence (or a
    /// collection), `ClassIter` when it is only an iterator.
    pub fn class_sequence_kind(&self, value: &Expr) -> Option<&'static str> {
        let t = self.type_of(value)?;
        self.class_sequence_kind_of(&t)
    }

    /// A class's object that is a sequence or an iterator, nested inside `value`'s type (`[Bag]`,
    /// `Bag?`) where the parameter's type nests a type parameter constrained to `Sequence` or
    /// `IteratorProtocol` (`[S]`): not wrapped yet, so an honest error instead of rustc's
    /// "does not conform" (#359).
    pub fn check_nested_class_seq(&mut self, param_ty: &Type, value: &Expr, bounds: &[(String, Vec<String>)]) -> bool {
        let seq_params: Vec<String> = bounds
            .iter()
            .filter(|(_, b)| b.iter().any(|p| p == "Sequence" || p == "IteratorProtocol"))
            .map(|(n, _)| n.clone())
            .collect();
        if seq_params.is_empty() || matches!(&param_ty.kind, TypeKind::Path(s) if s.len() == 1 && seq_params.contains(&s[0].name.name)) {
            return false;
        }
        if !crate::index::mentions_any(param_ty, &seq_params) {
            return false;
        }
        let Some(vt) = self.type_of(value) else { return false };
        let mut found = None;
        self.find_class_seq(&vt, &mut found);
        let Some(c) = found else { return false };
        let shown = crate::nested::qualified_name(&c);
        self.err_with_note(
            value.span,
            format!("storing class '{shown}' as a sequence inside another type (an Array, an Optional, a tuple) is not supported yet"),
            "store the object in a field or parameter typed by the type parameter itself, or pass `Array(object)`",
        );
        true
    }

    fn find_class_seq(&self, t: &Type, found: &mut Option<String>) {
        if found.is_some() {
            return;
        }
        if self.class_sequence_kind_of(t).is_some() {
            if let TypeKind::Path(s) = &self.norm_cow(t).kind {
                *found = s.first().map(|s| s.name.name.clone());
            }
            return;
        }
        match &t.kind {
            TypeKind::Array(e) | TypeKind::Optional(e) => self.find_class_seq(e, found),
            TypeKind::Dictionary(k, v) => {
                self.find_class_seq(k, found);
                self.find_class_seq(v, found);
            }
            TypeKind::Tuple(ts, _) => ts.iter().for_each(|t| self.find_class_seq(t, found)),
            TypeKind::Path(segs) => segs.iter().flat_map(|s| &s.generic_args).for_each(|t| self.find_class_seq(t, found)),
            _ => {}
        }
    }

    /// [`class_sequence_kind`](Self::class_sequence_kind) of a type.
    pub fn class_sequence_kind_of(&self, t: &Type) -> Option<&'static str> {
        let TypeKind::Path(segs) = &self.norm_cow(t).kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let c = &seg.name.name;
        if !self.ix.classes.contains_key(c) {
            return None;
        }
        let ps = self.ix.conformances.get(c)?;
        let std = |p: &str| ps.iter().any(|x| x == p) && !self.ix.protocols.contains_key(p);
        if std("Sequence") || ps.iter().any(|p| super::is_collection_protocol(p) && !self.ix.protocols.contains_key(p)) {
            Some("ClassSeq")
        } else if std("IteratorProtocol") {
            Some("ClassIter")
        } else {
            None
        }
    }

    /// Is a parameter of this type a sequence of the standard `Sequence` protocol: a generic
    /// parameter of the callee constrained to it, or `some Sequence`?
    fn is_sequence_param(&self, t: &Type) -> bool {
        let std_seq = |n: &str| n == "Sequence" && !self.ix.protocols.contains_key("Sequence");
        match &t.kind {
            TypeKind::Some(ps) => ps.iter().filter_map(crate::index::type_head_name).any(|n| std_seq(&n)),
            TypeKind::Path(segs) if let [seg] = segs.as_slice() && seg.generic_args.is_empty() => {
                self.callee_bounds.iter().any(|(n, b)| *n == seg.name.name && b.iter().any(|p| std_seq(p)))
            }
            _ => false,
        }
    }

    /// Is `value` a generic `C: Collection` that is not a Rust sequence (or `self` in an
    /// `extension Collection`), passed for a `some Sequence<T>` (or `S: Sequence`) parameter `p`?
    fn collection_for_some_sequence(&self, value: &Expr, p: &Param) -> bool {
        // (`some Sequence<T>` is a type parameter of the callee's by now: `<__Some0: Sequence>`)
        let seq_param = match &p.ty.kind {
            TypeKind::Some(ps) => ps.len() == 1 && crate::index::type_head_name(&ps[0]).as_deref() == Some("Sequence"),
            TypeKind::Path(segs) if segs.len() == 1 => self.callee_bounds.iter().any(|(n, b)| *n == segs[0].name.name && b.iter().any(|q| q == "Sequence")),
            _ => false,
        };
        seq_param
            && !self.ix.protocols.contains_key("Sequence")
            && matches!(p.mode, ParamMode::Owned | ParamMode::Consuming)
            && self.is_generic_collection(value)
            && !self.type_of(value).is_some_and(|t| self.opaque_collection(&t))
            && !matches!(self.type_of(value).map(|t| self.norm_ty(&t).kind), Some(TypeKind::Path(segs)) if segs.len() == 1 && self.generic_protocols(&segs[0].name.name).iter().any(|q| q == "Sequence"))
    }

    pub(super) fn arg_for_param(&mut self, a: &Arg, p: &Param) -> PExpr {
        // an `any P` opened for a generic parameter, whose static requirements (or initializers)
        // the callee may call: what they are called on is remembered for the call
        // (`ts_open_arg`, a temporary of the call's statement)
        match self.note_opened_existential(&a.value, &p.ty) {
            Some(key) => {
                let v = self.arg_for_param_inner(a, p);
                let sp = self.sp(a.span);
                let g = self.rb.call_global(&["rustyswift_rt", "TsOpen", "new"], ThinVec::new(), sp);
                let g = self.rb.addr_of(false, g, sp);
                let Some(k) = super::assoc_exist::parse_expr_src(self, &key, sp) else { return v };
                self.rb.call_global(&["rustyswift_rt", "ts_open_arg"], thin_vec![g, v, k], sp)
            }
            None => self.arg_for_param_inner(a, p),
        }
    }

    fn arg_for_param_inner(&mut self, a: &Arg, p: &Param) -> PExpr {
        let sp = self.sp(a.span);
        let generic = type_is_generic(&p.ty, self);
        let expect = if generic { None } else { Some(&p.ty) };
        // `pay(5)` with `pay(_ x: Money)`, `Money: ExpressibleByIntegerLiteral`
        if let Some(t) = expect
            && let Some(call) = self.literal_init(&a.value, &self.norm_cow(t))
        {
            return self.arg_for_param(&Arg { value: call, ..a.clone() }, p);
        }
        // a comparator closure's parameter (`sorted { key($0) < key($1) }`: rustc gives it a
        // `&T`) passed for a parameter of a concrete type: a copy of the value, as Swift passes it
        if let Some(t) = expect
            && matches!(p.mode, ParamMode::Owned | ParamMode::Consuming)
            && let Some(name) = match &a.value.kind {
                ExprKind::Ident(id, g) if g.is_empty() => Some(id.name.clone()),
                ExprKind::Dollar(n, _) => Some(format!("__dollar{n}")),
                _ => None,
            }
            && self.fns.last().is_some_and(|f| f.comparator_params.contains(&name))
            && !is_infer(Some(t))
            && !matches!(&t.kind, TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == rustyswift_syntax::ast::BORROWING_TYPE)
        {
            let v = self.expr_with(&a.value, None);
            return self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![v], sp);
        }
        match p.mode {
            ParamMode::Inout => match &a.value.kind {
                ExprKind::InOut(_) => self.expr(&a.value),
                _ => {
                    self.err_with_note(a.value.span, "passing a value to an `inout` parameter requires `&`", "write `&` before the argument");
                    self.expr(&a.value)
                }
            },
            // a borrow of a variable that the same call also passes `inout` would conflict with
            // it: an implicit copy is lent instead (`f(&names, names[0])`)
            ParamMode::Borrowing
                if self.implicit_copies
                    && !matches!(a.value.kind, ExprKind::Ownership(..))
                    && place_root_name(&a.value).is_some_and(|n| self.call_inout_roots.contains(&n)) =>
            {
                if let Some(text) = place_root_name(&a.value) {
                    self.note_implicit_copy(a.value.span, &text, None, format!("`{text}` is also passed `inout` to this call, so a copy is lent"));
                }
                let v = self.expr_with(&a.value, Some(&p.ty));
                let v = self.rb.method(v, "clone", sp, ThinVec::new(), sp);
                self.rb.addr_of(false, v, sp)
            }
            // `copy x` lent to a `borrowing` parameter (declared or inferred): the copy would be
            // borrowed and dropped, so `x` itself is lent
            ParamMode::Borrowing
                if self.implicit_copies
                    && let ExprKind::Ownership(OwnershipOp::Copy, inner) = &a.value.kind
                    && plain_place(inner)
                    && !place_root_name(inner).is_some_and(|n| self.call_inout_roots.contains(&n) || self.global_cell(&n).is_some()) =>
            {
                let text = path_text_of(inner);
                self.note_unneeded_copy(a.value.span, inner, format!("{text} is lent to a `borrowing` parameter, which cannot change or keep it"));
                let lent = Arg { value: (**inner).clone(), ..a.clone() };
                self.arg_for_param(&lent, p)
            }
            ParamMode::Borrowing if self.implicit_copies && !self.borrowed_args.contains(&a.value.span) => {
                // a borrowed argument is not moved: no implicit copy (`copies.rs`)
                self.borrowed_args.insert(a.value.span);
                let v = self.arg_for_param(a, p);
                self.borrowed_args.remove(&a.value.span);
                v
            }
            ParamMode::Borrowing => match &a.value.kind {
                ExprKind::Ownership(OwnershipOp::Borrow, _) => self.expr(&a.value),
                // `borrowing Animal` is `&dyn Animal__Class`: `x.as_ref()` coerces from any
                // subclass, and takes a borrowed `Rc` (a `for x in borrow xs` element) too; a
                // `borrowing` parameter passed on is already `&dyn` (#379)
                _ if self.class_of_type(&p.ty).is_some_and(|c| self.is_dispatch_class(&c)) => {
                    let borrowed = self.is_borrowed_dyn_param(&a.value);
                    let v = self.place(&a.value, false);
                    // (a method call: the receiver, not the parameter's type, picks the `Rc`)
                    if borrowed { self.rb.addr_of(false, v, sp) } else { self.rb.method(v, "as_ref", sp, ThinVec::new(), sp) }
                }
                // an Array of a subclass for an Array of its superclass: a new Array, lent
                _ if let Some(v) = self.hier_array_upcast(&a.value, &p.ty, false, sp) => self.rb.addr_of(false, v, sp),
                // a collection literal is typed by the parameter: `skipping: ["a"]` for a
                // `borrowing Set<String>` is a Set; so is an implicit member (`to: .zero`, `.at(5)`)
                ExprKind::Array(_) | ExprKind::Dictionary(_) | ExprKind::ImplicitMember(_) => {
                    let v = self.expr_with(&a.value, Some(&p.ty));
                    self.rb.addr_of(false, v, sp)
                }
                // a call of functions overloaded by result type: the parameter's type chooses
                _ if self.chosen_by_result(&a.value, &p.ty) => {
                    let v = self.expr_with(&a.value, Some(&p.ty));
                    self.rb.addr_of(false, v, sp)
                }
                ExprKind::Call(c, _) if matches!(c.kind, ExprKind::ImplicitMember(_)) => {
                    let v = self.expr_with(&a.value, Some(&p.ty));
                    self.rb.addr_of(false, v, sp)
                }
                // `borrowing Env?` given an `Env`: a borrow of `Some` of a copy (a second
                // reference, for an object), as Swift promotes the value to an optional
                _ if matches!(self.norm_cow(&p.ty).kind, TypeKind::Optional(_))
                    && !matches!(a.value.kind, ExprKind::Nil)
                    && self.type_of(&a.value).is_some_and(|t| !matches!(self.norm_cow(&t).kind, TypeKind::Optional(_) | TypeKind::Infer)) =>
                {
                    let c = Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(a.value.clone())), span: a.value.span };
                    let v = self.expr_with(&c, Some(&p.ty));
                    self.rb.addr_of(false, v, sp)
                }
                // `borrowing any Visitor` given a `Printer` object: a borrow of a second reference
                // to it, as the existential (`&(Rc::clone(&p) as Rc<dyn Visitor>)`)
                _ if self.is_class_existential(&p.ty)
                    && self.class_of_expr(&a.value).is_some()
                    && !self.type_of(&a.value).is_some_and(|t| self.is_class_existential(&self.norm_cow(&t))) =>
                {
                    let c = Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(a.value.clone())), span: a.value.span };
                    let v = self.expr_with(&c, Some(&p.ty));
                    self.rb.addr_of(false, v, sp)
                }
                // `borrowing any P` given an `any P` (a `Box<dyn P>`, or a `&dyn P` passed on):
                // its object, `&*x` (a `&Box<dyn P>` does not coerce to `&dyn P`)
                _ if matches!(self.norm_cow(&p.ty).kind, TypeKind::Any(_))
                    && !self.is_class_existential(&p.ty)
                    && self.type_of(&a.value).is_some_and(|t| matches!(self.norm_cow(&t).kind, TypeKind::Any(_))) =>
                {
                    let v = self.place(&a.value, false);
                    let d = self.rb.deref(v, sp);
                    self.rb.addr_of(false, d, sp)
                }
                _ => {
                    let v = self.place(&a.value, false);
                    self.rb.addr_of(false, v, sp)
                }
            },
            // a Rust closure value moves into an `@escaping` parameter
            // a named range passed on is copied: a range is a plain value (two bounds) in Swift (#145)
            ParamMode::Owned
                if is_place_like(&a.value)
                    && self.type_of(&a.value).is_some_and(|t| matches!(&self.norm_cow(&t).kind, TypeKind::Path(segs) if segs.len() == 1 && matches!(segs[0].name.name.as_str(), "Range" | "ClosedRange"))) =>
            {
                let v = self.expr_with(&a.value, expect);
                if self.implicit_copies && is_clone(&v) {
                    return v;
                }
                self.rb.method(v, "clone", sp, ThinVec::new(), sp)
            }
            ParamMode::Owned | ParamMode::Consuming if p.escaping && self.impl_fn_value(&a.value) => self.expr_with(&a.value, None),
            // a stored closure (`Rc<dyn Fn>`) for an `@escaping` parameter: a `move` closure over a copy
            ParamMode::Owned | ParamMode::Consuming
                if p.escaping
                    && !matches!(a.value.kind, ExprKind::Closure(_))
                    && let TypeKind::Function { params, .. } = self.norm_ty(&p.ty).kind
                    && self.type_of(&a.value).is_some_and(|t| matches!(self.norm_cow(&t).kind, TypeKind::Function { .. })) =>
            {
                let v = self.expr_with(&a.value, None);
                let r_ = self.rb.addr_of(false, v, sp);
                let v = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r_], sp);
                let bind = self.rb.local(self.rb.pat_ident("__f", false, sp), None, Some(v), None, sp);
                let names: Vec<String> = (0..params.len()).map(|i| format!("__a{i}")).collect();
                let ps = names.iter().map(|n| self.rb.param(self.rb.pat_ident(n, false, sp), self.rb.ty_infer(sp), sp)).collect();
                let args = names.iter().map(|n| self.rb.expr_ident(n, sp)).collect();
                let call = self.rb.call(self.rb.expr_ident("__f", sp), args, sp);
                let clo = self.rb.closure(ps, None, call, true, sp);
                self.rb.block_expr(self.rb.block(thin_vec![bind, self.rb.tail(clo)], sp), None)
            }
            // `a.union(borrow b)` for `S: Sequence` (or `some Sequence<Element>`): `b`'s elements,
            // read in place and copied one at a time, so `S.Element` is `b`'s element, not a
            // reference to it (docs/design/proposals/stdlib-in-rustyswift.md §5.2)
            ParamMode::Owned | ParamMode::Consuming
                if let ExprKind::Ownership(OwnershipOp::Borrow, inner) = &a.value.kind
                    && self.is_sequence_param(&p.ty) =>
            {
                let v = self.place(inner, false);
                let r_ = self.rb.addr_of(false, v, sp);
                self.rb.call_global(&["rustyswift_rt", "ts_borrowed_seq"], thin_vec![r_], sp)
            }
            // (after the two arms above: a closure value for a generic `@escaping` function
            // parameter is moved or wrapped like any other, #163)
            ParamMode::Owned | ParamMode::Consuming if generic => {
                self.closure_escaping = p.escaping && matches!(a.value.kind, ExprKind::Closure(_));
                let v = self.index_value(&a.value);
                self.closure_escaping = false;
                v
            }
            ParamMode::Owned | ParamMode::Consuming => {
                // a closure passed to an `@escaping` parameter is `move`: it may be stored
                self.closure_escaping = p.escaping && matches!(a.value.kind, ExprKind::Closure(_));
                let v = self.expr_unboxed(&a.value, expect);
                self.closure_escaping = false;
                v
            }
        }
    }

    /// `T(args)`: memberwise init, explicit init, primitive conversion, or std constructor.
    pub(super) fn construct(&mut self, t: &TypeRef, args: &[Arg], callee_span: rustyswift_syntax::Span, sp: rustc_span::Span) -> PExpr {
        // `IntPair(first: 1, second: 2)` with `typealias IntPair = Pair<Int, Int>`: the struct's
        // initializers (its memberwise one is a struct literal, not a function the alias names)
        if let TypeRef::Named(n, g) = t
            && g.is_empty()
            && let Some(target) = self.ix.alias_targets.get(n)
            && let TypeKind::Path(segs) = &target.kind
            && let [seg] = segs.as_slice()
            && self.ix.structs.contains_key(&seg.name.name)
        {
            let t = TypeRef::Named(seg.name.name.clone(), seg.generic_args.clone());
            return self.construct(&t, args, callee_span, sp);
        }
        let v = self.construct_value(t, args, callee_span, sp);
        // `await T(slow: n)` for a generic `T: P` with an `async` initializer requirement, and
        // `try T(text: s)` with a throwing one inside a larger expression
        let tname = self.type_ref_name(t);
        let Some(f) = self.generic_init_req(&tname, args) else { return v };
        let v = if f.is_async { self.awaited(v, true, sp) } else { v };
        if f.throws && self.in_known_try() { self.apply_try_inner(v, sp) } else { v }
    }

    /// (out of line: `construct_value` is on the recursion of nested expressions, and the
    /// `FuncInfo` would add to its frame in a debug build)
    #[inline(never)]
    fn has_generic_init_req(&self, tname: &str, args: &[Arg]) -> bool {
        self.generic_init_req(tname, args).is_some()
    }

    fn construct_value(&mut self, t: &TypeRef, args: &[Arg], callee_span: rustyswift_syntax::Span, sp: rustc_span::Span) -> PExpr {
        let csp = self.sp(callee_span);
        let tname = self.type_ref_name(t);
        // `Int(x)`, `Self(x)` from or to a generic integer (`numericCast`)
        if let [a] = args
            && a.label.is_none()
        {
            // `Self(n)` in `extension BinaryInteger`, from an `Int` too
            let target = match t {
                TypeRef::Builtin(b, g) | TypeRef::Named(b, g) if g.is_empty() => Some((crate::index::named_type(b), false)),
                TypeRef::SelfType if self.is_generic_name("Self") => Some((crate::index::named_type("Self"), true)),
                _ => None,
            };
            if let Some((target, from_int)) = target
                && let Some(c) = self.generic_int_convert(&target, &a.value, from_int, sp)
            {
                return c;
            }
        }
        // primitive conversions
        if let TypeRef::Builtin(b, _) = t {
            match (b.as_str(), args) {
                (n, [a]) if is_primitive_numeric(n) && a.label.is_none() && self.is_string_operand(&a.value) => {
                    // `Int("12")` is failable: `s.parse::<i64>().ok()`
                    let v = self.expr(&a.value);
                    let tp = self.type_ref_path(t, csp);
                    let ty = self.rb.ty_path(tp);
                    let p = self.method_turbofish(v, "parse", ty, ThinVec::new(), sp);
                    return self.rb.method(p, "ok", sp, ThinVec::new(), sp);
                }
                // `Float(2.5)`, `Double(3)`, `UInt8(-1)`: a literal of the target type, as in
                // Swift (and an out-of-range literal is a compile-time error, as there)
                (n, [a]) if is_primitive_numeric(n) && a.label.is_none() && is_plain_number_literal(&a.value)
                    && (matches!(n, "Double" | "Float" | "Float32" | "Float64") || !has_float_literal(&a.value)) =>
                {
                    return self.expr_with(&a.value, Some(&crate::index::named_type(n)));
                }
                (n, [a]) if is_primitive_numeric(n) && a.label.is_none() => {
                    // Swift conversions trap when the value doesn't fit (never `as`); a named
                    // argument is borrowed, so a `String` converted with `Int(text)` is not moved.
                    // A literal-only argument (`Int(7.9)`, `Float(1.5 * 2)`) has Swift's default
                    // literal type, `Int` or `Double`, so the conversion's source type is known.
                    let v = if is_literalish(&a.value) {
                        let def = crate::index::named_type(if has_float_literal(&a.value) { "Double" } else { "Int" });
                        self.expr_with(&a.value, Some(&def))
                    } else if is_place_like(&a.value) {
                        // a computed property (`x.magnitude`) lowers to a call: its result is a
                        // temporary, passed by value (a borrowed temporary of a generic type has
                        // no conversion)
                        let p = self.place(&a.value, false);
                        let psp = p.span;
                        if matches!(p.kind, r::ExprKind::MethodCall(..) | r::ExprKind::Call(..)) { p } else { self.rb.addr_of(false, p, psp) }
                    } else {
                        self.expr(&a.value)
                    };
                    let tp = self.type_ref_path(t, csp);
                    let ty = self.rb.ty_path(tp);
                    let infer = self.rb.ty_infer(csp);
                    let mut path = self.rb.global_path(&["rustyswift_rt", "ts_convert"], csp);
                    path.segments.last_mut().unwrap().args = Some(Box::new(r::GenericArgs::AngleBracketed(r::AngleBracketedArgs {
                        span: csp,
                        args: thin_vec![r::AngleBracketedArg::Arg(r::GenericArg::Type(ty)), r::AngleBracketedArg::Arg(r::GenericArg::Type(infer))],
                    })));
                    let f = self.rb.expr_path(path);
                    return self.rb.call(f, thin_vec![v], sp);
                }
                // `Bool("true")` is failable: `::rustyswift_rt::ts_bool_init(&s)`
                ("Bool", [a]) if a.label.is_none() && self.is_string_operand(&a.value) => {
                    let v = if is_place_like(&a.value) {
                        let p = self.place(&a.value, false);
                        let psp = p.span;
                        self.rb.addr_of(false, p, psp)
                    } else {
                        self.expr(&a.value)
                    };
                    return self.rb.call_global(&["rustyswift_rt", "ts_bool_init"], thin_vec![v], sp);
                }
                // Foundation's `String(format: "%d", n)` was removed (#427)
                ("String", [_, ..]) if super::format::is_printf_format_call(args) => return self.printf_format_removed(args, sp),
                // `String(x, format: ".2")`, `"\(x, format: ".2")"`: Rust's format spec (#427)
                ("String", [_, _]) if super::format::is_format_spec_call(args) => return self.string_format_spec(args, sp),
                // `String(word())` of a `some Collection<Character>`: its characters, joined
                ("String", [a]) if a.label.is_none() && self.type_of(&a.value).is_some_and(|t| self.opaque_collection(&t)) => {
                    let v = self.expr(&a.value);
                    let vsp = v.span;
                    let r = self.rb.addr_of(false, v, vsp);
                    return self.rb.call_global(&["rustyswift_rt", "ts_string_of_chars"], thin_vec![r], sp);
                }
                ("String", [a]) if a.label.is_none() => {
                    // `String((0..<w).map { on ? "#" : "." })`: one-character literals are
                    // `Character`s, the sequence `init`'s element
                    if let ExprKind::Call(f, margs) = &a.value.kind
                        && let ExprKind::Member(_, m) = &f.kind
                        && m.name == "map"
                        && let [ma] = margs.as_slice()
                        && let ExprKind::Closure(c) = &ma.value.kind
                        && single_char_literals(&c.body)
                    {
                        self.hint_literal_map(margs, &crate::index::named_type("Character"));
                    }
                    // Swift's `String(_:)`: joins a sequence of characters, else describes the
                    // value like `print` → `(&&&::rustyswift_rt::StringInit(&x)).ts_string()`
                    let v = if self.implicit_copies && plain_place(&a.value) { self.place(&a.value, false) } else { self.expr(&a.value) };
                    let vsp = v.span;
                    let r = self.rb.addr_of(false, v, vsp);
                    let mut w = self.rb.call_global(&["rustyswift_rt", "StringInit"], thin_vec![r], sp);
                    for _ in 0..3 {
                        w = self.rb.addr_of(false, w, sp);
                    }
                    let w = self.rb.paren(w, sp);
                    return self.rb.method(w, "ts_string", sp, ThinVec::new(), sp);
                }
                ("String", [a]) if a.label.is_none() || a.label.as_ref().is_some_and(|l| l.name == "describing") => {
                    return self.describe(&a.value);
                }
                // `Result { try f() }` / `Result(catching: { … })`: the closure is a throwing
                // closure (a `Result<T, any Error>`), called at once (#130)
                ("Result", [a])
                    if matches!(a.value.kind, ExprKind::Closure(_)) && a.label.as_ref().is_none_or(|l| l.name == "catching") =>
                {
                    // a body that throws one error type (`try inv.take(…)` of a `throws(Err)`
                    // method) makes a `Result<T, Err>`: the typed closure, called at once
                    let typed = match &a.value.kind {
                        ExprKind::Closure(c) => self.do_body_error_type(&c.body),
                        _ => None,
                    };
                    let ft = Type {
                        kind: TypeKind::Function {
                            params: vec![],
                            effects: Effects { is_async: false, throws: Some(typed.clone().map(Box::new)), rethrows: false, global_actor: None, sendable: false },
                            ret: Box::new(Type { kind: TypeKind::Infer, span: a.value.span }),
                        },
                        span: a.value.span,
                    };
                    let c = self.expr_unboxed(&a.value, Some(&ft));
                    if let Some(et) = typed {
                        // `{ let __r: Result<_, E> = (|| …)(); __r }`
                        let c = self.rb.paren(c, sp);
                        let call = self.rb.call(c, ThinVec::new(), sp);
                        let rt = Type {
                            kind: TypeKind::Path(vec![PathSegment {
                                name: Ident { name: "Result".into(), span: a.value.span },
                                generic_args: vec![Type { kind: TypeKind::Infer, span: a.value.span }, et],
                            }]),
                            span: a.value.span,
                        };
                        let rty = self.ty(&rt, super::ty::TyPos::Other);
                        let n = self.gensym("r");
                        let st = self.rb.local(self.rb.pat_ident(&n, false, sp), Some(rty), Some(call), None, sp);
                        let b = self.rb.block(thin_vec![st, self.rb.tail(self.rb.expr_ident(&n, sp))], sp);
                        return self.rb.block_expr(b, None);
                    }
                    return self.rb.call_global(&["rustyswift_rt", "ts_result_catching"], thin_vec![c], sp);
                }
                ("UnicodeScalar", [a]) if a.label.is_none() => {
                    // `UnicodeScalar(65 as UInt8)` is a `char`; a wider integer gives
                    // `Option<char>` (Swift's failable init) → `::rustyswift_rt::ts_unicode_scalar(v)`;
                    // an integer literal is a `UInt8` (`Unicode.Scalar(72)`)
                    let v = if byte_literal(&a.value) { self.expr_expect(&a.value, Some(&crate::index::named_type("UInt8"))) } else { self.expr(&a.value) };
                    return self.rb.call_global(&["rustyswift_rt", "ts_unicode_scalar"], thin_vec![v], sp);
                }
                // `Array(s)` with `S: Sequence`: `::rustyswift_rt::ts_sequence_array(&s)` (#305)
                // (and of an opaque `some Sequence` result)
                ("Array", [a])
                    if a.label.is_none()
                        && self.type_of(&a.value).is_some_and(|t| self.opaque_sequence(&t) || self.opaque_collection(&t) || matches!(&t.kind, TypeKind::Path(segs) if segs.len() == 1
                            && self.is_generic_name(&segs[0].name.name)
                            && self.generic_protocols(&segs[0].name.name).iter().any(|p| p == "Sequence" || super::is_collection_protocol(p)))) =>
                {
                    let coll = self.is_generic_collection(&a.value);
                    let v = self.place(&a.value, false);
                    let vsp = v.span;
                    let r = self.rb.addr_of(false, v, vsp);
                    // `Array(c)` with `C: Collection`: `::rustyswift_rt::ts_collection_array(&c)` (#330)
                    let f = if coll { "ts_collection_array" } else { "ts_sequence_array" };
                    return self.rb.call_global(&["rustyswift_rt", f], thin_vec![r], sp);
                }
                // `Set(s)` of a sequence parameter seen through `SeqOf` (`S: Sequence where
                // S.Element == X`): `::rustyswift_rt::ts_sequence_set(s)`, which takes `s` and
                // moves the elements it owns (docs/design/proposals/stdlib-in-rustyswift.md §5.2)
                ("Set", [a])
                    if a.label.is_none()
                        && matches!(a.value.kind, ExprKind::Ident(..))
                        && self.type_of(&a.value).is_some_and(|t| matches!(&t.kind, TypeKind::Path(segs) if segs.len() == 1
                            && segs[0].generic_args.is_empty()
                            && self.seq_elem_subst.iter().any(|(n, _)| *n == segs[0].name.name))) =>
                {
                    let v = self.expr(&a.value);
                    return self.rb.call_global(&["rustyswift_rt", "ts_sequence_set"], thin_vec![v], sp);
                }
                // `Array(self)` / `Set(self)` in an `extension Sequence`: through `SequenceView` (#372)
                ("Array" | "Set", [a]) if a.label.is_none() && self.sequence_self && matches!(a.value.kind, ExprKind::SelfValue) => {
                    let s = self.rb.expr_ident("self", sp);
                    // (the standard library's: `SwiftElements::ts_element_array(self)`, #470)
                    let (view, f) = if self.core_sequence_self { ("SwiftElements", "ts_element_array") } else { ("SequenceView", "ts_to_array") };
                    let arr = self.rb.call_global(&["rustyswift_rt", view, f], thin_vec![s], sp);
                    if b == "Set" {
                        let r = self.rb.addr_of(false, arr, sp);
                        return self.rb.call_global(&["rustyswift_rt", "ts_set"], thin_vec![r], sp);
                    }
                    return arr;
                }
                ("Array" | "Set", [a]) if a.label.is_none() => {
                    // `Array(seq)` / `Set(seq)` copy the elements: `::rustyswift_rt::ts_array(&seq)`
                    // (a String gives its `Character`s); `Array(ring)` of the program's own
                    // collection (a class's object too) is `ts_collection_array(&ring)` (#330)
                    let own = matches!(self.type_of(&a.value).map(|t| self.recv_of(&t)), Some(Recv::Crate(o)) if super::user_collection_trait(self.ix, &o, "ts_count").is_some());
                    let v = self.place(&a.value, false);
                    let vsp = v.span;
                    let r = self.rb.addr_of(false, v, vsp);
                    let f = if b == "Set" { "ts_set" } else if own { "ts_collection_array" } else { "ts_array" };
                    return self.rb.call_global(&["rustyswift_rt", f], thin_vec![r], sp);
                }
                // `AnyIterator { … }` / `AnyIterator(base)`, and the same for `AnySequence`
                ("AnyIterator" | "AnySequence", [a]) if a.label.is_none() => {
                    let closure = matches!(a.value.kind, ExprKind::Closure(_));
                    let f = if closure { "from_fn" } else { "new" };
                    // the closure is kept (`@escaping`), so it is `move`; `AnyIterator`'s returns
                    // an optional element (`() -> Element?`), so a plain `return x` is wrapped
                    let expect = match (b.as_str(), t) {
                        ("AnyIterator", TypeRef::Builtin(_, g)) if closure => {
                            let elem = g.first().cloned().unwrap_or_else(infer_ty);
                            let span = a.value.span;
                            let ret = Box::new(Type { kind: TypeKind::Optional(Box::new(elem)), span });
                            Type { kind: TypeKind::Function { params: vec![], effects: Effects::default(), ret }, span }
                        }
                        _ => infer_ty(),
                    };
                    self.closure_escaping = closure;
                    let v = self.expr_unboxed(&a.value, Some(&expect));
                    self.closure_escaping = false;
                    // `AnySequence(object)` / `AnyIterator(object)` of a class's object (#359)
                    let v = match self.class_sequence_kind(&a.value) {
                        Some(w) if !closure && (w == "ClassSeq") == (b == "AnySequence") => self.rb.call_global(&["rustyswift_rt", w], thin_vec![v], sp),
                        // `AnySequence("abc")`: its Characters (#384)
                        _ if !closure && b == "AnySequence" && self.is_text_value(&a.value) => self.rb.call_global(&["rustyswift_rt", "ts_str_seq"], thin_vec![v], sp),
                        _ => v,
                    };
                    let mut p = self.type_ref_path(t, csp);
                    p.segments.push(r::PathSegment::from_ident(self.rb.ident(f, csp)));
                    return self.rb.call(self.rb.expr_path(p), thin_vec![v], sp);
                }
                (_, []) => {
                    let mut p = self.type_ref_path(t, csp);
                    p.segments.push(r::PathSegment::from_ident(self.rb.ident("new", csp)));
                    return self.rb.call(self.rb.expr_path(p), ThinVec::new(), sp);
                }
                // `[Character](repeating: ".", count: n)`: the value is an element
                ("Array", [a, c])
                    if a.label.as_ref().is_some_and(|l| l.name == "repeating")
                        && c.label.as_ref().is_some_and(|l| l.name == "count")
                        && let TypeRef::Builtin(_, g) = t
                        && let [el] = g.as_slice()
                        && !matches!(el.kind, TypeKind::Infer) =>
                {
                    let el = el.clone();
                    let v = self.expr_expect(&a.value, Some(&el));
                    let n = self.expr(&c.value);
                    let mut p = self.type_ref_path(t, csp);
                    p.segments.push(r::PathSegment::from_ident(self.rb.ident("init__repeating_count", csp)));
                    return self.rb.call(self.rb.expr_path(p), thin_vec![v, n], sp);
                }
                _ => {}
            }
        }
        // crate struct
        if let Some(info) = self.ix.structs.get(&tname).cloned() {
            // inits declared only in extensions keep the memberwise initializer (#53)
            let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
            // an initializer of a protocol extension the struct conforms to (`init?(from:)` of
            // `extension Model`), when the struct has none with these labels: `S::init__from(…)`
            let memberwise_labels = !info.body_init && info.fields.iter().filter(|(f, _)| !info.let_fields.contains(f) || !info.field_defaults.contains_key(f)).map(|(f, _)| Some(f.clone())).collect::<Vec<_>>() == labels;
            // (a variadic or defaulted extension initializer matches by its arguments:
            // `init(arrayLiteral es: T...)` called with three)
            let explicit = self.ix.inits.get(&tname).is_some_and(|fs| fs.iter().any(|f| f.labels == labels || (!memberwise_labels && match_args(&f.params, args).is_some())));
            if !explicit
                && !memberwise_labels
                && let Some(o) = self.ix.owners_for(&tname).into_iter().filter(|o| self.ix.protocols.contains_key(o)).find(|o| {
                    self.ix.inits.get(o).is_some_and(|fs| fs.iter().any(|f| f.labels == labels && f.generics.is_empty() && match_args(&f.params, args).is_some()))
                })
            {
                let (mname, lowered, finfo) = self.resolve_args("init", args, Callee::Static(o));
                let throws = finfo.as_ref().is_some_and(|f| f.throws) && self.in_known_try();
                let mut p = self.type_ref_path(t, csp);
                p.segments.push(r::PathSegment::from_ident(self.rb.ident(&mname, csp)));
                let c = self.rb.call(self.rb.expr_path(p), lowered, sp);
                return if throws { self.apply_try_inner(c, sp) } else { c };
            }
            if info.inits.is_empty() || (!info.body_init && !explicit) {
                return self.memberwise(t, &tname, &info, args, csp, sp);
            }
            self.static_owner_args = written_args(t);
            let (mname, lowered, finfo) = self.resolve_args("init", args, Callee::Static(tname.clone()));
            if !info.inits.contains(&mname) {
                let labels: String = args.iter().map(|a| format!("{}:", a.label.as_ref().map_or("_", |l| l.name.as_str()))).collect();
                let mut available: Vec<String> = self.ix.inits.get(&tname).into_iter().flatten().map(|f| crate::overloads::signature("init", &f.labels)).collect();
                available.dedup();
                self.err_with_note(
                    callee_span,
                    format!("no initializer `{tname}({labels})` matches this call"),
                    format!("available: {}", available.join(", ")),
                );
            }
            let throws = finfo.as_ref().is_some_and(|f| f.throws) && self.in_known_try();
            let mut p = self.type_ref_path(t, csp);
            p.segments.push(r::PathSegment::from_ident(self.rb.ident(&mname, csp)));
            let c = self.rb.call(self.rb.expr_path(p), lowered, sp);
            // an `async` initializer is awaited (#553)
            let c = if finfo.as_ref().is_some_and(|f| f.is_async) { self.awaited(c, true, sp) } else { c };
            return if throws { self.apply_try_inner(c, sp) } else { c };
        }
        // an enum with a matching `init` (#133)
        if self.ix.enums.contains_key(&tname)
            && self.ix.inits.get(&tname).is_some_and(|fs| fs.iter().any(|f| match_args(&f.params, args).is_some()))
        {
            let (mname, lowered, finfo) = self.resolve_args("init", args, Callee::Static(tname.clone()));
            let throws = finfo.is_some_and(|f| f.throws) && self.in_known_try();
            let mut p = self.type_ref_path(t, csp);
            p.segments.push(r::PathSegment::from_ident(self.rb.ident(&mname, csp)));
            let c = self.rb.call(self.rb.expr_path(p), lowered, sp);
            return if throws { self.apply_try_inner(c, sp) } else { c };
        }
        // `V()` / `t.init()` with `V: Vehicle`: the bound class's `required` initializer
        if let Some(c) = self.generic_meta_class(&tname)
            && let Some(v) = self.meta_init_call(&c, &super::meta::MetaRecv::Generic(tname.clone(), c.clone()), args, callee_span, sp)
        {
            return v;
        }
        // generic param / unknown / enum: conventional constructors; `C()` with
        // `C: RangeReplaceableCollection` is the protocol's empty collection
        let rrc = self.is_generic_name(&tname) && self.generic_protocols(&tname).iter().any(|p| p == "RangeReplaceableCollection");
        // `T()` with `T: Counter` and `extension Counter { init() … }`: `T::init()`; `Self()` in
        // an extension of a protocol requiring (or giving) `init()`
        let self_protocols: Vec<String> = match t {
            TypeRef::SelfType => self.self_type_name().filter(|p| self.ix.protocols.contains_key(p)).into_iter().collect(),
            _ => vec![],
        };
        if args.is_empty()
            && (self.is_generic_name(&tname) || !self_protocols.is_empty())
            && let Some(o) = self.generic_protocols(&tname).into_iter().chain(self_protocols).flat_map(|p| self.ix.owners_for(&p)).find(|o| {
                self.ix.protocols.contains_key(o) && self.ix.inits.get(o).is_some_and(|fs| fs.iter().any(|f| f.params.is_empty() && f.generics.is_empty()))
            })
        {
            let (mname, lowered, finfo) = self.resolve_args("init", args, Callee::Static(o));
            let throws = finfo.as_ref().is_some_and(|f| f.throws) && self.in_known_try();
            let mut p = self.type_ref_path(t, csp);
            p.segments.push(r::PathSegment::from_ident(self.rb.ident(&mname, csp)));
            let c = self.rb.call(self.rb.expr_path(p), lowered, sp);
            return if throws { self.apply_try_inner(c, sp) } else { c };
        }
        match args {
            [] => {
                let mut p = self.type_ref_path(t, csp);
                p.segments.push(r::PathSegment::from_ident(self.rb.ident(if rrc { "ts_rrc_empty" } else { "new" }, csp)));
                self.rb.call(self.rb.expr_path(p), ThinVec::new(), sp)
            }
            // `Optional(2)`: the value typed as itself (a literal is an `Int`)
            [a] if a.label.is_none() && tname == "Optional" => {
                let v = self.expr(&a.value);
                self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![v], sp)
            }
            // `Reverse(x)` after `import std.cmp.Reverse`: std's one-field tuple structs, which
            // have no `From`, are built by their constructor
            [a] if a.label.is_none() && matches!(tname.as_str(), "Reverse" | "Wrapping" | "Saturating") && self.ix.imported_items.contains(&tname) => {
                let v = self.expr(&a.value);
                let p = self.type_ref_path(t, csp);
                self.rb.call(self.rb.expr_path(p), thin_vec![v], sp)
            }
            // (`T(text)` for `T: LosslessStringConvertible` is its `init?(_:)` requirement)
            [a] if a.label.is_none() && !self.has_generic_init_req(&tname, args) => {
                let v = self.expr_with(&a.value, Some(&infer_ty()));
                let mut p = self.type_ref_path(t, csp);
                p.segments.push(r::PathSegment::from_ident(self.rb.ident("from", csp)));
                self.rb.call(self.rb.expr_path(p), thin_vec![v], sp)
            }
            _ => {
                // (a generic parameter's initializer requirement: its arguments resolved against
                // the protocol that declares it, `T(1)` with `init?(_ value: Double)`)
                let owner = self.generic_init_owner(&tname, args).unwrap_or_else(|| tname.clone());
                let (mname, lowered, _) = self.resolve_args("init", args, Callee::Static(owner));
                let mut p = self.type_ref_path(t, csp);
                p.segments.push(r::PathSegment::from_ident(self.rb.ident(&mname, csp)));
                self.rb.call(self.rb.expr_path(p), lowered, sp)
            }
        }
    }

    #[inline(never)]
    fn generic_init_owner(&self, tname: &str, args: &[Arg]) -> Option<String> {
        if !self.is_generic_name(tname) {
            return None;
        }
        let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
        self.generic_protocols(tname).iter().flat_map(|p| self.ix.owners_for(p)).find(|p| self.ix.inits.get(p).is_some_and(|v| v.iter().any(|f| f.labels == labels)))
    }

    fn memberwise(&mut self, t: &TypeRef, tname: &str, info: &crate::index::StructInfo, args: &[Arg], csp: rustc_span::Span, sp: rustc_span::Span) -> PExpr {
        let mut fields = vec![];
        let mut ai = 0;
        for (fname, fty) in &info.fields {
            // `var x = 0.0`: an unannotated field with a literal default is typed by it, so
            // `A(x: 1)` gives a `Double`
            let inferred = fty.is_none().then(|| info.field_defaults.get(fname)).flatten().and_then(|d| match &d.kind {
                ExprKind::Float(_) | ExprKind::Int(_) | ExprKind::Bool(_) => self.type_of(d),
                _ => None,
            });
            let fty = if inferred.is_some() { &inferred } else { fty };
            // a trailing closure is the closure-typed field it is written for
            // (`Builtin(name: "len") { … }`)
            let trailing = |a: &Arg| {
                a.label.is_none()
                    && ai + 1 == args.len()
                    && matches!(a.value.kind, ExprKind::Closure(_))
                    && fty.as_ref().is_some_and(|t| matches!(self.norm_ty(t).kind, TypeKind::Function { .. }))
            };
            let matches = args.get(ai).is_some_and(|a| a.label.as_ref().is_some_and(|l| &l.name == fname) || trailing(a));
            if matches {
                let a = &args[ai];
                ai += 1;
                // a field typed by the struct's own parameter (`value: T`) gives no context
                let generic = fty.as_ref().is_some_and(|t| type_is_generic(t, self) || crate::index::mentions_any(t, &info.generic_params));
                // `Box<Double>(value: 1)`: the field's type with the written arguments (#391)
                let written = match (written_args(t), fty) {
                    (Some(g), Some(ft)) if generic && g.len() == info.generic_params.len() && !g.iter().any(|a| matches!(a.kind, TypeKind::Infer)) => {
                        let map: crate::fx::HashMap<String, Type> = info.generic_params.iter().cloned().zip(g).collect();
                        Some(super::tyenv::subst(ft, &map, None))
                    }
                    _ => None,
                };
                let (generic, fty) = match &written {
                    Some(w) => (false, &Some(w.clone())),
                    None => (generic, fty),
                };
                // a closure field over the struct's parameter (`f: (K) -> Int`) is still a stored
                // closure: the parameters are the explicit arguments (`S<String>`) or inferred (#234)
                let fn_ctx = match fty.as_ref().map(|t| self.norm_ty(t)) {
                    Some(ft) if generic && matches!(ft.kind, TypeKind::Function { .. }) => Some(self.generic_field_type(t, info, &ft, args)),
                    // `next: Node<T>?` given a `Node(1)`: the value is wrapped as for a
                    // non-generic optional field
                    Some(ft) if generic && matches!(ft.kind, TypeKind::Optional(_)) => Some(self.generic_field_type(t, info, &ft, args)),
                    _ => None,
                };
                // `V(x: .zero)` inside `V<T>` itself: the field's `T` is the one in scope
                let own_param = generic
                    && fn_ctx.is_none()
                    && matches!(&a.value.kind, ExprKind::ImplicitMember(_) | ExprKind::Int(_) | ExprKind::Float(_))
                    && self.self_types.last().is_some_and(|s| s == tname)
                    && fty.as_ref().is_some_and(|t| matches!(&t.kind, TypeKind::Path(segs) if segs.len() == 1 && info.generic_params.contains(&segs[0].name.name) && self.is_generic_name(&segs[0].name.name)));
                let ctx = if own_param { fty.as_ref() } else if generic { fn_ctx.as_ref() } else { fty.as_ref() };
                let v = self.expr_expect(&a.value, ctx);
                // a class's object stored in a field typed `S: Sequence` (`I: IteratorProtocol`) (#359)
                if let Some(fty) = fty
                    && generic
                {
                    let bounds = info.generic_bounds.clone();
                    self.check_nested_class_seq(fty, &a.value, &bounds);
                }
                let v = match fty {
                    Some(fty) if generic => {
                        let saved = std::mem::replace(&mut self.callee_bounds, info.generic_bounds.clone());
                        let w = self.class_seq_wrapper(fty, &a.value);
                        self.callee_bounds = saved;
                        match w {
                            Some(w) => self.rb.call_global(&["rustyswift_rt", w], thin_vec![v], sp),
                            None => v,
                        }
                    }
                    _ => v,
                };
                fields.push((self.rb.ident(fname, self.sp(a.span)), v));
            } else if let Some(d) = info.field_defaults.get(fname) {
                // a default that may construct its own struct again is a function (#362)
                if self.default_out_of_line(tname, fname) {
                    let mut p = self.type_ref_path(t, csp);
                    p.segments.push(r::PathSegment::from_ident(self.rb.ident(&Self::default_fn_name(fname), csp)));
                    let mut v = self.rb.call(self.rb.expr_path(p), ThinVec::new(), sp);
                    if fty.as_ref().is_some_and(|t| self.default_fn_wrapped(t)) {
                        // `__default_f().pop().unwrap()`
                        let popped = self.rb.method(v, "pop", sp, ThinVec::new(), sp);
                        v = self.rb.method(popped, "unwrap", sp, ThinVec::new(), sp);
                    }
                    fields.push((self.rb.ident(fname, csp), v));
                    continue;
                }
                // any other default is inlined at each construction; re-entering one means
                // `default_fns` missed a construction, and it would expand forever
                let key = (tname.to_string(), fname.clone());
                if self.inlining_defaults.contains(&key) {
                    self.err_with_note(
                        d.span,
                        format!("the default value of `{tname}.{fname}` constructs `{tname}` without `{fname}:`, which needs this default again"),
                        format!("pass `{fname}:` explicitly in the construction inside the default"),
                    );
                    return self.rb.err_expr(sp);
                }
                let d = d.clone();
                self.inlining_defaults.push(key);
                let v = self.expr_expect(&d, fty.as_ref());
                self.inlining_defaults.pop();
                fields.push((self.rb.ident(fname, csp), v));
            } else {
                let found = args.get(ai).map_or("`)`".to_string(), |a| match &a.label {
                    Some(l) => format!("label `{}`", l.name),
                    None => "an unlabeled argument".into(),
                });
                let sig = info.fields.iter().map(|(f, _)| format!("{f}:")).collect::<String>();
                self.err_with_note(
                    args.get(ai).map_or_else(|| args.last().map_or(self.tsp(sp), |a| a.span), |a| a.span),
                    format!("missing argument for `{fname}` in call to `{tname}({sig})`, found {found}"),
                    format!("the memberwise initializer is `{tname}({sig})`"),
                );
                return self.rb.err_expr(sp);
            }
        }
        if ai < args.len() {
            self.err(args[ai].span, format!("extra argument in call to `{tname}`"));
        }
        if let Some(f) = self.phantom_field(tname, sp) {
            fields.push(f);
        }
        let p = self.type_ref_path(t, csp);
        self.rb.struct_lit(p, fields, sp)
    }

    /// `(T, E)` of a `Result<T, E>` type.
    fn result_args(&self, t: &Type) -> Option<(Type, Type)> {
        match &self.norm_cow(t).kind {
            TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == "Result" && !self.ix.types.contains("Result") => match segs[0].generic_args.as_slice() {
                // `Result<T, Error>`: `Error` as a type is `any Error`
                [a, b] => {
                    let b = match &b.kind {
                        TypeKind::Path(e) if e.len() == 1 && e[0].name.name == "Error" && !self.ix.types.contains("Error") => {
                            Type { kind: TypeKind::Any(vec![b.clone()]), span: b.span }
                        }
                        _ => b.clone(),
                    };
                    Some((a.clone(), b))
                }
                _ => None,
            },
            _ => None,
        }
    }

    /// `.success(v)` / `.failure(e)` of a `Result<T, E>` with known `T` and `E`: the payload is
    /// lowered against `T` or `E` (so a concrete error is boxed into `any Error`); with `path`,
    /// the variant is qualified by the full type (`Result::<T, E>::Ok`).
    fn result_case(&mut self, case: &Ident, args: &[Arg], ok: &Type, err: &Type, path: Option<&TypeRef>, sp: rustc_span::Span) -> Option<PExpr> {
        let (variant, payload_ty) = match case.name.as_str() {
            "success" => ("Ok", ok),
            "failure" => ("Err", err),
            _ => return None,
        };
        let [a] = args else { return None };
        if a.label.is_some() {
            return None;
        }
        let payload_ty = payload_ty.clone();
        let v = self.expr_expect(&a.value, Some(&payload_ty));
        let csp = self.sp(case.span);
        let p = match path {
            Some(t) => {
                let mut p = self.type_ref_path(t, csp);
                p.segments.push(r::PathSegment::from_ident(self.rb.ident(variant, csp)));
                p
            }
            None => self.rb.global_path(&["std", "result", "Result", variant], csp),
        };
        Some(self.rb.call(self.rb.expr_path(p), thin_vec![v], sp))
    }

    /// `.case`, `.case(x)`, `Enum.case(x)` as values.
    fn enum_case_value(&mut self, ty: Option<&[PathSegment]>, case: &Ident, args: Option<&[Arg]>, expect_enum: Option<&str>, sp: rustc_span::Span) -> PExpr {
        use super::pat::CaseTarget;
        let Some(target) = self.resolve_case_target(ty, case, expect_enum) else {
            return self.rb.err_expr(sp);
        };
        let csp = self.sp(case.span);
        match target {
            CaseTarget::Builtin(segs, has_payload) => {
                let f = self.rb.expr_global(segs, csp);
                match (args, has_payload) {
                    (Some(a), true) => {
                        let v = self.plain_args(a);
                        self.rb.call(f, v, sp)
                    }
                    (None, false) => f,
                    (None, true) => f, // function value
                    (Some(_), false) => {
                        self.err(case.span, format!("`.{}` takes no arguments", case.name));
                        self.rb.err_expr(sp)
                    }
                }
            }
            CaseTarget::Crate { enum_name, info } => {
                let mut path = self.case_path(&enum_name, case);
                // `List<Int>.empty` → `List::<i64>::empty`
                if let Some(seg) = ty.and_then(|s| s.last()).filter(|s| !s.generic_args.is_empty()) {
                    let args: ThinVec<_> = seg.generic_args.iter().map(|t| self.ty(t, TyPos::Other)).collect();
                    let psp = path.segments[0].ident.span;
                    path.segments[0] = self.rb.segment(&enum_name, psp, Some(args));
                }
                match (&info.payload, args) {
                    (None, None) => self.rb.expr_path(path),
                    (None, Some(_)) => {
                        self.err(case.span, format!("enum case `{}` has no associated values", case.name));
                        self.rb.err_expr(sp)
                    }
                    (Some(_), None) => self.rb.expr_path(path),
                    (Some(labels), Some(args)) => {
                        if labels.len() != args.len() {
                            self.err(case.span, format!("enum case `{}` takes {} associated values, found {}", case.name, labels.len(), args.len()));
                            return self.rb.err_expr(sp);
                        }
                        let mut vals = vec![];
                        for (l, a) in labels.iter().zip(args) {
                            if l.as_ref() != a.label.as_ref().map(|x| &x.name) {
                                let want = l.as_deref().map_or("no label".to_string(), |l| format!("label `{l}:`"));
                                self.err(a.span, format!("expected {want} for this associated value of `.{}`", case.name));
                            }
                            let pt = info.payload_types.get(vals.len()).cloned().flatten();
                            let mut v = self.expr_expect(&a.value, pt.as_ref());
                            if info.is_boxed(vals.len()) {
                                let vsp = v.span;
                                let mut path = info.pointer().to_vec();
                                path.push("new");
                                v = self.rb.call_global(&path, thin_vec![v], vsp);
                            }
                            vals.push(v);
                        }
                        if info.is_struct_variant() {
                            let fields = labels
                                .iter()
                                .zip(vals)
                                .map(|(l, v)| (self.rb.ident(l.as_deref().unwrap_or("_"), v.span), v))
                                .collect();
                            self.rb.struct_lit(path, fields, sp)
                        } else {
                            let f = self.rb.expr_path(path);
                            self.rb.call(f, vals.into_iter().collect(), sp)
                        }
                    }
                }
            }
        }
    }

    // ───────────────────────────────────────────── try / throws

    /// A call of an `async` function: `c.await` inside an `await` operand, in an async context.
    /// Applied before the `try` (`f().await?`).
    pub fn awaited(&mut self, c: PExpr, is_async: bool, sp: rustc_span::Span) -> PExpr {
        if !is_async {
            self.async_callees.clear();
            return c;
        }
        // top-level code may always `await` (it then runs on the executor)
        self.record_async_call(&c);
        let (in_async, depth) = self.fns.last().map_or((false, 0), |f| (f.is_async || f.top_level, f.await_depth));
        if !in_async {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(self.tsp(sp), "'async' call in a function that does not support concurrency")
                    .with_note("mark the enclosing function `async`; top-level code may `await` directly"),
            );
        } else if depth == 0 {
            self.diags.push(
                rustyswift_syntax::Diagnostic::error(self.tsp(sp), "expression is 'async' but is not marked with 'await'")
                    .with_note("this is 'async': write `await` before it"),
            );
        }
        self.rb.await_(c, sp)
    }

    pub(super) fn in_known_try(&self) -> bool {
        self.fns.last().is_some_and(|f| f.known_try > 0)
    }

    fn try_expr(&mut self, kind: TryKind, inner: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        self.fcx().any_try += 1;
        let v = self.try_expr_inner(kind, inner, expected, sp);
        self.fcx().any_try -= 1;
        v
    }

    fn try_expr_inner(&mut self, kind: TryKind, inner: &Expr, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        if kind == TryKind::Plain {
            self.note_class_error_calls(inner, sp);
        }
        let known = contains_known_throwing(inner, self);
        // `try f()` of a function that does not throw: a warning, as in Swift, and the value
        if !known && surely_nonthrowing(inner, self) {
            self.diags.push(rustyswift_syntax::Diagnostic::warning(self.tsp(sp), "no calls to throwing functions occur within 'try' expression"));
            let v = self.expr_with(inner, if kind == TryKind::Optional { None } else { expected });
            if kind != TryKind::Optional {
                return v;
            }
            // `try? 3` is an `Int?`; `try? x` of an optional is that optional (SE-0230)
            if self.type_of(inner).is_some_and(|t| matches!(self.norm_ty(&t).kind, TypeKind::Optional(_))) {
                return v;
            }
            return self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![v], sp);
        }
        // `try r.get() + load(k)`: a Result's `get()` beside a known throwing call throws too
        let with_gets = if known { self.try_on_result_get(inner) } else { None };
        let inner = with_gets.as_ref().unwrap_or(inner);
        if known && kind == TryKind::Plain {
            self.fcx().known_try += 1;
            let v = self.expr_with(inner, expected);
            self.fcx().known_try -= 1;
            return v;
        }
        // `try! f() == x`, `try? a() + b()`: `try` covers the whole expression, so each throwing
        // call inside unwraps (`try!`) or leaves a labeled block with `nil` (`try?`)
        // (and so is `try? xs.map { try f($0) }.reduce(0, +)`: the call that throws is in the
        // receiver, not the outermost call)
        let throws_in_receiver = matches!(&inner.kind, ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Member(b, _) if contains_known_throwing(b, self)));
        if known && (!matches!(inner.kind, ExprKind::Call(..)) || throws_in_receiver) {
            let label = (kind == TryKind::Optional).then(|| self.gensym("try").trim_start_matches('_').to_string());
            self.fcx().known_try += 1;
            self.fcx().try_wrap.push(label.clone());
            let v = self.expr_with(inner, None);
            self.fcx().try_wrap.pop();
            self.fcx().known_try -= 1;
            return match label {
                None => v,
                Some(l) => {
                    let some = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![v], sp);
                    let b = self.rb.block(thin_vec![self.rb.tail(some)], sp);
                    self.rb.block_expr(b, Some(&l))
                }
            };
        }
        // `try parse(s).get() * 2`: a Result's `get()` inside the expression is the call that
        // throws, so `try` goes on it
        // `try std.fs.metadata(p).len()`: the call of a Rust function by path inside a method
        // chain is the one that throws, so the `?` goes right after it, not after `.len()` (#439)
        let rewritten = if known {
            None
        } else if let Some(r) = self.try_on_rust_call_in_chain(inner, true) {
            Some(r)
        } else if !matches!(inner.kind, ExprKind::Call(..)) {
            self.try_on_result_get(inner)
        } else {
            None
        };
        if let Some(rewritten) = rewritten {
            let label = (kind == TryKind::Optional).then(|| self.gensym("try").trim_start_matches('_').to_string());
            let wrap = kind != TryKind::Plain;
            if wrap {
                self.fcx().try_wrap.push(label.clone());
            }
            let v = self.expr_with(&rewritten, if wrap { None } else { expected });
            if wrap {
                self.fcx().try_wrap.pop();
            }
            return match label {
                None => v,
                Some(l) => {
                    let some = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![v], sp);
                    let b = self.rb.block(thin_vec![self.rb.tail(some)], sp);
                    self.rb.block_expr(b, Some(&l))
                }
            };
        }
        // (`let x: T? = try? f()`: the call is a `T`, which `try?` makes optional)
        let inner_optional = self.type_of(inner).is_some_and(|t| matches!(self.norm_ty(&t).kind, TypeKind::Optional(_)));
        let wrapped = match expected.map(|t| self.norm_ty(t)) {
            Some(Type { kind: TypeKind::Optional(w), .. }) if kind == TryKind::Optional && !inner_optional => Some(*w),
            _ => None,
        };
        let v = self.expr_with(inner, if wrapped.is_some() { wrapped.as_ref() } else { expected });
        match kind {
            TryKind::Plain => self.apply_try_inner(v, sp),
            TryKind::Optional => {
                let ok = self.rb.method(v, "ok", sp, ThinVec::new(), sp);
                // `try? f()` of an optional is that optional, not a double one (SE-0230)
                if self.type_of(inner).is_some_and(|t| matches!(self.norm_ty(&t).kind, TypeKind::Optional(_))) {
                    self.rb.method(ok, "flatten", sp, ThinVec::new(), sp)
                } else {
                    ok
                }
            }
            TryKind::Force => self.rb.method(v, "unwrap", sp, ThinVec::new(), sp),
        }
    }

    /// A literal where a type of the program's own that conforms to an `ExpressibleBy…Literal`
    /// protocol is expected: the call of its literal initializer (`Money(integerLiteral: 5)`,
    /// `Path(stringLiteral: "a/b")`, `Bag(arrayLiteral: 1, 2)`).
    fn literal_init(&self, e: &Expr, t: &Type) -> Option<Expr> {
        let TypeKind::Path(segs) = &t.kind else { return None };
        let [seg] = segs.as_slice() else { return None };
        let n = &seg.name.name;
        if !(self.ix.structs.contains_key(n) || self.ix.enums.contains_key(n) || self.ix.classes.contains_key(n)) {
            return None;
        }
        let inits = self.ix.inits.get(n)?;
        let has = |l: &str| inits.iter().any(|f| f.labels.first().and_then(|x| x.as_deref()) == Some(l));
        let sp = e.span;
        let is_num = |x: &Expr| matches!(x.kind, ExprKind::Int(_) | ExprKind::Float(_));
        let (label, args): (&str, Vec<Expr>) = match &e.kind {
            ExprKind::Int(_) if has("integerLiteral") => ("integerLiteral", vec![e.clone()]),
            ExprKind::Int(_) | ExprKind::Float(_) if has("floatLiteral") => ("floatLiteral", vec![e.clone()]),
            ExprKind::Unary(_, x) if is_num(x) && matches!(x.kind, ExprKind::Int(_)) && has("integerLiteral") => ("integerLiteral", vec![e.clone()]),
            ExprKind::Unary(_, x) if is_num(x) && has("floatLiteral") => ("floatLiteral", vec![e.clone()]),
            ExprKind::Str(parts) if parts.iter().all(|p| matches!(p, StrPart::Lit(_))) => {
                let l = ["stringLiteral", "extendedGraphemeClusterLiteral", "unicodeScalarLiteral"].into_iter().find(|l| has(l))?;
                (l, vec![e.clone()])
            }
            ExprKind::Bool(_) if has("booleanLiteral") => ("booleanLiteral", vec![e.clone()]),
            ExprKind::Nil if has("nilLiteral") => ("nilLiteral", vec![Expr { kind: ExprKind::Tuple(vec![]), span: sp }]),
            ExprKind::Array(xs) if !xs.is_empty() && has("arrayLiteral") => ("arrayLiteral", xs.clone()),
            ExprKind::Dictionary(kvs) if !kvs.is_empty() && has("dictionaryLiteral") => (
                "dictionaryLiteral",
                kvs.iter().map(|(k, v)| Expr { kind: ExprKind::Tuple(vec![Arg { label: None, value: k.clone(), span: k.span }, Arg { label: None, value: v.clone(), span: v.span }]), span: k.span.to(v.span) }).collect(),
            ),
            _ => return None,
        };
        // (`-5`, not `~5`)
        if let ExprKind::Unary(op, _) = &e.kind
            && !matches!(op, UnOp::Neg)
        {
            return None;
        }
        let callee = Expr { kind: ExprKind::Ident(seg.name.clone(), seg.generic_args.clone()), span: sp };
        let args = args
            .into_iter()
            .enumerate()
            .map(|(i, v)| Arg { label: (i == 0).then(|| Ident { name: label.to_string(), span: v.span }), span: v.span, value: v })
            .collect();
        Some(Expr { kind: ExprKind::Call(Box::new(callee), args), span: sp })
    }

    /// `e` with `try` put on each `r.get()` of a `Result` value inside it; `None` when it has none.
    fn try_on_result_get(&self, e: &Expr) -> Option<Expr> {
        let mk = |kind| Expr { kind, span: e.span };
        let sub = |x: &Expr| self.try_on_result_get(x);
        match &e.kind {
            ExprKind::Call(callee, args)
                if args.is_empty()
                    && let ExprKind::Member(b, n) = &callee.kind
                    && n.name == "get"
                    && self.type_of(b).is_some_and(|t| matches!(&self.norm_cow(&t).kind, TypeKind::Path(segs) if segs.len() == 1 && segs[0].name.name == "Result" && !self.ix.types.contains("Result"))) =>
            {
                Some(mk(ExprKind::Try(TryKind::Plain, Box::new(e.clone()))))
            }
            ExprKind::Binary(op, a, b) => {
                let (ra, rb) = (sub(a), sub(b));
                if ra.is_none() && rb.is_none() {
                    return None;
                }
                Some(mk(ExprKind::Binary(*op, Box::new(ra.unwrap_or_else(|| (**a).clone())), Box::new(rb.unwrap_or_else(|| (**b).clone())))))
            }
            ExprKind::Paren(a) => Some(mk(ExprKind::Paren(Box::new(sub(a)?)))),
            ExprKind::Unary(op, a) => Some(mk(ExprKind::Unary(*op, Box::new(sub(a)?)))),
            ExprKind::Member(b, n) => Some(mk(ExprKind::Member(Box::new(sub(b)?), n.clone()))),
            ExprKind::Call(callee, args) => {
                let rc = match &callee.kind {
                    ExprKind::Member(b, n) => sub(b).map(|b| Expr { kind: ExprKind::Member(Box::new(b), n.clone()), span: callee.span }),
                    _ => None,
                };
                let ras: Vec<Option<Expr>> = args.iter().map(|a| if matches!(a.value.kind, ExprKind::Closure(_)) { None } else { sub(&a.value) }).collect();
                if rc.is_none() && ras.iter().all(Option::is_none) {
                    return None;
                }
                let args = args
                    .iter()
                    .zip(ras)
                    .map(|(a, r)| match r {
                        Some(v) => Arg { value: v, ..a.clone() },
                        None => a.clone(),
                    })
                    .collect();
                Some(mk(ExprKind::Call(Box::new(rc.unwrap_or_else(|| (**callee).clone())), args)))
            }
            _ => None,
        }
    }

    /// Is `e` an imported Rust type by its name (`File` after `import std.fs.File`)?
    pub(super) fn is_imported_rust_type(&self, e: &Expr) -> bool {
        matches!(&e.kind, ExprKind::Ident(t, g) if g.is_empty()
            && t.name.starts_with(|c: char| c.is_ascii_uppercase())
            && self.ix.imported_items.contains(&t.name)
            && !self.ix.types.contains(&t.name)
            && !self.ix.external.contains(&t.name)
            && self.crate_path(e).is_none()
            && !self.fns.iter().any(|f| f.locals.contains(&t.name))
            && !self.globals.contains_key(&t.name))
    }

    /// Is `callee` a Rust function by its path (`fs.File.open`, `std.fs.read_to_string`,
    /// `File.open` for an imported Rust type)? Its errors are a Rust `Result`'s, whatever
    /// functions of the program share its name.
    fn is_rust_path_callee(&self, callee: &Expr) -> bool {
        self.crate_path(callee).is_some_and(|p| p.len() >= 2) || matches!(&callee.kind, ExprKind::Member(b, _) if self.is_imported_rust_type(b))
    }

    /// `e` with `try` put on the call of a Rust function by path (`std.fs.metadata(p)`,
    /// `fs.read_to_string(p)`, `File.open(p)` for an imported Rust type) that is the receiver of
    /// a method chain, other than `e` itself (#439); `None` when the chain has none.
    fn try_on_rust_call_in_chain(&self, e: &Expr, root: bool) -> Option<Expr> {
        let mk = |kind| Expr { kind, span: e.span };
        // (`Command.new(p).arg(a).output()`: a Rust constructor does not fail, so the `?` goes
        // on a later call, by default the whole chain's)
        if !root
            && let ExprKind::Call(callee, _) = &e.kind
            && let ExprKind::Member(b, n) = &callee.kind
            && !matches!(n.name.as_str(), "new" | "default" | "with_capacity" | "now")
            && (self.crate_path(callee).is_some_and(|p| p.len() >= 2)
                || matches!(&b.kind, ExprKind::Ident(t, g) if g.is_empty() && self.ix.imported_items.contains(&t.name) && !self.ix.types.contains(&t.name) && self.crate_path(b).is_none() && !self.fns.iter().any(|f| f.locals.contains(&t.name))))
        {
            return Some(mk(ExprKind::Try(TryKind::Plain, Box::new(e.clone()))));
        }
        match &e.kind {
            ExprKind::Call(callee, args) => match &callee.kind {
                ExprKind::Member(b, n) => {
                    let b = self.try_on_rust_call_in_chain(b, false)?;
                    let callee = Expr { kind: ExprKind::Member(Box::new(b), n.clone()), span: callee.span };
                    Some(mk(ExprKind::Call(Box::new(callee), args.clone())))
                }
                _ => None,
            },
            ExprKind::Member(b, n) => Some(mk(ExprKind::Member(Box::new(self.try_on_rust_call_in_chain(b, false)?), n.clone()))),
            ExprKind::Subscript(b, args) => Some(mk(ExprKind::Subscript(Box::new(self.try_on_rust_call_in_chain(b, false)?), args.clone()))),
            ExprKind::ForceUnwrap(b) => Some(mk(ExprKind::ForceUnwrap(Box::new(self.try_on_rust_call_in_chain(b, false)?)))),
            ExprKind::OptionalChain(b) => Some(mk(ExprKind::OptionalChain(Box::new(self.try_on_rust_call_in_chain(b, false)?)))),
            _ => None,
        }
    }

    /// The calls in `inner` (outside closures) whose error is a class object: a `Result<T, C>`'s
    /// `get()`, a call of a `throws(C)` function (`class_error_calls`); the `try` itself (`sp`)
    /// when it is one.
    fn note_class_error_calls(&mut self, inner: &Expr, sp: rustc_span::Span) {
        let mut found: Vec<rustyswift_syntax::Span> = vec![];
        super::class::walk_expr(inner, &mut |x| {
            if matches!(x.kind, ExprKind::Closure(_)) {
                return false;
            }
            if self.class_error_of_call(x) {
                found.push(x.span);
            }
            true
        });
        let mut top = inner;
        while let ExprKind::Await(b) | ExprKind::Paren(b) = &top.kind {
            top = b;
        }
        if found.contains(&top.span) {
            self.class_error_calls.insert((sp.lo().0, sp.hi().0));
        }
        for s in found {
            let r = self.sp(s);
            self.class_error_calls.insert((r.lo().0, r.hi().0));
        }
    }

    /// Does the call `e` throw a class object (`Result<T, C>.get()`, a `throws(C)` function)?
    fn class_error_of_call(&self, e: &Expr) -> bool {
        let ExprKind::Call(callee, args) = &e.kind else { return false };
        let err = if args.is_empty()
            && let ExprKind::Member(b, n) = &callee.kind
            && n.name == "get"
            && let Some(t) = self.type_of(b)
            && let TypeKind::Path(segs) = &self.norm_cow(&t).kind
            && let [seg] = segs.as_slice()
            && seg.name.name == "Result"
            && !self.ix.types.contains("Result")
            && let [_, f] = seg.generic_args.as_slice()
        {
            Some(f.clone())
        } else {
            self.callee_throws(callee, args).ok().flatten()
        };
        err.is_some_and(|t| self.class_of_type(&t).is_some())
    }

    /// `e?` – or, inside `do`, `match e { Ok(v) => v, Err(e) => break 'do Err(e) }`
    pub fn apply_try_inner(&mut self, e: PExpr, sp: rustc_span::Span) -> PExpr {
        // a class object thrown on to an untyped catch: a `ClassError` (`class_error_value`)
        let untyped = match self.fns.last().and_then(|f| f.do_labels.last().cloned()) {
            Some((_, typed)) => !typed,
            None => self.fns.last().is_none_or(|f| f.throws_ty.is_none()),
        };
        let e = if untyped && self.fns.last().is_none_or(|f| f.try_wrap.is_empty()) && self.class_error_calls.contains(&(sp.lo().0, sp.hi().0)) {
            let x = self.gensym("x");
            let param = self.rb.param(self.rb.pat_ident(&x, false, sp), self.rb.ty_infer(sp), sp);
            let b = self.rb.trait_bound(self.rb.global_path(&["rustyswift_rt", "ClassObject"], sp), false);
            let t = self.rb.ty_global_generic(&["std", "rc", "Rc"], thin_vec![self.rb.ty_dyn(thin_vec![b], sp)], sp);
            let c = self.rb.cast(self.rb.expr_ident(&x, sp), t, sp);
            let wrapped = self.rb.call_global(&["rustyswift_rt", "ClassError"], thin_vec![c], sp);
            let body = self.rb.block_expr(self.rb.block_of_expr(wrapped), None);
            let clo = self.rb.closure(thin_vec![param], None, body, false, sp);
            self.rb.method(e, "map_err", sp, thin_vec![clo], sp)
        } else {
            e
        };
        if let Some(wrap) = self.fns.last().and_then(|f| f.try_wrap.last().cloned()) {
            return match wrap {
                None => self.rb.method(e, "unwrap", sp, ThinVec::new(), sp),
                Some(label) => {
                    let v = self.gensym("v");
                    let ok_pat = self.rb.pat_tuple_struct(self.rb.global_path(&["std", "result", "Result", "Ok"], sp), thin_vec![*self.rb.pat_ident(&v, false, sp)], sp);
                    let err_pat = self.rb.pat_tuple_struct(self.rb.global_path(&["std", "result", "Result", "Err"], sp), thin_vec![*self.rb.pat_wild(sp)], sp);
                    let none = self.rb.expr_global(&["std", "option", "Option", "None"], sp);
                    let brk = self.rb.break_(Some(&label), Some(none), sp);
                    let arms = thin_vec![self.rb.arm(ok_pat, None, self.rb.expr_ident(&v, sp), sp), self.rb.arm(err_pat, None, brk, sp)];
                    self.rb.match_(e, arms, sp)
                }
            };
        }
        let do_target = self.fns.last().and_then(|f| f.do_labels.last().cloned());
        match do_target {
            None => {
                let f = self.fns.last();
                if f.is_some_and(|f| f.top_level && !f.throws) {
                    // top-level code: an error ends the program
                    return self.rb.call_global(&["rustyswift_rt", "ts_try_top"], thin_vec![e], sp);
                }
                if !self.fns.last().is_some_and(|f| f.throws) {
                    self.diags.push(
                        rustyswift_syntax::Diagnostic::error(self.tsp(sp), "errors thrown here are not handled")
                            .with_note("mark the enclosing function `throws`, or wrap the call in `do { … } catch { … }`"),
                    );
                }
                let pending = self.fns.last().is_some_and(|f| f.defers.iter().any(|s| !s.blocks.is_empty()));
                if !pending {
                    return self.rb.try_q(e, sp);
                }
                // `?` with deferred blocks pending: run them before propagating the error
                let v = self.gensym("v");
                let er = self.gensym("e");
                let ok_pat = self.rb.pat_tuple_struct(self.rb.global_path(&["std", "result", "Result", "Ok"], sp), thin_vec![*self.rb.pat_ident(&v, false, sp)], sp);
                let err_pat = self.rb.pat_tuple_struct(self.rb.global_path(&["std", "result", "Result", "Err"], sp), thin_vec![*self.rb.pat_ident(&er, false, sp)], sp);
                let conv = self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![self.rb.expr_ident(&er, sp)], sp);
                let errv = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![conv], sp);
                let pre = self.defer_stmts(|_| true);
                let r = self.rb.ret(Some(errv), sp);
                let exit = self.with_defers(pre, r, sp);
                let arms = thin_vec![self.rb.arm(ok_pat, None, self.rb.expr_ident(&v, sp), sp), self.rb.arm(err_pat, None, exit, sp)];
                self.rb.match_(e, arms, sp)
            }
            Some((label, typed)) => {
                let v = self.gensym("v");
                let er = self.gensym("e");
                let ok_pat = self.rb.pat_tuple_struct(self.rb.global_path(&["std", "result", "Result", "Ok"], sp), thin_vec![*self.rb.pat_ident(&v, false, sp)], sp);
                let err_pat = self.rb.pat_tuple_struct(self.rb.global_path(&["std", "result", "Result", "Err"], sp), thin_vec![*self.rb.pat_ident(&er, false, sp)], sp);
                let err_val = self.rb.expr_ident(&er, sp);
                let err_val = if typed { err_val } else { self.rb.call_global(&["std", "convert", "From", "from"], thin_vec![err_val], sp) };
                let errv = self.rb.call_global(&["std", "result", "Result", "Err"], thin_vec![err_val], sp);
                let brk = self.rb.break_(Some(&label), Some(errv), sp);
                let j = self.fcx().do_labels.len() - 1;
                let pre = self.defer_stmts(|s| s.dos > j);
                let brk = self.with_defers(pre, brk, sp);
                let arms = thin_vec![self.rb.arm(ok_pat, None, self.rb.expr_ident(&v, sp), sp), self.rb.arm(err_pat, None, brk, sp)];
                self.rb.match_(e, arms, sp)
            }
        }
    }

    pub fn tsp(&self, s: rustc_span::Span) -> rustyswift_syntax::Span {
        let lo = (s.lo() - self.rb.base).0;
        let hi = (s.hi() - self.rb.base).0;
        rustyswift_syntax::Span::new(lo, hi)
    }

    // ───────────────────────────────────────────── closures

    /// The names a closure literal reads from the enclosing function or closure (`locals`), other
    /// than its own parameters and `self` (#163).
    fn nested_captures(&self, c: &Closure, locals: &crate::fx::HashSet<String>) -> Vec<String> {
        let own: crate::fx::HashSet<String> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
        let mut out: Vec<String> = vec![];
        super::class::walk_block(&c.body, &mut |e| {
            if let ExprKind::Ident(id, _) = &e.kind
                && locals.contains(&id.name)
                && !own.contains(&id.name)
                && !out.contains(&id.name)
            {
                out.push(id.name.clone());
            }
            true
        });
        out
    }

    /// `try xs.map { try f($0) }`, `try xs.filter { try ok($0) }`, …: a call of a standard
    /// collection algorithm, inside `try`, whose closure argument throws. The start of the
    /// closure's body, and the runtime adapter for its result (`rustyswift_rt::ts_try_*`).
    fn try_closure_shape(&self, callee: &Expr, args: &[Arg]) -> Option<(u32, &'static str)> {
        if !self.fns.last().is_some_and(|f| f.any_try > 0) {
            return None;
        }
        self.try_closure_shape_any(callee, args)
    }

    /// `try_closure_shape`, inside `try` or not.
    fn try_closure_shape_any(&self, callee: &Expr, args: &[Arg]) -> Option<(u32, &'static str)> {
        let ExprKind::Member(recv, name) = &callee.kind else { return None };
        let [a] = args else { return None };
        let label = a.label.as_ref().map(|l| l.name.as_str());
        // a method the program declares (on the receiver's type, an extension of it or of a
        // protocol it conforms to) is a normal call, and so is an Optional's `map` (no
        // collection adapter fits it); a crate `Sequence`'s inherited algorithms are adapted
        let optional = match self.type_of(recv).map(|t| self.norm_ty(&t)) {
            Some(t) if matches!(t.kind, TypeKind::Optional(_)) => true,
            Some(t) => match self.recv_of(&t) {
                Recv::Crate(n) | Recv::Builtin(n) if !self.ix.methods_on(&n, &name.name).is_empty() => return None,
                _ => false,
            },
            _ => false,
        };
        let shape = match (name.name.as_str(), label) {
            // an Optional's `map`: `Option<Option<U>>`, flattened after the run
            ("map", None) if optional => "ts_try_val_opt",
            // an Optional's `flatMap`: the closure's optional, `None` after an error
            ("flatMap", None) if optional => "ts_try_opt",
            _ if optional => return None,
            ("map", None) => "ts_try_val",
            ("compactMap", None) => "ts_try_opt",
            ("forEach", None) => "ts_try_unit",
            ("filter" | "allSatisfy", None) => "ts_try_pred_false",
            // (after an error no element is removed)
            ("removeAll", Some("where") | None) => "ts_try_pred_false",
            ("contains" | "first" | "firstIndex", Some("where") | None) => "ts_try_pred_true",
            _ => return None,
        };
        let ExprKind::Closure(c) = &a.value.kind else { return None };
        // a user type's own method of that name on a receiver of unknown type is a normal call
        if self.type_of(recv).is_none() && self.ix.methods_by_base.get(name.name.as_str()).is_some_and(|ms| !ms.is_empty()) {
            return None;
        }
        closure_throws(c).then_some((c.body.span.lo, shape))
    }

    /// `try xs.sorted(by: { try … })`: a call, inside `try`, of a standard algorithm that has a
    /// throwing twin (`RETHROWS_TWINS`), whose closure argument throws. The call of the twin
    /// (`xs.ts_rethrows_sorted(by: …)`) and the start of the closure's body.
    fn rethrows_twin(&self, callee: &Expr, args: &[Arg]) -> Option<(Expr, Vec<Arg>, Option<u32>)> {
        if !self.fns.last().is_some_and(|f| f.any_try > 0) {
            return None;
        }
        self.rethrows_twin_any(callee, args)
    }

    /// `rethrows_twin`, inside `try` or not.
    fn rethrows_twin_any(&self, callee: &Expr, args: &[Arg]) -> Option<(Expr, Vec<Arg>, Option<u32>)> {
        let ExprKind::Member(recv, name) = &callee.kind else { return None };
        let labels: Vec<Option<&str>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.as_str())).collect();
        let &(_, want, at) = RETHROWS_TWINS.iter().find(|(n, ls, at)| {
            *n == name.name && ls.len() == labels.len() && ls.iter().zip(&labels).enumerate().all(|(i, (want, got))| want == got || (i == *at && got.is_none()))
        })?;
        // the closure: a literal, or a function or a local of a throwing function type
        // (`sorted(by: less)`)
        let body_lo = match &args[at].value.kind {
            ExprKind::Closure(c) if closure_throws(c) => Some(c.body.span.lo),
            ExprKind::Closure(_) => return None,
            ExprKind::Ident(id, _) if self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) => {
                if !matches!(self.var_type(&id.name).map(|t| t.kind), Some(TypeKind::Function { effects, .. }) if effects.throws.is_some()) {
                    return None;
                }
                None
            }
            ExprKind::Ident(id, _) if !self.ix.candidates(&id.name, false).is_empty() && self.ix.candidates(&id.name, false).iter().all(|f| f.throws) => None,
            _ => return None,
        };
        // a method the program declares, on the receiver's type or (when it is not known) on
        // any type, is a normal call; and an Optional has none of these algorithms
        let recv_ty = self.type_of(recv).map(|t| self.norm_ty(&t));
        match &recv_ty {
            Some(t) if matches!(t.kind, TypeKind::Optional(_)) => return None,
            Some(t) => match self.recv_of(t) {
                Recv::Crate(n) | Recv::Builtin(n) if !self.ix.methods_on(&n, &name.name).is_empty() => return None,
                _ => {}
            },
            None if self.ix.methods_by_base.get(name.name.as_str()).is_some_and(|ms| !ms.is_empty()) => return None,
            None => {}
        }
        // a String's pieces are Strings: its own twins (`ts_rethrows_string_split`); the forms
        // of `split` with more arguments, and a Substring's, have none
        let text = |n: &str| matches!(&recv_ty, Some(Type { kind: TypeKind::Path(segs), .. }) if segs.len() == 1 && segs[0].name.name == n);
        let twin = if text("String") && (matches!(name.name.as_str(), "prefix" | "drop") || name.name == "split" && args.len() == 1) {
            format!("ts_rethrows_string_{}", name.name)
        } else if (text("String") || text("Substring")) && matches!(name.name.as_str(), "prefix" | "drop" | "split") {
            return None;
        } else {
            format!("ts_rethrows_{}", name.name)
        };
        let twin = Ident { name: twin, span: name.span };
        // a trailing closure gets its parameter's label (`sorted { … }` is `sorted(by:)`)
        let mut args = args.to_vec();
        if args[at].label.is_none()
            && let Some(l) = want[at]
        {
            args[at].label = Some(Ident { name: l.to_string(), span: args[at].value.span.shrink_to_lo() });
        }
        Some((Expr { kind: ExprKind::Member(recv.clone(), twin), span: callee.span }, args, body_lo))
    }

    pub fn closure(&mut self, c: &Closure, expected: Option<&Type>, boxed: bool, sp: rustc_span::Span) -> PExpr {
        // (a hidden variable of the enclosing statement cannot be set from inside the closure)
        let saved = self.stmt_temps.take();
        let v = self.closure_outer(c, expected, boxed, sp);
        self.stmt_temps = saved;
        v
    }

    fn closure_outer(&mut self, c: &Closure, expected: Option<&Type>, boxed: bool, sp: rustc_span::Span) -> PExpr {
        let Some(shape) = self.try_closures.remove(&c.body.span.lo) else {
            return self.closure_inner(c, expected, boxed, sp);
        };
        if shape == RETHROWS_SHAPE {
            self.closure_force_throws = true;
            return self.closure_inner(c, expected, boxed, sp);
        }
        self.closure_force_throws = true;
        let f = self.closure_inner(c, expected, boxed, sp);
        // `|a| ts_try_val(&mut *__ts_try, a, f)`: `f`'s `Result` adapted to what the method
        // expects (the element goes first, so rustc infers `f`'s parameter type)
        let (adapter, extra): (&str, Option<bool>) = match shape {
            "ts_try_val_opt" => ("ts_try_val", None),
            "ts_try_pred_false" => ("ts_try_pred", Some(false)),
            "ts_try_pred_true" => ("ts_try_pred", Some(true)),
            s => (s, None),
        };
        let slot = self.rb.expr_ident(TRY_SLOT, sp);
        let slot = self.rb.deref(slot, sp);
        let slot = self.rb.addr_of(true, slot, sp);
        let a = self.gensym("a");
        let mut args = thin_vec![slot, self.rb.expr_ident(&a, sp), f];
        if let Some(b) = extra {
            args.push(self.rb.bool_lit(b, sp));
        }
        let call = self.rb.call_global(&["rustyswift_rt", adapter], args, sp);
        let param = self.rb.param(self.rb.pat_ident(&a, false, sp), self.rb.ty_infer(sp), sp);
        self.rb.closure(thin_vec![param], None, call, false, sp)
    }

    fn closure_inner(&mut self, c: &Closure, expected: Option<&Type>, boxed: bool, sp: rustc_span::Span) -> PExpr {
        // a closure for `(Int, inout T) -> Void`: its `inout` parameters are `&mut T`s
        let mut inout_positions: Vec<usize> = match expected.map(|t| &t.kind) {
            Some(TypeKind::Function { params, .. }) => params
                .iter()
                .enumerate()
                .filter(|(_, p)| matches!(&p.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == INOUT_TYPE))
                .map(|(i, _)| i)
                .collect(),
            _ => vec![],
        };
        // a comparator's parameters are `&T`s (`expr_with` copies one passed as a `T`)
        let comparator_params: crate::fx::HashSet<String> = if std::mem::take(&mut self.closure_comparator) {
            match &c.params {
                Some(ps) => ps.iter().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect(),
                None => (0..2).map(|i| format!("__dollar{i}")).collect(),
            }
        } else {
            Default::default()
        };
        if std::mem::take(&mut self.closure_inout_first) && !inout_positions.contains(&0) {
            inout_positions.push(0);
        }
        // a task body (`task.rs`): the body of an `async move` block
        let escaping_async = std::mem::take(&mut self.closure_async);
        // a closure for an `async` function parameter: an `async` closure (`AsyncFnMut`)
        let async_expected = matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { effects, .. }) if effects.is_async);
        let scoped_async = std::mem::take(&mut self.closure_scoped_async);
        // an unannotated closure that awaits (`let f = { await work() }`): an `async` closure,
        // as Swift infers
        let inferred_async = !escaping_async && !scoped_async && expected.is_none_or(|t| matches!(t.kind, TypeKind::Infer)) && super::task::closure_is_async(c);
        let is_async = escaping_async || scoped_async || async_expected || inferred_async;
        let force_throws = std::mem::take(&mut self.closure_force_throws);
        let void_ret = std::mem::take(&mut self.closure_void_ret);
        // a closure for a throwing function type throws (`try apply { x in throw E.bad }`)
        let closure_throws = force_throws
            || c.effects.throws.is_some()
            || matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { effects, .. }) if effects.throws.is_some());
        let tuple_param = std::mem::take(&mut self.closure_tuple_param);
        let param_hint = std::mem::take(&mut self.closure_param_hint);
        // a closure returned as a function's result: its parameter types are written, since the
        // body may be wrapped where rustc cannot infer them (a `dyn`-compatible getter, #360)
        let returned = matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { .. }))
            && self.fns.last().and_then(|f| f.ret.as_ref()).is_some_and(|r| matches!(self.norm_cow(r).kind, TypeKind::Function { .. }));
        let annotate = std::mem::take(&mut self.closure_annotate) || returned;
        // a closure that escapes through `return` owns its captures (Rust core: no shared boxes)
        let escapes = std::mem::take(&mut self.closure_escaping) || escaping_async || returned;
        let mut parent_deref = self.fns.last().map(|f| f.deref_names.clone()).unwrap_or_default();
        // a closure's own `$0` hides an enclosing closure's borrowed `$0` (`xss.map { $0.map(String.init) }`,
        // whose `String.init` is `{ String($0) }`)
        if c.params.is_none() {
            parent_deref.retain(|n| !n.starts_with("__dollar"));
        }
        let parent_ref_binds = self.fns.last().map(|f| f.ref_binds.clone()).unwrap_or_default();
        let ret_swift = c.ret.clone().or_else(|| match expected.map(|t| &t.kind) {
            Some(TypeKind::Function { ret, .. }) => Some((**ret).clone()),
            _ => None,
        });
        // (a literal body whose result the context types: `hint_literal_map`)
        let ret_swift = match self.closure_ret_hints.remove(&(c.body.span.lo, c.body.span.hi)) {
            Some(h) if ret_swift.as_ref().is_none_or(|t| matches!(t.kind, TypeKind::Infer)) => Some(h),
            _ => ret_swift,
        };
        // a task body that returns a value: its type is rustc's to infer (no `Ok(())` tail)
        let ret_swift = ret_swift.or_else(|| (is_async && c.body.stmts.len() > 1 && super::task::returns_value(&c.body.stmts)).then(super::tyenv::infer_ty));
        // `xs.compactMap { x in guard … else { return nil }; return f(x) }`: an optional result
        let ret_swift = ret_swift.or_else(|| {
            (!c.body.stmts.is_empty() && super::task::returns_nil(&c.body.stmts)).then(|| Type { kind: TypeKind::Optional(Box::new(super::tyenv::infer_ty())), span: c.body.span })
        });
        let (parent_locals, parent_static, mut vars) = self.fns.last().map(|f| (f.locals.clone(), f.is_static, f.vars.clone())).unwrap_or_default();
        let mut locals = parent_locals;
        // parameter types: written on the closure, or from the expected function type
        let expected_params: Vec<Type> = match expected.map(|t| &t.kind) {
            Some(TypeKind::Function { params, .. }) => params.clone(),
            _ => vec![],
        };
        match &c.params {
            Some(ps) => {
                for (i, p) in ps.iter().enumerate() {
                    if let Some(n) = &p.name {
                        locals.insert(n.name.clone());
                        let hint = param_hint.get(i).and_then(|t| t.as_ref()).filter(|_| param_hint.len() == ps.len());
                        match p.ty.as_ref().or(expected_params.get(i).filter(|_| expected_params.len() == ps.len())).or(hint) {
                            Some(t) => vars.insert(n.name.clone(), self.norm_ty(t)),
                            None => vars.remove(&n.name),
                        };
                    }
                }
            }
            None => {
                // an enclosing closure's `$0` is not this closure's
                vars.retain(|k, _| !k.starts_with("__dollar"));
                for (i, t) in expected_params.iter().enumerate() {
                    vars.insert(format!("__dollar{i}"), self.norm_ty(t));
                }
                if expected_params.is_empty() {
                    for (i, t) in param_hint.iter().enumerate() {
                        if let Some(t) = t {
                            vars.insert(format!("__dollar{i}"), self.norm_ty(t));
                        }
                    }
                }
                // one tuple element received by `$0`, `$1`, …(`|(__dollar0, __dollar1)|`): each
                // is an element of the tuple (`dict.sorted(by: <).map { "\($0)=\($1)" }`)
                if tuple_param
                    && let Some(TypeKind::Tuple(ts, _)) = vars.get("__dollar0").map(|t| self.norm_ty(t).kind)
                    && ts.len() >= 2
                {
                    let mut max = 0u32;
                    super::class::walk_block(&c.body, &mut |e| {
                        if let ExprKind::Dollar(n, _) = &e.kind {
                            max = max.max(*n);
                        }
                        true
                    });
                    if max >= 1 {
                        for (i, t) in ts.iter().enumerate() {
                            vars.insert(format!("__dollar{i}"), self.norm_ty(t));
                        }
                    }
                }
            }
        }
        // an element closure whose parameter is lent (`element_ref.rs`)
        if let Some(n) = std::mem::take(&mut self.closure_ref_param)
            && !n.is_empty()
        {
            parent_deref.insert(n);
        }
        for &i in &inout_positions {
            let name = match &c.params {
                Some(ps) => ps.get(i).and_then(|p| p.name.as_ref()).map(|n| n.name.clone()),
                None => Some(format!("__dollar{i}")),
            };
            if let Some(n) = name {
                locals.remove(&n);
                parent_deref.insert(n);
            }
        }
        let self_ref = self.fns.last().is_some_and(|f| f.self_ref);
        // a stored closure created by another closure (`{ a in { b in f(a, b) } }`) copies what it
        // captures from the enclosing closure, so that one can run again (#163)
        // (but one the stored closure changes lives in its own cell, below:
        // `{ var n = 0; return { n += 1; return n } }`)
        let changed_caps = if boxed { super::lifted::changed_outer(&c.body.stmts, &crate::fx::HashSet::default(), self) } else { Default::default() };
        let mut nested_caps = if boxed && self.fns.last().is_some_and(|f| f.boxed_ret) { self.nested_captures(c, &locals) } else { vec![] };
        // the boxed variables the closure uses (`boxes.rs`): it shares their boxes
        let parent_boxed = self.fns.last().map(|f| f.boxed_vars.clone()).unwrap_or_default();
        let own_names: crate::fx::HashSet<String> =
            c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).chain(c.captures.iter().map(|k| k.name.name.clone())).collect();
        let mut inner_boxed = parent_boxed.clone();
        inner_boxed.retain(|n, _| !own_names.contains(n));
        let mut shared_boxes = if inner_boxed.is_empty() { vec![] } else { self.nested_captures(c, &inner_boxed.keys().cloned().collect()) };
        // (and those of the lifted functions it calls, which take the boxes as arguments; the
        // values those borrow, it gets copies of when it owns its captures)
        let mut lifted_copies: Vec<String> = vec![];
        if !inner_boxed.is_empty() {
            let lifted: crate::fx::HashSet<String> = self.fns.iter().flat_map(|f| f.lifted_fns.keys().cloned()).filter(|n| !own_names.contains(n)).collect();
            let named: crate::fx::HashSet<String> = self.nested_captures(c, &locals).into_iter().collect();
            for n in self.nested_captures(c, &lifted) {
                let caps = self.fns.iter().rev().find_map(|f| f.lifted_fns.get(&n)).map(|l| l.caps.clone()).unwrap_or_default();
                if !caps.iter().any(|(cap, m)| *m == ParamMode::Owned && inner_boxed.contains_key(cap)) {
                    continue;
                }
                for (cap, m) in caps {
                    if m == ParamMode::Owned && inner_boxed.contains_key(&cap) && !shared_boxes.contains(&cap) {
                        shared_boxes.push(cap);
                    } else if m == ParamMode::Borrowing && !named.contains(&cap) && !own_names.contains(&cap) && !lifted_copies.contains(&cap) {
                        lifted_copies.push(cap);
                    }
                }
            }
        }
        // (and the local closures that share them: copies)
        let mut box_fns = self.fns.last().map(|f| f.box_fns.clone()).unwrap_or_default();
        box_fns.retain(|n| !own_names.contains(n));
        let shared_fns = if box_fns.is_empty() { vec![] } else { self.nested_captures(c, &box_fns) };
        nested_caps.retain(|n| !parent_boxed.contains_key(n));
        nested_caps.retain(|n| !changed_caps.contains(n) || self.fns.last().is_some_and(|f| f.vars.get(n).is_some_and(|t| self.class_of_type(t).is_some())));
        // capture lists, and `self` in a class (`class.rs`)
        self.capture_precopied.extend(nested_caps.iter().cloned());
        let shares_escaping = self.box_escaping.contains(&c.body.span);
        let (mut capture_pre, class_self, refs) = self.closure_captures(c, boxed || escapes || shares_escaping, sp);
        self.capture_precopied.clear();
        // (a closure that borrows its captures borrows the boxes too: only one that owns its
        // captures, or escapes as the analysis found, gets its own references)
        let owns = boxed || escapes || !c.captures.is_empty() || !capture_pre.is_empty() || shares_escaping;
        let (shared_boxes, shared_fns, lifted_copies) = if owns { (shared_boxes, shared_fns, lifted_copies) } else { (vec![], vec![], vec![]) };
        for n in &lifted_copies {
            let v = self.ident_expr(&Ident { name: n.clone(), span: c.body.span }, &[], sp);
            let cl = self.rb.method(v, "clone", sp, ThinVec::new(), sp);
            capture_pre.push(self.rb.local(self.rb.pat_ident(n, false, sp), None, Some(cl), None, sp));
            parent_deref.remove(n);
        }
        for n in &shared_boxes {
            let r = self.rb.addr_of(false, self.rb.expr_ident(n, sp), sp);
            let cl = self.rb.call_global(&["std", "rc", "Rc", "clone"], thin_vec![r], sp);
            capture_pre.push(self.rb.local(self.rb.pat_ident(n, false, sp), None, Some(cl), None, sp));
        }
        for n in &shared_fns {
            let r = self.rb.addr_of(false, self.rb.expr_ident(n, sp), sp);
            let cl = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp);
            capture_pre.push(self.rb.local(self.rb.pat_ident(n, true, sp), None, Some(cl), None, sp));
        }
        let shares = !shared_boxes.is_empty() || !shared_fns.is_empty();
        let in_class = class_self.is_some();
        for n in &nested_caps {
            let v = self.ident_expr(&Ident { name: n.clone(), span: c.body.span }, &[], sp);
            let r = self.rb.addr_of(false, v, sp);
            let cl = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp);
            capture_pre.push(self.rb.local(self.rb.pat_ident(n, false, sp), None, Some(cl), None, sp));
        }
        // `copy x` in a closure that owns its captures: the closure gets its own copy, made when
        // it is created, and the enclosing scope keeps `x` (a task body does this itself)
        let copies_all = std::mem::take(&mut self.closure_copies_all);
        if (boxed || escapes) && !escaping_async {
            let mut copied = self.copied_captures(c, false);
            if copies_all {
                // every local the body uses that it does not share through a box
                let own: Vec<String> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.clone())).collect();
                let mut own = own;
                super::task::declared_names(&c.body, &mut own);
                super::class::walk_block(&c.body, &mut |e| {
                    if let ExprKind::Ident(id, g) = &e.kind
                        && g.is_empty()
                        && locals.contains(&id.name)
                        && !own.contains(&id.name)
                        && !parent_boxed.contains_key(&id.name)
                        && !copied.iter().any(|c| c.name == id.name)
                    {
                        copied.push(id.clone());
                    }
                    true
                });
            }
            let pre = self.clone_captures(&copied);
            for (i, st) in pre.into_iter().enumerate() {
                capture_pre.insert(i, st);
            }
            for id in &copied {
                // the copy is a plain local, even when `x` is an `inout`/`borrowing` parameter
                parent_deref.remove(&id.name);
            }
        }
        let mut ref_captures = self.fns.last().map(|f| f.ref_captures.clone()).unwrap_or_default();
        for (n, o) in refs {
            ref_captures.insert(n, o);
        }
        let shared_async_fns = self.fns.last().map(|f| f.shared_async_fns.clone()).unwrap_or_default();
        let vars_fn: crate::fx::HashSet<String> = nested_caps.iter().filter(|n| vars.get(*n).is_some_and(|t| matches!(self.norm_cow(t).kind, TypeKind::Function { .. }))).cloned().collect();
        // a non-escaping closure in a struct's `init` reads the fields being initialized, which
        // are the init's locals (`precondition(cols > 0)` takes an autoclosure); a `return` in
        // the closure returns from the closure, so a body with one keeps a plain context
        let init = if escapes || boxed || super::item::count_returns(&c.body.stmts) > 0 { None } else { self.fns.last().filter(|f| f.class_init.is_none()).and_then(|f| f.init.clone()) };
        // (and in an initializer's phase 2, `self` is the value being built)
        let init_value = init.as_ref().and_then(|_| self.fns.last().and_then(|f| f.init_value.clone()));
        // a stored closure (`Rc<dyn Fn>`) that changes a variable it captures
        // (`fs.append { total += i; return total }`): the variable lives in a `RefCell` the
        // closure owns, and the body reaches it through a borrow, `*total`
        let mut cell_caps: Vec<String> = vec![];
        if boxed {
            let own: crate::fx::HashSet<&str> = c.params.iter().flatten().filter_map(|p| p.name.as_ref().map(|n| n.name.as_str())).chain(c.captures.iter().map(|k| k.name.name.as_str())).collect();
            // the captures the body changes: a `var rx` the body declares (at any depth) hides
            // the capture for the rest of its scope (`{ if c { var rx = 0; rx += 1 } }`)
            let changed = changed_caps;
            let parent = self.fns.last();
            let mut names: Vec<String> = changed
                .into_iter()
                .filter(|n| n != "self" && !own.contains(n.as_str()))
                .filter(|n| parent.is_some_and(|f| f.locals.contains(n) && !f.deref_names.contains(n) && !f.fn_params.contains(n)))
                .filter(|n| !self.fns.last().and_then(|f| f.vars.get(n)).is_some_and(|t| self.class_of_type(t).is_some()))
                .filter(|n| !nested_caps.contains(n) && !parent_boxed.contains_key(n))
                .collect();
            names.sort();
            for n in names {
                let v = self.ident_expr(&Ident { name: n.clone(), span: c.body.span }, &[], sp);
                let r = self.rb.addr_of(false, v, sp);
                let cl = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp);
                let cell = self.rb.call_global(&["std", "cell", "RefCell", "new"], thin_vec![cl], sp);
                capture_pre.push(self.rb.local(self.rb.pat_ident(&format!("__cell_{n}"), false, sp), None, Some(cell), None, sp));
                parent_deref.insert(n.clone());
                cell_caps.push(n);
            }
        }
        let mut isolation = self.closure_isolation(c);
        // (`let f: @MainActor () -> Int = { mainOnly() }`)
        if isolation == super::isolation::Isolation::Inherit
            && let Some(TypeKind::Function { effects, .. }) = expected.map(|t| &t.kind)
            && let Some(a) = &effects.global_actor
            && self.isolations.actors.contains(a)
        {
            isolation = super::isolation::Isolation::Actor(a.clone());
        }
        // a `@Sendable` closure is not isolated to the actor `self` is (`actor.rs`)
        let sendable_closure = matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { effects, .. }) if effects.sendable);
        // (an async one's captures are checked here; rustc checks a synchronous one's)
        if sendable_closure && is_async {
            self.check_sendable_async_captures(c);
        }
        let actor_turn = self.closure_actor_turn.take().or(if sendable_closure { Some(false) } else { None });
        let own_isolation = isolation.clone();
        self.fns.push(FnCtx {
            isolation,
            actor_turn,
            sendable_closure,
            init,
            init_value,
            self_ref,
            class_self,
            ref_captures,
            throws: closure_throws,
            ret: ret_swift.clone(),
            deref_names: parent_deref,
            ref_binds: parent_ref_binds,
            comparator_params,
            locals,
            vars,
            is_static: parent_static,
            boxed_ret: !is_async,
            clone_caps: nested_caps.iter().filter(|n| !vars_fn.contains(*n)).cloned().collect(),
            boxed_vars: inner_boxed,
            box_fns,
            is_async,
            shared_async_fns,
            named_params: c.params.is_some(),
            ..Default::default()
        });
        let body = if c.body.stmts.len() == 1
            && let StmtKind::Expr(e) = &c.body.stmts[0].kind
        {
            let rt = ret_swift.as_ref().filter(|t| !is_void(Some(t)));
            let fn_ret = rt.is_some_and(|t| matches!(t.kind, TypeKind::Function { .. }));
            let v = if c.ret.is_none() && !fn_ret && !rt.is_some_and(|t| self.is_async_fn_type(t)) { self.expr_unboxed(e, rt) } else { self.expr_expect(e, rt) };
            // a call whose result is discarded where the closure returns `Void`
            // (`hub.start(onReading: { continuation.yield($0) })`)
            // (or where the closure's type comes from the standard library: `xs.forEach { continuation.yield($0) }`)
            // (and an optional chain's `Void?`: `{ self?.log.append(x) }`, `{ handlers[k]?(v) }`,
            // parenthesized or not)
            let e = super::class::strip_parens(e);
            let discard = (ret_swift.as_ref().is_some_and(|t| is_void(Some(t))) || ret_swift.is_none() && void_ret)
                && ((matches!(e.kind, ExprKind::Call(..)) && self.type_of(e).is_some_and(|t| !is_void(Some(&t)) && !matches!(t.kind, TypeKind::Infer)))
                    || (matches!(e.kind, ExprKind::Call(..) | ExprKind::OptionalChain(_)) && chain_spine_has_optional(e)));
            let v = if discard { self.rb.block_expr(self.rb.block(thin_vec![self.rb.semi(v)], sp), None) } else { v };
            if closure_throws { self.ok(v) } else { v }
        } else {
            let b = self.fn_body(&c.body, ret_swift.as_ref(), closure_throws);
            self.rb.block_expr(b, None)
        };
        let dollar = self.fns.last().and_then(|f| f.dollar_max);
        self.fns.pop();
        // threaded mode: an `async` closure isolated to a global actor runs on its queue
        let body = if is_async { self.isolate_async_closure(&own_isolation, body, sp) } else { body };
        // `let mut __g_total = __cell_total.borrow_mut(); let total = &mut *__g_total;`
        let body = if cell_caps.is_empty() {
            body
        } else {
            let mut st = ThinVec::new();
            for n in &cell_caps {
                let cell = self.rb.expr_ident(&format!("__cell_{n}"), sp);
                let g = self.rb.method(cell, "borrow_mut", sp, ThinVec::new(), sp);
                st.push(self.rb.local(self.rb.pat_ident(&format!("__g_{n}"), true, sp), None, Some(g), None, sp));
                let d = self.rb.deref(self.rb.expr_ident(&format!("__g_{n}"), sp), sp);
                let r = self.rb.addr_of(true, d, sp);
                st.push(self.rb.local(self.rb.pat_ident(n, false, sp), None, Some(r), None, sp));
            }
            st.push(self.rb.tail(body));
            self.rb.block_expr(self.rb.block(st, sp), None)
        };
        // a capture-list entry is captured even when the body never names it (`{ [r] in 42 }`
        // keeps `r` alive as long as the closure, #109): `let _ = &r;` makes the `move` closure own it
        let body = if capture_pre.is_empty() {
            body
        } else {
            let mut st = ThinVec::new();
            for cap in &c.captures {
                let name = match (cap.name.name.as_str(), cap.ownership) {
                    ("self", Some(RefOwnership::Weak)) => "__weak_self",
                    ("self", Some(_)) => "__unowned_self",
                    ("self", None) => "__self",
                    (n, _) => n,
                };
                let csp = self.sp(cap.name.span);
                let r = self.rb.addr_of(false, self.rb.expr_ident(name, csp), csp);
                st.push(self.rb.local(self.rb.pat_wild(csp), None, Some(r), None, csp));
            }
            st.push(self.rb.tail(body));
            self.rb.block_expr(self.rb.block(st, sp), None)
        };
        let mut params = ThinVec::new();
        match &c.params {
            Some(ps) => {
                for (i, p) in ps.iter().enumerate() {
                    let psp = self.sp(p.span);
                    let ty = match &p.ty {
                        Some(t) => {
                            let t = self.ty(t, TyPos::Other);
                            match p.mode {
                                ParamMode::Inout => self.rb.ty_ref(true, t, psp),
                                ParamMode::Borrowing => self.rb.ty_ref(false, t, psp),
                                _ => t,
                            }
                        }
                        None => match expected_params.get(i).filter(|_| (boxed || annotate) && expected_params.len() == ps.len()) {
                            Some(t) => self.ty(t, TyPos::Other),
                            None => self.rb.ty_infer(psp),
                        },
                    };
                    let pat = match &p.name {
                        Some(n) => self.rb.pat_ident(&n.name, false, self.sp(n.span)),
                        None => self.rb.pat_wild(psp),
                    };
                    let mut param = self.rb.param(pat, ty, psp);
                    param.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_variables"], false, psp));
                    params.push(param);
                }
            }
            None => {
                if let Some(max) = dollar {
                    for i in 0..=max {
                        let ty = match expected_params.get(i as usize).filter(|_| boxed || annotate) {
                            Some(t) => self.ty(t, TyPos::Other),
                            None => self.rb.ty_infer(sp),
                        };
                        params.push(self.rb.param(self.rb.pat_ident(&format!("__dollar{i}"), false, sp), ty, sp));
                    }
                }
            }
        }
        // one tuple element received by several parameters: `|(a, b)|`
        if tuple_param && params.len() >= 2 {
            let pats: ThinVec<r::Pat> = params.iter().map(|p| (*p.pat).clone()).collect();
            let tp = self.rb.pat(r::PatKind::Tuple(pats), sp);
            let mut param = self.rb.param(tp, self.rb.ty_infer(sp), sp);
            param.attrs.push(self.rb.attr_list(self.sess, "allow", &["unused_variables"], false, sp));
            params = thin_vec![param];
        }
        let ret = c.ret.as_ref().map(|t| self.ty(t, TyPos::Other));
        let ret = match (ret, closure_throws) {
            (Some(t), true) => Some(self.result_ty(t, &c.effects, sp)),
            (r, _) => r,
        };
        let ret = ret.or_else(|| match expected.map(|t| &t.kind) {
            Some(TypeKind::Function { ret: r, effects, .. }) if boxed && !is_void(Some(r)) => {
                let t = self.ty(r, TyPos::Other);
                Some(if effects.throws.is_some() { self.result_ty(t, effects, sp) } else { t })
            }
            _ => None,
        });
        // a closure that outlives a value type's method captures a copy of `self`, as Swift
        // does: `let __self_copy = self.clone();` and `self` in the body is `(&__self_copy)`
        let mut body = body;
        let mut capture_pre = capture_pre;
        if (boxed || escapes) && !is_async && self_ref && !in_class && !self.sequence_self && self.value_self_type() {
            let mut v = SelfCopy { hits: 0 };
            rustc_ast::mut_visit::MutVisitor::visit_expr(&mut v, &mut body);
            if v.hits > 0 {
                let r = self.rb.addr_of(false, self.rb.deref(self.rb.expr_ident("self", sp), sp), sp);
                let cl = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r], sp);
                capture_pre.push(self.rb.local(self.rb.pat_ident(SELF_COPY, false, sp), None, Some(cl), None, sp));
            }
        }
        self.closure_shares_boxes = shares;
        let mut clo = self.rb.closure(params, ret, body, boxed || escapes || !c.captures.is_empty() || !capture_pre.is_empty(), sp);
        if (async_expected || inferred_async) && let r::ExprKind::Closure(cl) = &mut clo.kind {
            cl.coroutine_marker = Some(r::CoroutineMarker::new(r::CoroutineKind::Async, sp));
        }
        if capture_pre.is_empty() {
            return clo;
        }
        let mut st = capture_pre;
        st.push(self.rb.tail(clo));
        self.rb.block_expr(self.rb.block(st, sp), None)
    }

    // ───────────────────────────────────────────── if / switch

    pub fn conditions(&mut self, conds: &[Condition], sp: rustc_span::Span) -> PExpr {
        // (the casts inside a `case` pattern, as conditions after it)
        let expanded = self.expand_cast_conditions(conds);
        let conds = expanded.as_deref().unwrap_or(conds);
        let mut acc: Option<PExpr> = None;
        // names bound by earlier conditions of this chain (`if let p = …, let a = p.address`)
        let mut chain_bound: Vec<String> = vec![];
        for c in conds {
            let e = match c {
                Condition::Expr(e) => self.expr(e),
                Condition::OptionalBinding { is_let, pattern, ty, init, span } => {
                    let csp = self.sp(*span);
                    let bound_ty = self.optional_binding_type(pattern, ty.as_ref(), init.as_ref());
                    let cond_init = init.as_ref();
                    let init = match init {
                        // a part of an earlier binding is copied, as Swift's binding is a copy: moving it
                        // out would leave the earlier binding partly moved for the body (#212)
                        Some(i) if matches!(i.kind, ExprKind::Member(..) | ExprKind::Subscript(..))
                            && is_place_like(i)
                            && place_root(i).is_some_and(|r| chain_bound.contains(&r)) =>
                        {
                            let v = self.expr(i);
                            if self.implicit_copies && is_clone(&v) {
                                v
                            } else {
                                let vsp = v.span;
                                self.rb.method(v, "clone", vsp, ThinVec::new(), vsp)
                            }
                        }
                        Some(i) => self.expr(i),
                        None => match &pattern.kind {
                            // (copied when used later, as `if let p = p` is; a `[weak p]` capture
                            // reads to an owned value already)
                            PatternKind::Ident(id) if self.fns.last().is_some_and(|f| f.ref_captures.contains_key(&id.name)) => self.ident_expr(id, &[], self.sp(id.span)),
                            PatternKind::Ident(id) => self.expr(&Expr { kind: ExprKind::Ident(id.clone(), vec![]), span: id.span }),
                            _ => {
                                self.err(pattern.span, "shorthand `if let` needs a simple name");
                                self.rb.err_expr(csp)
                            }
                        },
                    };
                    // `if let x: Int = r.get("x")`: the annotation binds a generic callee's
                    // result type (`{ let v: Option<i64> = …; v }`)
                    let init = match (ty, cond_init) {
                        (Some(t), Some(Expr { kind: ExprKind::Call(..), .. })) => {
                            let ot = self.ty(&Type { kind: TypeKind::Optional(Box::new(t.clone())), span: t.span }, TyPos::Other);
                            let n = self.gensym("__b");
                            let l = self.rb.local(self.rb.pat_ident(&n, false, csp), Some(ot), Some(init), None, csp);
                            let tail = self.rb.tail(self.rb.expr_ident(&n, csp));
                            self.rb.block_expr(self.rb.block(thin_vec![l, tail], csp), None)
                        }
                        _ => init,
                    };
                    let inner = self.pat_irrefutable(pattern, !*is_let);
                    chain_bound.extend(bound_idents_mut(pattern, false).into_iter().map(|(id, _)| id.name.clone()));
                    self.unshadow(pattern);
                    self.bind_pattern(pattern, bound_ty.as_ref());
                    let p = self.rb.pat_some(inner, csp);
                    self.rb.let_expr(p, init, csp)
                }
                // `if case is Kid = x`: the dynamic test `x is Kid`
                Condition::Case { pattern: Pattern { kind: PatternKind::Is(t), .. }, init, span } => {
                    self.expr(&Expr { kind: ExprKind::Cast(Box::new(init.clone()), CastKind::Is, t.clone()), span: *span })
                }
                Condition::Case { pattern, init, span } => {
                    let csp = self.sp(*span);
                    let st = self.type_of(init);
                    let init = self.match_subject_for(init, &[pattern]);
                    let p = self.pat_refutable(pattern, None, st.as_ref());
                    let pg = self.take_pat_guard(csp);
                    let l = self.rb.let_expr(p, init, csp);
                    and_opt(self, Some(l), pg, csp).expect("let")
                }
            };
            acc = Some(match acc {
                None => e,
                Some(prev) => self.rb.binary(r::BinOpKind::And, sp, prev, e, sp),
            });
        }
        acc.unwrap_or_else(|| self.rb.bool_lit(true, sp))
    }

    /// Type bound by `if let x = e` / `guard let x: T = e`: `T`, or the payload of `e: T?`.
    pub fn optional_binding_type(&self, pattern: &Pattern, ty: Option<&Type>, init: Option<&Expr>) -> Option<Type> {
        if let Some(t) = ty {
            return Some(t.clone());
        }
        let t = match init {
            Some(e) => self.type_of(e)?,
            None => match &pattern.kind {
                // `type_of`, not `var_type`: a `[weak s]` capture is `S?` (#152)
                PatternKind::Ident(id) => self.type_of(&Expr { kind: ExprKind::Ident(id.clone(), vec![]), span: id.span })?,
                _ => return None,
            },
        };
        match self.norm_ty(&t).kind {
            TypeKind::Optional(i) => Some(*i),
            _ => None,
        }
    }

    /// `let x = ::rustyswift_rt::Unref::new(x).ts_unref();` for each binding: Swift pattern
    /// bindings are copies, Rust match ergonomics may bind `&T`.
    ///
    /// The rebinding is what the body reads, so rustc's unused-variable warning for a binding
    /// that nothing reads lands on it, at the binding's name (#202). Where the Swift binding is
    /// read outside the body instead (a `where` guard, a later condition: `rebind_elsewhere`,
    /// set by the caller), the rebinding carries `allow(unused_variables)`: it may go unused
    /// while the binding is used (#189). Without that context it is always allowed.
    pub fn rebind_stmts(&mut self, p: &Pattern, mutable: bool) -> Vec<r::Stmt> {
        let elsewhere = self.rebind_elsewhere.clone();
        bound_idents_mut(p, mutable)
            .into_iter()
            .map(|(id, m)| {
                let sp = self.sp(id.span);
                let n = &id.name;
                let v = self.rb.expr_ident(n, sp);
                let w = self.rb.call_global(&["rustyswift_rt", "Unref", "new"], thin_vec![v], sp);
                let mut u = self.rb.method(w, "ts_unref", sp, ThinVec::new(), sp);
                // a binding of a match made through a reference is still a copy (`match_subject_for`)
                if self.owned_binds.contains(&id.span.lo) {
                    let w = self.rb.call_global(&["rustyswift_rt", "Owned", "new"], thin_vec![u], sp);
                    u = self.rb.method(w, "ts_owned", sp, ThinVec::new(), sp);
                }
                let st = self.rb.local(self.rb.pat_ident(n, m, sp), None, Some(u), None, sp);
                let used_elsewhere = elsewhere.as_deref().is_none_or(|d| dump_mentions(d, n));
                self.allow_unused(st, used_elsewhere, sp)
            })
            .collect()
    }

    /// The rebinding of a pattern binding inside the code that uses it: `parts` are the other
    /// places of the construct where the Swift binding may be read (#202).
    pub fn rebind_in<T: std::fmt::Debug + ?Sized>(&mut self, p: &Pattern, mutable: bool, parts: &T) -> Vec<r::Stmt> {
        let saved = self.rebind_elsewhere.replace(format!("{parts:?}"));
        let out = self.rebind_stmts(p, mutable);
        self.rebind_elsewhere = saved;
        out
    }

    /// A compiler-made rebinding (`let x = Unref::new(x).ts_unref();`) of a `var` binding never
    /// mutated is not reported (`unused_mut`); with `unused`, neither is one never read (#189).
    fn allow_unused(&self, mut st: r::Stmt, unused: bool, sp: rustc_span::Span) -> r::Stmt {
        if let r::StmtKind::Let(l) = &mut st.kind {
            let lints: &[&str] = if unused { &["unused_variables", "unused_mut"] } else { &["unused_mut"] };
            l.attrs.push(self.rb.attr_list(self.sess, "allow", lints, false, sp));
        }
        st
    }

    /// Bound names shadow `inout`/`borrowing` parameters and implicit-`self` members.
    pub fn unshadow(&mut self, p: &Pattern) {
        for n in bound_names(p) {
            if let Some(f) = self.fns.last_mut() {
                f.deref_names.remove(&n);
                // `guard let s` after `[weak s]`: `s` is now the strong local (#152)
                f.ref_captures.remove(&n);
                f.locals.insert(n);
            }
        }
    }

    /// `where` guard with the pattern's bindings rebound as copies: `{ let r = …; cond }`
    ///
    /// A guard may not move its bindings (#128), so each is rebound from a borrow:
    /// `let w = Unref::new(Unref::new(&w).ts_unref()).ts_unref().clone();`: the inner part is the
    /// value of a `Copy` binding (bound by value or by reference) and a `&T` otherwise, and
    /// `.clone()` makes the copy Swift's binding is.
    pub fn guard_expr(&mut self, p: &Pattern, w: &Expr) -> PExpr {
        let sp = self.sp(p.span);
        let mut stmts: ThinVec<r::Stmt> = bound_names_mut(p, false)
            .into_iter()
            .map(|(n, _)| {
                let v = self.rb.expr_ident(&n, sp);
                let mut u = self.rb.addr_of(false, v, sp);
                for _ in 0..2 {
                    let w = self.rb.call_global(&["rustyswift_rt", "Unref", "new"], thin_vec![u], sp);
                    u = self.rb.method(w, "ts_unref", sp, ThinVec::new(), sp);
                }
                let u = self.rb.method(u, "clone", sp, ThinVec::new(), sp);
                let st = self.rb.local(self.rb.pat_ident(&n, false, sp), None, Some(u), None, sp);
                self.allow_unused(st, true, sp)
            })
            .collect();
        let c = self.expr(w);
        if stmts.is_empty() {
            return c;
        }
        let csp = c.span;
        stmts.push(self.rb.tail(c));
        self.rb.block_expr(self.rb.block(stmts, csp), None)
    }

    pub fn if_expr(&mut self, i: &IfExpr, as_value: bool, expected: Option<&Type>, sp: rustc_span::Span) -> PExpr {
        let label = self.pending_label.take();
        let scope = self.scope_save();
        let cond = self.conditions(&i.conds, sp);
        let mut then = self.branch_block(&i.then_block, as_value, expected);
        self.scope_restore(scope);
        let mut pre: ThinVec<r::Stmt> = ThinVec::new();
        let body_dump = format!("{:?}", i.then_block);
        for (ci, c) in i.conds.iter().enumerate() {
            // a binding read by a later condition (`if let a = f(), a > 0`) counts as used
            let others: Vec<&Condition> = i.conds.iter().enumerate().filter(|(j, _)| *j != ci).map(|(_, c)| c).collect();
            // a binding a later condition reads (and may move: `let t = parse(tokens)`) and the
            // body does not is not rebound in the body
            let later = format!("{:?}", &i.conds[ci + 1..]);
            let keep = |st: &r::Stmt| match &st.kind {
                r::StmtKind::Let(l) if let r::PatKind::Ident(_, id, _) = &l.pat.kind => {
                    let n = id.name.as_str();
                    !dump_mentions(&later, n) || dump_mentions(&body_dump, n)
                }
                _ => true,
            };
            match c {
                Condition::OptionalBinding { is_let, pattern, .. } => pre.extend(self.rebind_in(pattern, !*is_let, &others).into_iter().filter(keep)),
                Condition::Case { pattern, .. } => pre.extend(self.rebind_in(pattern, false, &others).into_iter().filter(keep)),
                Condition::Expr(_) => {}
            }
        }
        if !pre.is_empty() {
            pre.append(&mut then.stmts);
            then.stmts = pre;
        }
        let els = i.else_branch.as_ref().map(|b| match b {
            ElseBranch::If(e) => match &e.kind {
                ExprKind::If(ie) => {
                    let esp = self.sp(e.span);
                    self.if_expr(ie, as_value, expected, esp)
                }
                _ => self.expr(e),
            },
            ElseBranch::Block(b) => {
                let blk = self.branch_block(b, as_value, expected);
                self.rb.block_expr(blk, None)
            }
        });
        let e = self.rb.if_(cond, then, els, sp);
        match label {
            Some(l) => self.labeled_block(e, &l, sp),
            None => e,
        }
    }

    /// A branch body; as a value, a single expression statement is the result.
    pub fn branch_block(&mut self, b: &Block, as_value: bool, expected: Option<&Type>) -> Box<r::Block> {
        let sp = self.sp(b.span);
        let scope = self.scope_save();
        let mut stmts = ThinVec::new();
        if as_value
            && b.stmts.len() == 1
            && let StmtKind::Expr(e) = &b.stmts[0].kind
        {
            let v = self.expr_expect(e, expected);
            stmts.push(self.rb.tail(v));
        } else {
            self.stmts_into(&b.stmts, &mut stmts);
        }
        self.scope_restore(scope);
        self.rb.block(stmts, sp)
    }

    fn labeled_block(&mut self, e: PExpr, swift_label: &str, sp: rustc_span::Span) -> PExpr {
        let b = self.rb.block(thin_vec![self.rb.tail(e)], sp);
        self.rb.block_expr(b, Some(swift_label))
    }

    /// `switch` → `'swN: { match subject { … } }`
    pub fn switch(&mut self, s: &SwitchExpr, as_value: bool, expected: Option<&Type>, label: Option<String>, sp: rustc_span::Span) -> PExpr {
        if let Some(s2) = self.nested_cast_cases(s) {
            return self.switch(&s2, as_value, expected, label, sp);
        }
        if let Some(s2) = self.optional_subject_cases(s) {
            return self.switch(&s2, as_value, expected, label, sp);
        }
        // `switch shapes[2] { case let c as Circle: … }`: the subject, evaluated once, is a
        // local the cast chain can name
        if let Some(s2) = self.cast_switch_subject(s) {
            let (tmp, init, s2) = s2;
            let ty = self.type_of(&s.subject);
            let init = self.expr(&init);
            let scope = self.scope_save();
            self.bind_var(&tmp, ty);
            self.fcx().locals.insert(tmp.clone());
            let inner = self.switch(&s2, as_value, expected, label, sp);
            self.scope_restore(scope);
            let local = self.rb.local(self.rb.pat_ident(&tmp, false, sp), None, Some(init), None, sp);
            let blk = self.rb.block(thin_vec![local, self.rb.tail(inner)], sp);
            return self.rb.block_expr(blk, None);
        }
        let label = label.or_else(|| self.pending_label.take());
        let rust_label = label.clone().unwrap_or_else(|| self.gensym("sw").trim_start_matches('_').to_string());
        // `case let b as Box:` / `case is Group:` on a class value: an `if let … as?` chain
        if let Some(chain) = self.cast_switch_chain(s) {
            // (reported there)
            let Ok(chain) = chain else { return self.rb.err_expr(sp) };
            self.fcx().breakables.push(Breakable { swift_label: label, rust_label: rust_label.clone(), kind: BreakKind::Switch });
            let e = self.if_expr(&chain, as_value, expected, sp);
            self.fcx().breakables.pop();
            let blk = self.rb.block(thin_vec![self.rb.tail(e)], sp);
            return self.rb.block_expr(blk, Some(&rust_label));
        }
        let subject_ty = self.type_of(&s.subject);
        let subject_ty = subject_ty.as_ref();
        // `switch error { case MyError.notFound(let k): … default: … }` over an `Error` value:
        // the cases are catch clauses, `do { throw error } catch MyError.notFound(let k) { … }`
        let leaves = |c: &SwitchCase| matches!(c.body.last().map(|st| &st.kind), Some(StmtKind::Return(_) | StmtKind::Throw(_)));
        if (!as_value || s.cases.iter().all(leaves))
            && subject_ty.is_some_and(|t| self.is_error_existential(t))
            && s.cases.iter().flat_map(|c| &c.items).any(|i| self.pattern_error_type(&i.pattern).is_some())
            && !s.cases.iter().any(|c| c.body.iter().any(|st| matches!(st.kind, StmtKind::Break(_) | StmtKind::Fallthrough)))
        {
            // (a copy of a stored error: the switch only reads it)
            let subject = if matches!(s.subject.kind, ExprKind::Ident(..) | ExprKind::Member(..) | ExprKind::SelfValue) {
                Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(s.subject.clone())), span: s.subject.span }
            } else {
                s.subject.clone()
            };
            let throw = Stmt { kind: StmtKind::Throw(subject), span: s.subject.span };
            let body = Block { stmts: vec![throw], span: s.subject.span };
            let mut catches = vec![];
            for c in &s.cases {
                let block = Block { stmts: c.body.clone(), span: c.span };
                if c.items.is_empty() {
                    catches.push(CatchClause { patterns: vec![], where_clause: None, body: block, span: c.span });
                    continue;
                }
                for i in &c.items {
                    catches.push(CatchClause { patterns: vec![i.pattern.clone()], where_clause: i.where_clause.clone(), body: block.clone(), span: c.span });
                }
            }
            self.pending_label = label;
            return self.do_catch(&body, &catches, sp);
        }
        let pats: Vec<&Pattern> = s.cases.iter().flat_map(|c| c.items.iter().map(|i| &i.pattern)).collect();
        let subject = self.match_subject_for(&s.subject, &pats);
        self.fcx().breakables.push(Breakable { swift_label: label, rust_label: rust_label.clone(), kind: BreakKind::Switch });
        let mut arms = ThinVec::new();
        for (ci, c) in s.cases.iter().enumerate() {
            let csp = self.sp(c.span);
            // `fallthrough` as the last statement: this case's body, then the next case's
            // (whose patterns cannot bind names), repeated while the next one falls through too
            let mut case_body: Vec<Stmt> = c.body.clone();
            let mut next = ci + 1;
            while let Some(Stmt { kind: StmtKind::Fallthrough, span }) = case_body.last().cloned() {
                case_body.pop();
                match s.cases.get(next) {
                    Some(n) => {
                        if n.items.iter().any(|i| !super::expr::bound_names(&i.pattern).is_empty()) {
                            self.err(span, "`fallthrough` cannot transfer control to a case that binds names");
                        }
                        case_body.extend(n.body.iter().cloned());
                        next += 1;
                    }
                    None => self.err(span, "`fallthrough` cannot transfer control out of the last `switch` case"),
                }
            }
            let c_body = &case_body;
            // a binding read only by the case's `where` guard counts as used
            let wheres: Vec<&Option<Expr>> = c.items.iter().map(|i| &i.where_clause).collect();
            let body = |this: &mut Self, rebind: &Pattern, scope: super::tyenv::ScopeSave| -> PExpr {
                let mut stmts: ThinVec<r::Stmt> = this.rebind_in(rebind, false, &wheres).into_iter().collect();
                let only_break = c_body.len() == 1 && matches!(c_body[0].kind, StmtKind::Break(None));
                if as_value
                    && c_body.len() == 1
                    && let StmtKind::Expr(e) = &c_body[0].kind
                {
                    let v = this.expr_expect(e, expected);
                    stmts.push(this.rb.tail(v));
                } else if !only_break {
                    this.stmts_into(c_body, &mut stmts);
                }
                this.scope_restore(scope);
                let b = this.rb.block(stmts, csp);
                this.rb.block_expr(b, None)
            };
            let wild = Pattern { kind: PatternKind::Wildcard, span: c.span };
            let scope = self.scope_save();
            if c.items.is_empty() {
                let b = body(self, &wild, scope);
                arms.push(self.rb.arm(self.rb.pat_wild(csp), None, b, csp));
                continue;
            }
            // a guard per alternative (`where`, text literal patterns) needs an arm per alternative
            let any_guard = c.items.iter().any(|i| i.where_clause.is_some() || has_text_literal(&i.pattern));
            if !any_guard || c.items.len() == 1 {
                let pats: ThinVec<r::Pat> = c.items.iter().map(|i| *self.pat_refutable(&i.pattern, None, subject_ty)).collect();
                let pat = if pats.len() == 1 { Box::new(pats.into_iter().next().expect("one")) } else { self.rb.pat(r::PatKind::Or(pats), csp) };
                let pg = self.take_pat_guard(csp);
                let guard = c.items[0].where_clause.as_ref().map(|w| self.guard_expr(&c.items[0].pattern, w));
                let guard = and_opt(self, pg, guard, csp);
                let b = body(self, &c.items[0].pattern, scope);
                arms.push(self.rb.arm(pat, guard, b, csp));
            } else {
                for it in &c.items {
                    let scope = self.scope_save();
                    let pat = self.pat_refutable(&it.pattern, None, subject_ty);
                    let pg = self.take_pat_guard(csp);
                    let guard = it.where_clause.as_ref().map(|w| self.guard_expr(&it.pattern, w));
                    let guard = and_opt(self, pg, guard, csp);
                    let b = body(self, &it.pattern, scope);
                    arms.push(self.rb.arm(pat, guard, b, csp));
                }
            }
        }
        // a stream's enums are not frozen (`#[non_exhaustive]` in the runtime): a switch that
        // covers their cases without `@unknown default` gets an arm for the unknown ones
        if !s.cases.iter().any(|c| c.items.is_empty())
            && self.expect_enum(subject_ty, "").is_some_and(|e| e.starts_with('$'))
        {
            let trap = self.rb.call_global(&["std", "process", "abort"], ThinVec::new(), sp);
            arms.push(self.rb.arm(self.rb.pat_wild(sp), None, trap, sp));
        }
        self.fcx().breakables.pop();
        let m = self.rb.match_(subject, arms, sp);
        let blk = self.rb.block(thin_vec![self.rb.tail(m)], sp);
        self.rb.block_expr(blk, Some(&rust_label))
    }
}

/// The members of `::rustyswift_rt::SequenceView` itself, which a generic sequence reaches by
/// path; its algorithms (`ts_map`, `contains__where`, …) are the receiver kind's (#470).
const SEQUENCE_VIEW_MEMBERS: &[&str] = &["ts_elems", "ts_to_array", "lazy", "joined", "joined__separator"];

impl Lcx<'_> {
    /// The type of `e`, optional when `e` is an optional chain (`stock?.item.sku`: `String?`).
    pub fn chained_type(&self, e: &Expr) -> Option<Type> {
        let t = self.type_of(e)?;
        let mut cur = e;
        let chained = loop {
            match &cur.kind {
                ExprKind::OptionalChain(_) => break true,
                ExprKind::Member(b, _) | ExprKind::Subscript(b, _) => cur = b,
                ExprKind::Call(c, _) => cur = c,
                _ => break false,
            }
        };
        if chained && !std::ptr::eq(cur, e) && !matches!(self.norm_cow(&t).kind, TypeKind::Optional(_)) {
            return Some(Type { span: t.span, kind: TypeKind::Optional(Box::new(t)) });
        }
        Some(t)
    }

    /// Cases with a cast inside a payload (`case .failure(let e as NetError):`,
    /// `case .done(is Timeout):`) as a binding, a `where … is T` and a rebinding in the body:
    /// `case .failure(let __cast1) where __cast1 is NetError: let e = __cast1 as! NetError`.
    /// `None` when no case has one. A case that also has a `where` is reported.
    /// `switch c { case "n": … case nil: … }` with `c: Character?`: a literal, range or enum
    /// case pattern of the wrapped type matches `.some` of it (`case "n"?`), as in Swift.
    fn optional_subject_cases(&self, s: &SwitchExpr) -> Option<SwitchExpr> {
        let t = self.norm_ty(&self.type_of(&s.subject)?);
        let TypeKind::Optional(inner) = &t.kind else { return None };
        if matches!(self.norm_cow(inner).kind, TypeKind::Optional(_)) {
            return None;
        }
        let wraps = |p: &Pattern| match &p.kind {
            // (a name whose value is optional already compares as an optional: `case expected:`)
            PatternKind::Literal(e) => !matches!(e.kind, ExprKind::Nil) && !matches!(self.type_of(e).map(|t| self.norm_ty(&t).kind), Some(TypeKind::Optional(_))),
            PatternKind::Range { .. } => true,
            PatternKind::EnumCase { ty: None, case, .. } => !matches!(case.name.as_str(), "none" | "some"),
            _ => false,
        };
        if !s.cases.iter().flat_map(|c| &c.items).any(|i| wraps(&i.pattern)) {
            return None;
        }
        let mut s2 = s.clone();
        for c in &mut s2.cases {
            for i in &mut c.items {
                if wraps(&i.pattern) {
                    let sp = i.pattern.span;
                    i.pattern = Pattern { kind: PatternKind::OptionalSome(Box::new(i.pattern.clone())), span: sp };
                }
            }
        }
        Some(s2)
    }

    fn nested_cast_cases(&mut self, s: &SwitchExpr) -> Option<SwitchExpr> {
        use super::dyn_cast::has_nested_cast as has_nested;
        if !s.cases.iter().flat_map(|c| &c.items).any(|i| has_nested(&i.pattern, true)) {
            return None;
        }
        // (pattern, conditions, rebindings)
        fn rewrite(cx: &mut Lcx<'_>, p: &Pattern, top: bool, conds: &mut Vec<Expr>, pre: &mut Vec<Stmt>) -> Pattern {
            let mk = |kind| Pattern { kind, span: p.span };
            let ident = |n: &str| Expr { kind: ExprKind::Ident(Ident { name: n.to_string(), span: p.span }, vec![]), span: p.span };
            match &p.kind {
                PatternKind::Cast(inner, t) if !top => {
                    let n = cx.gensym("cast");
                    conds.push(Expr { kind: ExprKind::Cast(Box::new(ident(&n)), CastKind::Is, t.clone()), span: p.span });
                    let (name_pat, is_let) = match &inner.kind {
                        PatternKind::Binding { is_let, inner } => ((**inner).clone(), *is_let),
                        _ => ((**inner).clone(), true),
                    };
                    if !matches!(name_pat.kind, PatternKind::Wildcard) {
                        let v = Expr { kind: ExprKind::Cast(Box::new(ident(&n)), CastKind::AsForce, t.clone()), span: p.span };
                        pre.push(Stmt { kind: StmtKind::Item(Box::new(Item { kind: ItemKind::Var(VarDecl { is_let, pattern: name_pat, ty: None, init: Some(v), getter: None, setter: None, will_set: None, did_set: None, settable: false }), mods: Default::default(), vis: Visibility::Internal, attrs: vec![], span: p.span })), span: p.span });
                    }
                    mk(PatternKind::Binding { is_let: true, inner: Box::new(mk(PatternKind::Ident(Ident { name: n, span: p.span }))) })
                }
                PatternKind::Is(t) if !top => {
                    let n = cx.gensym("cast");
                    conds.push(Expr { kind: ExprKind::Cast(Box::new(ident(&n)), CastKind::Is, t.clone()), span: p.span });
                    mk(PatternKind::Binding { is_let: true, inner: Box::new(mk(PatternKind::Ident(Ident { name: n, span: p.span }))) })
                }
                PatternKind::Binding { is_let, inner } => mk(PatternKind::Binding { is_let: *is_let, inner: Box::new(rewrite(cx, inner, top, conds, pre)) }),
                PatternKind::OptionalSome(inner) => mk(PatternKind::OptionalSome(Box::new(rewrite(cx, inner, false, conds, pre)))),
                PatternKind::Typed(inner, t) => mk(PatternKind::Typed(Box::new(rewrite(cx, inner, top, conds, pre)), t.clone())),
                PatternKind::Tuple(ps) => mk(PatternKind::Tuple(ps.iter().map(|q| rewrite(cx, q, false, conds, pre)).collect())),
                PatternKind::EnumCase { ty, case, payload: Some(ps) } => {
                    mk(PatternKind::EnumCase { ty: ty.clone(), case: case.clone(), payload: Some(ps.iter().map(|a| PatternArg { label: a.label.clone(), pattern: rewrite(cx, &a.pattern, false, conds, pre) }).collect()) })
                }
                _ => p.clone(),
            }
        }
        let mut out = s.clone();
        let mut cases = vec![];
        for c in &s.cases {
            // one case per item: each binds its own names
            if c.items.is_empty() || !c.items.iter().any(|i| has_nested(&i.pattern, true)) {
                cases.push(c.clone());
                continue;
            }
            for it in &c.items {
                let (mut conds, mut pre) = (vec![], vec![]);
                let pattern = rewrite(self, &it.pattern, true, &mut conds, &mut pre);
                // (a `where` clause runs after the casts' tests; one that reads a name an `as`
                // binds is a closure that binds them first: `{ let s = __cast as! String;
                // return s.count > 3 }()`)
                let mut where_clause = it.where_clause.clone();
                if let Some(wc) = &where_clause
                    && !pre.is_empty()
                {
                    let wsp = wc.span;
                    let mut stmts = pre.clone();
                    stmts.push(Stmt { kind: StmtKind::Return(Some(wc.clone())), span: wsp });
                    let clo = Closure {
                        captures: vec![],
                        params: Some(vec![]),
                        effects: Effects::default(),
                        ret: Some(crate::index::named_type("Bool")),
                        body: Block { stmts, span: wsp },
                        key_path: None,
                        global_actor: None,
                        sendable: false,
                    };
                    let callee = Expr { kind: ExprKind::Closure(Box::new(clo)), span: wsp };
                    where_clause = Some(Expr { kind: ExprKind::Call(Box::new(callee), vec![]), span: wsp });
                }
                let mut w: Option<Expr> = None;
                for cnd in conds.into_iter().chain(where_clause) {
                    w = Some(match w {
                        None => cnd,
                        Some(a) => Expr { span: a.span, kind: ExprKind::Binary(BinOp::And, Box::new(a), Box::new(cnd)) },
                    });
                }
                pre.extend(c.body.iter().cloned());
                cases.push(SwitchCase { items: vec![CaseItem { pattern, where_clause: w }], body: pre, span: c.span });
            }
        }
        out.cases = cases;
        Some(out)
    }

    /// A `switch` with type-cast cases over a subject that is not a plain name or member path:
    /// the name of a local for it, the subject, and the `switch` over that local.
    fn cast_switch_subject(&mut self, s: &SwitchExpr) -> Option<(String, Expr, SwitchExpr)> {
        let cast = |p: &Pattern| match &p.kind {
            PatternKind::Is(_) | PatternKind::Cast(..) => true,
            PatternKind::Binding { inner, .. } => matches!(inner.kind, PatternKind::Cast(..)),
            _ => false,
        };
        if !s.cases.iter().flat_map(|c| &c.items).any(|i| cast(&i.pattern)) {
            return None;
        }
        let mut e = &s.subject;
        loop {
            match &e.kind {
                ExprKind::Ident(..) | ExprKind::SelfValue => return None,
                ExprKind::Member(b, _) | ExprKind::Paren(b) => e = b,
                _ => break,
            }
        }
        let tmp = self.gensym("subject");
        let span = s.subject.span;
        let mut s2 = s.clone();
        s2.subject = Expr { kind: ExprKind::Ident(rustyswift_syntax::ast::Ident { name: tmp.clone(), span }, vec![]), span };
        Some((tmp, s.subject.clone(), s2))
    }

    /// A `switch` whose cases are type-cast patterns (`case let b as Box`, `case is Group`,
    /// `default`), as an `if let b = x as? Box {…} else if x is Group {…} else {…}` chain.
    /// `None` when no case casts. A cast case mixed with other patterns is an error here
    /// (`Some(Err(()))`); a subject that is not a plain name or member path was made a local
    /// first (`cast_switch_subject`).
    fn cast_switch_chain(&mut self, s: &SwitchExpr) -> Option<Result<IfExpr, ()>> {
        fn is_cast(p: &Pattern) -> bool {
            match &p.kind {
                PatternKind::Is(_) | PatternKind::Cast(..) => true,
                PatternKind::Binding { inner, .. } => matches!(inner.kind, PatternKind::Cast(..)),
                _ => false,
            }
        }
        let items = || s.cases.iter().flat_map(|c| c.items.iter());
        if !items().any(|i| is_cast(&i.pattern)) {
            return None;
        }
        let simple = |mut e: &Expr| loop {
            match &e.kind {
                ExprKind::Ident(..) | ExprKind::SelfValue => return true,
                ExprKind::Member(b, _) | ExprKind::Paren(b) => e = b,
                _ => return false,
            }
        };
        if !simple(&s.subject) {
            self.err(s.subject.span, "a `switch` with `as` or `is` patterns needs a named value; bind it with `let` first");
            return Some(Err(()));
        }
        if let Some(i) = items().find(|i| !is_cast(&i.pattern) && !matches!(i.pattern.kind, PatternKind::Wildcard)) {
            self.err(i.pattern.span, "`as` and `is` patterns cannot be mixed with other patterns in one `switch`");
            return Some(Err(()));
        }
        let subject = &s.subject;
        let cast = |kind: CastKind, t: &Type, span| Expr { kind: ExprKind::Cast(Box::new(subject.clone()), kind, t.clone()), span };
        let mut arms: Vec<(Vec<Condition>, Block)> = vec![];
        let mut default: Option<Block> = None;
        for c in &s.cases {
            let mut stmts = c.body.clone();
            if stmts.len() == 1 && matches!(stmts[0].kind, StmtKind::Break(None)) {
                stmts.clear();
            }
            let body = Block { stmts, span: c.span };
            let wild = c.items.is_empty() || c.items.iter().any(|i| matches!(i.pattern.kind, PatternKind::Wildcard) && i.where_clause.is_none());
            if wild {
                default = Some(body);
                break;
            }
            let mut conds = vec![];
            if c.items.len() == 1 {
                let it = &c.items[0];
                let p = &it.pattern;
                match &p.kind {
                    PatternKind::Is(t) => conds.push(Condition::Expr(cast(CastKind::Is, t, p.span))),
                    PatternKind::Cast(..) | PatternKind::Binding { .. } => {
                        // `let x as T` parses as Cast(Binding(x), T); `let (x as T)` as Binding(Cast(x, T))
                        let (is_let, name, t) = match &p.kind {
                            PatternKind::Cast(inner, t) => match &inner.kind {
                                PatternKind::Binding { is_let, inner } => (*is_let, (**inner).clone(), t.clone()),
                                _ => (true, (**inner).clone(), t.clone()),
                            },
                            PatternKind::Binding { is_let, inner } => match &inner.kind {
                                PatternKind::Cast(n, t) => (*is_let, (**n).clone(), t.clone()),
                                _ => unreachable!(),
                            },
                            _ => unreachable!(),
                        };
                        if matches!(name.kind, PatternKind::Wildcard) {
                            conds.push(Condition::Expr(cast(CastKind::Is, &t, p.span)));
                        } else {
                            let init = cast(CastKind::AsOptional, &t, p.span);
                            conds.push(Condition::OptionalBinding { is_let, pattern: name, ty: None, init: Some(init), span: p.span });
                        }
                    }
                    _ => unreachable!(),
                }
                if let Some(w) = &it.where_clause {
                    conds.push(Condition::Expr(w.clone()));
                }
            } else {
                // `case is A, is B:` (alternatives cannot bind names)
                let mut any: Option<Expr> = None;
                for it in &c.items {
                    let t = match &it.pattern.kind {
                        PatternKind::Is(t) => t,
                        PatternKind::Cast(inner, t) if matches!(inner.kind, PatternKind::Wildcard) => t,
                        _ => {
                            self.err(it.pattern.span, "a `case` with several `as` patterns cannot bind names; use `is`");
                            return Some(Err(()));
                        }
                    };
                    let mut e = cast(CastKind::Is, t, it.pattern.span);
                    if let Some(w) = &it.where_clause {
                        e = Expr { kind: ExprKind::Binary(BinOp::And, Box::new(e), Box::new(w.clone())), span: it.pattern.span };
                    }
                    any = Some(match any {
                        None => e,
                        Some(a) => Expr { kind: ExprKind::Binary(BinOp::Or, Box::new(a), Box::new(e)), span: c.span },
                    });
                }
                conds.push(Condition::Expr(any.expect("a case has items")));
            }
            arms.push((conds, body));
        }
        let mut else_branch = default.map(ElseBranch::Block);
        let mut chain = None;
        for (conds, body) in arms.into_iter().rev() {
            let span = body.span;
            let i = IfExpr { conds, then_block: body, else_branch: else_branch.take() };
            else_branch = Some(ElseBranch::If(Box::new(Expr { kind: ExprKind::If(Box::new(i.clone())), span })));
            chain = Some(i);
        }
        chain.map(Ok)
    }
}

/// Swift's mutating methods of the standard collections (and `Bool`/numbers).
/// The names a place expression is rooted at (`self.heap[i]` → `self`, `heap`); `self` is
/// always included, since a bare field name inside a method reads through it.
fn place_roots(e: &Expr) -> Vec<String> {
    let mut out = vec!["self".to_string()];
    let mut cur = e;
    loop {
        match &cur.kind {
            ExprKind::Member(b, n) => {
                out.push(n.name.clone());
                cur = b;
            }
            ExprKind::Subscript(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::Paren(b) | ExprKind::OptionalChain(b) => cur = b,
            ExprKind::Ident(id, _) => {
                out.push(id.name.clone());
                return out;
            }
            _ => return out,
        }
    }
}

/// Does `e` read one of `names` (an identifier, a member name, or `self`)? Conservative:
/// `if`/`switch` expressions count as reading.
/// A literal (or a negated simple operand): an index that cannot read the collection.
fn reads_nothing(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Str(parts) => parts.iter().all(|p| matches!(p, StrPart::Lit(_))),
        ExprKind::Char(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Nil | ExprKind::Dollar(..) => true,
        ExprKind::Unary(_, i) | ExprKind::Paren(i) => is_simple_index(i) || reads_nothing(i),
        _ => false,
    }
}

fn mk_expr(kind: ExprKind, span: rustyswift_syntax::Span) -> Expr {
    Expr { kind, span }
}

/// Is there a subscript with a computed index (`xs[xs.count - 1]`) on the spine of the member
/// access `e`?
fn inner_subscript_index(e: &Expr) -> bool {
    let mut cur = e;
    loop {
        match &cur.kind {
            ExprKind::Member(b, _) | ExprKind::Paren(b) => cur = b,
            ExprKind::Subscript(b, args) => {
                // (a `default:` argument or a literal key reads nothing)
                if args.iter().any(|a| a.label.is_none() && !is_simple_index(&a.value) && !reads_nothing(&a.value)) {
                    return true;
                }
                cur = b;
            }
            _ => return false,
        }
    }
}

/// `Point(…)`, `String(…)`: a capitalized callee names a type (a construction, not a method call).
fn is_type_name_like(c: &Expr) -> bool {
    matches!(&c.kind, ExprKind::Ident(id, _) if id.name.starts_with(|ch: char| ch.is_ascii_uppercase()))
}

fn expr_mentions(e: &Expr, names: &[String]) -> bool {
    let m = |x: &Expr| expr_mentions(x, names);
    let has = |n: &str| names.iter().any(|x| x == n);
    match &e.kind {
        ExprKind::Ident(id, _) => has(&id.name),
        ExprKind::SelfValue => has("self"),
        ExprKind::Member(b, n) => has(&n.name) || m(b),
        // `memory[0] = pop()`: a call of a bare name may be a method of `self` (#147)
        ExprKind::Call(c, _) if has("self") && matches!(&c.kind, ExprKind::Ident(id, _) if !has(&id.name)) && !is_type_name_like(c) => true,
        ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => m(c) || args.iter().any(|a| m(&a.value)),
        ExprKind::ForceUnwrap(x) | ExprKind::OptionalChain(x) | ExprKind::Unary(_, x) | ExprKind::Cast(x, _, _)
        | ExprKind::InOut(x) | ExprKind::Try(_, x) | ExprKind::Await(x) | ExprKind::Ownership(_, x) | ExprKind::Paren(x) => m(x),
        ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => m(a) || m(b),
        ExprKind::Ternary(a, b, c) => m(a) || m(b) || m(c),
        ExprKind::Tuple(args) => args.iter().any(|a| m(&a.value)),
        ExprKind::Array(es) => es.iter().any(m),
        ExprKind::Dictionary(ps) => ps.iter().any(|(k, v)| m(k) || m(v)),
        ExprKind::Str(parts) => parts.iter().any(|p| matches!(p, StrPart::Interp(x) if m(x))),
        ExprKind::Range(a, b, _) => a.as_deref().is_some_and(m) || b.as_deref().is_some_and(m),
        ExprKind::If(_) | ExprKind::Switch(_) => true,
        _ => false,
    }
}

pub const MUTATING_BUILTINS: &[&str] = &[
    "append", "insert", "remove", "removeAll", "removeFirst", "removeLast", "popLast", "popFirst", "sort", "reverse",
    "shuffle", "swapAt", "formUnion", "formIntersection", "formSymmetricDifference", "subtract", "removeValue",
    "updateValue", "merge", "reserveCapacity", "toggle", "negate", "removeSubrange", "replaceSubrange",
];

/// Is `e` a place reached through a subscript (`a[i]`, `a[i].field`, `(a[i])`)?
/// The label of a standard-library method's closure parameter, for a trailing closure after
/// arguments with `labels` (`sorted { }` → `by`, `merge(d) { }` → `uniquingKeysWith`).
fn trailing_closure_label(base: &str, labels: &[Option<String>]) -> Option<&'static str> {
    let l: Vec<Option<&str>> = labels.iter().map(|l| l.as_deref()).collect();
    Some(match (base, l.as_slice()) {
        ("sorted" | "sort" | "max" | "min" | "partition", []) => "by",
        ("first" | "last" | "firstIndex" | "lastIndex" | "contains" | "removeAll" | "count", []) => "where",
        ("prefix" | "drop" | "trimmingPrefix" | "trimPrefix", []) => "while",
        ("split", []) => "whereSeparator",
        ("elementsEqual" | "lexicographicallyPrecedes", [None]) | ("starts", [Some("with")]) => "by",
        ("merge" | "merging", [None]) => "uniquingKeysWith",
        ("init", [None]) => "uniquingKeysWith",
        ("init", [Some("grouping")]) => "by",
        _ => return None,
    })
}

/// A type written in expression position (`Int`, `[Int]`, `[String: Int]`, `Point`) as a type.
pub fn type_of_type_expr(e: &Expr) -> Option<Type> {
    let kind = match &e.kind {
        ExprKind::Ident(id, gargs) if id.name.starts_with(|c: char| c.is_uppercase()) => {
            TypeKind::Path(vec![PathSegment { name: id.clone(), generic_args: gargs.clone() }])
        }
        ExprKind::Array(es) if es.len() == 1 => TypeKind::Array(Box::new(type_of_type_expr(&es[0])?)),
        ExprKind::Dictionary(ps) if ps.len() == 1 => TypeKind::Dictionary(Box::new(type_of_type_expr(&ps[0].0)?), Box::new(type_of_type_expr(&ps[0].1)?)),
        // `[Int?](repeating: nil, count: n)`: the element `Int?` parses as `Int` chained with `?`
        ExprKind::OptionalChain(inner) => TypeKind::Optional(Box::new(type_of_type_expr(inner)?)),
        _ => return None,
    };
    Some(Type { kind, span: e.span })
}

/// Does the member chain `e` go through `opt!` of a stored optional (`best!.items`)?
pub fn through_unwrap(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::ForceUnwrap(b) => is_place_like(b),
        ExprKind::Member(b, _) | ExprKind::Paren(b) => through_unwrap(b),
        _ => false,
    }
}

pub fn through_subscript(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Subscript(..) => true,
        ExprKind::Member(b, _) | ExprKind::Paren(b) | ExprKind::ForceUnwrap(b) => through_subscript(b),
        _ => false,
    }
}

/// Does the pattern contain a string literal (lowered with a `ts_matches` guard)?
pub fn has_text_literal(p: &Pattern) -> bool {
    match &p.kind {
        // (and expression patterns, `case [1], [2]:`, `case a, b:`, matched by a guard too)
        PatternKind::Literal(e) => matches!(e.kind, ExprKind::Str(_) | ExprKind::Char(_) | ExprKind::Array(_) | ExprKind::Ident(..)),
        PatternKind::Range { lo, hi, .. } => [lo, hi].iter().any(|b| b.as_ref().is_some_and(|e| matches!(e.kind, ExprKind::Str(_) | ExprKind::Char(_)))),
        PatternKind::Binding { inner, .. } | PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) => has_text_literal(inner),
        PatternKind::Tuple(ps) => ps.iter().any(has_text_literal),
        PatternKind::EnumCase { payload: Some(args), .. } => args.iter().any(|a| has_text_literal(&a.pattern)),
        _ => false,
    }
}

/// `a && b` when both are present.
pub fn and_opt(cx: &Lcx<'_>, a: Option<PExpr>, b: Option<PExpr>, sp: rustc_span::Span) -> Option<PExpr> {
    match (a, b) {
        (Some(a), Some(b)) => Some(cx.rb.binary(r::BinOpKind::And, sp, a, b, sp)),
        (a, b) => a.or(b),
    }
}

/// Every name a pattern binds, with whether it is mutable (`var`).
pub fn bound_names_mut(p: &Pattern, mutable: bool) -> Vec<(String, bool)> {
    let mut out = vec![];
    fn go(p: &Pattern, m: bool, out: &mut Vec<(String, bool)>) {
        match &p.kind {
            PatternKind::Ident(id) => out.push((id.name.clone(), m)),
            PatternKind::Binding { is_let, inner } => go(inner, !*is_let, out),
            PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) => go(inner, m, out),
            PatternKind::Tuple(ps) => ps.iter().for_each(|p| go(p, m, out)),
            PatternKind::EnumCase { payload: Some(args), .. } => args.iter().for_each(|a| go(&a.pattern, m, out)),
            _ => {}
        }
    }
    go(p, mutable, &mut out);
    out
}

/// The identifiers a pattern binds, with whether each is mutable.
pub fn bound_idents_mut(p: &Pattern, mutable: bool) -> Vec<(Ident, bool)> {
    let mut out = vec![];
    fn go(p: &Pattern, m: bool, out: &mut Vec<(Ident, bool)>) {
        match &p.kind {
            PatternKind::Ident(id) => out.push((id.clone(), m)),
            PatternKind::Binding { is_let, inner } => go(inner, !*is_let, out),
            PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) => go(inner, m, out),
            PatternKind::Tuple(ps) => ps.iter().for_each(|p| go(p, m, out)),
            PatternKind::EnumCase { payload: Some(args), .. } => args.iter().for_each(|a| go(&a.pattern, m, out)),
            _ => {}
        }
    }
    go(p, mutable, &mut out);
    out
}

/// Does the `Debug` dump of some AST read the name `n` (an identifier expression; also a
/// shorthand `if let n`, which over-approximates)?
pub fn dump_mentions(dump: &str, n: &str) -> bool {
    dump.contains(&format!("Ident(Ident {{ name: {n:?}, span: "))
}

/// Every name a pattern binds.
/// `(*x)`: a borrowed binding read in place.
fn is_deref(e: &r::Expr) -> bool {
    matches!(&e.kind, r::ExprKind::Paren(d) if matches!(&d.kind, r::ExprKind::Unary(r::UnOp::Deref, _)))
}

pub fn bound_names(p: &Pattern) -> Vec<String> {
    let mut out = vec![];
    fn go(p: &Pattern, out: &mut Vec<String>) {
        match &p.kind {
            PatternKind::Ident(id) => out.push(id.name.clone()),
            PatternKind::Binding { inner, .. } | PatternKind::OptionalSome(inner) | PatternKind::Typed(inner, _) => go(inner, out),
            PatternKind::Tuple(ps) => ps.iter().for_each(|p| go(p, out)),
            PatternKind::EnumCase { payload: Some(args), .. } => args.iter().for_each(|a| go(&a.pattern, out)),
            _ => {}
        }
    }
    go(p, &mut out);
    out
}

/// How a parameter gets its value in a call.
#[derive(Clone, Debug)]
pub enum ArgMap {
    /// the argument at this index
    Arg(usize),
    /// the parameter's default value
    Default,
    /// a variadic parameter: these arguments, collected into an array
    Variadic(Vec<usize>),
}

/// Map call arguments to parameters. Returns, for each parameter, where its value comes from.
pub fn match_args(params: &[Param], args: &[Arg]) -> Option<Vec<ArgMap>> {
    let mut out = vec![];
    let mut ai = 0;
    for (pi, p) in params.iter().enumerate() {
        let fits = args.get(ai).is_some_and(|a| {
            let pl = p.label.as_ref().map(|l| l.name.as_str());
            let al = a.label.as_ref().map(|l| l.name.as_str());
            // Swift's forward scan: a trailing closure skips a defaulted closure parameter when a
            // later parameter still needs an argument (`init(_:where: = {…}, handle:)`)
            let skip = p.default.is_some() && params[pi + 1..].iter().any(|q| q.default.is_none() && !q.variadic);
            let is_fn = |t: &Type| match &t.kind {
                TypeKind::Function { .. } => true,
                TypeKind::Optional(i) => matches!(i.kind, TypeKind::Function { .. }),
                _ => false,
            };
            // and a closure skips a defaulted parameter that can't hold a function when a later
            // parameter can (`walk(_ depth: Int = 0, _ f: (T) -> Void)` called as `walk { … }`)
            let not_fn_slot = matches!(a.value.kind, ExprKind::Closure(_))
                && p.default.is_some()
                && !is_fn(&p.ty)
                && params[pi + 1..].iter().any(|q| is_fn(&q.ty));
            (pl == al && !(al.is_none() && not_fn_slot)) || (al.is_none() && matches!(a.value.kind, ExprKind::Closure(_)) && matches!(p.ty.kind, TypeKind::Function { .. }) && !skip)
        });
        if p.variadic {
            // the labeled first value, then every following unlabeled one
            let mut idx = vec![];
            if fits {
                idx.push(ai);
                ai += 1;
                while args.get(ai).is_some_and(|a| a.label.is_none()) {
                    idx.push(ai);
                    ai += 1;
                }
            }
            out.push(ArgMap::Variadic(idx));
        } else if fits {
            out.push(ArgMap::Arg(ai));
            ai += 1;
        } else if p.default.is_some() {
            out.push(ArgMap::Default);
        } else {
            return None;
        }
    }
    (ai == args.len()).then_some(out)
}

/// Does `e` (outside closures) call a function the index knows throws?
/// `parts.map(String.init)`, `xs.compactMap(Int.init)`: an initializer used as a function is the
/// closure `{ String($0) }`. The arguments with that replacement, or `None` when there is none.
fn init_refs_as_closures(callee: &Expr, args: &[Arg]) -> Option<Vec<Arg>> {
    let ExprKind::Member(_, m) = &callee.kind else { return None };
    if !matches!(m.name.as_str(), "map" | "compactMap" | "flatMap" | "forEach") || args.len() != 1 {
        return None;
    }
    let a = &args[0];
    let ExprKind::Member(ty, init) = &a.value.kind else { return None };
    let is_type = matches!(&ty.kind, ExprKind::Ident(t, _) if t.name.starts_with(|c: char| c.is_uppercase()));
    if init.name != "init" || !is_type || a.label.is_some() {
        return None;
    }
    let sp = a.value.span;
    let arg = Arg { label: None, value: Expr { kind: ExprKind::Dollar(0, sp), span: sp }, span: sp };
    let call = Expr { kind: ExprKind::Call(ty.clone(), vec![arg]), span: sp };
    let body = Block { stmts: vec![Stmt { kind: StmtKind::Expr(call), span: sp }], span: sp };
    let closure = Closure { key_path: None, global_actor: None, sendable: false, captures: vec![], params: None, effects: Default::default(), ret: None, body };
    Some(vec![Arg { label: None, value: Expr { kind: ExprKind::Closure(Box::new(closure)), span: sp }, span: sp }])
}

/// `e` has no call that can throw: each call in it is of a function, method or initializer of the
/// program known not to throw (`try f()` with a plain `func f() -> Int`), so a `try` on it is
/// only a warning, as in Swift. `false` when unsure (a closure, a Rust call, a call through a
/// value of function type, a subscript).
fn surely_nonthrowing(e: &Expr, cx: &Lcx<'_>) -> bool {
    let args_ok = |args: &[Arg]| args.iter().all(|a| surely_nonthrowing(&a.value, cx));
    let op_throws = |op: BinOp| cx.ix.candidates(binop_text(op), true).iter().chain(cx.ix.candidates(binop_text(op), false).iter()).any(|f| f.throws || f.rethrows);
    let local = |n: &str| cx.fns.last().is_some_and(|f| f.locals.contains(n) || f.async_lets.contains_key(n));
    // a value of a type that is not known, or a `Result` (`try entry` of a Rust iterator's
    // `io::Result` item): the `try` may be what unwraps it
    let result_like = |t: &Type| matches!(&cx.norm_ty(t).kind, TypeKind::Path(segs) if segs.last().is_some_and(|s| s.name.name == "Result") && !cx.ix.types.contains("Result"));
    // a throwing task group whose body catches every error (`task.rs` `with_group`)
    if let ExprKind::Call(c, args) = &e.kind
        && matches!(&c.kind, ExprKind::Ident(id, _) if id.name == "withThrowingTaskGroup" && !cx.ix.funcs.contains_key("withThrowingTaskGroup"))
        && matches!(args.last().map(|a| &a.value.kind), Some(ExprKind::Closure(b)) if !super::task::body_throws(&b.body))
    {
        return true;
    }
    if !matches!(e.kind, ExprKind::Closure(_) | ExprKind::OperatorRef(_)) && cx.type_of(e).is_none_or(|t| result_like(&t) || matches!(t.kind, TypeKind::Infer)) {
        return false;
    }
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Char(_) | ExprKind::Bool(_) | ExprKind::Nil | ExprKind::SelfValue => true,
        ExprKind::Str(parts) => parts.iter().all(|p| match p {
            StrPart::Interp(x) => surely_nonthrowing(x, cx),
            _ => true,
        }),
        // a variable, not a throwing `async let`
        ExprKind::Ident(id, _) => local(&id.name) && cx.fns.last().is_some_and(|f| f.async_lets.get(&id.name) != Some(&true)),
        ExprKind::Paren(x) | ExprKind::Await(x) | ExprKind::ForceUnwrap(x) | ExprKind::Cast(x, _, _) => surely_nonthrowing(x, cx),
        ExprKind::Unary(_, x) => surely_nonthrowing(x, cx),
        // a stored or computed property of a value of the program's own type
        ExprKind::Member(b, n) => {
            surely_nonthrowing(b, cx)
                && n.name != "value"
                && matches!(cx.type_of(b).map(|t| cx.recv_of(&t)), Some(Recv::Crate(_)))
        }
        // an operator with no throwing implementation in the program
        ExprKind::Binary(op, a, b) => {
            !op_throws(*op) && surely_nonthrowing(a, cx)
                && surely_nonthrowing(b, cx)
        }
        ExprKind::Tuple(args) => args_ok(args),
        ExprKind::Array(es) => es.iter().all(|x| surely_nonthrowing(x, cx)),
        // a reduction over an async sequence whose iterator does not throw (`try await s.reduce(0, +)`)
        ExprKind::Call(callee, args) if cx.async_reduction(callee, args) == Some(false) => {
            args.iter().all(|a| match &a.value.kind {
                ExprKind::Closure(c) => !closure_throws(c),
                ExprKind::OperatorRef(op) => !op_throws(*op),
                _ => surely_nonthrowing(&a.value, cx),
            })
        }
        ExprKind::Call(callee, args) => {
            // a closure argument that does not throw, for a `rethrows` method (`xs.map { $0 * 2 }`)
            let closures_ok = args.iter().all(|a| match &a.value.kind {
                ExprKind::Closure(c) => !closure_throws(c),
                ExprKind::OperatorRef(op) => !op_throws(*op),
                _ => !matches!(cx.type_of(&a.value).map(|t| t.kind), Some(TypeKind::Function { .. }) | None),
            });
            let fn_arg = |a: &Arg| matches!(a.value.kind, ExprKind::Closure(_) | ExprKind::OperatorRef(_));
            let has_closure = args.iter().any(fn_arg);
            if !args.iter().all(|a| fn_arg(a) || surely_nonthrowing(&a.value, cx)) {
                return false;
            }
            if has_closure {
                return match &callee.kind {
                    ExprKind::Member(b, n) if closures_ok && cx.type_ref_of(b).is_none() && surely_nonthrowing(b, cx) => match cx.type_of(b).map(|t| cx.recv_of(&t)) {
                        Some(Recv::Crate(o)) => cx.method_on(&o, &n.name, args).is_some_and(|f| !f.throws),
                        // a `rethrows` algorithm of a standard collection (not a Rust method)
                        Some(Recv::Builtin(o)) => {
                            matches!(o.as_str(), "Array" | "Dictionary" | "Set" | "String" | "Substring")
                                && cx.ix.methods_on(&o, &n.name).is_empty()
                                && (RETHROWS_TWINS.iter().any(|(m, _, _)| *m == n.name)
                                    || matches!(n.name.as_str(), "map" | "filter" | "compactMap" | "forEach" | "contains" | "first" | "firstIndex" | "allSatisfy" | "mapValues"))
                        }
                        _ => false,
                    },
                    _ => false,
                };
            }
            match &callee.kind {
                ExprKind::Ident(id, _) if local(&id.name) => false,
                ExprKind::Ident(id, _) if cx.implicit_member_of(id).is_some() => false,
                ExprKind::Ident(id, _) if cx.ix.inits.contains_key(&id.name) => {
                    let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                    let inits = &cx.ix.inits[&id.name];
                    inits.iter().any(|f| f.labels == labels) && inits.iter().all(|f| f.labels != labels || !f.throws)
                }
                // a struct's memberwise initializer
                ExprKind::Ident(id, _) if cx.ix.structs.contains_key(&id.name) => true,
                ExprKind::Ident(id, _) => {
                    let fs = cx.ix.candidates(&id.name, false);
                    !fs.is_empty() && fs.iter().all(|f| !f.throws && !f.rethrows)
                }
                ExprKind::Member(b, n) if cx.type_ref_of(b).is_none() && surely_nonthrowing(b, cx) => {
                    match cx.type_of(b).map(|t| cx.recv_of(&t)) {
                        Some(Recv::Crate(o)) => cx.method_on(&o, &n.name, args).is_some_and(|f| !f.throws && !f.rethrows),
                        _ => false,
                    }
                }
                _ => false,
            }
        }
        _ => false,
    }
}

fn contains_known_throwing(e: &Expr, cx: &Lcx<'_>) -> bool {
    // `t.init(text: s)` on a metatype value: `T(text: s)`
    if let Some(r) = cx.metatype_value_member(e) {
        return contains_known_throwing(&r, cx);
    }
    if let ExprKind::Call(callee, args) = &e.kind
        && let Some(Ok(call)) = cx.resolve_overload(callee, args, e.span, None)
    {
        return contains_known_throwing(&call, cx);
    }
    let here = match &e.kind {
        // `fs.File.open(p)` beside a throwing `open` of the program: a Rust call, not that one
        ExprKind::Call(c, _) if cx.is_rust_path_callee(c) => false,
        // `xs.map { try f($0) }` (`try_closure_shape`)
        ExprKind::Call(c, args) if cx.try_closure_shape(c, args).is_some() => true,
        // `xs.sorted { try k($0) < k($1) }`: the call goes to the throwing twin (`rethrows_twin`)
        ExprKind::Call(c, args) if cx.rethrows_twin(c, args).is_some() => true,
        // `Task.sleep`, `Task.checkCancellation()`, a throwing task's `value`, a throwing `async let`
        ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Member(b, n) if matches!(&b.kind, ExprKind::Ident(t, _) if t.name == "Task") && matches!(n.name.as_str(), "sleep" | "checkCancellation")) && !cx.ix.types.contains("Task") => true,
        ExprKind::Member(b, n) if n.name == "value" && cx.task_handle_throws(b) == Some(true) => true,
        ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Member(b, n) if matches!(n.name.as_str(), "next" | "waitForAll" | "reduce" | "contains" | "allSatisfy" | "first" | "min" | "max") && cx.group_handle_throws(b) == Some(true)) => true,
        ExprKind::Call(c, args)
            if matches!(&c.kind, ExprKind::Ident(id, _) if id.name == "withThrowingTaskGroup" && !cx.ix.funcs.contains_key("withThrowingTaskGroup"))
                && !matches!(args.last().map(|a| &a.value.kind), Some(ExprKind::Closure(b)) if !super::task::body_throws(&b.body)) =>
        {
            true
        }
        ExprKind::Ident(id, _) if cx.fns.last().is_some_and(|f| f.async_lets.get(&id.name) == Some(&true)) => true,
        // a throwing stream's `next()`, `withCheckedThrowingContinuation`
        ExprKind::Call(..) if cx.stream_call_throws(e) => true,
        ExprKind::Call(callee, args) => match &callee.kind {
            // a local of a throwing function type (`f: (Int) throws -> Int`)
            ExprKind::Ident(id, _) if cx.fns.last().is_some_and(|f| f.locals.contains(&id.name)) => {
                matches!(cx.var_type(&id.name).map(|t| t.kind), Some(TypeKind::Function { effects, .. }) if effects.throws.is_some())
            }
            // a method reached through implicit `self` (`try -eval(3)` in a method, #146)
            ExprKind::Ident(id, _) if matches!(cx.implicit_member_of(id), Some(crate::index::MemberKind::Method | crate::index::MemberKind::StaticMethod)) => {
                match cx.self_type_name().and_then(|o| cx.method_on(&o, &id.name, args)) {
                    Some(f) => f.throws,
                    None => cx.ix.candidates(&id.name, true).iter().any(|f| f.throws),
                }
            }
            // a generic `T`'s throwing initializer requirement: `try T(text: s)`
            ExprKind::Ident(id, _) if cx.generic_init_req(&id.name, args).is_some() => cx.generic_init_req(&id.name, args).is_some_and(|f| f.throws),
            // a throwing initializer: `try! Name(parsing: s).text` (#192)
            ExprKind::Ident(id, _) if cx.ix.inits.contains_key(&id.name) => {
                let labels: Vec<Option<String>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.clone())).collect();
                cx.ix.inits[&id.name].iter().any(|f| f.throws && f.labels == labels)
            }
            ExprKind::Ident(id, _) => cx.ix.candidates(&id.name, false).iter().any(|f| f.throws),
            // by the receiver's type when known
            ExprKind::Member(b, n) if cx.type_ref_of(b).is_none() => match cx.type_of(b).map(|t| cx.recv_of(&t)) {
                Some(Recv::Crate(o) | Recv::Builtin(o)) => match cx.method_on(&o, &n.name, args) {
                    Some(f) => f.throws,
                    None => false,
                },
                _ => cx.ix.candidates(&n.name, true).iter().any(|f| f.throws),
            },
            ExprKind::Member(_, n) => cx.ix.candidates(&n.name, true).iter().any(|f| f.throws),
            _ => false,
        },
        _ => false,
    };
    if here {
        return true;
    }
    let mut found = false;
    each_child(e, &mut |c| found |= contains_known_throwing(c, cx));
    found
}

fn each_child(e: &Expr, f: &mut dyn FnMut(&Expr)) {
    match &e.kind {
        ExprKind::Member(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) | ExprKind::Unary(_, b) | ExprKind::InOut(b) | ExprKind::Await(b) | ExprKind::Ownership(_, b) | ExprKind::Paren(b) | ExprKind::Cast(b, _, _) => f(b),
        ExprKind::Call(c, args) | ExprKind::Subscript(c, args) => {
            f(c);
            args.iter().filter(|a| !matches!(a.value.kind, ExprKind::Closure(_))).for_each(|a| f(&a.value));
        }
        ExprKind::Binary(_, a, b) | ExprKind::Assign(_, a, b) => {
            f(a);
            f(b);
        }
        ExprKind::Ternary(a, b, c) => {
            f(a);
            f(b);
            f(c);
        }
        ExprKind::Tuple(args) => args.iter().for_each(|a| f(&a.value)),
        ExprKind::Array(es) => es.iter().for_each(f),
        ExprKind::Dictionary(ps) => ps.iter().for_each(|(k, v)| {
            f(k);
            f(v);
        }),
        ExprKind::Str(parts) => parts.iter().for_each(|p| {
            if let StrPart::Interp(e) = p {
                f(e)
            }
        }),
        _ => {}
    }
}

/// An index whose evaluation has no side effects and reads nothing that the right-hand side
/// of a compound assignment could change: a literal or a plain name.
fn is_simple_index(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Ident(..) | ExprKind::SelfValue => true,
        ExprKind::Paren(i) => is_simple_index(i),
        ExprKind::Member(b, _) => is_simple_index(b),
        _ => false,
    }
}

/// An expression naming existing storage (a variable, property or element), as opposed
/// to a temporary value.
/// A place, or a member of a closure's `$0` (`$0.team`), for a tuple comparison's borrows.
/// A variable or a stored-property path (`s`, `p.name`): borrowed in place where the lowering
/// takes a reference anyway (no subscript, no call)
/// `` `x` `` for a place, for a diagnostic; "the value" otherwise
fn path_text_of(e: &Expr) -> String {
    fn go(e: &Expr) -> Option<String> {
        match &e.kind {
            ExprKind::Ident(id, _) => Some(id.name.clone()),
            ExprKind::SelfValue => Some("self".into()),
            ExprKind::Member(b, n) => Some(format!("{}.{}", go(b)?, n.name)),
            ExprKind::Paren(b) => go(b),
            _ => None,
        }
    }
    go(e).map_or_else(|| "the value".into(), |t| format!("`{t}`"))
}

fn plain_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(_, g) => g.is_empty(),
        ExprKind::SelfValue => true,
        ExprKind::Member(b, _) | ExprKind::Paren(b) => plain_place(b),
        _ => false,
    }
}

fn cmp_place(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Dollar(..) => true,
        ExprKind::Member(b, _) | ExprKind::Paren(b) => cmp_place(b),
        _ => is_place_like(e),
    }
}

pub(super) fn is_place_like(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(..) | ExprKind::SelfValue | ExprKind::Subscript(..) => true,
        ExprKind::Member(b, _) => is_place_like(b),
        ExprKind::Paren(i) | ExprKind::ForceUnwrap(i) => is_place_like(i),
        _ => false,
    }
}

impl Lcx<'_> {
    /// A receiver of unknown type that is still certainly a builtin value: a literal
    /// (`[1, 2].count`, `"ab".count`), or what a runtime method returned for a builtin
    /// receiver (`xs.dropFirst(1).count`).
    fn builtin_looking(&self, e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Array(_) | ExprKind::Dictionary(_) | ExprKind::Str(_) | ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) => true,
            ExprKind::Paren(i) => self.builtin_looking(i),
            ExprKind::Call(callee, args) => match &callee.kind {
                ExprKind::Member(b, n) if self.type_ref_of(b).is_none() => {
                    let recv = match self.type_of(b) {
                        Some(t) => self.recv_of(&t),
                        None if self.builtin_looking(b) => Recv::Builtin(String::new()),
                        None => Recv::Unknown,
                    };
                    matches!(&recv, Recv::Builtin(o) if self.method_on(o, &n.name, args).is_none())
                }
                _ => false,
            },
            _ => false,
        }
    }
}

/// Value of a Swift integer literal (`0x1F`, `0b101`, `0o17`, `42`).
fn parse_int_literal(text: &str) -> Option<u128> {
    let (radix, digits) = match text.get(..2) {
        Some("0x") => (16, &text[2..]),
        Some("0b") => (2, &text[2..]),
        Some("0o") => (8, &text[2..]),
        _ => (10, text),
    };
    u128::from_str_radix(digits, radix).ok()
}

/// Expressions whose optionality is unknown syntactically (variables, calls, members…).
fn needs_promote(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(..) | ExprKind::Dollar(..) | ExprKind::Member(..) | ExprKind::Call(..) | ExprKind::Subscript(..) | ExprKind::Binary(..) => true,
        ExprKind::Paren(i) | ExprKind::Try(TryKind::Plain, i) | ExprKind::Await(i) => needs_promote(i),
        _ => false,
    }
}

/// Literal-ish expressions that may be implicitly wrapped in `Some` when an Optional is expected.
fn promotable(e: &Expr, cx: &Lcx<'_>) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Str(_) | ExprKind::Bool(_) | ExprKind::Char(_) | ExprKind::Array(_) | ExprKind::Dictionary(_) | ExprKind::Tuple(_) | ExprKind::Closure(_) => true,
        ExprKind::Unary(UnOp::Neg, i) => promotable(i, cx),
        ExprKind::ImplicitMember(n) => n.name != "none" && n.name != "some",
        ExprKind::Call(callee, _) => match &callee.kind {
            ExprKind::Ident(id, _) => cx.ix.structs.contains_key(&id.name) || cx.ix.enums.contains_key(&id.name),
            ExprKind::ImplicitMember(n) => n.name != "some",
            ExprKind::Member(b, _) => cx.type_ref_of(b).is_some_and(|t| matches!(t, TypeRef::Named(ref n, _) if cx.ix.enums.contains_key(n))),
            _ => false,
        },
        ExprKind::Member(b, _) => cx.type_ref_of(b).is_some_and(|t| matches!(t, TypeRef::Named(ref n, _) if cx.ix.enums.contains_key(n))),
        _ => false,
    }
}

/// The type arguments written on a crate type (`Box<Double>`), if any.
fn written_args(t: &TypeRef) -> Option<Vec<Type>> {
    match t {
        TypeRef::Named(_, g) if !g.is_empty() => Some(g.clone()),
        _ => None,
    }
}

/// The variable a place is rooted at: `names` in `names[0]`, `self` in `self.a.b`
fn place_root_name(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Ident(id, _) => Some(id.name.clone()),
        ExprKind::SelfValue => Some("self".into()),
        ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::Paren(b) | ExprKind::ForceUnwrap(b) | ExprKind::OptionalChain(b) => place_root_name(b),
        _ => None,
    }
}

/// A named type as the expression that names it (`G<Int>.E` → `G<Int>.E`), to call its
/// initializer.
pub(super) fn type_as_expr(t: &Type, span: rustyswift_syntax::Span) -> Option<Expr> {
    // `[T]` and `[K: V]` are `Array<T>` and `Dictionary<K, V>` (`c = .init(repeating: x, count: n)`)
    let sugar = |name: &str, args: Vec<Type>| Expr { kind: ExprKind::Ident(Ident { name: name.to_string(), span }, args), span };
    let segs = match &t.kind {
        TypeKind::Path(segs) => segs,
        TypeKind::Array(el) => return Some(sugar("Array", vec![(**el).clone()])),
        TypeKind::Dictionary(k, v) => return Some(sugar("Dictionary", vec![(**k).clone(), (**v).clone()])),
        _ => return None,
    };
    let (first, rest) = segs.split_first()?;
    let mut e = Expr { kind: ExprKind::Ident(Ident { name: first.name.name.clone(), span }, first.generic_args.clone()), span };
    for s in rest {
        if !s.generic_args.is_empty() {
            return None;
        }
        e = Expr { kind: ExprKind::Member(Box::new(e), Ident { name: s.name.name.clone(), span }), span };
    }
    Some(e)
}

pub(super) fn type_is_generic(t: &Type, cx: &Lcx<'_>) -> bool {
    match &t.kind {
        TypeKind::Path(segs) if segs.len() == 1 => cx.is_generic_name(&segs[0].name.name),
        // `C.Element`: an associated type of a type parameter
        TypeKind::Path(segs) => segs.len() == 2 && segs[0].generic_args.is_empty() && cx.is_generic_name(&segs[0].name.name),
        _ => false,
    }
}

pub fn rename_method(name: &str) -> &str {
    METHOD_RENAMES.iter().find(|(s, _)| *s == name).map_or(name, |(_, r)| r)
}

/// The Swift name of a method `rename_method` named `name`.
pub fn swift_method_name(name: &str) -> &str {
    METHOD_RENAMES.iter().find(|(_, r)| *r == name).map_or(name, |(s, _)| s)
}

fn builtin_constant(ty: &str, member: &str) -> Option<&'static [&'static str]> {
    Some(match (ty, member) {
        ("Int" | "Int64", "max") => &["std", "primitive", "i64", "MAX"],
        ("Int" | "Int64", "min") => &["std", "primitive", "i64", "MIN"],
        ("Int32", "max") => &["std", "primitive", "i32", "MAX"],
        ("Int32", "min") => &["std", "primitive", "i32", "MIN"],
        ("UInt", "max") => &["std", "primitive", "usize", "MAX"],
        ("UInt64", "max") => &["std", "primitive", "u64", "MAX"],
        ("UInt8", "max") => &["std", "primitive", "u8", "MAX"],
        ("Double", "pi") => &["std", "f64", "consts", "PI"],
        ("Double", "infinity") => &["std", "primitive", "f64", "INFINITY"],
        ("Double", "greatestFiniteMagnitude") => &["std", "primitive", "f64", "MAX"],
        ("Double", "nan") => &["std", "primitive", "f64", "NAN"],
        _ => return None,
    })
}

/// `[k, default: v]` → `Some(v)`
fn default_arg(args: &[Arg]) -> Option<&Expr> {
    match args {
        [k, d] if k.label.is_none() && d.label.as_ref().is_some_and(|l| l.name == "default") => Some(&d.value),
        _ => None,
    }
}

pub fn bin_op(op: BinOp) -> r::BinOpKind {
    use r::BinOpKind as K;
    match op {
        BinOp::Add => K::Add,
        BinOp::Sub => K::Sub,
        BinOp::Mul => K::Mul,
        BinOp::Div => K::Div,
        BinOp::Rem => K::Rem,
        BinOp::BitAnd => K::BitAnd,
        BinOp::BitOr => K::BitOr,
        BinOp::BitXor => K::BitXor,
        BinOp::Shl => K::Shl,
        BinOp::Shr => K::Shr,
        BinOp::Eq => K::Eq,
        BinOp::Ne => K::Ne,
        BinOp::Lt => K::Lt,
        BinOp::Le => K::Le,
        BinOp::Gt => K::Gt,
        BinOp::Ge => K::Ge,
        BinOp::And => K::And,
        BinOp::Or => K::Or,
        BinOp::NilCoalesce | BinOp::RangeHalfOpen | BinOp::RangeClosed | BinOp::WrapAdd | BinOp::WrapSub | BinOp::WrapMul
        | BinOp::MaskShl | BinOp::MaskShr | BinOp::Identical | BinOp::NotIdentical | BinOp::PatternMatch => unreachable!("handled separately"),
    }
}

/// The runtime function of an overflow operator (`&+` → `ts_wrapping_add`).
fn overflow_fn(op: BinOp) -> &'static str {
    match op {
        BinOp::WrapAdd => "ts_wrapping_add",
        BinOp::WrapSub => "ts_wrapping_sub",
        BinOp::WrapMul => "ts_wrapping_mul",
        BinOp::MaskShl => "ts_masking_shl",
        _ => "ts_masking_shr",
    }
}

fn assign_op(op: AssignOp) -> r::AssignOpKind {
    use r::AssignOpKind as K;
    match op {
        AssignOp::Add => K::AddAssign,
        AssignOp::Sub => K::SubAssign,
        AssignOp::Mul => K::MulAssign,
        AssignOp::Div => K::DivAssign,
        AssignOp::Rem => K::RemAssign,
        AssignOp::BitAnd => K::BitAndAssign,
        AssignOp::BitOr => K::BitOrAssign,
        AssignOp::BitXor => K::BitXorAssign,
        AssignOp::Shl => K::ShlAssign,
        AssignOp::Shr => K::ShrAssign,
        AssignOp::Assign | AssignOp::WrapAdd | AssignOp::WrapSub | AssignOp::WrapMul => unreachable!("handled separately"),
    }
}

/// Swift spelling of a binary operator.
/// `{ $0 op $1 }`: an operator used as a function value, as a closure.
fn operator_closure(op: BinOp, span: rustyswift_syntax::Span) -> Expr {
    let d = |i: u32| Box::new(Expr { kind: ExprKind::Dollar(i, span), span });
    let body = Expr { kind: ExprKind::Binary(op, d(0), d(1)), span };
    let c = Closure {
        key_path: None,
        global_actor: None,
        sendable: false,
        captures: vec![],
        params: None,
        effects: Effects::default(),
        ret: None,
        body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(body), span }], span },
    };
    Expr { kind: ExprKind::Closure(Box::new(c)), span }
}

/// `+=` for `AssignOp::Add`; `None` for `=` and the wrapping forms.
fn compound_op_text(op: AssignOp) -> Option<&'static str> {
    Some(match op {
        AssignOp::Add => "+=",
        AssignOp::Sub => "-=",
        AssignOp::Mul => "*=",
        AssignOp::Div => "/=",
        AssignOp::Rem => "%=",
        AssignOp::BitAnd => "&=",
        AssignOp::BitOr => "|=",
        AssignOp::BitXor => "^=",
        AssignOp::Shl => "<<=",
        AssignOp::Shr => ">>=",
        _ => return None,
    })
}

pub fn binop_text(op: BinOp) -> &'static str {
    match op {
        BinOp::Add => "+",
        BinOp::Sub => "-",
        BinOp::Mul => "*",
        BinOp::Div => "/",
        BinOp::Rem => "%",
        BinOp::BitAnd => "&",
        BinOp::BitOr => "|",
        BinOp::BitXor => "^",
        BinOp::Shl => "<<",
        BinOp::Shr => ">>",
        BinOp::Eq => "==",
        BinOp::Ne => "!=",
        BinOp::Lt => "<",
        BinOp::Le => "<=",
        BinOp::Gt => ">",
        BinOp::Ge => ">=",
        BinOp::And => "&&",
        BinOp::Or => "||",
        BinOp::NilCoalesce => "??",
        BinOp::RangeHalfOpen => "..<",
        BinOp::RangeClosed => "...",
        BinOp::WrapAdd => "&+",
        BinOp::WrapSub => "&-",
        BinOp::WrapMul => "&*",
        BinOp::MaskShl => "&<<",
        BinOp::MaskShr => "&>>",
        BinOp::Identical => "===",
        BinOp::NotIdentical => "!==",
        BinOp::PatternMatch => "~=",
    }
}

impl<'a> Lcx<'a> {
    /// `f`, a function-typed (`impl FnMut`) parameter of the current function, lent instead of moved:
    /// `&mut f`, cast to `&mut dyn FnMut(A) -> B` when `dyn_cast`.
    /// A recursive call of the function being lowered, with a closure literal for one of its
    /// (non-escaping, `impl FnMut`) function parameters (`visitAll(s) { g, d in body(g, d) }`):
    /// the closure is lent as `&mut dyn FnMut`, so the function instantiates once (each closure
    /// literal is its own Rust type, and the recursion would nest them without end).
    #[inline(never)]
    fn recursive_closure_args(&mut self, info: Option<&FuncInfo>, lowered: &mut ThinVec<PExpr>) {
        let Some(f) = info else { return };
        if !self.fns.iter().rev().find_map(|c| c.fn_key.as_ref()).is_some_and(|(o, m)| *o == f.owner && *m == f.mangled) || lowered.len() != f.params.len() {
            return;
        }
        for (i, p) in f.params.iter().enumerate() {
            if !matches!(lowered[i].kind, r::ExprKind::Closure(_)) || matches!(p.mode, ParamMode::Borrowing | ParamMode::Inout) {
                continue;
            }
            let Type { kind: TypeKind::Function { params, effects, ret }, .. } = self.norm_ty(&p.ty) else { continue };
            if p.escaping || effects.is_async {
                continue;
            }
            let sp = lowered[i].span;
            let inputs: ThinVec<_> = params.iter().map(|t| self.ty(t, TyPos::Other)).collect();
            let ret_ty = self.ty(&ret, TyPos::Other);
            let ret_ty = if effects.throws.is_some() { self.result_ty(ret_ty, &effects, sp) } else { ret_ty };
            let path = self.rb.fn_trait_path("FnMut", inputs, Some(ret_ty), sp);
            let dynt = self.rb.ty_dyn(thin_vec![self.rb.trait_bound(path, false)], sp);
            let t = self.rb.ty_ref(true, dynt, sp);
            let v = std::mem::replace(&mut lowered[i], self.rb.expr_ident("_", sp));
            let r_ = self.rb.addr_of(true, v, sp);
            let c = self.rb.cast(r_, t, sp);
            lowered[i] = self.rb.paren(c, sp);
        }
    }

    /// Is `name` a function-typed parameter of the function being lowered, or of the one
    /// enclosing the closure being lowered (`children.forEach { $0.walk(visit) }`), not shadowed?
    fn fn_param_in_scope(&self, name: &str) -> bool {
        let n = self.fns.len();
        for (i, f) in self.fns.iter().enumerate().rev() {
            if f.fn_params.contains(name) {
                return true;
            }
            // (a closure's frame starts with its parent's variables: the same entry there is
            // the captured one)
            let inherited = i > 0 && {
                let p = &self.fns[i - 1];
                p.locals.contains(name) == f.locals.contains(name)
                    && p.vars.get(name).map(crate::overloads::type_text) == f.vars.get(name).map(crate::overloads::type_text)
                    && p.deref_names.contains(name) == f.deref_names.contains(name)
            };
            if !inherited && (i + 1 < n || f.locals.contains(name) || f.vars.contains_key(name) || f.deref_names.contains(name)) {
                return false;
            }
            if f.top_level {
                return false;
            }
        }
        false
    }

    fn lend_fn_param(&mut self, e: &Expr, dyn_cast: bool, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Ident(id, g) = &e.kind else { return None };
        if !g.is_empty() || !self.fn_param_in_scope(&id.name) {
            return None;
        }
        let Some(Type { kind: TypeKind::Function { params, effects, ret }, .. }) = self.var_type(&id.name).map(|t| self.norm_ty(&t)) else {
            return None;
        };
        let v = self.rb.expr_ident(&id.name, sp);
        let r = self.rb.addr_of(true, v, sp);
        if !dyn_cast {
            return Some(r);
        }
        let inputs: ThinVec<_> = params.iter().map(|t| self.ty(t, TyPos::Other)).collect();
        let ret_ty = self.ty(&ret, TyPos::Other);
        let ret_ty = if effects.throws.is_some() { self.result_ty(ret_ty, &effects, sp) } else { ret_ty };
        let path = self.rb.fn_trait_path("FnMut", inputs, Some(ret_ty), sp);
        let bound = self.rb.trait_bound(path, false);
        let dynt = self.rb.ty_dyn(thin_vec![bound], sp);
        let t = self.rb.ty_ref(true, dynt, sp);
        let c = self.rb.cast(r, t, sp);
        Some(self.rb.paren(c, sp))
    }

    /// A stored function value (`let square: (Int) -> Int`, a field, an element, a parameter)
    /// passed to an `impl FnMut` slot is an `Rc<dyn Fn>` or an `impl FnMut`, neither of which
    /// fits directly: pass `{ square($0, …) }` instead, which calls it (#66).
    fn fn_value_wrapper(&self, e: &Expr, expected: Option<&Type>) -> Option<Expr> {
        let own = self.type_of(e);
        // an unapplied method of `self` (`xs.map(encode)`, `xs.forEach(self.visit)`): the one
        // whose parameters are all unlabeled, called by `{ encode($0) }`
        // (or of another value of a crate type: `xs.forEach(root.insert)`)
        let method = match &e.kind {
            ExprKind::Ident(id, g) if g.is_empty() && self.implicit_member_of(id) == Some(crate::index::MemberKind::Method) => Some((id.name.as_str(), None)),
            ExprKind::Member(b, n) if matches!(b.kind, ExprKind::SelfValue) => Some((n.name.as_str(), None)),
            // (a receiver that names a value: `makeScaler().apply` would call the factory on
            // each call of the wrapper)
            ExprKind::Member(b, n)
                if names_value(b)
                    && let Some(owner) = self.type_of(b).and_then(|t| crate::index::type_head_name(&self.norm_ty(&t)))
                    && self.ix.types.contains(&owner)
                    && !self.ix.methods_on(&owner, &n.name).is_empty() =>
            {
                Some((n.name.as_str(), Some(owner)))
            }
            // (a requirement of a generic value: `body = h.handle` with `h: H`, `H: Handler`)
            ExprKind::Member(b, _)
                if names_value(b)
                    && let Some(TypeKind::Function { params, .. }) = expected.map(|t| &t.kind)
                    && !matches!(own.as_ref().map(|t| self.norm_ty(t).kind), Some(TypeKind::Function { .. }))
                    && self.type_of(b).and_then(|t| crate::index::type_head_name(&self.norm_ty(&t))).is_some_and(|h| self.is_generic_name(&h)) =>
            {
                return Some(call_wrapper(e, params.len()));
            }
            // (a requirement of a generic value passed to a standard-library method:
            // `xs.map(r.render)` with `r: R`, `R: Renderer`)
            ExprKind::Member(b, n)
                if names_value(b)
                    && matches!(expected.map(|t| &t.kind), None | Some(TypeKind::Infer))
                    && !matches!(own.as_ref().map(|t| self.norm_ty(t).kind), Some(TypeKind::Function { .. }))
                    && let Some(h) = self.type_of(b).and_then(|t| crate::index::type_head_name(&self.norm_ty(&t)))
                    && self.is_generic_name(&h) =>
            {
                let mut ks: Vec<usize> = self
                    .generic_protocols(&h)
                    .iter()
                    .filter(|p| self.ix.protocols.contains_key(*p))
                    .flat_map(|p| self.ix.owners_for(p))
                    .flat_map(|p| self.ix.methods_on(&p, &n.name).iter().filter(|f| !f.is_static && f.params.iter().all(|p| p.label.is_none())).map(|f| f.params.len()).collect::<Vec<_>>())
                    .collect();
                ks.sort_unstable();
                ks.dedup();
                if let [k] = ks.as_slice() {
                    return Some(call_wrapper(e, *k));
                }
                None
            }
            _ => None,
        };
        if let Some((m, recv_owner)) = method
            && !matches!(own.as_ref().map(|t| self.norm_ty(t).kind), Some(TypeKind::Function { .. }))
            && let Some(ty) = recv_owner.as_ref().or(self.self_types.last())
        {
            let mut fs: Vec<usize> = self.ix.methods_on(ty, m).iter().filter(|f| !f.is_static && f.params.iter().all(|p| p.label.is_none())).map(|f| f.params.len()).collect();
            fs.sort_unstable();
            fs.dedup();
            let n = match expected.map(|t| &t.kind) {
                Some(TypeKind::Function { params, .. }) => Some(params.len()),
                _ => None,
            };
            match (fs.as_slice(), n) {
                (_, Some(n)) if fs.contains(&n) => return Some(call_wrapper(e, n)),
                ([k], None) => return Some(call_wrapper(e, *k)),
                _ => {}
            }
        }
        let params = match (expected.map(|t| &t.kind), own.as_ref().map(|t| &t.kind)) {
            (Some(TypeKind::Function { params, .. }), _) => params.len(),
            // a standard-library method's closure argument (`xs.map(square)`)
            (None | Some(TypeKind::Infer), Some(TypeKind::Function { params, .. })) => params.len(),
            _ => return None,
        };
        // a non-throwing function for a throwing parameter (`apply(5, double)` with `rethrows`):
        // `{ double($0) }` lowered against the throwing type wraps the result in `Ok`
        let to_throwing = matches!(expected.map(|t| &t.kind), Some(TypeKind::Function { effects, .. }) if effects.throws.is_some());
        if to_throwing
            && let ExprKind::Ident(id, g) = &e.kind
            && g.is_empty()
            && !self.fns.last().is_some_and(|f| f.locals.contains(&id.name))
            && let Some(fs) = self.ix.funcs_by_base.get(&id.name)
            && fs.iter().all(|f| !f.throws)
        {
            return Some(call_wrapper(e, params));
        }
        let named = match &e.kind {
            ExprKind::Ident(id, g) => {
                g.is_empty()
                    && (self.fns.last().is_some_and(|f| (f.locals.contains(&id.name) || f.deref_names.contains(&id.name)) && !f.fn_params.contains(&id.name))
                        // a stored closure reached through implicit `self` (`staff.filter(filter)`)
                        || self.implicit_member_of(id).is_some())
            }
            // a closure's `$0` (`fs.map { apply($0, to: 1) }` over stored closures)
            ExprKind::Member(..) | ExprKind::Subscript(..) | ExprKind::Dollar(..) => true,
            // a stored curried closure applied to plain arguments (`xs.map(add(10))` with
            // `let add: (Int) -> (Int) -> Int`): its result is a shared closure value
            ExprKind::Call(callee, args) => {
                matches!(&callee.kind, ExprKind::Ident(id, g) if g.is_empty() && self.fns.last().is_some_and(|f| f.locals.contains(&id.name)) && !self.ix.funcs_by_base.contains_key(&id.name))
                    && args.iter().all(|a| matches!(a.value.kind, ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_) | ExprKind::Str(_) | ExprKind::Ident(..)))
            }
            _ => false,
        };
        let own = own.map(|t| self.norm_ty(&t).kind);
        if !named || !matches!(own, Some(TypeKind::Function { .. })) {
            return None;
        }
        // a stored async closure passed for an async parameter: `{ try await f($0) }`
        match own {
            Some(TypeKind::Function { effects, .. }) if effects.is_async => Some(effects_wrapper(call_wrapper(e, params), &effects)),
            _ => Some(call_wrapper(e, params)),
        }
    }
}

impl<'a> Lcx<'a> {
    /// A generic callee's type parameters that its return type binds against the call's expected
    /// type (`func by<T, K>(…) -> Comparator<T>` where `Comparator<Employee>` is expected: `T`).
    /// The element type of a collection parameter and the first closure in the literal passed
    /// for it (`[() -> T]` and `{ 1 }` in `[{ 1 }, { 2 }]`; a dictionary's value).
    fn literal_closure_elem<'e>(&self, ty: &Type, lit: &'e Expr) -> Option<(Type, &'e Closure)> {
        let (elem, mut values): (&Type, Vec<&Expr>) = match (&ty.kind, &lit.kind) {
            (TypeKind::Array(e), ExprKind::Array(xs)) => (e, xs.iter().collect()),
            (TypeKind::Dictionary(_, v), ExprKind::Dictionary(kvs)) => (v, kvs.iter().map(|(_, v)| v).collect()),
            _ => return None,
        };
        let elem = self.norm_ty(elem);
        let closure = values.drain(..).find_map(|v| match &v.kind {
            ExprKind::Closure(c) => Some(c),
            _ => None,
        })?;
        Some((elem, closure))
    }

    fn generic_bindings(&self, f: &FuncInfo, expected: Option<&Type>, args: &[Arg]) -> crate::fx::HashMap<String, Type> {
        let mut map = crate::fx::HashMap::default();
        if f.generics.is_empty() {
            return map;
        }
        let mut pairs = Vec::new();
        if let (Some(ret), Some(exp)) = (f.ret.as_ref(), expected) {
            pairs.push((self.norm_ty(ret), self.norm_ty(exp)));
        }
        // the other arguments' types (`twice(&label) { $0 + $0 }` binds `T` from `label`, #116)
        if let Some(mapping) = match_args(&f.params, args) {
            for (p, m) in f.params.iter().zip(mapping) {
                let ArgMap::Arg(i) = m else { continue };
                let v = match &args[i].value.kind {
                    ExprKind::Closure(_) => continue,
                    ExprKind::InOut(inner) => inner,
                    _ => &args[i].value,
                };
                if let Some(at) = self.type_of(v) {
                    pairs.push((self.norm_ty(&p.ty), self.norm_ty(&at)));
                }
            }
        }
        for (pt, at) in &pairs {
            for g in &f.generics {
                if !map.contains_key(g)
                    && let Some(t) = super::item::bind_assoc(pt, at, g)
                    // (an existential argument binds too: `maxBy(events) { $0.priority }` with
                    // `events: [any Event]` types the closure's `$0`)
                    && !super::tyenv::names_any(&t, &f.generics)
                    && !matches!(t.kind, TypeKind::Infer)
                {
                    map.insert(g.clone(), t);
                }
            }
        }
        map
    }

    /// A comparator value for `sorted(by:)`, `sort(by:)`, `min(by:)`, `max(by:)`, whose runtime
    /// closure receives `&T`: `{ let mut __cmp = v; move |__a: &_, __b: &_| __cmp(__a.clone(), __b.clone()) }`.
    /// A stored closure (`Rc<dyn Fn>`) is copied first, as Swift shares it.
    /// Is `e` a function value whose parameters are all `borrowing` (`(borrowing T, borrowing T)
    /// -> Bool`, a `&T` each): it is passed to a comparator slot as it is, not adapted.
    fn borrowing_fn_value(&self, e: &Expr) -> bool {
        matches!(self.type_of(e).map(|t| t.kind), Some(TypeKind::Function { params, .. })
            if !params.is_empty() && params.iter().all(|p| matches!(&p.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == rustyswift_syntax::ast::BORROWING_TYPE)))
    }

    fn comparator_adapter(&mut self, e: &Expr) -> PExpr {
        let sp = self.sp(e.span);
        let mut v = self.expr_with(e, None);
        let named_impl = matches!(&e.kind, ExprKind::Ident(id, _) if self.fns.last().is_some_and(|f| f.fn_params.contains(&id.name) || f.impl_fns.contains(&id.name)));
        if named_impl {
            // a Rust closure in a local is borrowed for the call, so it stays usable
            v = self.rb.addr_of(true, v, sp);
        } else if !self.impl_fn_value(e) {
            let r_ = self.rb.addr_of(false, v, sp);
            v = self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![r_], sp);
        }
        let bind = self.rb.local(self.rb.pat_ident("__cmp", true, sp), None, Some(v), None, sp);
        let mut params = ThinVec::new();
        let mut args = ThinVec::new();
        for n in ["__a", "__b"] {
            let ty = self.rb.ty_ref(false, self.rb.ty_infer(sp), sp);
            params.push(self.rb.param(self.rb.pat_ident(n, false, sp), ty, sp));
            args.push(self.rb.call_global(&["std", "clone", "Clone", "clone"], thin_vec![self.rb.expr_ident(n, sp)], sp));
        }
        let call = self.rb.call(self.rb.expr_ident("__cmp", sp), args, sp);
        let clo = self.rb.closure(params, None, call, true, sp);
        let b = self.rb.block(thin_vec![bind, self.rb.tail(clo)], sp);
        self.rb.block_expr(b, None)
    }

    /// Is `e` a function value that Rust holds as a closure or `impl FnMut`, not as the stored
    /// `Rc<dyn Fn>`: a function-typed parameter, a local bound to a closure literal or to such a
    /// value, a crate function's name, or a call of a crate function returning a function type.
    /// Is `e` a read of a function-typed property through its getter (`impl FnMut`), not a
    /// stored closure (`Rc<dyn Fn>`): a computed property of the value's type, or a protocol's
    /// requirement read from `any P` or a generic `T: P` (#395)?
    pub(super) fn fn_property_getter(&self, e: &Expr) -> bool {
        let ExprKind::Member(b, n) = &e.kind else { return false };
        if matches!(b.kind, ExprKind::Super) || self.type_ref_of(b).is_some() {
            return false;
        }
        let is_fn = |t: &Type| matches!(self.norm_cow(t).kind, TypeKind::Function { .. });
        let required = |p: &str| self.ix.protocols.get(p).is_some_and(|pi| pi.properties.contains(&n.name)) && self.ix.property_type(p, &n.name).is_some_and(is_fn);
        // `self.handle` in a protocol extension
        if matches!(b.kind, ExprKind::SelfValue)
            && let Some(p) = self.self_types.last().filter(|p| self.ix.protocols.contains_key(*p))
        {
            return self.ix.owners_for(p).iter().any(|o| required(o));
        }
        let Some(bt) = self.type_of(b).map(|t| self.norm_ty(&t)) else { return false };
        match &bt.kind {
            TypeKind::Any(ps) => ps.iter().filter_map(crate::index::type_head_name).any(|p| self.ix.owners_for(&p).iter().any(|o| required(o))),
            TypeKind::Path(segs) if segs.len() == 1 && self.is_generic_name(&segs[0].name.name) => {
                self.generic_protocols(&segs[0].name.name).iter().any(|p| self.ix.owners_for(p).iter().any(|o| required(o)))
            }
            _ => match self.recv_of(&bt) {
                // `self.handle` in a protocol extension
                Recv::Crate(o) if self.ix.protocols.contains_key(&o) => self.ix.owners_for(&o).iter().any(|p| required(p)),
                Recv::Crate(o) => {
                    self.ix.type_members.get(&o).and_then(|m| m.get(&n.name)).is_some_and(|k| matches!(k, crate::index::MemberKind::Computed))
                        && self.ix.property_type(&o, &n.name).is_some_and(is_fn)
                }
                _ => false,
            },
        }
    }

    pub(super) fn impl_fn_value(&self, e: &Expr) -> bool {
        let f = self.fns.last();
        let local = |n: &str| f.is_some_and(|f| f.locals.contains(n) || f.vars.contains_key(n));
        match &e.kind {
            ExprKind::Paren(i) => self.impl_fn_value(i),
            ExprKind::Member(..) => self.fn_property_getter(e),
            // `handle` for `self.handle` (a getter's closure)
            ExprKind::Ident(id, g) if g.is_empty() && self.implicit_member_of(id).is_some() => {
                let m = Expr { kind: ExprKind::Member(Box::new(Expr { kind: ExprKind::SelfValue, span: id.span.shrink_to_lo() }), id.clone()), span: e.span };
                self.fn_property_getter(&m)
            }
            ExprKind::Ident(id, _) => {
                f.is_some_and(|f| f.fn_params.contains(&id.name) || f.impl_fns.contains(&id.name))
                    || !local(&id.name) && self.ix.funcs_by_base.contains_key(&id.name)
            }
            ExprKind::Call(callee, _) => {
                let returns_fn = |fs: Option<&Vec<crate::index::FuncInfo>>| {
                    // (a returned async closure is a stored one, `ty.rs`)
                    fs.is_some_and(|fs| !fs.is_empty() && fs.iter().all(|f| f.ret.as_ref().is_some_and(|r| matches!(&self.norm_cow(r).kind, TypeKind::Function { effects, .. } if !effects.is_async))))
                };
                match &callee.kind {
                    ExprKind::Ident(id, _) => !local(&id.name) && returns_fn(self.ix.funcs_by_base.get(&id.name)),
                    ExprKind::Member(_, n) => returns_fn(self.ix.methods.get(&n.name)),
                    _ => false,
                }
            }
            _ => false,
        }
    }
}

/// `{ e($0, …) }` with `params` shorthand arguments.
fn call_wrapper(e: &Expr, params: usize) -> Expr {
    let sp = e.span;
    // the enclosing closure's `$0` (`fs.map { apply($0, to: 1) }`) must not be the wrapper's:
    // the wrapper names its parameters then
    let named = matches!(e.kind, ExprKind::Dollar(..));
    let name = |i: usize| Ident { name: format!("__fnw{i}"), span: sp };
    let args = (0..params)
        .map(|i| {
            let kind = if named { ExprKind::Ident(name(i), vec![]) } else { ExprKind::Dollar(i as u32, sp) };
            Arg { label: None, value: Expr { kind, span: sp }, span: sp }
        })
        .collect();
    let call = Expr { kind: ExprKind::Call(Box::new(e.clone()), args), span: sp };
    let body = Block { stmts: vec![Stmt { kind: StmtKind::Expr(call), span: sp }], span: sp };
    let ps = named.then(|| (0..params).map(|i| ClosureParam { name: Some(name(i)), mode: ParamMode::Owned, ty: None, span: sp }).collect());
    Expr { kind: ExprKind::Closure(Box::new(Closure { key_path: None, global_actor: None, sendable: false, captures: vec![], params: ps, effects: Default::default(), ret: None, body })), span: sp }
}

/// `{ f($0) }` (`call_wrapper`) for an `async` (and maybe throwing) `f`: `{ try await f($0) }`,
/// an async closure with the same effects.
fn effects_wrapper(mut w: Expr, effects: &Effects) -> Expr {
    if let ExprKind::Closure(c) = &mut w.kind
        && let Some(Stmt { kind: StmtKind::Expr(call), .. }) = c.body.stmts.first_mut()
    {
        let sp = call.span;
        let inner = std::mem::replace(call, Expr { kind: ExprKind::Error, span: sp });
        let mut v = Expr { kind: ExprKind::Await(Box::new(inner)), span: sp };
        if effects.throws.is_some() {
            v = Expr { kind: ExprKind::Try(TryKind::Plain, Box::new(v)), span: sp };
        }
        *call = v;
        c.effects = effects.clone();
    }
    w
}

/// Is there an `a?` on the postfix spine of `e` (`a?.b`, `a?.f().c`, `a?[0]`)?
pub fn chain_spine_has_optional(e: &Expr) -> bool {
    let mut cur = e;
    loop {
        match &cur.kind {
            ExprKind::OptionalChain(_) => return true,
            ExprKind::Member(b, _) | ExprKind::ForceUnwrap(b) => cur = b,
            ExprKind::Call(c, _) => cur = c,
            ExprKind::Subscript(b, _) => cur = b,
            _ => return false,
        }
    }
}

impl<'a> Lcx<'a> {
    /// `a?.b.c` → `'oc: { Some(match &a { Some(v) => v, None => break 'oc None }.b.c.clone()) }`.
    /// The last step's value is copied out of the borrowed optional (a field), and a chain
    /// that ends in an optional is not wrapped again.
    fn optional_chain(&mut self, e: &Expr, sp: rustc_span::Span) -> PExpr {
        let label = self.gensym("oc").trim_start_matches('_').to_string();
        // `a?.b = v`, `a?.b += 1`, `xs?.append(1)`: the optional is borrowed mutably
        let (assign, top) = match &e.kind {
            ExprKind::Assign(_, l, _) => (true, &**l),
            _ => (false, e),
        };
        let mutable = assign
            || matches!(&e.kind, ExprKind::Call(c, _) if matches!(&c.kind, ExprKind::Member(_, n)
                if MUTATING_BUILTINS.contains(&n.name.as_str())
                    || self.ix.methods_by_base.get(&n.name).is_some_and(|v| v.iter().any(|(_, f)| f.mutating))));
        // `obj.p?.x = v`: the chain changes a class's (or a global's, or a shared variable's)
        // property: the whole chain is one `modify` access, so the change is to the property
        // (when the property is reached before the chain's `?`: `head?.prev = n` changes the
        // object's `prev`, which the assignment itself reaches)
        if assign
            && let Some(root) = self.class_place_root(top)
            && root.prop.kind == crate::index::PropKind::Var
            && super::class::walk_expr(&root.base, &mut |x| !matches!(x.kind, ExprKind::OptionalChain(_)))
        {
            return self.class_access(&root.base, &root.class, &root.prop, &root.name, "modify", sp, |this| this.optional_chain(e, sp));
        }
        self.chain_labels.push((label.clone(), mutable));
        // every step of the spine belongs to this chain (`a?.b.f()`: `a?.b` is not a chain of its own)
        let mark = self.chain_tops.len();
        if assign {
            self.chain_tops.push((e.span.lo, e.span.hi));
        }
        let mut cur = top;
        loop {
            self.chain_tops.push((cur.span.lo, cur.span.hi));
            match &cur.kind {
                ExprKind::OptionalChain(b) | ExprKind::Member(b, _) | ExprKind::ForceUnwrap(b) | ExprKind::Call(b, _) | ExprKind::Subscript(b, _) => cur = b,
                _ => break,
            }
        }
        let v = self.expr(e);
        self.chain_tops.truncate(mark);
        self.chain_labels.pop();
        if assign {
            // `Void?`: `Some(())` when the assignment happened
            let unit = self.rb.unit(sp);
            let some = self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![unit], sp);
            let b = self.rb.block(thin_vec![self.rb.semi(v), self.rb.tail(some)], sp);
            return self.rb.block_expr(b, Some(&label));
        }
        // a stored field is reached through a reference: copy it out
        let v = if matches!(e.kind, ExprKind::Member(..)) { self.rb.method(v, "clone", sp, ThinVec::new(), sp) } else { v };
        let inner = self.type_of_unwrapped_chain(e);
        let v = match inner.map(|t| self.norm_ty(&t).kind) {
            Some(TypeKind::Optional(_)) => v,
            Some(_) => self.rb.call_global(&["std", "option", "Option", "Some"], thin_vec![v], sp),
            None => {
                let w = self.rb.call_global(&["rustyswift_rt", "Promote", "new"], thin_vec![v], sp);
                self.rb.method(w, "ts_promote", sp, ThinVec::new(), sp)
            }
        };
        let b = self.rb.block(thin_vec![self.rb.tail(v)], sp);
        self.rb.block_expr(b, Some(&label))
    }

    /// The type of the chain's last step, before the chain makes it optional.
    fn type_of_unwrapped_chain(&self, e: &Expr) -> Option<Type> {
        match self.norm_ty(&self.type_of(e)?).kind {
            // `type_of` made it optional; whether the step itself was optional is not known
            // from that, so look at the step again with its base unwrapped
            TypeKind::Optional(inner) => {
                let plain = match &e.kind {
                    ExprKind::Member(..) | ExprKind::Call(..) | ExprKind::Subscript(..) | ExprKind::ForceUnwrap(_) => self.type_of_plain(e),
                    _ => None,
                };
                Some(plain.unwrap_or(*inner))
            }
            t => Some(Type { kind: t, span: e.span }),
        }
    }
}

/// `init_ts1a2b3c4d`: an initializer renamed by the overload pass (#326).
pub fn is_init_overload(n: &str) -> bool {
    n.len() == 15 && n.starts_with("init_ts") && n[7..].bytes().all(|c| c.is_ascii_hexdigit())
}

/// Free functions of Swift's standard library (never members reached through implicit `self`).
const SWIFT_FREE_FUNCTIONS: &[&str] = &[
    "print", "debugPrint", "min", "max", "abs", "sqrt", "pow", "floor", "ceil", "round", "zip", "stride", "fatalError", "_trap",
    "precondition", "preconditionFailure", "assert", "assertionFailure", "readLine", "swap", "type", "repeatElement",
    "sequence", "numericCast", "withUnsafePointer", "dump",
];

/// `T` / `C.Item` paths rooted in one of `own`'s names, anywhere in `t` (`[T]`, `T?`, `(T, Int)`).
fn collect_param_rooted(t: &Type, own: &crate::fx::HashMap<String, Vec<String>>, out: &mut Vec<Type>) {
    match &t.kind {
        TypeKind::Path(segs) => {
            if (1..=2).contains(&segs.len()) && own.contains_key(&segs[0].name.name) && segs.iter().all(|s| s.generic_args.is_empty()) {
                out.push(t.clone());
            } else {
                for s in segs {
                    for a in &s.generic_args {
                        collect_param_rooted(a, own, out);
                    }
                }
            }
        }
        TypeKind::Array(x) | TypeKind::Optional(x) => collect_param_rooted(x, own, out),
        TypeKind::Dictionary(k, v) => {
            collect_param_rooted(k, own, out);
            collect_param_rooted(v, own, out);
        }
        TypeKind::Tuple(xs, _) => xs.iter().for_each(|x| collect_param_rooted(x, own, out)),
        _ => {}
    }
}

pub(super) fn path_key(t: &Type) -> String {
    match &t.kind {
        TypeKind::Path(ss) => ss.iter().map(|s| s.name.name.as_str()).collect::<Vec<_>>().join("."),
        _ => String::new(),
    }
}

impl Lcx<'_> {
    /// The `Character` type when ternary branch `e` is a `Character` (not a literal), so a string
    /// literal in the other branch is typed as one: `c ? "." : Character("x")` (#209).
    fn character_branch(&mut self, e: &Expr) -> Option<Type> {
        if is_literalish(e) {
            return None;
        }
        let t = self.type_of(e)?;
        self.is_type_named(&t, "Character").then(|| crate::index::named_type("Character"))
    }

    /// Is `base.name(…)` a call of a closure stored in a tuple element: `rule.1(x)`, or
    /// `rule.apply(x)` on a `(name: String, apply: Rule)` (#207)?
    fn tuple_element_call(&self, base: &Expr, name: &str) -> bool {
        if !name.is_empty() && name.chars().all(|c| c.is_ascii_digit()) {
            return true;
        }
        self.type_of(base).is_some_and(|t| match self.norm_ty(&t).kind {
            TypeKind::Tuple(ts, ls) => {
                ls.iter().position(|l| l.as_deref() == Some(name)).is_some_and(|i| matches!(ts[i].kind, TypeKind::Function { .. }))
            }
            _ => false,
        })
    }
}

/// Does `t` still name an associated type through a path (`C.Element`)?
fn has_assoc_path(t: &Type) -> bool {
    match &t.kind {
        TypeKind::Path(segs) => segs.len() > 1 || segs.iter().any(|s| s.generic_args.iter().any(has_assoc_path)),
        TypeKind::Array(e) | TypeKind::Optional(e) => has_assoc_path(e),
        TypeKind::Dictionary(k, v) => has_assoc_path(k) || has_assoc_path(v),
        TypeKind::Tuple(ts, _) => ts.iter().any(has_assoc_path),
        _ => false,
    }
}

pub fn place_root_of(e: &Expr) -> Option<String> {
    place_root(e)
}

pub fn contains_known_throwing_pub(e: &Expr, cx: &Lcx<'_>) -> bool {
    contains_known_throwing(e, cx)
}

/// The variable an `inout` argument's place starts from: `a`, `a[i]`, `a.x` → `a`.
fn place_root(e: &Expr) -> Option<String> {
    match &e.kind {
        ExprKind::Ident(n, _) => Some(n.name.clone()),
        ExprKind::Member(b, _) | ExprKind::Subscript(b, _) | ExprKind::Paren(b) | ExprKind::ForceUnwrap(b) => place_root(b),
        _ => None,
    }
}

impl Lcx<'_> {
    /// Field type `ft` of generic struct `info` with its parameters replaced by the explicit
    /// arguments of `t` (`S<String>`), or by `_` (#234).
    /// A parameter with no explicit argument is bound from a field typed by it alone
    /// (`base: Base` with `base: stream`), so `Base.Element` in the closure's type can be named.
    fn generic_field_type(&self, t: &TypeRef, info: &crate::index::StructInfo, ft: &Type, call_args: &[Arg]) -> Type {
        let args: Vec<Type> = match t {
            TypeRef::Named(_, ga) => ga.clone(),
            _ => vec![],
        };
        let bound = |p: &str| {
            info.fields.iter().find_map(|(fname, fty)| match fty.as_ref().map(|t| &t.kind) {
                Some(TypeKind::Path(segs)) if segs.len() == 1 && segs[0].name.name == p && segs[0].generic_args.is_empty() => {
                    let a = call_args.iter().find(|a| a.label.as_ref().is_some_and(|l| &l.name == fname))?;
                    self.type_of(&a.value).filter(|t| !super::tyenv::mentions(t, &info.generic_params))
                }
                _ => None,
            })
        };
        let map: crate::fx::HashMap<String, Type> = info
            .generic_params
            .iter()
            .enumerate()
            .map(|(i, p)| (p.clone(), args.get(i).cloned().or_else(|| bound(p)).unwrap_or(Type { kind: TypeKind::Infer, span: ft.span })))
            .collect();
        let ft = self.resolve_assoc_paths(ft, &map);
        super::tyenv::subst(&ft, &map, None)
    }

    /// `P.Element` with `P` bound in `map` to a type whose associated type is known: an
    /// `AsyncStream<Int>` (`Int`), a type declaring `typealias Element = String`.
    pub(super) fn resolve_assoc_paths(&self, t: &Type, map: &crate::fx::HashMap<String, Type>) -> Type {
        let go = |t: &Type| self.resolve_assoc_paths(t, map);
        let mk = |kind| Type { kind, span: t.span };
        match &t.kind {
            TypeKind::Path(segs) if segs.len() == 2 && segs[0].generic_args.is_empty() && let Some(b) = map.get(&segs[0].name.name) => {
                self.assoc_of(b, &segs[1].name.name).unwrap_or_else(|| t.clone())
            }
            TypeKind::Array(e) => mk(TypeKind::Array(Box::new(go(e)))),
            TypeKind::Optional(e) => mk(TypeKind::Optional(Box::new(go(e)))),
            TypeKind::Dictionary(k, v) => mk(TypeKind::Dictionary(Box::new(go(k)), Box::new(go(v)))),
            TypeKind::Tuple(ts, ls) => mk(TypeKind::Tuple(ts.iter().map(go).collect(), ls.clone())),
            TypeKind::Function { params, effects, ret } => mk(TypeKind::Function { params: params.iter().map(go).collect(), effects: effects.clone(), ret: Box::new(go(ret)) }),
            _ => t.clone(),
        }
    }

    /// The associated type `name` of a concrete type, when rustyswift knows it.
    pub fn assoc_of(&self, t: &Type, name: &str) -> Option<Type> {
        let t = self.norm_cow(t);
        if let Some((_, _, Some(elem))) = self.stream_part(&t)
            && name == "Element"
        {
            return Some(elem);
        }
        // the standard collections' `Element` and `Index` (#330)
        let named = |n: &str, ga: Vec<Type>| Type { kind: TypeKind::Path(vec![PathSegment { name: Ident { name: n.into(), span: t.span }, generic_args: ga }]), span: t.span };
        match (&t.kind, name) {
            (TypeKind::Array(e), "Element") => return Some((**e).clone()),
            (TypeKind::Array(_), "Index") => return Some(named("Int", vec![])),
            (TypeKind::Dictionary(k, v), "Element") => {
                return Some(Type { kind: TypeKind::Tuple(vec![(**k).clone(), (**v).clone()], vec![Some("key".into()), Some("value".into())]), span: t.span });
            }
            (TypeKind::Path(segs), _) if segs.len() == 1 && !self.ix.types.contains(&segs[0].name.name) => {
                let ga = &segs[0].generic_args;
                match (segs[0].name.name.as_str(), name, ga.as_slice()) {
                    ("String" | "Substring", "Element", []) => return Some(named("Character", vec![])),
                    ("String" | "Substring" | "ArraySlice", "Index", _) => return Some(named("Int", vec![])),
                    ("String" | "Substring", "UnicodeScalarView", []) => return Some(Type { kind: TypeKind::Array(Box::new(named("UnicodeScalar", vec![]))), span: t.span }),
                    ("Set" | "ArraySlice" | "Range" | "ClosedRange", "Element", [e]) => return Some(e.clone()),
                    ("Range", "Index", [e]) => return Some(e.clone()),
                    _ => {}
                }
            }
            _ => {}
        }
        let h = crate::index::type_head_name(&t)?;
        if let Some(a) = self.ix.member_aliases.get(&h).and_then(|m| m.get(name)).filter(|a| !matches!(&a.kind, TypeKind::Path(s) if s.len() == 1 && s[0].name.name == name)) {
            return Some(a.clone());
        }
        // a number's, from the `where` clauses of the core's numeric protocols
        // (`BinaryInteger`'s `where Stride == Int`)
        if let Some(c) = self.ix.core.as_deref()
            && !self.ix.types.contains(&h)
            && let Some(a) = super::numeric_protocols_of(&h).iter().find_map(|p| c.protocols.get(*p)?.same_types.get(name))
        {
            return Some(super::item::replace_self(a, &t));
        }
        self.core_witness_assoc(&h, name)
    }

    /// The associated type `name` that a program's type conforming to one of the core's
    /// protocols gives it through its witnesses (`Day: Strideable` with
    /// `func distance(to other: Day) -> Int`: `Stride` is `Int`).
    fn core_witness_assoc(&self, h: &str, name: &str) -> Option<Type> {
        let core = self.ix.core.as_deref()?;
        for p in self.ix.conformances.get(h)? {
            if self.ix.protocols.contains_key(p) || !core.protocols.contains_key(p) {
                continue;
            }
            for o in core.owners_for(p) {
                let Some(info) = core.protocols.get(&o).filter(|i| i.assoc_types.contains(name)) else { continue };
                for req in core.methods_by_base.values().flatten().filter(|(ow, f)| *ow == o && info.is_witness(&f.mangled)).map(|(_, f)| f) {
                    for w in self.ix.methods_on(h, &req.base).into_iter().filter(|w| w.mangled == req.mangled && w.param_types.len() == req.param_types.len()) {
                        let pairs = req.param_types.iter().zip(&w.param_types).chain(req.ret.iter().zip(w.ret.iter()));
                        if let Some(t) = pairs.into_iter().find_map(|(r, w)| super::item::bind_assoc(r, w, name)) {
                            return Some(t);
                        }
                    }
                }
            }
        }
        None
    }
}

impl Lcx<'_> {
    /// The receiver argument of `SubscriptGet::ts_get` / `SubscriptSet::ts_set`: `&a` / `&mut a`.
    /// An object of a class with its own subscript is reached through the shared reference,
    /// `Deref::deref(&g)` (`&C`) or `&mut Deref::deref(&g)` (the `&C` impl), since its
    /// accessors write through cells (#235).
    fn subscript_recv(&mut self, base: &Expr, mutable: bool, sp: rustc_span::Span) -> PExpr {
        let class = match &base.kind {
            ExprKind::SelfValue if self.class_self().is_some() => self.self_type_name(),
            _ => self.class_of_expr(base),
        };
        if class.as_ref().is_some_and(|c| self.ix.subscripts.contains_key(c)) {
            // `self[i]` in a member of a dispatch class (a trait default): `self.__self_C()`
            let dispatch_self = matches!(base.kind, ExprKind::SelfValue) && self.self_dispatch_class().is_some() && matches!(self.class_self(), Some(super::ClassSelf::Strong(n)) if n == "self");
            let r = if dispatch_self {
                self.class_self_value(sp).expect("self")
            } else if self.is_class_recv(base) {
                self.class_recv(base)
            } else {
                self.place(base, false)
            };
            let rr = self.rb.addr_of(false, r, sp);
            // a reference to a class of a hierarchy is an `Rc`, and `Rc::as_ref` also takes a
            // borrowed one (the element of a `for x in borrow xs` loop, an `inout` parameter);
            // a `borrowing` parameter of a dispatch class is already the object (#379)
            let d = if self.is_borrowed_dyn_param(base) {
                rr
            } else if !matches!(base.kind, ExprKind::SelfValue) && class.as_deref().is_some_and(|c| self.in_hierarchy(c)) {
                self.rb.call_global(&["std", "rc", "Rc", "as_ref"], thin_vec![rr], sp)
            } else {
                self.rb.call_global(&["std", "ops", "Deref", "deref"], thin_vec![rr], sp)
            };
            return if mutable { self.rb.addr_of(true, d, sp) } else { d };
        }
        let b = self.place(base, mutable);
        self.rb.addr_of(mutable, b, sp)
    }
}

impl Lcx<'_> {
    /// A `borrowing` parameter of a class with subclasses: `&dyn C__Class`, used as `(*p)`.
    fn is_borrowed_dyn_param(&self, e: &Expr) -> bool {
        let ExprKind::Ident(n, g) = &e.kind else { return false };
        g.is_empty()
            && self.fns.last().is_some_and(|f| f.borrow_params.contains(&n.name) && f.deref_names.contains(&n.name))
            && self.class_of_expr(e).is_some_and(|c| self.is_dispatch_class(&c))
    }

    /// The indices of a call of generic subscript `info` (#235): each against its parameter's
    /// type, unless that mentions the subscript's own parameters.
    fn generic_subscript_args(&mut self, info: &crate::index::SubscriptInfo, args: &[Arg]) -> ThinVec<PExpr> {
        let mut out = ThinVec::new();
        for (a, p) in args.iter().zip(&info.params) {
            let pl = p.label.as_ref().map(|l| l.name.as_str());
            if a.label.as_ref().map(|l| l.name.as_str()) != pl {
                let want = pl.map_or("no label".to_string(), |l| format!("label `{l}:`"));
                self.err(a.span, format!("expected {want} for this subscript index"));
            }
            let generic = crate::index::mentions_any(&p.ty, &info.generics);
            let v = if generic { self.expr(&a.value) } else { self.expr_expect(&a.value, Some(&p.ty)) };
            out.push(self.foreign_copy(&a.value, v));
        }
        out
    }

    /// `s[k] = v` / `s[k] op= v` through a generic subscript (`subscript<K: Hashable>(_ k: K)`):
    /// its accessor methods, since generic subscripts have no runtime-trait impls (#235).
    fn generic_subscript_assign(&mut self, op: AssignOp, l: &Expr, rhs: &Expr, sp: rustc_span::Span) -> Option<PExpr> {
        let ExprKind::Subscript(base, args) = &l.kind else { return None };
        let info = self.user_subscript(base, args).filter(|i| i.direct)?;
        let mut st = ThinVec::new();
        let mut idx = ThinVec::new();
        for a in self.generic_subscript_args(&info, args) {
            let name = self.gensym("i");
            st.push(self.rb.local(self.rb.pat_ident(&name, false, sp), None, Some(a), None, sp));
            idx.push(name);
        }
        let ids = |this: &Self| -> ThinVec<PExpr> { idx.iter().map(|n| this.rb.expr_ident(n, sp)).collect() };
        let et = self.type_of(l).filter(|t| !crate::index::mentions_any(t, &info.generics));
        let v = self.expr_with(rhs, et.as_ref());
        let v = if op == AssignOp::Assign {
            v
        } else {
            let b = self.place(base, false);
            let clones: ThinVec<PExpr> = ids(self).into_iter().map(|e| self.rb.method(e, "clone", sp, ThinVec::new(), sp)).collect();
            let get = self.rb.method(b, &subscript_accessor(&info, "get"), sp, clones, sp);
            let cur = self.gensym("v");
            st.push(self.rb.local(self.rb.pat_ident(&cur, true, sp), None, Some(get), None, sp));
            st.push(self.rb.semi(self.rb.assign_op(assign_op(op), sp, self.rb.expr_ident(&cur, sp), v, sp)));
            self.rb.expr_ident(&cur, sp)
        };
        let mut a = ids(self);
        a.push(v);
        let b = self.place(base, true);
        let set = self.rb.method(b, &subscript_accessor(&info, "set"), sp, a, sp);
        st.push(self.rb.semi(set));
        Some(self.rb.block_expr(self.rb.block(st, sp), None))
    }
}

/// The mangled name of a subscript's accessor method (`ts_subscript_get1__wrap`), as
/// `item::subscript_methods` declares it: the index labels, and for `set` the new value.
fn subscript_accessor(info: &crate::index::SubscriptInfo, which: &str) -> String {
    subscript_accessor_name(&info.params, info.index, which)
}

pub(super) fn subscript_accessor_name(params: &[Param], index: usize, which: &str) -> String {
    let mut labels: Vec<Option<String>> = params.iter().map(|p| p.label.as_ref().map(|l| l.name.clone())).collect();
    if which == "set" {
        labels.push(None);
    }
    mangle(&format!("ts_subscript_{which}{index}"), &labels)
}

/// `x.clone()` or `Clone::clone(&x)`: the lowering copied the value already.
fn is_clone(e: &r::Expr) -> bool {
    match &e.kind {
        r::ExprKind::MethodCall(m) => m.seg.ident.name.as_str() == "clone",
        r::ExprKind::Call(f, _) => matches!(&f.kind, r::ExprKind::Path(_, p) if p.segments.last().is_some_and(|s| s.ident.name.as_str() == "clone")),
        r::ExprKind::Paren(i) => is_clone(i),
        _ => false,
    }
}

/// Rust `str` methods whose string arguments are patterns or `&str`: a string literal passed to
/// one on a `String` is a `&str`, so `s.split(",")` needs no `borrow` (#427). Only unlabeled
/// calls: Swift's own members (`split(separator:)`, `replacing(_:with:)`) have labels.
const STR_PATTERN_METHODS: &[&str] = &[
    "split",
    "rsplit",
    "split_terminator",
    "rsplit_terminator",
    "splitn",
    "rsplitn",
    "split_once",
    "rsplit_once",
    "split_inclusive",
    "find",
    "rfind",
    "matches",
    "rmatches",
    "match_indices",
    "rmatch_indices",
    "replace",
    "replacen",
    "trim_matches",
    "trim_start_matches",
    "trim_end_matches",
    "starts_with",
    "ends_with",
    "strip_prefix",
    "strip_suffix",
];

/// Rust std functions called by path (`std.process.exit`, `mpsc.sync_channel`,
/// `VecDeque<Int>.with_capacity`) whose integer parameters have a fixed type other than `i64`: a
/// literal argument is left for rustc to type. Elsewhere (a generic `Mutex.new(0)`,
/// `std.cmp.max(3, 9)`) a literal is an `Int`, as in Swift (#440).
const STD_INT_PARAM_FNS: &[&str] = &[
    "exit", "sync_channel", "with_capacity", "with_capacity_and_hasher", "from_secs", "from_millis", "from_micros", "from_nanos",
    "from_secs_f64", "sleep_ms", "repeat_n", "from_u32", "from_digit", "from_le_bytes", "from_be_bytes", "from_raw_os_error",
];

/// `4`, `-1`, `(4)`: an integer literal, possibly negated or parenthesized.
/// `c ? { body1 } : { body2 }` → `{ c ? body1 : body2 }`, for two closures with the same
/// parameters and one expression each, and a condition that only reads values (so evaluating
/// it at each call, from the closure's copies, is evaluating it once).
fn merge_closure_ternary(e: &Expr) -> Option<Expr> {
    fn unparen(e: &Expr) -> &Expr {
        match &e.kind {
            ExprKind::Paren(i) => unparen(i),
            _ => e,
        }
    }
    fn pure(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Ident(_, g) => g.is_empty(),
            ExprKind::Bool(_) | ExprKind::Int(_) | ExprKind::Str(_) | ExprKind::Nil => !matches!(&e.kind, ExprKind::Str(ps) if ps.iter().any(|p| matches!(p, StrPart::Interp(_)))),
            ExprKind::Paren(i) | ExprKind::Unary(UnOp::Not, i) => pure(i),
            ExprKind::Binary(op, a, b) => matches!(op, BinOp::And | BinOp::Or | BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge) && pure(a) && pure(b),
            _ => false,
        }
    }
    fn single(c: &Closure) -> Option<&Expr> {
        let plain = c.captures.is_empty() && c.key_path.is_none() && c.global_actor.is_none() && c.ret.is_none() && !c.effects.is_async && c.effects.throws.is_none();
        match c.body.stmts.as_slice() {
            [Stmt { kind: StmtKind::Expr(x) | StmtKind::Return(Some(x)), .. }] if plain => Some(x),
            _ => None,
        }
    }
    let ExprKind::Ternary(c, x, y) = &unparen(e).kind else { return None };
    let (ExprKind::Closure(cx), ExprKind::Closure(cy)) = (&unparen(x).kind, &unparen(y).kind) else { return None };
    // (the same parameters: both `$n`, or the same names and types)
    let same = match (&cx.params, &cy.params) {
        (None, None) => true,
        (Some(a), Some(b)) => a.len() == b.len() && a.iter().zip(b).all(|(p, q)| p.name.as_ref().map(|n| &n.name) == q.name.as_ref().map(|n| &n.name) && format!("{:?}", p.ty.as_ref().map(|t| &t.kind)) == format!("{:?}", q.ty.as_ref().map(|t| &t.kind))),
        _ => false,
    };
    if !same || !pure(c) {
        return None;
    }
    let (bx, by) = (single(cx)?, single(cy)?);
    let t = Expr { kind: ExprKind::Ternary(c.clone(), Box::new(bx.clone()), Box::new(by.clone())), span: e.span };
    let body = Block { stmts: vec![Stmt { kind: StmtKind::Expr(t), span: e.span }], span: e.span };
    Some(Expr { kind: ExprKind::Closure(Box::new(Closure { body, ..(**cx).clone() })), span: e.span })
}

/// An integer literal that fits a `UInt8` (`72`, `0x41`).
pub(super) fn byte_literal(e: &Expr) -> bool {
    let ExprKind::Int(t) = &e.kind else { return false };
    let t = t.replace('_', "");
    let v = if let Some(h) = t.strip_prefix("0x") { u64::from_str_radix(h, 16).ok() } else { t.parse::<u64>().ok() };
    v.is_some_and(|v| v <= 255)
}

fn is_int_literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) => true,
        ExprKind::Unary(UnOp::Neg, b) | ExprKind::Paren(b) => is_int_literal(b),
        _ => false,
    }
}

/// A Foundation `String` method (removed with the Foundation layer, #427) and what to use instead.
fn foundation_string_method(name: &str, args: &[Arg]) -> Option<&'static str> {
    let labels: Vec<Option<&str>> = args.iter().map(|a| a.label.as_ref().map(|l| l.name.as_str())).collect();
    Some(match (name, labels.as_slice()) {
        ("trimmingCharacters", [Some("in")]) => "use `String(s.trim())` (Rust's `trim`, also `trim_start()`, `trim_end()`, `trim_matches(c)`, gives a borrowed `&str`)",
        ("components", [Some("separatedBy")]) => "use `s.split(separator: \",\")` (Swift) or Rust's `s.split(\", \")`",
        ("replacingOccurrences", [Some("of"), Some("with")]) => "use Rust's `s.replace(old, new)`, or the standard library's `s.replacing(old, with: new)`",
        ("range", [Some("of")]) => "use the standard library's `s.firstRange(of: other)`",
        ("compare", [None]) | ("localizedCompare", [None]) => "use `<`, `==` and `>` (strings are `Comparable`), or Rust's `s.cmp(&other)` for an `Ordering`",
        ("caseInsensitiveCompare", [None]) | ("localizedCaseInsensitiveCompare", [None]) => "compare `s.lowercased()` with `other.lowercased()`",
        ("localizedCaseInsensitiveContains", [None]) => "use `s.lowercased().contains(other.lowercased())`",
        ("padding", [Some("toLength"), Some("withPad"), Some("startingAt")]) => "use a Rust format spec: `String(s, format: \"<8\")`",
        _ => return None,
    })
}

/// A Foundation `String` property (#427) and what to use instead.
fn foundation_string_property(name: &str) -> Option<&'static str> {
    Some(match name {
        "capitalized" | "localizedCapitalized" => "uppercase the first character yourself: `s.prefix(1).uppercased() + s.dropFirst().lowercased()`",
        "localizedUppercase" => "use `s.uppercased()`",
        "localizedLowercase" => "use `s.lowercased()`",
        _ => return None,
    })
}

fn foundation_signature(name: &str, args: &[Arg]) -> String {
    let labels: String = args.iter().map(|a| format!("{}:", a.label.as_ref().map_or("_", |l| l.name.as_str()))).collect();
    format!("{name}({labels})")
}

/// `2.5`, `-1`, `(4)`: a number literal, possibly negated or parenthesized.
fn is_plain_number_literal(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Int(_) | ExprKind::Float(_) => true,
        ExprKind::Unary(UnOp::Neg, b) | ExprKind::Paren(b) => is_plain_number_literal(b),
        _ => false,
    }
}

/// `{ e }`: the closure that an argument for an `@autoclosure` parameter becomes. A variable (or
/// a property of one) is copied when the closure is called, not moved into it: the closure may be
/// called more than once, and the argument stays the caller's (`fatalError(why)`).
fn autoclosure(e: &Expr) -> Expr {
    let value = if plain_place(e) && !matches!(e.kind, ExprKind::SelfValue) {
        Expr { kind: ExprKind::Ownership(OwnershipOp::Copy, Box::new(e.clone())), span: e.span }
    } else {
        e.clone()
    };
    let body = Block { stmts: vec![Stmt { kind: StmtKind::Expr(value), span: e.span }], span: e.span };
    Expr { kind: ExprKind::Closure(Box::new(Closure { key_path: None, global_actor: None, sendable: false, captures: vec![], params: None, effects: Effects::default(), ret: None, body })), span: e.span }
}

const SELF_COPY: &str = "__self_copy";

/// Rewrites `self` to `(&__self_copy)` in an escaping closure's body (see `closure_inner`).
struct SelfCopy {
    hits: usize,
}

impl rustc_ast::mut_visit::MutVisitor for SelfCopy {
    fn visit_expr(&mut self, e: &mut r::Expr) {
        if let r::ExprKind::Path(None, p) = &e.kind
            && p.segments.len() == 1
            && p.segments[0].ident.name == rustc_span::kw::SelfLower
        {
            let sp = p.segments[0].ident.span;
            let mut path = p.clone();
            path.segments[0].ident = rustc_span::Ident::from_str_and_span(SELF_COPY, sp);
            let inner = Box::new(r::Expr { id: r::DUMMY_NODE_ID, kind: r::ExprKind::Path(None, path), span: sp, attrs: Default::default(), tokens: None });
            e.kind = r::ExprKind::Paren(Box::new(r::Expr { id: r::DUMMY_NODE_ID, kind: r::ExprKind::AddrOf(r::BorrowKind::Ref, r::Mutability::Not, inner), span: sp, attrs: Default::default(), tokens: None }));
            self.hits += 1;
            return;
        }
        rustc_ast::mut_visit::walk_expr(self, e)
    }
}

/// Does the closure's body throw (a `throw`, or a `try` that is not `try?`/`try!`)?
fn closure_throws(c: &Closure) -> bool {
    if c.effects.throws.is_some() || c.body.stmts.iter().any(super::stmt::stmt_throws) {
        return true;
    }
    // a `try` of its own: not one in a closure inside it (`{ s in Result { try parse(s) } }`),
    // nor one in a `do` with a catch-all clause
    let mut throws = false;
    let mut inner: Vec<rustyswift_syntax::Span> = vec![];
    for st in &c.body.stmts {
        let st = match &st.kind {
            StmtKind::Do { body, catches } if catches.iter().any(|k| k.where_clause.is_none() && (k.patterns.is_empty() || k.patterns.iter().all(super::stmt::is_catch_all))) => {
                if catches.iter().any(|k| !super::class::walk_block(&k.body, &mut |e| !matches!(e.kind, ExprKind::Try(TryKind::Plain, _)))) {
                    return true;
                }
                let _ = body;
                continue;
            }
            _ => st,
        };
        super::class::walk_stmt(st, &mut |e| {
            match &e.kind {
                ExprKind::Closure(k) => inner.push(k.body.span),
                ExprKind::Try(TryKind::Plain, _) if !inner.iter().any(|sp| sp.lo <= e.span.lo && e.span.hi <= sp.hi) => throws = true,
                _ => {}
            }
            !throws
        });
        if throws {
            return true;
        }
    }
    false
}

/// `a..<b`, `a...b`, `a...`, `..<b` or `...b`.
pub fn is_range_expr(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Paren(x) => is_range_expr(x),
        ExprKind::Range(..) | ExprKind::Binary(BinOp::RangeHalfOpen | BinOp::RangeClosed, ..) => true,
        _ => false,
    }
}

/// The wrapped type of an Optional written as a type expression: `Int?` (`Int` chained with
/// `?`) or `Optional<Int>`, the standard one (not a program type of that name).
pub fn optional_type_expr(ix: &crate::index::Index, e: &Expr) -> Option<Type> {
    match &e.kind {
        ExprKind::OptionalChain(inner) => type_of_type_expr(inner),
        ExprKind::Ident(id, g) if id.name == "Optional" && g.len() == 1 && !ix.types.contains("Optional") => Some(g[0].clone()),
        ExprKind::Paren(i) => optional_type_expr(ix, i),
        _ => None,
    }
}

/// Is the closure body one expression of one-character string literals (`on ? "#" : "."`)?
fn single_char_literals(b: &Block) -> bool {
    let [Stmt { kind: StmtKind::Expr(e) | StmtKind::Return(Some(e)), .. }] = b.stmts.as_slice() else { return false };
    fn one(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Str(parts) => matches!(parts.as_slice(), [StrPart::Lit(t)] if grapheme_count_is_one(t)),
            ExprKind::Ternary(_, a, b) => one(a) && one(b),
            ExprKind::Paren(x) => one(x),
            _ => false,
        }
    }
    one(e)
}

fn grapheme_count_is_one(t: &str) -> bool {
    let mut cs = t.chars();
    cs.next().is_some() && cs.all(|c| matches!(c as u32, 0x300..=0x36F | 0x1F3FB..=0x1F3FF | 0xFE0F | 0x200D))
}

/// A plain name or a chain of stored members (`root`, `self.tree.root`): evaluating it again has
/// no effects.
fn names_value(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(_, g) => g.is_empty(),
        ExprKind::SelfValue => true,
        ExprKind::Member(b, _) => names_value(b),
        _ => false,
    }
}
