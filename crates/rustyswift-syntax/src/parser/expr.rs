//! Expressions: Pratt parsing of binary operators, prefix/postfix operators, primaries.

use super::Parser;
use crate::ast::*;
use crate::diag::Diagnostic;
use crate::span::Span;
use crate::token::{Fixity, Keyword, Op, StrLit, StrSeg, Token, TokenKind};

// Precedence levels (higher binds tighter), from Swift's standard precedence groups. They are
// ten thousand apart so that chains of a program's `precedencegroup`s fit between two of them
// (`OperatorDecls::table` halves the gap for each group declared between two others).
pub(crate) type Prec = u32;
const PREC_ASSIGN: Prec = 10_000;
const PREC_TERNARY: Prec = 20_000;
const PREC_OR: Prec = 30_000;
const PREC_AND: Prec = 40_000;
const PREC_CMP: Prec = 50_000;
const PREC_NIL: Prec = 60_000;
const PREC_CAST: Prec = 70_000;
const PREC_RANGE: Prec = 80_000;
const PREC_ADD: Prec = 90_000;
const PREC_MUL: Prec = 100_000;
const PREC_SHIFT: Prec = 110_000;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Assoc {
    Left,
    Right,
    None,
}

#[derive(Clone, Copy)]
enum Infix {
    Bin(BinOp),
    Assign(AssignOp),
    Ternary,
    Cast,
    /// a custom operator (its name is the token's)
    Custom,
}

/// The precedence of one of Swift's standard precedence groups, by name.
pub(crate) fn standard_group(name: &str) -> Option<(Prec, Assoc)> {
    Some(match name {
        "AssignmentPrecedence" => (PREC_ASSIGN, Assoc::Right),
        "TernaryPrecedence" => (PREC_TERNARY, Assoc::Right),
        // (Swift's `DefaultPrecedence` is only known to be above the ternary operator)
        "DefaultPrecedence" => (PREC_TERNARY + 5_000, Assoc::None),
        "LogicalDisjunctionPrecedence" => (PREC_OR, Assoc::Left),
        "LogicalConjunctionPrecedence" => (PREC_AND, Assoc::Left),
        "ComparisonPrecedence" => (PREC_CMP, Assoc::None),
        "NilCoalescingPrecedence" => (PREC_NIL, Assoc::Right),
        "CastingPrecedence" => (PREC_CAST, Assoc::None),
        "RangeFormationPrecedence" => (PREC_RANGE, Assoc::None),
        "AdditionPrecedence" => (PREC_ADD, Assoc::Left),
        "MultiplicationPrecedence" => (PREC_MUL, Assoc::Left),
        "BitwiseShiftPrecedence" => (PREC_SHIFT, Assoc::None),
        _ => return None,
    })
}

struct InfixInfo {
    kind: Infix,
    prec: Prec,
    assoc: Assoc,
    /// The operator is lexed as prefix/postfix because of asymmetric whitespace.
    misspaced: bool,
}

/// Binary meaning of an operator token.
fn binary_op(op: Op) -> Option<(Infix, Prec, Assoc)> {
    use Assoc::*;
    use Infix::*;
    Some(match op {
        Op::Shl => (Bin(BinOp::Shl), PREC_SHIFT, None),
        Op::Shr => (Bin(BinOp::Shr), PREC_SHIFT, None),
        Op::Star => (Bin(BinOp::Mul), PREC_MUL, Left),
        Op::Slash => (Bin(BinOp::Div), PREC_MUL, Left),
        Op::Percent => (Bin(BinOp::Rem), PREC_MUL, Left),
        Op::Amp => (Bin(BinOp::BitAnd), PREC_MUL, Left),
        Op::Plus => (Bin(BinOp::Add), PREC_ADD, Left),
        Op::Minus => (Bin(BinOp::Sub), PREC_ADD, Left),
        Op::Pipe => (Bin(BinOp::BitOr), PREC_ADD, Left),
        Op::Caret => (Bin(BinOp::BitXor), PREC_ADD, Left),
        Op::HalfOpen => (Bin(BinOp::RangeHalfOpen), PREC_RANGE, None),
        Op::Closed => (Bin(BinOp::RangeClosed), PREC_RANGE, None),
        Op::QuestionQuestion => (Bin(BinOp::NilCoalesce), PREC_NIL, Right),
        Op::EqEq => (Bin(BinOp::Eq), PREC_CMP, None),
        Op::Ne => (Bin(BinOp::Ne), PREC_CMP, None),
        Op::Identical => (Bin(BinOp::Identical), PREC_CMP, None),
        Op::NotIdentical => (Bin(BinOp::NotIdentical), PREC_CMP, None),
        Op::TildeEq => (Bin(BinOp::PatternMatch), PREC_CMP, None),
        Op::Lt => (Bin(BinOp::Lt), PREC_CMP, None),
        Op::Le => (Bin(BinOp::Le), PREC_CMP, None),
        Op::Gt => (Bin(BinOp::Gt), PREC_CMP, None),
        Op::Ge => (Bin(BinOp::Ge), PREC_CMP, None),
        Op::AndAnd => (Bin(BinOp::And), PREC_AND, Left),
        Op::OrOr => (Bin(BinOp::Or), PREC_OR, Left),
        Op::Question => (Ternary, PREC_TERNARY, Right),
        Op::Assign => (Assign(AssignOp::Assign), PREC_ASSIGN, Right),
        Op::PlusEq => (Assign(AssignOp::Add), PREC_ASSIGN, Right),
        Op::MinusEq => (Assign(AssignOp::Sub), PREC_ASSIGN, Right),
        Op::StarEq => (Assign(AssignOp::Mul), PREC_ASSIGN, Right),
        Op::SlashEq => (Assign(AssignOp::Div), PREC_ASSIGN, Right),
        Op::PercentEq => (Assign(AssignOp::Rem), PREC_ASSIGN, Right),
        Op::AmpEq => (Assign(AssignOp::BitAnd), PREC_ASSIGN, Right),
        Op::PipeEq => (Assign(AssignOp::BitOr), PREC_ASSIGN, Right),
        Op::CaretEq => (Assign(AssignOp::BitXor), PREC_ASSIGN, Right),
        Op::ShlEq => (Assign(AssignOp::Shl), PREC_ASSIGN, Right),
        Op::ShrEq => (Assign(AssignOp::Shr), PREC_ASSIGN, Right),
        Op::AmpPlus => (Bin(BinOp::WrapAdd), PREC_ADD, Left),
        Op::AmpMinus => (Bin(BinOp::WrapSub), PREC_ADD, Left),
        Op::AmpStar => (Bin(BinOp::WrapMul), PREC_MUL, Left),
        Op::AmpShl => (Bin(BinOp::MaskShl), PREC_SHIFT, None),
        Op::AmpShr => (Bin(BinOp::MaskShr), PREC_SHIFT, None),
        Op::AmpPlusEq => (Assign(AssignOp::WrapAdd), PREC_ASSIGN, Right),
        Op::AmpMinusEq => (Assign(AssignOp::WrapSub), PREC_ASSIGN, Right),
        Op::AmpStarEq => (Assign(AssignOp::WrapMul), PREC_ASSIGN, Right),
        Op::Tilde | Op::Bang | Op::Arrow => return Option::None,
    })
}

fn group_name(prec: Prec) -> &'static str {
    match prec {
        PREC_CMP => "comparison operators",
        PREC_RANGE => "range operators",
        PREC_CAST => "casts",
        PREC_SHIFT => "shift operators",
        _ => "these operators",
    }
}

pub(crate) fn mk(kind: ExprKind, span: Span) -> Expr {
    Expr { kind, span }
}

/// A use of a custom operator: a call of its function (`a <> b` is `__op_lt_gt(a, b)`).
fn operator_call(op: &str, fixity: Fixity, op_span: Span, args: Vec<Expr>, span: Span) -> Expr {
    let callee = mk(ExprKind::Ident(Ident { name: crate::token::operator_fn_name(op, fixity), span: op_span }, vec![]), op_span);
    let args = args.into_iter().map(|value| Arg { label: None, span: value.span, value }).collect();
    mk(ExprKind::Call(Box::new(callee), args), span)
}

impl<'a> Parser<'a> {
    /// A full expression; clears restrictions.
    pub(crate) fn parse_expr(&mut self) -> Expr {
        self.with_ntc(false, |p| p.parse_binary(0))
    }

    /// An expression in condition position: trailing closures are not allowed.
    pub(crate) fn parse_expr_nc(&mut self) -> Expr {
        self.with_ntc(true, |p| p.parse_binary(0))
    }

