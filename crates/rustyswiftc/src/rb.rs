//! "rustc builder": every construction of a `rustc_ast` node goes through here, so a
//! toolchain bump (field additions/renames in `rustc_ast`) touches only this file.

use rustc_ast::token::{self, Delimiter, IdentKind, LitKind, TokenKind};
use rustc_ast::tokenstream::{DelimSpan, TokenStream, TokenTree};
use rustc_ast::*;
use rustc_span::{BytePos, Ident, Span, Symbol, SyntaxContext, kw, respan};
use thin_vec::{ThinVec, thin_vec};

/// Converts rustyswift byte-offset spans to rustc spans and builds AST nodes.
#[derive(Clone, Copy)]
pub struct Rb {
    pub base: BytePos,
}

pub type PExpr = Box<Expr>;

impl Rb {
    pub fn sp(&self, s: rustyswift_syntax::Span) -> Span {
        Span::new(self.base + BytePos(s.lo), self.base + BytePos(s.hi), SyntaxContext::root(), None)
    }

    // ───────────────────────────── names & paths
    pub fn ident(&self, name: &str, sp: Span) -> Ident {
        // `$x` (a property wrapper's projected value): `$` is in no Rust identifier, and symbol
        // mangling rejects it; `·` is accepted (as in other names source code cannot spell)
        if name.contains('$') {
            return Ident::new(Symbol::intern(&name.replace('$', "·dollar·")), sp);
        }
        Ident::new(Symbol::intern(name), sp)
    }
    pub fn path(&self, segs: &[&str], sp: Span) -> Path {
        Path { span: sp, segments: segs.iter().map(|s| PathSegment::from_ident(self.ident(s, sp))).collect() }
    }
    /// `::a::b::c`
    pub fn global_path(&self, segs: &[&str], sp: Span) -> Path {
        let mut segments = ThinVec::with_capacity(segs.len() + 1);
        segments.push(PathSegment::path_root(sp));
        segments.extend(segs.iter().map(|s| PathSegment::from_ident(self.ident(s, sp))));
        Path { span: sp, segments }
    }
    pub fn path_from_segments(&self, segments: ThinVec<PathSegment>, sp: Span) -> Path {
        Path { span: sp, segments }
    }
    pub fn segment(&self, name: &str, sp: Span, args: Option<ThinVec<Box<Ty>>>) -> PathSegment {
        let mut seg = PathSegment::from_ident(self.ident(name, sp));
        if let Some(args) = args.filter(|a| !a.is_empty()) {
            seg.args = Some(Box::new(GenericArgs::AngleBracketed(AngleBracketedArgs {
                span: sp,
                args: args.into_iter().map(|t| AngleBracketedArg::Arg(GenericArg::Type(t))).collect(),
            })));
        }
        seg
    }
    /// `Trait<Assoc = Ty>` constraint segment
    pub fn segment_with_constraints(&self, name: &str, sp: Span, args: ThinVec<Box<Ty>>, eqs: Vec<(String, Box<Ty>)>) -> PathSegment {
        let mut seg = PathSegment::from_ident(self.ident(name, sp));
        let mut all: ThinVec<AngleBracketedArg> = args.into_iter().map(|t| AngleBracketedArg::Arg(GenericArg::Type(t))).collect();
        for (n, t) in eqs {
            all.push(AngleBracketedArg::Constraint(AssocItemConstraint {
                id: DUMMY_NODE_ID,
                ident: self.ident(&n, sp),
                gen_args: None,
                kind: AssocItemConstraintKind::Equality { term: Term::Ty(t) },
                span: sp,
            }));
        }
        if !all.is_empty() {
            seg.args = Some(Box::new(GenericArgs::AngleBracketed(AngleBracketedArgs { span: sp, args: all })));
        }
        seg
    }

