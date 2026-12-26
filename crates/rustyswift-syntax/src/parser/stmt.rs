//! Statements, blocks, conditions, `if`/`switch` expressions.

use super::expr::mk;
use super::Parser;
use crate::ast::*;
use crate::diag::Diagnostic;
use crate::token::{Keyword, Op, TokenKind};

/// What ends a statement list.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum ListEnd {
    /// top level of a file
    Eof,
    /// `}` of a block or closure
    Brace,
    /// a `switch` case body: `case`, `default` or `}`
    SwitchCase,
}

impl<'a> Parser<'a> {
    fn at_list_end(&self, end: ListEnd) -> bool {
        if self.at_if_config_clause_end() || (end == ListEnd::SwitchCase && self.at_if_config_of_cases()) {
            return true;
        }
        let t = self.tok();
        match t.kind {
            TokenKind::Eof => true,
            TokenKind::RBrace => end != ListEnd::Eof,
            TokenKind::Keyword(Keyword::Case | Keyword::Default) => end == ListEnd::SwitchCase,
            TokenKind::At => end == ListEnd::SwitchCase && self.nth(1).is_contextual("unknown"),
            _ => false,
        }
    }

    /// Parse statements (and local declarations) until the list end. Does not consume it.
    pub(crate) fn parse_stmt_list(&mut self, end: ListEnd) -> Vec<Stmt> {
        let mut stmts = Vec::new();
        loop {
            while self.eat(TokenKind::Semi) {}
            if self.at_list_end(end) {
                break;
            }
            if end == ListEnd::Eof && self.at(&TokenKind::RBrace) {
                self.error_here("unexpected closing delimiter `}`");
                self.bump();
                continue;
            }
            self.expected.clear();
            let start = self.progress_marker();
            let nd = self.diags.len();
            self.parse_stmt_into(&mut stmts, end);
            if self.diags.len() > nd {
                self.recover_to_stmt_end();
            } else {
                self.check_stmt_end(end);
            }
            if self.progress_marker() == start {
                // nothing was consumed: report (once) and skip the rest of the statement
                self.expect_thing("statement");
                self.error_expected();
                self.bump();
                self.recover_to_stmt_end();
            }
        }
        stmts
    }

    /// After a statement: the next token must be on a new line, or `;`, or end the list.
    fn check_stmt_end(&mut self, end: ListEnd) {
        let t = self.tok();
        if t.at_line_start || t.kind == TokenKind::Semi || self.at_list_end(end) {
            return;
        }
        if t.kind == TokenKind::RBrace {
            return;
        }
        let sp = self.span();
        let at = self.prev_span.shrink_to_hi();
        let prev_text = self.text(self.prev_span);
        let next_is_ident = self.at_ident();
        // Common habits from other languages.
        let d = match prev_text {
            "fn" | "def" | "fun" | "function" if next_is_ident => Diagnostic::error(self.prev_span, format!("unknown keyword `{prev_text}`"))
                .with_suggestion(self.prev_span, "func", "use `func` to declare a function"),
            "match" => Diagnostic::error(self.prev_span, "unknown keyword `match`").with_suggestion(self.prev_span, "switch", "use `switch` to match on a value"),
            "}" if self.at(&TokenKind::LBrace) => Diagnostic::error(sp, "unexpected `{` after a block")
                .with_note("trailing closures are not allowed in `if`, `guard`, `while`, `for` and `switch` heads; wrap the call in parentheses: `xs.filter({ ... })`"),
            "mut" if next_is_ident => Diagnostic::error(self.prev_span, "`let mut` is not valid rustyswift")
                .with_suggestion(self.prev_span.to(sp.shrink_to_lo()), "", "declare the binding with `var` instead of `let` to make it mutable"),
            // (at the end of the first statement, where the `;` goes, as Swift reports it)
            _ => Diagnostic::error(at, "consecutive statements on a line must be separated by `;`")
                .with_label(at, "expected `;` or a newline here")
                .with_suggestion(at, ";", "add `;`"),
        };
        self.emit(d);
        let key = (self.pos, sp.lo);
        self.last_err_pos = Some(key);
    }

    /// One statement or local declaration; declarations may expand to several items.
    pub(crate) fn parse_stmt_into(&mut self, out: &mut Vec<Stmt>, end: ListEnd) {
        // `#if os(Linux)` … `#endif` around statements and declarations: the active branch's
        if self.at_if_config() {
            if let Some(stmts) = self.parse_if_config(|p| p.parse_stmt_list(end)) {
                out.extend(stmts);
            }
            return;
        }
        if self.at_decl_start() {
            for item in self.parse_decl(super::item::DeclCtx::Local) {
                out.push(Stmt { span: item.span, kind: StmtKind::Item(Box::new(item)) });
            }
            return;
        }
        let s = self.parse_stmt();
        out.push(s);
    }