    /// Can the current token start an expression?
    pub(crate) fn at_expr_start(&self) -> bool {
        let t = self.tok();
        match &t.kind {
            TokenKind::Ident { .. }
            | TokenKind::Dollar(_)
            | TokenKind::Backslash
            | TokenKind::Underscore
            | TokenKind::Int(_)
            | TokenKind::Float(_)
            | TokenKind::Str(_)
            | TokenKind::Char(_)
            | TokenKind::Period
            | TokenKind::LParen
            | TokenKind::LBracket
            | TokenKind::LBrace => true,
            TokenKind::Keyword(k) => matches!(
                k,
                Keyword::True | Keyword::False | Keyword::Nil | Keyword::SelfValue | Keyword::SelfType | Keyword::Try | Keyword::If | Keyword::Switch
            ),
            TokenKind::Op(_, Fixity::Prefix) => true,
            _ => false,
        }
    }

    /// Is the contextual keyword at `nth(0)` followed by an operand on the same line?
    /// (`consume x`, `await f()`, but not `consume(x)` or `copy = 1`).
    fn contextual_prefix_applies(&self) -> bool {
        let next = self.nth(1);
        if next.at_line_start {
            return false;
        }
        match &next.kind {
            TokenKind::Ident { .. }
            | TokenKind::Dollar(_)
            | TokenKind::Int(_)
            | TokenKind::Float(_)
            | TokenKind::Str(_)
            | TokenKind::Char(_) => true,
            TokenKind::Keyword(k) => matches!(k, Keyword::SelfValue | Keyword::Super | Keyword::SelfType | Keyword::True | Keyword::False | Keyword::Nil | Keyword::Try),
            TokenKind::Op(_, Fixity::Prefix) | TokenKind::CustomOp(_, Fixity::Prefix) => true,
            // `consume (x)` is a keyword + operand, `consume(x)` is a call
            TokenKind::LParen | TokenKind::LBracket => !next.left_bound,
            _ => false,
        }
    }

    /// Classify the current token as an infix operator, if it is one.
    fn peek_infix(&self) -> Option<InfixInfo> {
        let t = self.tok();
        match &t.kind {
            TokenKind::Keyword(Keyword::As | Keyword::Is) => Some(InfixInfo { kind: Infix::Cast, prec: PREC_CAST, assoc: Assoc::None, misspaced: false }),
            TokenKind::CustomOp(name, fix) => {
                let (prec, assoc) = self.custom_infix(name);
                match fix {
                    Fixity::Binary => Some(InfixInfo { kind: Infix::Custom, prec, assoc, misspaced: false }),
                    Fixity::Prefix if !t.at_line_start => Some(InfixInfo { kind: Infix::Custom, prec, assoc, misspaced: true }),
                    _ => None,
                }
            }
            TokenKind::Op(op, fix) => {
                let (kind, prec, assoc) = binary_op(*op)?;
                // In conditions `a && let x = y` is a misspelled `,`: stop here.
                if *op == Op::AndAnd
                    && self.no_trailing_closure
                    && matches!(self.nth(1).kind, TokenKind::Keyword(Keyword::Let | Keyword::Var | Keyword::Case))
                {
                    return None;
                }
                match fix {
                    Fixity::Binary => Some(InfixInfo { kind, prec, assoc, misspaced: false }),
                    // `a -b`: a prefix operator right after an operand on the same line.
                    Fixity::Prefix if !t.at_line_start && *op != Op::Question => Some(InfixInfo { kind, prec, assoc, misspaced: true }),
                    // `a- b`: postfix-looking binary operator.
                    Fixity::Postfix if !matches!(op, Op::Question | Op::Bang | Op::Closed) => {
                        Some(InfixInfo { kind, prec, assoc, misspaced: true })
                    }
                    _ => None,
                }
            }
            _ => None,
        }
    }

    pub(crate) fn parse_binary(&mut self, min: Prec) -> Expr {
        let outer = self.take_height();
        let mut lhs = self.parse_prefixed(min);
        let mut last_nonassoc: Option<(Prec, Span)> = None;
        let mut links = 0;
        while let Some(info) = self.peek_infix() {
            if info.prec < min {
                break;
            }
            if info.misspaced {
                self.err_misspaced_binary();
            }
            if let Some((p, prev_sp)) = last_nonassoc
                && p == info.prec {
                    self.err_chained(p, prev_sp);
                }
            let op_tok = self.bump();
            last_nonassoc = if info.assoc == Assoc::None { Some((info.prec, op_tok.span)) } else { None };
            let lo = lhs.span;
            lhs = match info.kind {
                Infix::Cast => self.parse_cast_rest(lhs, op_tok.is_kw(Keyword::Is)),
                Infix::Ternary => self.parse_ternary_rest(lhs, op_tok.span, info.prec),
                Infix::Bin(op) => {
                    let next_min = if info.assoc == Assoc::Right { info.prec } else { info.prec + 1 };
                    let rhs = self.parse_binary_nested(next_min);
                    mk(ExprKind::Binary(op, Box::new(lhs), Box::new(rhs)), lo.to(self.prev_span))
                }
                Infix::Assign(op) => {
                    let rhs = self.parse_binary_nested(info.prec);
                    mk(ExprKind::Assign(op, Box::new(lhs), Box::new(rhs)), lo.to(self.prev_span))
                }
                // `a <> b`: a call of the operator's function, `__op_lt_gt(a, b)`
                Infix::Custom => {
                    let next_min = if info.assoc == Assoc::Right { info.prec } else { info.prec + 1 };
                    let rhs = self.parse_binary_nested(next_min);
                    let name = match &op_tok.kind {
                        TokenKind::CustomOp(n, _) => n.clone(),
                        _ => String::new(),
                    };
                    operator_call(&name, Fixity::Binary, op_tok.span, vec![lhs, rhs], lo.to(self.prev_span))
                }
            };
            lhs = self.chain_link(&mut links, lhs);
        }
        self.hang_below(outer, 0);
        lhs
    }

    /// `parse_binary` for an operand that nests (a right operand, a ternary branch, the
    /// operand of `try`/`await`): right-associative chains (`a ?? b ?? …`, `a = b = …`,
    /// `c ? x : c ? y : …`) and prefix runs (`try try …`) count against `MAX_DEPTH`.
    fn parse_binary_nested(&mut self, min: Prec) -> Expr {
        self.nested(|p| p.parse_binary(min), |sp| mk(ExprKind::Error, sp))
    }

    #[inline(never)]
    fn parse_cast_rest(&mut self, lhs: Expr, is: bool) -> Expr {
        let lo = lhs.span;
        let mut kind = if is { CastKind::Is } else { CastKind::As };
        if kind == CastKind::As {
            match self.tok().kind {
                TokenKind::Op(Op::Question, Fixity::Postfix) => {
                    self.bump();
                    kind = CastKind::AsOptional;
                }
                TokenKind::Op(Op::Bang, Fixity::Postfix) => {
                    self.bump();
                    kind = CastKind::AsForce;
                }
                _ => {}
            }
        }
        let ty = self.parse_type();
        mk(ExprKind::Cast(Box::new(lhs), kind, ty), lo.to(self.prev_span))
    }

    #[inline(never)]
    fn parse_ternary_rest(&mut self, cond: Expr, q: Span, prec: Prec) -> Expr {
        let lo = cond.span;
        let mid = Box::new(self.with_ntc(false, |p| p.parse_binary_nested(0)));
        let rhs = if self.check(TokenKind::Colon) {
            self.bump();
            self.parse_binary_nested(prec)
        } else {
            self.err_ternary_colon(q);
            mk(ExprKind::Error, self.prev_span)
        };
        mk(ExprKind::Ternary(Box::new(cond), mid, Box::new(rhs)), lo.to(self.prev_span))
    }

    #[cold]
    #[inline(never)]
    fn err_misspaced_binary(&mut self) {
        let span = self.span();
        let text = self.token_text(self.tok());
        let d = Diagnostic::error(span, format!("`{text}` is used as a binary operator but has whitespace on one side only"))
            .with_label(span, "add whitespace on both sides (or remove it on both sides)")
            .with_note("in rustyswift, as in Swift, whitespace decides whether an operator is prefix, postfix or binary");
        self.emit(d);
    }

    #[cold]
    #[inline(never)]
    fn err_chained(&mut self, prec: Prec, prev_sp: Span) {
        let span = self.span();
        let d = Diagnostic::error(span, format!("{} cannot be chained", group_name(prec)))
            .with_label(prev_sp, "first operator")
            .with_label(span, "second operator")
            .with_note("these operators are non-associative; use parentheses or split the expression (`a < b && b < c`)");
        self.emit(d);
    }