    // ───────────────────────────── expressions
    pub fn expr(&self, kind: ExprKind, span: Span) -> PExpr {
        Box::new(Expr { id: DUMMY_NODE_ID, kind, span, attrs: AttrVec::new(), tokens: None })
    }
    pub fn expr_path(&self, path: Path) -> PExpr {
        let sp = path.span;
        self.expr(ExprKind::Path(None, path), sp)
    }
    /// `<ty as trait_path>::item`
    pub fn expr_qpath(&self, ty: Box<Ty>, trait_path: Path, item: &str, sp: Span) -> PExpr {
        let position = trait_path.segments.len();
        let mut path = trait_path;
        path.segments.push(PathSegment::from_ident(self.ident(item, sp)));
        let qself = Box::new(QSelf { ty, path_span: sp, position });
        self.expr(ExprKind::Path(Some(qself), path), sp)
    }
    pub fn expr_ident(&self, name: &str, sp: Span) -> PExpr {
        self.expr_path(self.path(&[name], sp))
    }
    pub fn expr_global(&self, segs: &[&str], sp: Span) -> PExpr {
        self.expr_path(self.global_path(segs, sp))
    }
    pub fn lit(&self, kind: LitKind, sym: &str, suffix: Option<&str>, sp: Span) -> PExpr {
        self.expr(ExprKind::Lit(token::Lit::new(kind, Symbol::intern(sym), suffix.map(Symbol::intern))), sp)
    }
    pub fn int(&self, text: &str, suffix: Option<&str>, sp: Span) -> PExpr {
        self.lit(LitKind::Integer, text, suffix, sp)
    }
    pub fn float(&self, text: &str, suffix: Option<&str>, sp: Span) -> PExpr {
        self.lit(LitKind::Float, text, suffix, sp)
    }
    /// `s` is the *decoded* string value.
    pub fn str_lit(&self, s: &str, sp: Span) -> PExpr {
        self.lit(LitKind::Str, &escape_str(s), None, sp)
    }
    pub fn char_lit(&self, c: char, sp: Span) -> PExpr {
        self.lit(LitKind::Char, &c.escape_debug().to_string(), None, sp)
    }
    pub fn bool_lit(&self, b: bool, sp: Span) -> PExpr {
        self.expr(ExprKind::Lit(token::Lit::new(LitKind::Bool, if b { kw::True } else { kw::False }, None)), sp)
    }
    pub fn call(&self, f: PExpr, args: ThinVec<PExpr>, sp: Span) -> PExpr {
        self.expr(ExprKind::Call(f, args), sp)
    }
    pub fn call_global(&self, segs: &[&str], args: ThinVec<PExpr>, sp: Span) -> PExpr {
        self.call(self.expr_global(segs, sp), args, sp)
    }
    pub fn method(&self, recv: PExpr, name: &str, name_sp: Span, args: ThinVec<PExpr>, sp: Span) -> PExpr {
        self.method_seg(recv, PathSegment::from_ident(self.ident(name, name_sp)), args, sp)
    }
    pub fn method_seg(&self, recv: PExpr, seg: PathSegment, args: ThinVec<PExpr>, sp: Span) -> PExpr {
        self.expr(ExprKind::MethodCall(Box::new(MethodCall { seg, receiver: recv, args, span: sp })), sp)
    }
    pub fn field(&self, base: PExpr, name: &str, name_sp: Span, sp: Span) -> PExpr {
        self.expr(ExprKind::Field(base, self.ident(name, name_sp)), sp)
    }
    pub fn binary(&self, op: BinOpKind, op_sp: Span, l: PExpr, r: PExpr, sp: Span) -> PExpr {
        self.expr(ExprKind::Binary(respan(op_sp, op), l, r), sp)
    }
    pub fn unary(&self, op: UnOp, e: PExpr, sp: Span) -> PExpr {
        self.expr(ExprKind::Unary(op, e), sp)
    }
    pub fn not(&self, e: PExpr, sp: Span) -> PExpr {
        let p = self.paren(e, sp);
        self.unary(UnOp::Not, p, sp)
    }
    pub fn deref(&self, e: PExpr, sp: Span) -> PExpr {
        self.unary(UnOp::Deref, e, sp)
    }
    pub fn addr_of(&self, mutbl: bool, e: PExpr, sp: Span) -> PExpr {
        self.expr(ExprKind::AddrOf(BorrowKind::Ref, if mutbl { Mutability::Mut } else { Mutability::Not }, e), sp)
    }
    pub fn paren(&self, e: PExpr, sp: Span) -> PExpr {
        self.expr(ExprKind::Paren(e), sp)
    }
    pub fn tuple(&self, es: ThinVec<PExpr>, sp: Span) -> PExpr {
        self.expr(ExprKind::Tup(es), sp)
    }
    pub fn unit(&self, sp: Span) -> PExpr {
        self.tuple(ThinVec::new(), sp)
    }
    pub fn assign(&self, l: PExpr, r: PExpr, sp: Span) -> PExpr {
        self.expr(ExprKind::Assign(l, r, sp), sp)
    }
    pub fn assign_op(&self, op: AssignOpKind, op_sp: Span, l: PExpr, r: PExpr, sp: Span) -> PExpr {
        self.expr(ExprKind::AssignOp(respan(op_sp, op), l, r), sp)
    }
    pub fn cast(&self, e: PExpr, ty: Box<Ty>, sp: Span) -> PExpr {
        self.expr(ExprKind::Cast(e, ty), sp)
    }
    pub fn try_q(&self, e: PExpr, sp: Span) -> PExpr {
        self.expr(ExprKind::Try(e), sp)
    }
    pub fn await_(&self, e: PExpr, sp: Span) -> PExpr {
        self.expr(ExprKind::Await(e, sp), sp)
    }
    pub fn ret(&self, e: Option<PExpr>, sp: Span) -> PExpr {
        self.expr(ExprKind::Ret(e), sp)
    }
    pub fn label(&self, name: &str, sp: Span) -> Label {
        Label { ident: self.ident(&format!("'{name}"), sp) }
    }
    pub fn break_(&self, label: Option<&str>, e: Option<PExpr>, sp: Span) -> PExpr {
        self.expr(ExprKind::Break(label.map(|l| self.label(l, sp)), e), sp)
    }
    pub fn continue_(&self, label: Option<&str>, sp: Span) -> PExpr {
        self.expr(ExprKind::Continue(label.map(|l| self.label(l, sp))), sp)
    }
    pub fn block_expr(&self, b: Box<Block>, label: Option<&str>) -> PExpr {
        let sp = b.span;
        self.expr(ExprKind::Block(b, label.map(|l| self.label(l, sp))), sp)
    }
    pub fn if_(&self, cond: PExpr, then: Box<Block>, els: Option<PExpr>, sp: Span) -> PExpr {
        self.expr(ExprKind::If(cond, then, els), sp)
    }
    pub fn let_expr(&self, pat: Box<Pat>, init: PExpr, sp: Span) -> PExpr {
        self.expr(ExprKind::Let(pat, init, sp, Recovered::No), sp)
    }
    pub fn match_(&self, subject: PExpr, arms: ThinVec<Arm>, sp: Span) -> PExpr {
        self.expr(ExprKind::Match(subject, arms, MatchKind::Prefix), sp)
    }
    pub fn arm(&self, pat: Box<Pat>, guard: Option<PExpr>, body: PExpr, sp: Span) -> Arm {
        Arm {
            attrs: AttrVec::new(),
            pat,
            guard: guard.map(|cond| Box::new(Guard { cond: *cond, span_with_leading_if: sp })),
            body: Some(body),
            span: sp,
            id: DUMMY_NODE_ID,
            is_placeholder: false,
        }
    }
    pub fn loop_(&self, body: Box<Block>, label: Option<&str>, sp: Span) -> PExpr {
        self.expr(ExprKind::Loop(body, label.map(|l| self.label(l, sp)), sp), sp)
    }
    pub fn while_(&self, cond: PExpr, body: Box<Block>, label: Option<&str>, sp: Span) -> PExpr {
        self.expr(ExprKind::While(cond, body, label.map(|l| self.label(l, sp))), sp)
    }
    pub fn for_(&self, pat: Box<Pat>, iter: PExpr, body: Box<Block>, label: Option<&str>, sp: Span) -> PExpr {
        self.expr(
            ExprKind::ForLoop(Box::new(ForLoop { pat, iter, body, label: label.map(|l| self.label(l, sp)), kind: ForLoopKind::For })),
            sp,
        )
    }
    pub fn range(&self, lo: Option<PExpr>, hi: Option<PExpr>, closed: bool, sp: Span) -> PExpr {
        // `2...` (Swift `PartialRangeFrom`) is Rust's `2..`; `..=` needs an end
        let closed = closed && hi.is_some();
        self.expr(ExprKind::Range(lo, hi, if closed { RangeLimits::Closed } else { RangeLimits::HalfOpen }), sp)
    }
    pub fn array(&self, es: ThinVec<PExpr>, sp: Span) -> PExpr {
        self.expr(ExprKind::Array(es), sp)
    }
    pub fn closure(&self, params: ThinVec<Param>, ret: Option<Box<Ty>>, body: PExpr, is_move: bool, sp: Span) -> PExpr {
        self.expr(
            ExprKind::Closure(Box::new(Closure {
                binder: ClosureBinder::NotPresent,
                capture_clause: if is_move { CaptureBy::Value { move_kw: sp } } else { CaptureBy::Ref },
                constness: Const::No,
                coroutine_marker: None,
                movability: Movability::Movable,
                fn_decl: Box::new(FnDecl { inputs: params, output: self.ret_ty(ret, sp) }),
                body,
                fn_decl_span: sp,
                fn_arg_span: sp,
            })),
            sp,
        )
    }
    /// `async move { .. }` (or `async { .. }`)
    pub fn async_block(&self, body: Box<Block>, is_move: bool, sp: Span) -> PExpr {
        let capture = if is_move { CaptureBy::Value { move_kw: sp } } else { CaptureBy::Ref };
        self.expr(ExprKind::Gen(capture, body, CoroutineKind::Async, sp), sp)
    }
    pub fn struct_lit(&self, path: Path, fields: Vec<(Ident, PExpr)>, sp: Span) -> PExpr {
        self.expr(
            ExprKind::Struct(Box::new(StructExpr {
                qself: None,
                path,
                fields: fields
                    .into_iter()
                    .map(|(ident, expr)| ExprField {
                        attrs: AttrVec::new(),
                        id: DUMMY_NODE_ID,
                        span: expr.span,
                        ident,
                        expr,
                        is_shorthand: false,
                        is_placeholder: false,
                    })
                    .collect(),
                rest: StructRest::None,
            })),
            sp,
        )
    }
    #[allow(deprecated)] // only built when a rustyswift error was already recorded; compilation stops first
    pub fn err_expr(&self, sp: Span) -> PExpr {
        self.expr(ExprKind::Err(rustc_span::ErrorGuaranteed::unchecked_error_guaranteed()), sp)
    }