    /// Does the current token end a statement (for `return` / `break` operands)?
    fn at_stmt_terminator(&self) -> bool {
        let t = self.tok();
        t.at_line_start
            || matches!(t.kind, TokenKind::RBrace | TokenKind::Semi | TokenKind::Eof | TokenKind::RParen | TokenKind::Keyword(Keyword::Case | Keyword::Default))
    }

    pub(crate) fn parse_stmt(&mut self) -> Stmt {
        let lo = self.span();
        let tok = self.tok().clone();
        let kind = match &tok.kind {
            TokenKind::Keyword(Keyword::Return) => {
                self.bump();
                let value = if self.at_stmt_terminator() { None } else { Some(self.parse_expr()) };
                StmtKind::Return(value)
            }
            TokenKind::Keyword(Keyword::Throw) => {
                self.bump();
                if self.at_stmt_terminator() {
                    self.expect_thing("expression");
                    self.error_expected();
                    StmtKind::Throw(mk(ExprKind::Error, self.prev_span.shrink_to_hi()))
                } else {
                    StmtKind::Throw(self.parse_expr())
                }
            }
            TokenKind::Keyword(kw @ (Keyword::Break | Keyword::Continue)) => {
                let kw = *kw;
                self.bump();
                let label = if self.at_ident() && !self.tok().at_line_start { self.parse_ident() } else { None };
                if kw == Keyword::Break { StmtKind::Break(label) } else { StmtKind::Continue(label) }
            }
            TokenKind::Keyword(Keyword::Defer) => {
                self.bump();
                StmtKind::Defer(self.parse_block())
            }
            TokenKind::Keyword(Keyword::Guard) => {
                self.bump();
                let conds = self.parse_conditions();
                if !self.check_kw(Keyword::Else) {
                    if let Some(d) = self.build_expected_error() {
                        let d = d.with_note("`guard` must be followed by `else { ... }`");
                        self.emit(d);
                    }
                    let else_block = if self.at(&TokenKind::LBrace) { self.parse_block() } else { Block { stmts: vec![], span: self.span() } };
                    StmtKind::Guard { conds, else_block }
                } else {
                    self.bump();
                    let else_block = self.parse_block();
                    StmtKind::Guard { conds, else_block }
                }
            }
            TokenKind::Keyword(Keyword::While | Keyword::Repeat | Keyword::For) => return self.parse_loop(None, lo),
            TokenKind::Keyword(Keyword::Do) => self.parse_do(),
            TokenKind::Keyword(Keyword::If) => StmtKind::Expr(self.parse_if_expr()),
            TokenKind::Keyword(Keyword::Switch) => StmtKind::Expr(self.parse_switch_expr()),
            TokenKind::Keyword(Keyword::Fallthrough) => {
                self.bump();
                StmtKind::Fallthrough
            }
            TokenKind::Ident { name, .. }
                if self.nth(1).kind == TokenKind::Colon
                    && matches!(
                        self.nth(2).kind,
                        TokenKind::Keyword(Keyword::For | Keyword::While | Keyword::Repeat | Keyword::If | Keyword::Switch | Keyword::Do)
                    ) =>
            {
                let label = crate::ast::Ident { name: name.clone(), span: tok.span };
                self.bump();
                self.bump();
                let inner_lo = self.span();
                if matches!(self.tok().kind, TokenKind::Keyword(Keyword::For | Keyword::While | Keyword::Repeat)) {
                    let mut s = self.parse_loop(Some(label), inner_lo);
                    s.span = lo.to(s.span);
                    return s;
                }
                let inner = self.parse_stmt();
                StmtKind::Labeled(label, Box::new(inner))
            }
            _ => StmtKind::Expr(self.parse_expr()),
        };
        Stmt { kind, span: lo.to(self.prev_span) }
    }