    #[cold]
    #[inline(never)]
    fn err_ternary_colon(&mut self, q: Span) {
        if let Some(d) = self.build_expected_error() {
            let d = d.with_label(q, "ternary `?` needs a matching `:`");
            self.emit(d);
        }
    }

    #[cold]
    #[inline(never)]
    fn err_unary_space(&mut self) {
        let tok_span = self.span();
        let text = self.token_text(self.tok());
        let after = self.nth(1).span;
        let d = Diagnostic::error(tok_span, format!("unary operator `{text}` cannot be separated from its operand"))
            .with_suggestion(Span::new(tok_span.hi, after.lo), "", "remove the whitespace");
        self.emit(d);
    }

    /// `try`, `await`, `consume`/`copy`/`borrow`, then a unary expression.
    fn parse_prefixed(&mut self, min: Prec) -> Expr {
        let lo = self.span();
        if self.at_kw(Keyword::Try) {
            self.bump();
            let kind = match &self.tok().kind {
                TokenKind::Op(Op::Question, Fixity::Postfix) => {
                    self.bump();
                    TryKind::Optional
                }
                TokenKind::Op(Op::Bang, Fixity::Postfix) => {
                    self.bump();
                    TryKind::Force
                }
                _ => TryKind::Plain,
            };
            // `try` covers the whole binary expression to its right.
            let inner = self.parse_binary_nested(min);
            return mk(ExprKind::Try(kind, Box::new(inner)), lo.to(self.prev_span));
        }
        if self.at_contextual("await") && self.contextual_prefix_applies() {
            self.bump();
            let inner = self.parse_binary_nested(min);
            return mk(ExprKind::Await(Box::new(inner)), lo.to(self.prev_span));
        }
        let own = if self.at_contextual("consume") {
            Some(OwnershipOp::Consume)
        } else if self.at_contextual("copy") {
            Some(OwnershipOp::Copy)
        } else if self.at_contextual("borrow") {
            Some(OwnershipOp::Borrow)
        } else {
            None
        };
        if let Some(op) = own
            && self.contextual_prefix_applies() {
                self.bump();
                let inner = self.parse_unary();
                return mk(ExprKind::Ownership(op, Box::new(inner)), lo.to(self.prev_span));
            }
        self.parse_unary()
    }

    pub(crate) fn parse_unary(&mut self) -> Expr {
        if !self.enter() {
            let sp = self.span();
            self.leave();
            return mk(ExprKind::Error, sp);
        }
        let e = self.parse_unary_inner();
        self.leave();
        e
    }

    fn parse_unary_inner(&mut self) -> Expr {
        // `√x`: a custom prefix operator, `__opp_…(x)`
        if let TokenKind::CustomOp(name, Fixity::Prefix) = &self.tok().kind {
            let name = name.clone();
            let t = self.bump();
            let operand = self.parse_unary();
            let span = t.span.to(self.prev_span);
            return operator_call(&name, Fixity::Prefix, t.span, vec![operand], span);
        }
        // `xs[...]`: the unbounded range, as a whole subscript argument
        if matches!(self.tok().kind, TokenKind::Op(Op::Closed, _)) && self.nth(1).kind == TokenKind::RBracket {
            let t = self.bump();
            return mk(ExprKind::Range(None, None, true), t.span);
        }
        if let TokenKind::Op(op, fix) = self.tok().kind {
            let prefix_ok = matches!(op, Op::Minus | Op::Plus | Op::Bang | Op::Tilde | Op::Amp | Op::HalfOpen | Op::Closed);
            if fix == Fixity::Prefix || (fix == Fixity::Binary && prefix_ok && !self.nth(1).at_line_start && self.can_start_operand(1)) {
                return self.parse_prefix_op(op, fix, prefix_ok);
            }
        }
        self.parse_postfix()
    }

    #[inline(never)]
    fn parse_prefix_op(&mut self, op: Op, fix: Fixity, prefix_ok: bool) -> Expr {
        let lo = self.span();
        if fix == Fixity::Binary {
            self.err_unary_space();
        }
        if !prefix_ok {
            let text = self.token_text(self.tok());
            self.error_here(format!("`{text}` is not a prefix operator"));
            self.bump();
            return self.parse_unary();
        }
        self.bump();
        let operand = Box::new(self.parse_unary());
        let span = lo.to(self.prev_span);
        let kind = match op {
            Op::Minus => ExprKind::Unary(UnOp::Neg, operand),
            Op::Plus => ExprKind::Unary(UnOp::Plus, operand),
            Op::Bang => ExprKind::Unary(UnOp::Not, operand),
            Op::Tilde => ExprKind::Unary(UnOp::BitNot, operand),
            Op::Amp => ExprKind::InOut(operand),
            Op::HalfOpen => ExprKind::Range(None, Some(operand), false),
            _ => ExprKind::Range(None, Some(operand), true),
        };
        mk(kind, span)
    }

    /// `\.name.count`, `\Person.address?.city`, `\[Int].[0]`: a key path. Its closure is the
    /// function a key path is where a function is expected (SE-0249): `{ $0.name.count }` (with a
    /// root type, `{ (r: Person) in r.address?.city }`); `key_path` keeps the components for a
    /// key path used as a value (`KeyPath<Root, Value>`, `lower/key_path.rs`).
    fn parse_key_path(&mut self) -> Expr {
        let outer = self.take_height();
        let e = self.parse_key_path_chain();
        self.hang_below(outer, 0);
        e
    }

    fn parse_key_path_chain(&mut self) -> Expr {
        let lo = self.span();
        self.bump(); // `\`
        let root_ty = match &self.tok().kind {
            // (the root is a type whatever its spelling: `\person.name` for `struct person`)
            TokenKind::Ident { .. } if matches!(self.nth(1).kind, TokenKind::Period) => {
                let name = self.bump_name();
                let span = name.span;
                Some(Type { kind: TypeKind::Path(vec![PathSegment { name, generic_args: vec![] }]), span })
            }
            // `\Box<Int>.value`
            TokenKind::Ident { .. } if matches!(self.nth(1).kind, TokenKind::Op(Op::Lt, _)) => {
                let name = self.bump_name();
                let generic_args = self.try_parse_expr_generic_args().unwrap_or_default();
                let span = name.span.to(self.prev_span);
                Some(Type { kind: TypeKind::Path(vec![PathSegment { name, generic_args }]), span })
            }
            // `\[Int].[0]`, `\(Int, String).0`
            TokenKind::LBracket | TokenKind::LParen => Some(self.parse_type()),
            _ => None,
        };
        let root = Ident { name: "__key_path_root".into(), span: lo };
        let mut e = match &root_ty {
            Some(_) => mk(ExprKind::Ident(root.clone(), vec![]), lo),
            None => mk(ExprKind::Dollar(0, lo), lo),
        };
        let mut components = vec![];
        let mut links = 0;
        loop {
            let tok = self.tok().clone();
            match &tok.kind {
                TokenKind::Period => {
                    self.bump();
                    if let TokenKind::Int(text) = &self.tok().kind {
                        let name = Ident { name: text.clone(), span: self.span() };
                        self.bump();
                        components.push(KeyPathComponent::Member(name.clone()));
                        e = mk(ExprKind::Member(Box::new(e), name), lo.to(self.prev_span));
                    } else if matches!(self.tok().kind, TokenKind::LBracket) && components.is_empty() {
                        // `\.[0]`: the `[` is handled on the next turn
                        continue;
                    } else if !self.at_name_like() {
                        self.expect_thing("member name");
                        self.error_expected();
                        return mk(ExprKind::Error, lo);
                    } else if matches!(self.tok().kind, TokenKind::Keyword(Keyword::SelfValue)) {
                        components.push(KeyPathComponent::SelfRef(self.bump().span));
                    } else {
                        let name = self.bump_name();
                        components.push(KeyPathComponent::Member(name.clone()));
                        e = mk(ExprKind::Member(Box::new(e), name), lo.to(self.prev_span));
                    }
                }
                TokenKind::LBracket if !tok.at_line_start => {
                    let open = self.bump().span;
                    let args = self.parse_arg_list(TokenKind::RBracket, open);
                    components.push(KeyPathComponent::Subscript(args.clone(), open.to(self.prev_span)));
                    e = mk(ExprKind::Subscript(Box::new(e), args), lo.to(self.prev_span));
                }
                TokenKind::Op(Op::Question, Fixity::Postfix) if !components.is_empty() => {
                    self.bump();
                    components.push(KeyPathComponent::Optional(tok.span));
                    e = mk(ExprKind::OptionalChain(Box::new(e)), lo.to(self.prev_span));
                }
                TokenKind::Op(Op::Bang, Fixity::Postfix) if !components.is_empty() => {
                    self.bump();
                    components.push(KeyPathComponent::Force(tok.span));
                    e = mk(ExprKind::ForceUnwrap(Box::new(e)), lo.to(self.prev_span));
                }
                _ => break,
            }
            e = self.chain_link(&mut links, e);
        }
        if components.is_empty() {
            let d = Diagnostic::error(lo.to(self.prev_span), "a key path needs a property: `\\.name` or `\\Type.name`");
            self.emit(d);
            return mk(ExprKind::Error, lo);
        }
        let span = lo.to(self.prev_span);
        let key_path = Some(Box::new(KeyPathExpr { root: root_ty.clone(), components, call_arg: false, span }));
        let params = root_ty.map(|t| vec![ClosureParam { name: Some(root), mode: ParamMode::Owned, ty: Some(t), span: lo }]);
        let body = Block { stmts: vec![Stmt { kind: StmtKind::Expr(e), span }], span };
        let closure = Closure { key_path, global_actor: None, sendable: false, captures: vec![], params, effects: Default::default(), ret: None, body };
        mk(ExprKind::Closure(Box::new(closure)), span)
    }