    /// `::std::<name>!(<tokens>)` as an expression.
    pub fn mac_expr(&self, segs: &[&str], tts: Vec<TokenTree>, sp: Span) -> PExpr {
        self.expr(ExprKind::MacCall(self.mac(segs, tts, sp)), sp)
    }
    pub fn mac(&self, segs: &[&str], tts: Vec<TokenTree>, sp: Span) -> Box<MacCall> {
        Box::new(MacCall {
            path: self.global_path(segs, sp),
            args: Box::new(DelimArgs {
                dspan: DelimSpan::from_single(sp),
                delim: Delimiter::Parenthesis,
                tokens: TokenStream::new(tts),
            }),
        })
    }
    pub fn tok(&self, k: TokenKind, sp: Span) -> TokenTree {
        TokenTree::token_alone(k, sp)
    }
    pub fn tok_ident(&self, s: &str, sp: Span) -> TokenTree {
        self.tok(TokenKind::Ident(Symbol::intern(s), IdentKind::Normal), sp)
    }
    /// format string token; `s` is the raw (already brace-escaped, unescaped-chars) text
    pub fn tok_str(&self, s: &str, sp: Span) -> TokenTree {
        self.tok(TokenKind::lit(LitKind::Str, Symbol::intern(&escape_str(s)), None), sp)
    }