    fn parse_loop(&mut self, label: Option<crate::ast::Ident>, lo: crate::span::Span) -> Stmt {
        let kw = self.bump();
        let kind = if kw.is_kw(Keyword::While) {
            let conds = self.parse_conditions();
            let body = self.parse_block();
            StmtKind::While { label, conds, body }
        } else if kw.is_kw(Keyword::Repeat) {
            let body = self.parse_block();
            let cond = if self.expect_kw(Keyword::While) { self.parse_expr_nc() } else { mk(ExprKind::Error, self.prev_span) };
            StmtKind::Repeat { label, body, cond }
        } else {
            // `for await x in s` / `for try await x in s`: kept as `seq` = `await s` / `try await s`
            let for_try = self.at_kw(Keyword::Try) && self.nth(1).is_contextual("await");
            if for_try {
                self.bump();
            }
            let for_await = self.at_contextual("await");
            let await_span = self.span();
            if for_await {
                self.bump();
            }
            let is_case = self.eat_kw(Keyword::Case);
            let var_lo = self.span();
            // `for var x in xs`: each element bound to a variable
            let is_var = !is_case && self.eat_kw(Keyword::Var);
            let mut pattern = if is_case { self.parse_pattern() } else { self.parse_irrefutable_pattern() };
            if is_var {
                let span = var_lo.to(pattern.span);
                pattern = Pattern { kind: PatternKind::Binding { is_let: false, inner: Box::new(pattern) }, span };
            }
            // `for case let k as Key in events`
            if is_case && self.eat_kw(Keyword::As) {
                let ty = self.parse_type();
                let span = pattern.span.to(ty.span);
                pattern = Pattern { kind: PatternKind::Cast(Box::new(pattern), ty), span };
            }
            if self.eat(TokenKind::Colon) {
                let ty = self.parse_type();
                let span = pattern.span.to(ty.span);
                pattern = Pattern { kind: PatternKind::Typed(Box::new(pattern), ty), span };
            }
            let seq = if self.expect_kw(Keyword::In) { self.parse_expr_nc() } else { mk(ExprKind::Error, self.prev_span) };
            let seq = if for_await {
                let sp = await_span.to(seq.span);
                let awaited = mk(ExprKind::Await(Box::new(seq)), sp);
                if for_try { mk(ExprKind::Try(TryKind::Plain, Box::new(awaited)), sp) } else { awaited }
            } else {
                seq
            };
            let where_clause = if self.eat_kw(Keyword::Where) { Some(self.parse_expr_nc()) } else { None };
            let body = self.parse_block();
            StmtKind::For { label, is_case, is_await: for_await, pattern, seq, where_clause, body }
        };
        Stmt { kind, span: lo.to(self.prev_span) }
    }

    fn parse_do(&mut self) -> StmtKind {
        self.bump(); // do
        if self.at_kw(Keyword::Throws) {
            let sp = self.span();
            self.error(sp, "`do throws` is not supported in rustyswift");
            let _ = self.parse_effects();
        }
        let body = self.parse_block();
        let mut catches = Vec::new();
        while self.at_kw(Keyword::Catch) {
            let lo = self.bump().span;
            let mut patterns = vec![];
            while !(self.at(&TokenKind::LBrace) || self.at_kw(Keyword::Where) || self.at_eof()) {
                let mark = self.progress_marker();
                let mut p = self.parse_pattern();
                // `catch let e as MyError`
                if self.eat_kw(Keyword::As) {
                    let ty = self.parse_type();
                    let span = p.span.to(ty.span);
                    p = Pattern { kind: PatternKind::Cast(Box::new(p), ty), span };
                }
                patterns.push(p);
                if !self.eat(TokenKind::Comma) || self.progress_marker() == mark {
                    break;
                }
            }
            let where_clause = if self.eat_kw(Keyword::Where) { Some(self.parse_expr_nc()) } else { None };
            let body = self.parse_block();
            catches.push(CatchClause { patterns, where_clause, body, span: lo.to(self.prev_span) });
        }
        StmtKind::Do { body, catches }
    }

    /// `{ stmts }`
    pub(crate) fn parse_block(&mut self) -> Block {
        let lo = self.span();
        if !self.check(TokenKind::LBrace) {
            self.error_expected();
            return Block { stmts: vec![], span: lo.shrink_to_lo() };
        }
        let open = self.bump().span;
        if !self.enter() {
            self.leave();
            self.recover_to(&[TokenKind::RBrace]);
            self.eat(TokenKind::RBrace);
            return Block { stmts: vec![], span: open.to(self.prev_span) };
        }
        let stmts = self.with_ntc(false, |p| p.parse_stmt_list(ListEnd::Brace));
        self.leave();
        self.expect_closing(TokenKind::RBrace, open);
        Block { stmts, span: open.to(self.prev_span) }
    }

    // ───────────────────────────────────────────────────────── conditions