    /// Can `nth(n)` start an operand (used for `- x` recovery)?
    fn can_start_operand(&self, n: usize) -> bool {
        matches!(
            self.nth(n).kind,
            TokenKind::Ident { .. }
                | TokenKind::Dollar(_)
                | TokenKind::Int(_)
                | TokenKind::Float(_)
                | TokenKind::LParen
                | TokenKind::Keyword(Keyword::SelfValue | Keyword::True | Keyword::False)
        )
    }

    fn parse_postfix(&mut self) -> Expr {
        let outer = self.take_height();
        let e = self.parse_primary();
        self.parse_postfix_rest(e, outer)
    }

    /// The rest of `parse_postfix`, which is on the parser's recursion (keeping its frame small).
    #[inline(never)]
    fn parse_postfix_rest(&mut self, e: Expr, outer: u32) -> Expr {
        let e = if matches!(e.kind, ExprKind::If(_) | ExprKind::Switch(_)) { e } else { self.parse_postfix_suffixes(e) };
        self.hang_below(outer, 0);
        e
    }

    #[inline(never)]
    fn parse_postfix_suffixes(&mut self, mut e: Expr) -> Expr {
        let mut links = 0;
        loop {
            let tok = self.tok().clone();
            let lo = e.span;
            match &tok.kind {
                TokenKind::Period => {
                    self.bump();
                    match &self.tok().kind {
                        TokenKind::Ident { .. } | TokenKind::Keyword(_) => {
                            // `w. count`: Swift's error (whitespace goes before the `.`)
                            if self.span().lo > tok.span.hi {
                                let msg = if self.tok().at_line_start { "expected member name following `.`" } else { "extraneous whitespace after `.` is not permitted" };
                                let d = Diagnostic::error(tok.span, msg)
                                    .with_suggestion(Span::new(tok.span.hi, self.span().lo), "", "remove the whitespace");
                                self.emit(d);
                            }
                            let name = self.bump_name();
                            e = mk(ExprKind::Member(Box::new(e), name), lo.to(self.prev_span));
                            // `std.collections.BTreeMap<String, Int>()`, `mpsc.channel<Int>()` (#442)
                            if is_plain_path(&e)
                                && let Some(generics) = self.try_parse_expr_generic_args()
                            {
                                e = mk(ExprKind::Specialize(Box::new(e), generics), lo.to(self.prev_span));
                            }
                        }
                        TokenKind::Int(text) => {
                            let name = Ident { name: text.clone(), span: self.span() };
                            self.bump();
                            e = mk(ExprKind::Member(Box::new(e), name), lo.to(self.prev_span));
                        }
                        _ => {
                            self.error_member_name(tok.span);
                            return mk(ExprKind::Error, lo.to(self.prev_span));
                        }
                    }
                }
                // `Cell.init(rawValue:)`, `f(_:with:)`: a function named with its argument labels,
                // as a value: the closure `{ f($0, with: $1) }`
                TokenKind::LParen if !tok.at_line_start && self.compound_name_ahead() => {
                    self.bump(); // (
                    let mut args = vec![];
                    while !self.eat(TokenKind::RParen) {
                        let t = self.bump();
                        let label = match &t.kind {
                            TokenKind::Ident { name, .. } => Some(Ident { name: name.clone(), span: t.span }),
                            TokenKind::Keyword(k) => Some(Ident { name: k.as_str().to_string(), span: t.span }),
                            _ => None,
                        };
                        self.bump(); // :
                        let i = args.len() as u32;
                        args.push(Arg { label, value: mk(ExprKind::Dollar(i, t.span), t.span), span: t.span });
                    }
                    let span = lo.to(self.prev_span);
                    let call = mk(ExprKind::Call(Box::new(init_callee(e)), args), span);
                    let body = Block { stmts: vec![Stmt { kind: StmtKind::Expr(call), span }], span };
                    let closure = Closure { key_path: None, global_actor: None, sendable: false, captures: vec![], params: None, effects: Effects::default(), ret: None, body };
                    e = mk(ExprKind::Closure(Box::new(closure)), span);
                }
                TokenKind::LParen if !tok.at_line_start => {
                    let mut args = self.parse_call_args();
                    mark_key_path_args(&e, &mut args);
                    let had_closure = self.trailing_closure_allowed();
                    if had_closure {
                        self.parse_trailing_closures(&mut args);
                    }
                    e = mk(ExprKind::Call(Box::new(init_callee(e)), args), lo.to(self.prev_span));
                    if had_closure && self.at(&TokenKind::LBrace) {
                        break;
                    }
                }
                TokenKind::LBracket if !tok.at_line_start => {
                    let open = self.bump().span;
                    let args = self.parse_arg_list(TokenKind::RBracket, open);
                    e = mk(ExprKind::Subscript(Box::new(e), args), lo.to(self.prev_span));
                }
                TokenKind::LBrace if self.trailing_closure_allowed() && is_callable(&e) => {
                    let mut args = Vec::new();
                    self.parse_trailing_closures(&mut args);
                    e = mk(ExprKind::Call(Box::new(init_callee(e)), args), lo.to(self.prev_span));
                    if self.at(&TokenKind::LBrace) {
                        break;
                    }
                }
                TokenKind::Op(Op::Question, Fixity::Postfix) => {
                    self.bump();
                    e = mk(ExprKind::OptionalChain(Box::new(e)), lo.to(self.prev_span));
                }
                // `x\n#if DEBUG\n.traced()\n#endif`: the active branch's member accesses (Swift 5.5)
                TokenKind::Hash if self.at_postfix_if_config() => {
                    let base = e.clone();
                    e = self.parse_if_config(|p| p.parse_postfix_suffixes(base.clone())).unwrap_or(e);
                }
                // `n°`: a custom postfix operator, `__opq_…(n)`
                TokenKind::CustomOp(name, Fixity::Postfix) => {
                    let name = name.clone();
                    self.bump();
                    e = operator_call(&name, Fixity::Postfix, tok.span, vec![e], lo.to(self.prev_span));
                }
                TokenKind::Op(Op::Bang, Fixity::Postfix) => {
                    self.bump();
                    e = mk(ExprKind::ForceUnwrap(Box::new(e)), lo.to(self.prev_span));
                }
                TokenKind::Op(Op::Closed, Fixity::Postfix) => {
                    self.bump();
                    return mk(ExprKind::Range(Some(Box::new(e)), None, true), lo.to(self.prev_span));
                }
                TokenKind::Op(Op::HalfOpen, Fixity::Postfix) => {
                    self.bump();
                    let d = Diagnostic::error(tok.span, "`..<` needs an upper bound")
                        .with_suggestion(tok.span, "...", "use `...` for a range without an upper bound");
                    self.emit(d);
                    return mk(ExprKind::Range(Some(Box::new(e)), None, true), lo.to(self.prev_span));
                }
                _ => break,
            }
            e = self.chain_link(&mut links, e);
        }
        e
    }

    fn trailing_closure_allowed(&self) -> bool {
        let t = self.tok();
        t.kind == TokenKind::LBrace
            && !t.at_line_start
            && !self.no_trailing_closure
            // `var x = make() { didSet { … } }`: property observers, not a trailing closure
            && !(self.nth(1).is_contextual("willSet") || self.nth(1).is_contextual("didSet"))
    }