    // ───────────────────────────── statements & blocks
    pub fn stmt(&self, kind: StmtKind, span: Span) -> Stmt {
        Stmt { id: DUMMY_NODE_ID, kind, span }
    }
    pub fn semi(&self, e: PExpr) -> Stmt {
        let sp = e.span;
        self.stmt(StmtKind::Semi(e), sp)
    }
    pub fn tail(&self, e: PExpr) -> Stmt {
        let sp = e.span;
        self.stmt(StmtKind::Expr(e), sp)
    }
    pub fn item_stmt(&self, item: Box<Item>) -> Stmt {
        let sp = item.span;
        self.stmt(StmtKind::Item(item), sp)
    }
    pub fn local(&self, pat: Box<Pat>, ty: Option<Box<Ty>>, init: Option<PExpr>, els: Option<Box<Block>>, sp: Span) -> Stmt {
        let kind = match (init, els) {
            (Some(e), Some(b)) => LocalKind::InitElse(e, b),
            (Some(e), None) => LocalKind::Init(e),
            (None, _) => LocalKind::Decl,
        };
        let local = Local {
            id: DUMMY_NODE_ID,
            super_: None,
            pat,
            colon_sp: ty.as_ref().map(|t| t.span),
            ty,
            kind,
            span: sp,
            attrs: AttrVec::new(),
            tokens: None,
        };
        self.stmt(StmtKind::Let(Box::new(local)), sp)
    }
    pub fn block(&self, stmts: ThinVec<Stmt>, sp: Span) -> Box<Block> {
        Box::new(Block { stmts, id: DUMMY_NODE_ID, rules: BlockCheckMode::Default, span: sp })
    }
    pub fn block_of_expr(&self, e: PExpr) -> Box<Block> {
        let sp = e.span;
        self.block(thin_vec![self.tail(e)], sp)
    }