    /// Comma separated condition list of `if` / `guard` / `while`.
    pub(crate) fn parse_conditions(&mut self) -> Vec<Condition> {
        let mut conds = Vec::new();
        loop {
            let mark = self.progress_marker();
            conds.push(self.parse_condition());
            if self.eat(TokenKind::Comma) {
                continue;
            }
            // `a && let x = b`: recover the misspelled `,`
            if self.at_op(Op::AndAnd) && matches!(self.nth(1).kind, TokenKind::Keyword(Keyword::Let | Keyword::Var | Keyword::Case)) {
                let sp = self.span();
                let d = Diagnostic::error(sp, "expected `,` joining parts of a multi-clause condition")
                    .with_suggestion(sp, ",", "replace `&&` with `,`");
                self.emit(d);
                self.bump();
                continue;
            }
            let _ = mark;
            break;
        }
        conds
    }

    fn parse_condition(&mut self) -> Condition {
        let lo = self.span();
        if self.at_kw(Keyword::Let) || self.at_kw(Keyword::Var) {
            let is_let = self.bump().is_kw(Keyword::Let);
            // `if let self` / `guard let self = self` (a `[weak self]` closure)
            let pattern = if self.at_kw(Keyword::SelfValue) {
                let t = self.bump();
                Pattern { kind: PatternKind::Ident(Ident { name: "self".into(), span: t.span }), span: t.span }
            } else {
                self.parse_irrefutable_pattern()
            };
            let ty = if self.eat(TokenKind::Colon) { Some(self.parse_type()) } else { None };
            let init = if self.eat_op(Op::Assign) {
                Some(self.parse_expr_nc())
            } else {
                if !matches!(pattern.kind, PatternKind::Ident(_)) {
                    self.check_op(Op::Assign);
                    self.error_expected();
                }
                None
            };
            return Condition::OptionalBinding { is_let, pattern, ty, init, span: lo.to(self.prev_span) };
        }
        if self.eat_kw(Keyword::Case) {
            let mut pattern = self.parse_pattern();
            // `if case let s as String = x`
            if self.eat_kw(Keyword::As) {
                let ty = self.parse_type();
                let span = pattern.span.to(ty.span);
                pattern = Pattern { kind: PatternKind::Cast(Box::new(pattern), ty), span };
            }
            let init = if self.expect_op_assign() { self.parse_expr_nc() } else { mk(ExprKind::Error, self.prev_span) };
            return Condition::Case { pattern, init, span: lo.to(self.prev_span) };
        }
        let e = self.parse_expr_nc();
        if let ExprKind::Assign(AssignOp::Assign, lhs, _) = &e.kind {
            let op_span = crate::span::Span::new(lhs.span.hi, lhs.span.hi);
            let d = Diagnostic::error(e.span, "assignment cannot be used as a condition")
                .with_label(op_span, "`=` assigns")
                .with_note("use `==` to compare values");
            self.emit(d);
        }
        Condition::Expr(e)
    }

    fn expect_op_assign(&mut self) -> bool {
        if self.eat_op(Op::Assign) {
            true
        } else {
            self.error_expected();
            false
        }
    }

    // ───────────────────────────────────────────────────────── if / switch

    /// `if c {…} else if d {…} … else {…}`. The `else if` chain is parsed with a loop (it can be
    /// long), then folded into nested `IfExpr`s; past `MAX_CHAIN` branches it is an error (#81).
    pub(crate) fn parse_if_expr(&mut self) -> Expr {
        let outer = self.take_height();
        let e = self.parse_if_chain();
        self.hang_below(outer, 0);
        e
    }

    fn parse_if_chain(&mut self) -> Expr {
        let mut arms = Vec::new();
        let mut links = 0;
        let mut else_branch = None;
        loop {
            let lo = self.bump().span; // if
            // the `n`th arm hangs `n` levels down the folded tree (`MAX_TREE_HEIGHT`)
            let tree = self.take_height();
            let conds = self.parse_conditions();
            let then_block = self.parse_block();
            links += 1;
            if links == super::MAX_CHAIN + 1 {
                let sp = self.prev_span;
                self.error(sp, format!("`if` has too many `else if` branches (more than {})", super::MAX_CHAIN));
            }
            self.hang_below(tree, links);
            if !self.height_ok() {
                links = links.max(super::MAX_CHAIN + 2);
            }
            if links <= super::MAX_CHAIN {
                arms.push((lo, conds, then_block));
            }
            if !self.eat_kw(Keyword::Else) {
                break;
            }
            if !self.at_kw(Keyword::If) {
                let tree = self.take_height();
                let b = self.parse_block();
                self.hang_below(tree, links);
                if !self.height_ok() {
                    links = links.max(super::MAX_CHAIN + 2);
                }
                if links <= super::MAX_CHAIN {
                    else_branch = Some(ElseBranch::Block(b));
                }
                break;
            }
        }
        let end = self.prev_span;
        let mut e = None;
        for (lo, conds, then_block) in arms.into_iter().rev() {
            let else_branch = match e.take() {
                Some(inner) => Some(ElseBranch::If(Box::new(inner))),
                None => else_branch.take(),
            };
            e = Some(mk(ExprKind::If(Box::new(IfExpr { conds, then_block, else_branch })), lo.to(end)));
        }
        e.expect("at least one `if` arm")
    }