    /// `{ ... }` then any number of `label: { ... }`.
    fn parse_trailing_closures(&mut self, args: &mut Vec<Arg>) {
        let c = self.parse_closure();
        args.push(Arg { label: None, span: c.span, value: c });
        loop {
            let is_labeled = matches!(self.tok().kind, TokenKind::Ident { .. } | TokenKind::Underscore)
                && self.nth(1).kind == TokenKind::Colon
                && self.nth(2).kind == TokenKind::LBrace;
            if !is_labeled {
                break;
            }
            let label_tok = self.bump();
            let label = match &label_tok.kind {
                TokenKind::Ident { name, .. } => Some(Ident { name: name.clone(), span: label_tok.span }),
                _ => None,
            };
            self.bump(); // :
            let c = self.parse_closure();
            args.push(Arg { label, span: label_tok.span.to(c.span), value: c });
        }
    }

    /// `( args )` for a call; current token is `(`.
    pub(crate) fn parse_call_args(&mut self) -> Vec<Arg> {
        let open = self.bump().span;
        self.parse_arg_list(TokenKind::RParen, open)
    }

    /// Comma separated `[label:] expr` up to `close` (consumed).
    pub(crate) fn parse_arg_list(&mut self, close: TokenKind, open: Span) -> Vec<Arg> {
        let mut args = Vec::new();
        self.parse_arg_list_into(&mut args, close, open);
        args
    }

    /// Returns true if the list had a trailing comma.
    fn parse_arg_list_into(&mut self, args: &mut Vec<Arg>, close: TokenKind, open: Span) -> bool {
        let saved = std::mem::replace(&mut self.no_trailing_closure, false);
        let trailing = self.parse_arg_list_loop(args, &close, open);
        self.no_trailing_closure = saved;
        trailing
    }

    fn parse_arg_list_loop(&mut self, args: &mut Vec<Arg>, close: &TokenKind, open: Span) -> bool {
        let mut trailing_comma = false;
        loop {
            if self.eat(close.clone()) {
                return trailing_comma;
            }
            let start = self.progress_marker();
            let nd = self.diags.len();
            let arg = self.parse_arg();
            args.push(arg);
            if self.diags.len() > nd {
                self.recover_to(&[TokenKind::Comma, close.clone()]);
            }
            if self.eat(TokenKind::Comma) {
                trailing_comma = self.at(close);
                continue;
            }
            if !self.expect_closing(close.clone(), open) {
                // missing `,` between arguments? continue if an expression follows
                if self.at_expr_start() && !self.tok().at_line_start && self.progress_marker() != start {
                    continue;
                }
                self.recover_to(std::slice::from_ref(close));
                self.eat(close.clone());
            }
            return false;
        }
    }

    fn parse_arg(&mut self) -> Arg {
        let lo = self.span();
        // `label: value`
        let label = if (self.at_name_like() || self.at(&TokenKind::Underscore)) && self.nth(1).kind == TokenKind::Colon {
            let id = if self.at(&TokenKind::Underscore) {
                self.bump();
                None
            } else {
                Some(self.bump_name())
            };
            self.bump(); // :
            id
        } else {
            None
        };
        // `case <pattern>`: a Rust macro's pattern argument (`#matches(x, case .some(1))`, #427)
        if label.is_none() && self.at_kw(Keyword::Case) {
            self.bump();
            let pat = self.parse_pattern();
            let span = lo.to(self.prev_span);
            return Arg { label, value: mk(ExprKind::CasePattern(Box::new(pat)), span), span };
        }
        // a custom operator as a function value (`reduce(M.empty, <>)`): `{ $0 <> $1 }`
        if let TokenKind::CustomOp(name, _) = &self.tok().kind
            && matches!(self.nth(1).kind, TokenKind::Comma | TokenKind::RParen)
        {
            let name = name.clone();
            let sp = self.bump().span;
            let d = |i: u32| mk(ExprKind::Dollar(i, sp), sp);
            let body = operator_call(&name, Fixity::Binary, sp, vec![d(0), d(1)], sp);
            let c = Closure {
                key_path: None,
                global_actor: None,
                sendable: false,
                captures: vec![],
                params: None,
                effects: Effects::default(),
                ret: None,
                body: Block { stmts: vec![Stmt { kind: StmtKind::Expr(body), span: sp }], span: sp },
            };
            return Arg { label, value: mk(ExprKind::Closure(Box::new(c)), sp), span: lo.to(sp) };
        }
        // operator reference `reduce(0, +)`, `sorted(by: <)`
        if let TokenKind::Op(op, _) = self.tok().kind
            && matches!(self.nth(1).kind, TokenKind::Comma | TokenKind::RParen)
            && op != Op::Amp
        {
            return match binary_op(op) {
                Some((Infix::Bin(b), ..)) if !matches!(b, BinOp::NilCoalesce | BinOp::RangeClosed | BinOp::RangeHalfOpen) => {
                    let sp = self.bump().span;
                    Arg { label, value: mk(ExprKind::OperatorRef(b), sp), span: lo.to(sp) }
                }
                _ => {
                    let sp = self.err_operator_ref(op);
                    Arg { label, value: mk(ExprKind::Error, sp), span: lo.to(sp) }
                }
            };
        }
        let value = self.parse_expr();
        Arg { label, span: lo.to(self.prev_span), value }
    }

    #[cold]
    #[inline(never)]
    fn err_operator_ref(&mut self, op: Op) -> Span {
        let sp = self.span();
        let d = Diagnostic::error(sp, format!("operator references like `{}` are not supported", op.as_str()))
            .with_suggestion(sp, format!("{{ $0 {} $1 }}", op.as_str()), "use a closure");
        self.emit(d);
        self.bump();
        sp
    }

    // ───────────────────────────────────────────────────────── primary

    fn parse_primary(&mut self) -> Expr {
        let tok = self.tok().clone();
        let lo = tok.span;
        match &tok.kind {
            TokenKind::Int(text) => {
                self.bump();
                mk(ExprKind::Int(text.clone()), lo)
            }
            TokenKind::Float(text) => {
                self.bump();
                mk(ExprKind::Float(text.clone()), lo)
            }
            TokenKind::Str(lit) => {
                self.bump();
                let parts = self.lower_str(lit);
                mk(ExprKind::Str(parts), lo)
            }
            TokenKind::Char(c) => {
                self.bump();
                mk(ExprKind::Char(*c), lo)
            }
            TokenKind::Keyword(Keyword::True) => {
                self.bump();
                mk(ExprKind::Bool(true), lo)
            }
            TokenKind::Keyword(Keyword::False) => {
                self.bump();
                mk(ExprKind::Bool(false), lo)
            }
            TokenKind::Keyword(Keyword::Nil) => {
                self.bump();
                mk(ExprKind::Nil, lo)
            }
            TokenKind::Keyword(Keyword::SelfValue) => {
                self.bump();
                mk(ExprKind::SelfValue, lo)
            }
            TokenKind::Keyword(Keyword::SelfType) => {
                self.bump();
                mk(ExprKind::SelfType, lo)
            }
            TokenKind::Keyword(Keyword::If) => self.parse_if_expr(),
            TokenKind::Keyword(Keyword::Switch) => self.parse_switch_expr(),
            TokenKind::Ident { name, .. } => {
                self.bump();
                let id = Ident { name: name.clone(), span: lo };
                let generics = self.try_parse_expr_generic_args().unwrap_or_default();
                mk(ExprKind::Ident(id, generics), lo.to(self.prev_span))
            }
            TokenKind::Dollar(n) => {
                self.bump();
                mk(ExprKind::Dollar(*n, lo), lo)
            }
            TokenKind::Backslash => self.parse_key_path(),
            TokenKind::Hash => self.parse_pound(),
            TokenKind::Underscore => {
                self.bump();
                mk(ExprKind::Discard, lo)
            }
            TokenKind::Period => {
                self.bump();
                if self.at_name_like() {
                    let name = self.bump_name();
                    mk(ExprKind::ImplicitMember(name), lo.to(self.prev_span))
                } else if let TokenKind::Int(text) = &self.tok().kind {
                    let text = text.clone();
                    let sp = lo.to(self.span());
                    let d = Diagnostic::error(sp, "floating-point literals must have a digit before the `.`")
                        .with_suggestion(sp, format!("0.{text}"), "add a leading zero");
                    self.emit(d);
                    self.bump();
                    mk(ExprKind::Float(format!("0.{text}")), sp)
                } else {
                    self.error_member_name(lo);
                    mk(ExprKind::Error, lo)
                }
            }
            TokenKind::LParen => self.parse_paren_or_tuple(),
            TokenKind::LBracket => self.parse_array_or_dict(),
            TokenKind::LBrace => {
                if self.no_trailing_closure {
                    self.expect_thing("expression");
                    self.error_expected();
                    return mk(ExprKind::Error, lo.shrink_to_lo());
                }
                self.parse_closure()
            }
            TokenKind::Keyword(Keyword::Super) => {
                self.bump();
                if !matches!(self.tok().kind, TokenKind::Period | TokenKind::LBracket) {
                    self.error(lo, "expected '.' or '[' after 'super'");
                    return mk(ExprKind::Error, lo);
                }
                mk(ExprKind::Super, lo)
            }
            _ => {
                self.expect_thing("expression");
                self.error_expected();
                mk(ExprKind::Error, lo.shrink_to_lo())
            }
        }
    }