    // ───────────────────────────── patterns
    pub fn pat(&self, kind: PatKind, sp: Span) -> Box<Pat> {
        Box::new(Pat { id: DUMMY_NODE_ID, kind, span: sp })
    }
    pub fn pat_ident(&self, name: &str, mutable: bool, sp: Span) -> Box<Pat> {
        let bm = if mutable { BindingMode::MUT } else { BindingMode::NONE };
        self.pat(PatKind::Ident(bm, self.ident(name, sp), None), sp)
    }
    /// `ref name`
    pub fn pat_ident_ref(&self, name: &str, sp: Span) -> Box<Pat> {
        self.pat(PatKind::Ident(BindingMode::REF, self.ident(name, sp), None), sp)
    }
    pub fn pat_wild(&self, sp: Span) -> Box<Pat> {
        self.pat(PatKind::Wild, sp)
    }
    pub fn pat_tuple_struct(&self, path: Path, pats: ThinVec<Pat>, sp: Span) -> Box<Pat> {
        self.pat(PatKind::TupleStruct(None, path, pats), sp)
    }
    pub fn pat_struct(&self, path: Path, fields: Vec<(Ident, Box<Pat>)>, sp: Span) -> Box<Pat> {
        self.pat(
            PatKind::Struct(
                None,
                path,
                fields
                    .into_iter()
                    .map(|(ident, pat)| PatField {
                        // `Case { pc }`, not `Case { pc: pc }`, which rustc flags as redundant (#189)
                        is_shorthand: matches!(&pat.kind, PatKind::Ident(_, id, None) if id.name == ident.name),
                        ident,
                        span: pat.span,
                        pat,
                        attrs: AttrVec::new(),
                        id: DUMMY_NODE_ID,
                        is_placeholder: false,
                    })
                    .collect(),
                PatFieldsRest::None,
            ),
            sp,
        )
    }
    pub fn pat_path(&self, path: Path) -> Box<Pat> {
        let sp = path.span;
        self.pat(PatKind::Path(None, path), sp)
    }
    pub fn pat_some(&self, inner: Box<Pat>, sp: Span) -> Box<Pat> {
        self.pat_tuple_struct(self.path(&["Some"], sp), thin_vec![*inner], sp)
    }
    pub fn pat_expr(&self, e: PExpr) -> Box<Pat> {
        let sp = e.span;
        self.pat(PatKind::Expr(e), sp)
    }
    pub fn pat_range(&self, lo: Option<PExpr>, hi: Option<PExpr>, closed: bool, sp: Span) -> Box<Pat> {
        let end = if closed { RangeEnd::Included(RangeSyntax::DotDotEq) } else { RangeEnd::Excluded };
        self.pat(PatKind::Range(lo, hi, respan(sp, end)), sp)
    }