    pub(crate) fn parse_switch_expr(&mut self) -> Expr {
        let lo = self.bump().span; // switch
        let subject = self.parse_expr_nc();
        let mut cases = Vec::new();
        if !self.check(TokenKind::LBrace) {
            self.error_expected();
            return mk(ExprKind::Switch(Box::new(SwitchExpr { subject, cases })), lo.to(self.prev_span));
        }
        let open = self.bump().span;
        // a `switch` in a case body nests without a block (#81)
        if !self.enter() {
            self.leave();
            self.recover_to(&[TokenKind::RBrace]);
            self.eat(TokenKind::RBrace);
            return mk(ExprKind::Switch(Box::new(SwitchExpr { subject, cases })), lo.to(self.prev_span));
        }
        self.parse_switch_cases(&mut cases);
        self.leave();
        self.expect_closing(TokenKind::RBrace, open);
        mk(ExprKind::Switch(Box::new(SwitchExpr { subject, cases })), lo.to(self.prev_span))
    }

    fn parse_switch_cases(&mut self, cases: &mut Vec<SwitchCase>) {
        loop {
            if self.at(&TokenKind::RBrace) || self.at_eof() || self.at_if_config_clause_end() {
                break;
            }
            let mark = self.progress_marker();
            // `#if DEBUG` … `#endif` around cases
            if self.at_if_config() {
                if let Some(more) = self.parse_if_config(|p| {
                    let mut v = vec![];
                    p.parse_switch_cases(&mut v);
                    v
                }) {
                    cases.extend(more);
                }
                continue;
            }
            let clo = self.span();
            if self.at(&TokenKind::At) && self.nth(1).is_contextual("unknown") {
                self.bump();
                self.bump();
            }
            if self.eat_kw(Keyword::Case) {
                let mut items = Vec::new();
                loop {
                    let mut pattern = self.parse_pattern();
                    // `case let shape as Circle:`
                    if self.eat_kw(Keyword::As) {
                        let ty = self.parse_type();
                        let span = pattern.span.to(ty.span);
                        pattern = Pattern { kind: PatternKind::Cast(Box::new(pattern), ty), span };
                    }
                    let where_clause = if self.eat_kw(Keyword::Where) { Some(self.parse_expr()) } else { None };
                    items.push(CaseItem { pattern, where_clause });
                    if !self.eat(TokenKind::Comma) {
                        break;
                    }
                }
                let ok = self.expect(TokenKind::Colon);
                if !ok {
                    self.recover_to(&[TokenKind::Colon, TokenKind::Keyword(Keyword::Case), TokenKind::Keyword(Keyword::Default)]);
                    self.eat(TokenKind::Colon);
                }
                let body = self.parse_case_body(clo);
                cases.push(SwitchCase { items, body, span: clo.to(self.prev_span) });
            } else if self.eat_kw(Keyword::Default) {
                if !self.expect(TokenKind::Colon) {
                    self.recover_to(&[TokenKind::Colon, TokenKind::Keyword(Keyword::Case)]);
                    self.eat(TokenKind::Colon);
                }
                let body = self.parse_case_body(clo);
                cases.push(SwitchCase { items: vec![], body, span: clo.to(self.prev_span) });
            } else {
                self.check_kw(Keyword::Case);
                self.check_kw(Keyword::Default);
                if let Some(d) = self.build_expected_error() {
                    let d = d.with_note("all statements inside a `switch` must be covered by a `case` or `default` label");
                    self.emit(d);
                }
                // skip the stray statements
                let _ = self.parse_stmt_list(ListEnd::SwitchCase);
            }
            if self.progress_marker() == mark {
                self.bump();
            }
        }
    }

    fn parse_case_body(&mut self, case_lo: crate::span::Span) -> Vec<Stmt> {
        let body = self.parse_stmt_list(ListEnd::SwitchCase);
        if body.is_empty() {
            let label_span = case_lo.to(self.prev_span);
            let d = Diagnostic::error(label_span, "`case` label in a `switch` must have at least one executable statement")
                .with_suggestion(self.prev_span.shrink_to_hi(), " break", "add `break` to do nothing");
            self.emit(d);
        }
        body
    }
}