    /// `#name`, `#path.name` (#427): a Rust macro's name (the call's `(…)` is parsed as for any
    /// callee) or one of Swift's own forms (`#line`, `#function`). `#if` is an error here.
    fn parse_pound(&mut self) -> Expr {
        let hash = self.bump().span;
        if self.span().lo != hash.hi || !self.at_name_like() {
            self.error(hash, "expected a macro name directly after `#`, such as `#vec(1, 2)`");
            return mk(ExprKind::Error, hash);
        }
        let first = self.bump_name();
        if matches!(first.name.as_str(), "elseif" | "else" | "endif") {
            if self.if_config_depth > 0 {
                // the end of the `#if` branch this expression is in: leave it to `parse_if_config`
                self.pos -= 2;
                self.split = None;
                self.prev_span = hash;
                self.expect_thing("expression");
                self.error_expected();
                return mk(ExprKind::Error, hash.shrink_to_lo());
            }
            self.error(hash.to(first.span), "unexpected conditional compilation block terminator");
            return mk(ExprKind::Error, hash.to(first.span));
        }
        if first.name == "if" {
            // an `#if` block where an expression is expected: parsed (for its errors), then dropped
            self.error(
                hash.to(first.span),
                "`#if` cannot be used as an expression; it goes around declarations, statements, switch cases or postfix member accesses",
            );
            // (back to the `#`, which `parse_if_config` starts at)
            self.pos -= 2;
            self.split = None;
            let _ = self.parse_if_config(|p| p.parse_stmt_list(super::stmt::ListEnd::Brace));
            return mk(ExprKind::Error, hash.to(self.prev_span));
        }
        // `#available(macOS 10.15, *)`: its arguments are not expressions
        if matches!(first.name.as_str(), "available" | "unavailable") {
            self.error(
                hash.to(first.span),
                format!("`#{}` is not available in RustySwift: it checks an Apple platform version, and RustySwift has none", first.name),
            );
            if self.at(&TokenKind::LParen) {
                let mut depth = 0;
                loop {
                    match self.tok().kind {
                        TokenKind::LParen => depth += 1,
                        TokenKind::RParen => depth -= 1,
                        TokenKind::Eof => break,
                        _ => {}
                    }
                    self.bump();
                    if depth == 0 {
                        break;
                    }
                }
            }
            return mk(ExprKind::Error, hash.to(self.prev_span));
        }
        let mut path = vec![first];
        // a path is a Rust macro's: Swift's own forms are single names (`#line.description`)
        if !SWIFT_POUND_FORMS.contains(&path[0].name.as_str()) {
            while self.at(&TokenKind::Period) && self.span().lo == self.prev_span.hi && matches!(self.nth(1).kind, TokenKind::Ident { .. } | TokenKind::Keyword(_)) {
                self.bump();
                path.push(self.bump_name());
            }
        }
        let function = (path.len() == 1 && path[0].name == "function").then(|| self.fn_names.last().cloned()).flatten();
        mk(ExprKind::Macro(MacroName { path, function }), hash.to(self.prev_span))
    }

    /// Speculatively parse `<T, U>` after an identifier in expression position. Accepted
    /// only if the closing `>` is followed by a token that disambiguates (Swift's rule).
    pub(crate) fn try_parse_expr_generic_args(&mut self) -> Option<Vec<Type>> {
        if !self.at_op(Op::Lt) {
            return None;
        }
        let starts_type = matches!(
            self.nth(1).kind,
            TokenKind::Ident { .. } | TokenKind::Keyword(Keyword::SelfType) | TokenKind::LBracket | TokenKind::LParen | TokenKind::Op(Op::Tilde, _)
        );
        if !starts_type {
            return None;
        }
        let snap = self.snapshot();
        self.speculating += 1;
        self.bump(); // <
        let mut args = Vec::new();
        let mut ok = true;
        loop {
            let ty = self.parse_type();
            args.push(ty);
            if self.diags.len() > snap.ndiags {
                ok = false;
                break;
            }
            if self.eat(TokenKind::Comma) {
                continue;
            }
            break;
        }
        ok = ok && self.eat_gt() && self.diags.len() == snap.ndiags && self.generic_args_follow_ok();
        self.speculating -= 1;
        if ok {
            Some(args)
        } else {
            self.restore(snap);
            None
        }
    }

    fn generic_args_follow_ok(&self) -> bool {
        let t = self.tok();
        t.at_line_start
            || matches!(
                t.kind,
                TokenKind::RParen
                    | TokenKind::RBracket
                    | TokenKind::RBrace
                    | TokenKind::LBrace
                    | TokenKind::Comma
                    | TokenKind::Semi
                    | TokenKind::Colon
                    | TokenKind::Period
                    | TokenKind::Eof
                    | TokenKind::LParen
                    | TokenKind::LBracket
                    | TokenKind::Op(Op::Question | Op::Bang, Fixity::Postfix)
                    | TokenKind::Op(Op::Amp, _)
            )
    }

    fn parse_paren_or_tuple(&mut self) -> Expr {
        let open = self.bump().span;
        if self.eat(TokenKind::RParen) {
            return mk(ExprKind::Tuple(vec![]), open.to(self.prev_span));
        }
        let mut args = Vec::new();
        let trailing = self.parse_arg_list_into(&mut args, TokenKind::RParen, open);
        let span = open.to(self.prev_span);
        if args.len() == 1 && args[0].label.is_none() && !trailing
            && let Some(a) = args.pop() {
                return mk(ExprKind::Paren(Box::new(a.value)), span);
            }
        mk(ExprKind::Tuple(args), span)
    }

    fn parse_array_or_dict(&mut self) -> Expr {
        let open = self.bump().span;
        if self.at(&TokenKind::Colon) && self.nth(1).kind == TokenKind::RBracket {
            self.bump();
            self.bump();
            return mk(ExprKind::Dictionary(vec![]), open.to(self.prev_span));
        }
        if self.eat(TokenKind::RBracket) {
            return mk(ExprKind::Array(vec![]), open.to(self.prev_span));
        }
        self.with_ntc(false, |p| {
            let first = p.parse_expr();
            if p.eat(TokenKind::Colon) {
                let v = p.parse_expr();
                let mut entries = vec![(first, v)];
                loop {
                    if !p.eat(TokenKind::Comma) {
                        break;
                    }
                    if p.at(&TokenKind::RBracket) {
                        break;
                    }
                    let mark = p.progress_marker();
                    let k = p.parse_expr();
                    let v = if p.expect(TokenKind::Colon) { p.parse_expr() } else { mk(ExprKind::Error, p.prev_span) };
                    entries.push((k, v));
                    if p.progress_marker() == mark {
                        break;
                    }
                }
                if !p.expect_closing(TokenKind::RBracket, open) {
                    p.recover_to(&[TokenKind::RBracket]);
                    p.eat(TokenKind::RBracket);
                }
                mk(ExprKind::Dictionary(entries), open.to(p.prev_span))
            } else {
                let mut elems = vec![first];
                loop {
                    if !p.eat(TokenKind::Comma) {
                        break;
                    }
                    if p.at(&TokenKind::RBracket) {
                        break;
                    }
                    let mark = p.progress_marker();
                    elems.push(p.parse_expr());
                    if p.progress_marker() == mark {
                        break;
                    }
                }
                if !p.expect_closing(TokenKind::RBracket, open) {
                    p.recover_to(&[TokenKind::RBracket]);
                    p.eat(TokenKind::RBracket);
                }
                mk(ExprKind::Array(elems), open.to(p.prev_span))
            }
        })
    }

    // ───────────────────────────────────────────────────────── strings