    // ───────────────────────────── types
    pub fn ty(&self, kind: TyKind, sp: Span) -> Box<Ty> {
        Box::new(Ty { id: DUMMY_NODE_ID, kind, span: sp })
    }
    pub fn ty_path(&self, path: Path) -> Box<Ty> {
        let sp = path.span;
        self.ty(TyKind::Path(None, path), sp)
    }
    /// `<ty as trait_path>::assoc`
    pub fn ty_qpath(&self, ty: Box<Ty>, trait_path: Path, assoc: &str, sp: Span) -> Box<Ty> {
        let position = trait_path.segments.len();
        let mut path = trait_path;
        path.segments.push(PathSegment::from_ident(self.ident(assoc, sp)));
        let qself = Box::new(QSelf { ty, path_span: sp, position });
        self.ty(TyKind::Path(Some(qself), path), sp)
    }
    pub fn ty_name(&self, name: &str, sp: Span) -> Box<Ty> {
        self.ty_path(self.path(&[name], sp))
    }
    /// `::a::b<args>`
    pub fn ty_global_generic(&self, segs: &[&str], args: ThinVec<Box<Ty>>, sp: Span) -> Box<Ty> {
        let mut p = self.global_path(segs, sp);
        if let Some(last) = p.segments.last_mut() {
            *last = self.segment(segs[segs.len() - 1], sp, Some(args));
        }
        self.ty_path(p)
    }
    pub fn ty_ref(&self, mutbl: bool, inner: Box<Ty>, sp: Span) -> Box<Ty> {
        self.ty(TyKind::Ref(None, inner, if mutbl { Mutability::Mut } else { Mutability::Not }), sp)
    }
    /// `&'static inner`
    pub fn ty_static_ref(&self, inner: Box<Ty>, sp: Span) -> Box<Ty> {
        let lt = Lifetime { id: DUMMY_NODE_ID, ident: Ident::new(kw::StaticLifetime, sp) };
        self.ty(TyKind::Ref(Some(lt), inner, Mutability::Not), sp)
    }
    /// `[inner]`
    pub fn ty_slice(&self, inner: Box<Ty>, sp: Span) -> Box<Ty> {
        self.ty(TyKind::Slice(inner), sp)
    }
    pub fn ty_tuple(&self, tys: ThinVec<Box<Ty>>, sp: Span) -> Box<Ty> {
        self.ty(TyKind::Tup(tys), sp)
    }
    pub fn ty_infer(&self, sp: Span) -> Box<Ty> {
        self.ty(TyKind::Infer, sp)
    }
    pub fn ty_never(&self, sp: Span) -> Box<Ty> {
        self.ty(TyKind::Never, sp)
    }
    pub fn ty_impl(&self, bounds: GenericBounds, sp: Span) -> Box<Ty> {
        self.ty(TyKind::ImplTrait(DUMMY_NODE_ID, bounds), sp)
    }
    pub fn ty_dyn(&self, bounds: GenericBounds, sp: Span) -> Box<Ty> {
        self.ty(TyKind::TraitObject(bounds, TraitObjectSyntax::Dyn), sp)
    }
    pub fn trait_bound(&self, path: Path, maybe: bool) -> GenericBound {
        let sp = path.span;
        GenericBound::Trait(PolyTraitRef {
            bound_generic_params: ThinVec::new(),
            modifiers: if maybe {
                TraitBoundModifiers { polarity: BoundPolarity::Maybe(sp), ..TraitBoundModifiers::NONE }
            } else {
                TraitBoundModifiers::NONE
            },
            trait_ref: TraitRef { path, ref_id: DUMMY_NODE_ID },
            span: sp,
            parens: Parens::No,
        })
    }
    /// `Fn(A, B) -> R` path (parenthesized generic args)
    pub fn fn_trait_path(&self, which: &str, inputs: ThinVec<Box<Ty>>, ret: Option<Box<Ty>>, sp: Span) -> Path {
        let mut seg = PathSegment::from_ident(self.ident(which, sp));
        seg.args = Some(Box::new(GenericArgs::Parenthesized(ParenthesizedArgs {
            span: sp,
            inputs: inputs.into_iter().map(|ty| self.param(self.pat(PatKind::Missing, sp), ty, sp)).collect(),
            inputs_span: sp,
            output: self.ret_ty(ret, sp),
        })));
        Path { span: sp, segments: thin_vec![seg] }
    }
    pub fn ret_ty(&self, ret: Option<Box<Ty>>, sp: Span) -> FnRetTy {
        match ret {
            Some(t) => FnRetTy::Ty(t),
            None => FnRetTy::Default(sp.shrink_to_hi()),
        }
    }