    pub(crate) fn lower_str(&mut self, lit: &StrLit) -> Vec<StrPart> {
        let mut parts: Vec<StrPart> = Vec::new();
        for seg in &lit.segments {
            match seg {
                StrSeg::Lit(s) => match parts.last_mut() {
                    Some(StrPart::Lit(prev)) => prev.push_str(s),
                    _ => parts.push(StrPart::Lit(s.clone())),
                },
                StrSeg::Interp { tokens, span } => {
                    let e = self.parse_interpolation(tokens.clone(), *span);
                    parts.push(StrPart::Interp(e));
                }
            }
        }
        if parts.is_empty() {
            parts.push(StrPart::Lit(String::new()));
        }
        parts
    }

    fn parse_interpolation(&mut self, tokens: Vec<Token>, span: Span) -> Expr {
        let mut sub = Parser::new(self.src, self.base, tokens);
        sub.fn_names = self.fn_names.clone();
        // (the enclosing file's operators: `"\(2 <> 3 + 4)"` groups as it does outside)
        sub.custom_ops = self.custom_ops.clone();
        sub.depth = self.depth;
        sub.prev_span = Span::new(span.lo, span.lo + 2);
        if sub.at_eof() {
            self.error(span, "empty string interpolation");
            return mk(ExprKind::Error, span);
        }
        let mut e = sub.parse_expr();
        // `\(x, format: ".2")`: `String(x, format: ".2")`, Rust's format spec (#427)
        if sub.at(&TokenKind::Comma) && matches!(&sub.nth(1).kind, TokenKind::Ident { name, .. } if name == "format") && sub.nth(2).kind == TokenKind::Colon {
            sub.bump();
            let label = sub.parse_ident();
            sub.bump();
            let spec = sub.parse_expr();
            let sp = e.span.to(spec.span);
            let callee = mk(ExprKind::Ident(Ident { name: "String".into(), span: e.span.shrink_to_lo() }, vec![]), e.span.shrink_to_lo());
            let args = vec![Arg { label: None, span: e.span, value: e }, Arg { label, span: spec.span, value: spec }];
            e = mk(ExprKind::Call(Box::new(callee), args), sp);
        }
        if !sub.at_eof() {
            if sub.at(&TokenKind::Comma) {
                let sp = sub.span();
                sub.error(sp, "string interpolation takes a single expression");
            } else {
                sub.expect_thing("`)`");
                sub.error_expected();
            }
        }
        self.diags.append(&mut sub.diags);
        e
    }

    // ───────────────────────────────────────────────────────── closures

    /// `{ [captures] (params) throws -> R in stmts }`
    pub(crate) fn parse_closure(&mut self) -> Expr {
        let open = self.bump().span;
        let mut closure = Closure { key_path: None, global_actor: None, sendable: false, captures: vec![], params: None, effects: Effects::default(), ret: None, body: Block { stmts: vec![], span: open } };
        // `{ @MainActor in … }`, `{ @Sendable (x: Int) -> Int in … }`: attributes before the
        // signature (a global actor isolates the closure; `@Sendable` changes nothing here)
        let mut attrs = 0;
        while self.nth(2 * attrs).kind == TokenKind::At && matches!(self.nth(2 * attrs + 1).kind, TokenKind::Ident { .. }) {
            attrs += 1;
        }
        if attrs > 0 && self.closure_signature_ahead_from(2 * attrs) {
            for _ in 0..attrs {
                self.bump();
                let t = self.bump();
                let TokenKind::Ident { name, .. } = t.kind else { unreachable!() };
                closure.sendable |= name == "Sendable";
                if name != "Sendable" && closure.global_actor.is_none() {
                    closure.global_actor = Some(Ident { name, span: t.span });
                }
            }
            if self.at_kw(Keyword::In) {
                self.bump();
            } else {
                self.parse_closure_signature(&mut closure);
            }
        } else if self.closure_signature_ahead() {
            self.parse_closure_signature(&mut closure);
        }
        let stmts = self.with_ntc(false, |p| p.parse_stmt_list(super::stmt::ListEnd::Brace));
        if !self.expect_closing(TokenKind::RBrace, open) {
            self.recover_to(&[TokenKind::RBrace]);
            self.eat(TokenKind::RBrace);
        }
        let span = open.to(self.prev_span);
        closure.body = Block { stmts, span };
        mk(ExprKind::Closure(Box::new(closure)), span)
    }

    /// At `(`: only argument labels follow, each with its colon, up to `)` (`(rawValue:)`,
    /// `(_:with:)`): a compound function name, not a call.
    fn compound_name_ahead(&self) -> bool {
        let mut i = 1;
        loop {
            match &self.nth(i).kind {
                TokenKind::Ident { .. } | TokenKind::Keyword(_) | TokenKind::Underscore if self.nth(i + 1).kind == TokenKind::Colon => i += 2,
                TokenKind::RParen => return i > 1,
                _ => return false,
            }
            if i > 64 {
                return false;
            }
        }
    }

    /// Bounded lookahead: does a closure signature (ending in `in`) follow the `{`?
    fn closure_signature_ahead(&self) -> bool {
        self.closure_signature_ahead_from(0)
    }

    /// `closure_signature_ahead` after `start` tokens of attributes (`@MainActor`); then a
    /// bare `in` is a signature too.
    fn closure_signature_ahead_from(&self, start: usize) -> bool {
        let mut i = start;
        let skip_group = |i: &mut usize| -> bool {
            let mut depth = 0i32;
            loop {
                match self.nth(*i).kind {
                    TokenKind::LParen | TokenKind::LBracket => depth += 1,
                    TokenKind::RParen | TokenKind::RBracket => {
                        depth -= 1;
                        if depth == 0 {
                            *i += 1;
                            return true;
                        }
                    }
                    TokenKind::LBrace | TokenKind::RBrace | TokenKind::Eof => return false,
                    _ => {}
                }
                *i += 1;
                if *i > 256 {
                    return false;
                }
            }
        };
        if self.nth(i).kind == TokenKind::LBracket && !skip_group(&mut i) {
            return false;
        }
        match self.nth(i).kind {
            TokenKind::LParen => {
                if !skip_group(&mut i) {
                    return false;
                }
            }
            TokenKind::Ident { .. } | TokenKind::Underscore => {
                i += 1;
                while self.nth(i).kind == TokenKind::Comma && matches!(self.nth(i + 1).kind, TokenKind::Ident { .. } | TokenKind::Underscore) {
                    i += 2;
                }
            }
            TokenKind::Keyword(Keyword::In) if i > 0 => return true,
            _ => return false,
        }
        // effects and return type, then `in`
        let mut depth = 0i32;
        for _ in 0..128 {
            let t = self.nth(i);
            match &t.kind {
                TokenKind::Keyword(Keyword::In) if depth == 0 => return true,
                TokenKind::Keyword(Keyword::Throws | Keyword::SelfType | Keyword::Rethrows) => {}
                TokenKind::Ident { .. } | TokenKind::Period | TokenKind::Comma | TokenKind::Colon | TokenKind::Underscore => {}
                TokenKind::Op(Op::Arrow | Op::Lt | Op::Gt | Op::Shr | Op::Question | Op::Bang | Op::Amp | Op::Tilde, _) => {}
                TokenKind::LParen | TokenKind::LBracket => depth += 1,
                TokenKind::RParen | TokenKind::RBracket => {
                    depth -= 1;
                    if depth < 0 {
                        return false;
                    }
                }
                _ => return false,
            }
            i += 1;
        }
        false
    }

    fn parse_closure_signature(&mut self, c: &mut Closure) {
        // capture list
        if self.at(&TokenKind::LBracket) {
            let open = self.bump().span;
            loop {
                if self.eat(TokenKind::RBracket) {
                    break;
                }
                let mut ownership = None;
                if (self.at_contextual("weak") || self.at_contextual("unowned")) && !matches!(self.nth(1).kind, TokenKind::Comma | TokenKind::RBracket) {
                    let t = self.bump();
                    ownership = Some(if t.is_contextual("weak") { RefOwnership::Weak } else { RefOwnership::Unowned });
                    if t.is_contextual("unowned") && self.at(&TokenKind::LParen) && self.nth(2).kind == TokenKind::RParen {
                        self.bump();
                        if self.tok().is_contextual("unsafe") {
                            ownership = Some(RefOwnership::UnownedUnsafe);
                        }
                        self.bump();
                        self.bump();
                    }
                }
                if self.at_kw(Keyword::SelfValue) {
                    let t = self.bump();
                    c.captures.push(Capture { ownership, name: Ident { name: "self".into(), span: t.span } });
                } else if let Some(id) = self.parse_ident() {
                    if self.at_op(Op::Assign) {
                        let sp = self.span();
                        self.error(sp, "capture initializers (`[x = expr]`) are not supported; bind the value with `let` before the closure");
                        self.bump();
                        let _ = self.parse_expr();
                    }
                    c.captures.push(Capture { ownership, name: id });
                }
                if self.eat(TokenKind::Comma) {
                    continue;
                }
                if !self.expect_closing(TokenKind::RBracket, open) {
                    self.recover_to(&[TokenKind::RBracket, TokenKind::Keyword(Keyword::In)]);
                    self.eat(TokenKind::RBracket);
                    break;
                }
                break;
            }
        }
        // parameters
        let mut params = Vec::new();
        if self.at(&TokenKind::LParen) {
            let open = self.bump().span;
            loop {
                if self.eat(TokenKind::RParen) {
                    break;
                }
                let mark = self.progress_marker();
                if let Some(p) = self.parse_closure_param() {
                    params.push(p);
                }
                if self.eat(TokenKind::Comma) {
                    if self.progress_marker() == mark {
                        break;
                    }
                    continue;
                }
                if !self.expect_closing(TokenKind::RParen, open) {
                    self.recover_to(&[TokenKind::RParen, TokenKind::Keyword(Keyword::In)]);
                    self.eat(TokenKind::RParen);
                }
                break;
            }
            c.params = Some(params);
        } else if matches!(self.tok().kind, TokenKind::Ident { .. } | TokenKind::Underscore) {
            loop {
                let t = self.bump();
                let name = match &t.kind {
                    TokenKind::Ident { name, .. } => Some(Ident { name: name.clone(), span: t.span }),
                    _ => None,
                };
                params.push(ClosureParam { name, mode: ParamMode::Owned, ty: None, span: t.span });
                if self.at(&TokenKind::Comma) && matches!(self.nth(1).kind, TokenKind::Ident { .. } | TokenKind::Underscore) {
                    self.bump();
                    continue;
                }
                break;
            }
            c.params = Some(params);
        }
        c.effects = self.parse_effects();
        if self.eat_op(Op::Arrow) {
            c.ret = Some(self.parse_type());
        }
        if !self.expect_kw(Keyword::In) {
            self.recover_to(&[TokenKind::Keyword(Keyword::In)]);
            self.eat_kw(Keyword::In);
        }
    }

    fn parse_closure_param(&mut self) -> Option<ClosureParam> {
        let lo = self.span();
        let first = self.tok().clone();
        let name = match &first.kind {
            TokenKind::Ident { name, .. } => Some(Ident { name: name.clone(), span: first.span }),
            TokenKind::Underscore => None,
            _ => {
                self.expect_thing("parameter name");
                self.error_expected();
                return None;
            }
        };
        self.bump();
        // `(_ x: Int)`: a label followed by the name; closures ignore labels
        let name = match &self.tok().kind {
            TokenKind::Ident { name: n, .. } => {
                let id = Ident { name: n.clone(), span: self.span() };
                self.bump();
                Some(id)
            }
            TokenKind::Underscore => {
                self.bump();
                None
            }
            _ => name,
        };
        let mut mode = ParamMode::Owned;
        let mut ty = None;
        if self.eat(TokenKind::Colon) {
            let sendable;
            (mode, sendable) = self.parse_param_mode_sendable();
            let mut t = self.parse_type();
            if sendable {
                super::ty::mark_sendable(&mut t);
            }
            ty = Some(t);
        }
        Some(ClosureParam { name, mode, ty, span: lo.to(self.prev_span) })
    }

    /// `inout` / `borrowing` / `consuming` before a parameter type.
    /// Also says whether `@Sendable` was written before it (it belongs to the parameter's
    /// function type: `f: @escaping @Sendable () -> Void`).
    pub(crate) fn parse_param_mode_sendable(&mut self) -> (ParamMode, bool) {
        // `@escaping` changes nothing here: every stored closure is boxed and `move`
        // (`@autoclosure` is recorded by the parameter parser)
        let mut sendable = false;
        while self.at(&TokenKind::At) && (self.nth(1).is_contextual("escaping") || self.nth(1).is_contextual("Sendable") || self.nth(1).is_contextual("autoclosure")) {
            self.bump();
            sendable |= self.bump().is_contextual("Sendable");
        }
        (self.parse_param_mode_rest(), sendable)
    }

    fn parse_param_mode_rest(&mut self) -> ParamMode {
        if self.eat_kw(Keyword::Inout) {
            return ParamMode::Inout;
        }
        let starts_type = |t: &Token| !t.at_line_start && matches!(t.kind, TokenKind::Ident { .. } | TokenKind::LParen | TokenKind::LBracket | TokenKind::Keyword(Keyword::SelfType));
        if self.at_contextual("borrowing") && starts_type(self.nth(1)) {
            self.bump();
            return ParamMode::Borrowing;
        }
        if self.at_contextual("consuming") && starts_type(self.nth(1)) {
            self.bump();
            return ParamMode::Consuming;
        }
        ParamMode::Owned
    }

    /// `async`, `throws`, `throws(E)`.
    pub(crate) fn parse_effects(&mut self) -> Effects {
        let mut fx = Effects::default();
        if self.check_contextual("async") {
            self.bump();
            fx.is_async = true;
        }
        if self.at_kw(Keyword::Rethrows) {
            self.bump();
            fx.throws = Some(None);
            fx.rethrows = true;
        } else if self.eat_kw(Keyword::Throws) {
            if self.at(&TokenKind::LParen) && !self.tok().at_line_start {
                let open = self.bump().span;
                let ty = self.parse_type();
                if !self.expect_closing(TokenKind::RParen, open) {
                    self.recover_to(&[TokenKind::RParen]);
                    self.eat(TokenKind::RParen);
                }
                fx.throws = Some(Some(Box::new(ty)));
            } else {
                fx.throws = Some(None);
            }
        }
        if self.at_contextual("async") && fx.throws.is_some() {
            let sp = self.span();
            self.error(sp, "`async` must precede `throws`");
            self.bump();
            fx.is_async = true;
        }
        fx
    }
}

/// Expressions a trailing closure may follow.
fn is_callable(e: &Expr) -> bool {
    matches!(
        e.kind,
        ExprKind::Ident(..)
            | ExprKind::Member(..)
            | ExprKind::Call(..)
            | ExprKind::Subscript(..)
            | ExprKind::ImplicitMember(_)
            | ExprKind::SelfType
            | ExprKind::Dollar(..)
            | ExprKind::ForceUnwrap(_)
            | ExprKind::OptionalChain(_)
    )
}

/// `a.b.c`: a `Member` chain over a name, with no generic arguments or calls in between.
fn is_plain_path(e: &Expr) -> bool {
    match &e.kind {
        ExprKind::Ident(_, g) => g.is_empty(),
        ExprKind::Member(b, _) => is_plain_path(b),
        _ => false,
    }
}

/// `Point.init(x: 1)` is `Point(x: 1)`: an initializer named explicitly on a type (written with
/// a capital, or `Self`), not `self.init` / `super.init` in an initializer.
fn init_callee(e: Expr) -> Expr {
    fn type_like(e: &Expr) -> bool {
        match &e.kind {
            ExprKind::Ident(id, _) => id.name.starts_with(|c: char| c.is_ascii_uppercase()),
            ExprKind::Member(b, n) => n.name.starts_with(|c: char| c.is_ascii_uppercase()) && type_like(b),
            ExprKind::Specialize(b, _) => type_like(b),
            _ => false,
        }
    }
    match e.kind {
        ExprKind::Member(b, n) if n.name == "init" && type_like(&b) => *b,
        kind => Expr { kind, span: e.span },
    }
}

/// The `#` forms that are Swift's own, not a Rust macro (#427).
pub const SWIFT_POUND_FORMS: &[&str] = &[
    "line", "column", "file", "filePath", "fileID", "function", "dsohandle", "warning", "error", "available", "unavailable",
    "selector", "keyPath", "colorLiteral", "imageLiteral", "fileLiteral", "Preview", "externalMacro", "isolation",
    "sourceLocation", "expect", "require",
];

/// `f(\.name)`: a key path written as a call's argument is the function SE-0249 makes of it,
/// unless the parameter is a key path type (the lowering knows that). `print` takes `Any`: a
/// key path there is a value.
fn mark_key_path_args(callee: &Expr, args: &mut [Arg]) {
    if matches!(&callee.kind, ExprKind::Ident(id, _) if matches!(id.name.as_str(), "print" | "debugPrint")) {
        return;
    }
    for a in args {
        if let ExprKind::Closure(c) = &mut a.value.kind
            && let Some(kp) = &mut c.key_path
        {
            kp.call_arg = true;
        }
    }
}