    // ───────────────────────────── items
    pub fn generics(&self, params: ThinVec<GenericParam>, preds: ThinVec<WherePredicate>, sp: Span) -> Generics {
        Generics {
            params,
            where_clause: WhereClause { has_where_token: !preds.is_empty(), predicates: preds, span: sp },
            span: sp,
        }
    }
    pub fn generic_param(&self, name: Ident, bounds: GenericBounds) -> GenericParam {
        GenericParam {
            id: DUMMY_NODE_ID,
            ident: name,
            attrs: AttrVec::new(),
            bounds,
            is_placeholder: false,
            kind: GenericParamKind::Type { default: None },
            colon_span: None,
        }
    }
    pub fn where_bound(&self, ty: Box<Ty>, bounds: GenericBounds, sp: Span) -> WherePredicate {
        WherePredicate {
            attrs: AttrVec::new(),
            kind: WherePredicateKind::BoundPredicate(WhereBoundPredicate { bound_generic_params: ThinVec::new(), bounded_ty: ty, bounds }),
            id: DUMMY_NODE_ID,
            span: sp,
            is_placeholder: false,
        }
    }
    pub fn param(&self, pat: Box<Pat>, ty: Box<Ty>, sp: Span) -> Param {
        Param { attrs: AttrVec::new(), ty, pat, id: DUMMY_NODE_ID, span: sp, is_placeholder: false, has_const_keyword: false }
    }
    pub fn self_param(&self, kind: SelfKind, sp: Span) -> Param {
        Param::from_self(AttrVec::new(), respan(sp, kind), Ident::new(kw::SelfLower, sp))
    }
    #[allow(clippy::too_many_arguments)]
    pub fn fn_(
        &self,
        name: Ident,
        generics: Generics,
        params: ThinVec<Param>,
        ret: Option<Box<Ty>>,
        body: Option<Box<Block>>,
        is_async: bool,
        sp: Span,
    ) -> Box<Fn> {
        Box::new(Fn {
            defaultness: Defaultness::Implicit,
            ident: name,
            generics,
            sig: FnSig {
                header: FnHeader {
                    constness: Const::No,
                    coroutine_marker: if is_async {
                        Some(CoroutineMarker::new(CoroutineKind::Async, sp))
                    } else {
                        None
                    },
                    safety: Safety::Default,
                    ext: Extern::None,
                },
                decl: Box::new(FnDecl { inputs: params, output: self.ret_ty(ret, sp) }),
                span: sp,
            },
            contract: None,
            define_opaque: None,
            body,
            eii_impl: None,
        })
    }
    pub fn vis(&self, public: bool, sp: Span) -> Visibility {
        Visibility { kind: if public { VisibilityKind::Public } else { VisibilityKind::Inherited }, span: sp.shrink_to_lo() }
    }
    pub fn item(&self, kind: ItemKind, attrs: AttrVec, public: bool, sp: Span) -> Box<Item> {
        Box::new(Item { attrs, id: DUMMY_NODE_ID, span: sp, vis: self.vis(public, sp), kind, tokens: None })
    }
    pub fn assoc(&self, kind: AssocItemKind, public: bool, sp: Span) -> Box<AssocItem> {
        Box::new(Item { attrs: AttrVec::new(), id: DUMMY_NODE_ID, span: sp, vis: self.vis(public, sp), kind, tokens: None })
    }
    pub fn field_def(&self, name: Option<Ident>, ty: Box<Ty>, public: bool, sp: Span) -> FieldDef {
        FieldDef {
            attrs: AttrVec::new(),
            id: DUMMY_NODE_ID,
            span: sp,
            vis: self.vis(public, sp),
            extras: None,
            ident: name,
            ty,
            is_placeholder: false,
        }
    }
    pub fn variant(&self, name: Ident, data: VariantData, disr: Option<PExpr>, sp: Span) -> Variant {
        Variant {
            attrs: AttrVec::new(),
            id: DUMMY_NODE_ID,
            span: sp,
            vis: self.vis(false, sp),
            ident: name,
            data,
            disr_expr: disr.map(|value| AnonConst { id: DUMMY_NODE_ID, value }),
            is_placeholder: false,
        }
    }
    pub fn impl_(&self, generics: Generics, trait_path: Option<Path>, self_ty: Box<Ty>, mut items: ThinVec<Box<AssocItem>>, sp: Span) -> Box<Item> {
        // the items of a trait impl have the trait's visibility (`public func` in a conformance)
        if trait_path.is_some() {
            for it in items.iter_mut() {
                it.vis = self.vis(false, it.span);
            }
        }
        self.item(
            ItemKind::Impl(Impl {
                generics,
                constness: Const::No,
                of_trait: trait_path.map(|path| {
                    Box::new(TraitImplHeader {
                        defaultness: Defaultness::Implicit,
                        safety: Safety::Default,
                        polarity: ImplPolarity::Positive,
                        trait_ref: TraitRef { path, ref_id: DUMMY_NODE_ID },
                    })
                }),
                self_ty,
                items,
            }),
            AttrVec::new(),
            false,
            sp,
        )
    }
    pub fn trait_(&self, name: Ident, generics: Generics, bounds: GenericBounds, items: ThinVec<Box<AssocItem>>, public: bool, sp: Span) -> Box<Item> {
        self.item(
            ItemKind::Trait(Box::new(Trait {
                impl_restriction: ImplRestriction { kind: RestrictionKind::Unrestricted, span: sp },
                constness: Const::No,
                safety: Safety::Default,
                is_auto: IsAuto::No,
                ident: name,
                generics,
                bounds,
                items,
            })),
            AttrVec::new(),
            public,
            sp,
        )
    }
    pub fn assoc_type(&self, name: Ident, bounds: GenericBounds, ty: Option<Box<Ty>>, sp: Span) -> Box<AssocItem> {
        self.assoc(
            AssocItemKind::Type(Box::new(TyAlias {
                defaultness: Defaultness::Implicit,
                ident: name,
                generics: self.generics(ThinVec::new(), ThinVec::new(), sp),
                after_where_clause: WhereClause { has_where_token: false, predicates: ThinVec::new(), span: sp },
                bounds,
                ty,
            })),
            false,
            sp,
        )
    }
    pub fn type_alias(&self, name: Ident, generics: Generics, ty: Box<Ty>, public: bool, sp: Span) -> Box<Item> {
        self.item(
            ItemKind::TyAlias(Box::new(TyAlias {
                defaultness: Defaultness::Implicit,
                ident: name,
                generics,
                after_where_clause: WhereClause { has_where_token: false, predicates: ThinVec::new(), span: sp },
                bounds: ThinVec::new(),
                ty: Some(ty),
            })),
            AttrVec::new(),
            public,
            sp,
        )
    }
    pub fn use_glob(&self, segs: &[&str], sp: Span) -> Box<Item> {
        self.item(ItemKind::Use(UseTree { prefix: self.global_path(segs, sp), kind: UseTreeKind::Glob(sp) }), AttrVec::new(), false, sp)
    }
    pub fn use_simple(&self, path: Path, sp: Span) -> Box<Item> {
        self.item(ItemKind::Use(UseTree { prefix: path, kind: UseTreeKind::Simple(None) }), AttrVec::new(), false, sp)
    }

    // ───────────────────────────── attributes
    /// `#[name(a, b)]` (outer) or `#![name(a, b)]` (inner)
    pub fn attr_list(&self, sess: &rustc_session::Session, name: &str, args: &[&str], inner: bool, sp: Span) -> Attribute {
        let mut tts = vec![];
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                tts.push(self.tok(TokenKind::Comma, sp));
            }
            // allow paths like `std::fmt::Debug` / `rustfmt::skip`
            for (j, seg) in a.split("::").enumerate() {
                if j > 0 {
                    tts.push(self.tok(TokenKind::PathSep, sp));
                }
                tts.push(self.tok_ident(seg, sp));
            }
        }
        let item = AttrItem {
            unsafety: Safety::Default,
            path: self.path(&[name], sp),
            args: AttrArgs::Delimited(DelimArgs {
                dspan: DelimSpan::from_single(sp),
                delim: Delimiter::Parenthesis,
                tokens: TokenStream::new(tts),
            }),
            span: sp,
        };
        rustc_ast::attr::mk_attr_from_item(
            &sess.psess.attr_id_generator,
            item,
            None,
            if inner { AttrStyle::Inner } else { AttrStyle::Outer },
            sp,
        )
    }
    /// `#[name]` (outer) or `#![name]` (inner)
    pub fn attr_word(&self, sess: &rustc_session::Session, name: &str, inner: bool, sp: Span) -> Attribute {
        let item = AttrItem { unsafety: Safety::Default, path: self.path(&[name], sp), args: AttrArgs::Empty, span: sp };
        rustc_ast::attr::mk_attr_from_item(&sess.psess.attr_id_generator, item, None, if inner { AttrStyle::Inner } else { AttrStyle::Outer }, sp)
    }
}

/// Escape a decoded string so it is valid as the *source text* of a Rust string literal
/// (what `token::Lit::symbol` holds).
pub fn escape_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            c if c.is_control() => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}
