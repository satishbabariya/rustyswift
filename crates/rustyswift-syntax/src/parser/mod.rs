//! Hand-written recursive-descent parser (Pratt for binary operators).
//!
//! Structure follows rustc's parser: a token cursor with `check`/`eat`/`expect`
//! primitives that record the set of expected tokens (for "expected one of ..."
//! messages), a restriction flag for condition positions (no trailing closures),
//! speculative parsing via snapshots, and statement-level error recovery.
//!
//! Submodules: [`expr`] (expressions), [`stmt`] (statements, blocks),
//! [`item`] (declarations), [`ty`] (types), [`pat`] (patterns).

mod expr;
mod ifconfig;
mod item;
mod pat;
mod stmt;
mod ty;

pub use expr::SWIFT_POUND_FORMS;

use crate::ast::{File, Ident, Item, ItemKind, StmtKind};
use crate::diag::Diagnostic;
use crate::lexer::fixity_for;
use crate::span::Span;
use crate::token::{Keyword, Op, Token, TokenKind};

/// Parse a token stream (from [`crate::lexer::lex`]) into a [`File`].
pub fn parse(src: &str, tokens: Vec<Token>) -> (File, Vec<Diagnostic>) {
    parse_at(src, 0, tokens)
}

/// [`parse`] for a file whose first byte is at offset `base`: `tokens`' spans already are.
pub fn parse_at(src: &str, base: u32, tokens: Vec<Token>) -> (File, Vec<Diagnostic>) {
    let mut p = Parser::new(src, base, tokens);
    let file = p.parse_file();
    (file, p.diags)
}

/// Maximum nesting of expressions / types / blocks / patterns / declarations before we give up.
/// Every recursive production goes through [`Parser::enter`] (or [`Parser::nested`]), so the
/// parser's own recursion, and the depth of the tree everything after it walks, stay bounded
/// (issue #81).
pub(crate) const MAX_DEPTH: u32 = 128;

/// Maximum number of links in one left-deep chain that the parser builds with a loop
/// (`a + b + …`, `x.f()[0]!…`, `if … else if …`). The tree is as deep as the chain is long,
/// and the lowering and rustc recurse once per link (issue #84).
pub(crate) const MAX_CHAIN: u32 = 4096;

/// Maximum height of an expression tree. `MAX_DEPTH` and `MAX_CHAIN` bound nesting and the
/// length of one chain, but a chain can sit at the leaf of another (`(a + … + b) + c + …`),
/// up to `MAX_DEPTH` times; every pass after the parser recurses once per level of the tree,
/// so its height is bounded on its own, with room for one chain of `MAX_CHAIN` links in
/// `MAX_DEPTH` levels of nesting.
pub(crate) const MAX_TREE_HEIGHT: u32 = 6000;

pub(crate) struct Parser<'a> {
    src: &'a str,
    /// the offset of `src`'s first byte in the spans
    base: u32,
    toks: Vec<Token>,
    pos: usize,
    /// Remainder of the current token after splitting off a leading `>`.
    split: Option<Token>,
    prev_span: Span,
    /// Descriptions of tokens tried at the current position (cleared on bump).
    expected: Vec<String>,
    /// Restriction: `{` after an expression is not a trailing closure (conditions).
    no_trailing_closure: bool,
    /// Inside the operand of `let`/`var` in a matching pattern: a bare name binds there, and is
    /// an expression pattern (`case limit:`) outside one.
    pub(crate) in_binding_pattern: bool,
    pub(crate) diags: Vec<Diagnostic>,
    depth: u32,
    /// The height of the tree parsed so far at this nesting level (`MAX_TREE_HEIGHT`): what
    /// the chain being built adds to, and what `leave` passes up one level
    height: u32,
    /// `height` of each enclosing nesting level, saved by `enter`
    heights: Vec<u32>,
    /// whether a tree taller than `MAX_TREE_HEIGHT` has been reported
    too_tall_reported: bool,
    /// Token position of the last "expected ..." error, to avoid duplicate reports.
    last_err_pos: Option<(usize, u32)>,
    /// > 0 while parsing speculatively.
    speculating: u32,
    /// the custom infix operators the file (and the rest of its module) declares, with their
    /// precedence and associativity (`infix operator <>: AdditionPrecedence`)
    custom_ops: std::collections::HashMap<String, (expr::Prec, expr::Assoc)>,
    /// the enclosing declarations' names as Swift's `#function` spells them (`greet(name:)`)
    pub(crate) fn_names: Vec<String>,
    /// what the conditions of `#if` are evaluated against (`crate::ifconfig`)
    config: std::rc::Rc<crate::ifconfig::BuildConfig>,
    /// > 0 inside a branch of an `#if` block: `#elseif`, `#else` and `#endif` end a list
    if_config_depth: u32,
    /// the directives and inactive branches of `#if` blocks (`File::inactive`)
    pub(crate) inactive: Vec<Span>,
    /// `File::actor_fn_types`
    actor_fn_types: bool,
    /// the span of `@unchecked` in the inheritance list just parsed (`class C: @unchecked
    /// Sendable`), taken by the declaration that owns the list
    unchecked: Option<Span>,
}

/// How far above (or below) its only bound a `precedencegroup` is placed.
const GROUP_STEP: expr::Prec = 1_000;
/// The highest level a group gets (a long `higherThan` chain stops here, well below
/// `Prec::MAX`, so the parser's `prec + 1` never overflows).
const MAX_LEVEL: expr::Prec = 1_000_000_000;

/// The `operator` and `precedencegroup` declarations of a token stream.
#[derive(Clone, Debug, Default)]
pub struct OperatorDecls {
    /// infix operator → its precedence group (`None`: `DefaultPrecedence`)
    infix: Vec<(String, Option<String>)>,
    /// group → (higherThan, lowerThan, associativity)
    groups: Vec<(String, Vec<String>, Vec<String>, Option<String>)>,
}

impl OperatorDecls {
    /// The declarations among `tokens` (`infix operator <>: AdditionPrecedence`,
    /// `precedencegroup ExponentPrecedence { higherThan: MultiplicationPrecedence }`).
    pub fn scan(tokens: &[Token]) -> OperatorDecls {
        let mut out = OperatorDecls::default();
        let name_at = |i: usize| match tokens.get(i).map(|t| &t.kind) {
            Some(TokenKind::Ident { name, .. }) => Some(name.clone()),
            _ => None,
        };
        let mut i = 0;
        while i < tokens.len() {
            match &tokens[i].kind {
                TokenKind::Keyword(Keyword::Operator) if i > 0 && tokens[i - 1].is_contextual("infix") => {
                    let op = match tokens.get(i + 1).map(|t| &t.kind) {
                        Some(TokenKind::CustomOp(n, _)) => Some(n.clone()),
                        Some(TokenKind::Op(o, _)) => Some(o.as_str().to_string()),
                        _ => None,
                    };
                    if let Some(op) = op {
                        let group = if matches!(tokens.get(i + 2).map(|t| &t.kind), Some(TokenKind::Colon)) { name_at(i + 3) } else { None };
                        out.infix.push((op, group));
                    }
                }
                TokenKind::Ident { name, .. } if name == "precedencegroup" && matches!(tokens.get(i + 2).map(|t| &t.kind), Some(TokenKind::LBrace)) => {
                    if let Some(g) = name_at(i + 1) {
                        let (mut higher, mut lower, mut assoc) = (vec![], vec![], None);
                        let mut j = i + 3;
                        while j < tokens.len() && !matches!(tokens[j].kind, TokenKind::RBrace | TokenKind::Eof) {
                            if let (Some(key), Some(TokenKind::Colon)) = (name_at(j), tokens.get(j + 1).map(|t| &t.kind)) {
                                let mut k = j + 2;
                                let mut vals = vec![];
                                while let Some(v) = name_at(k) {
                                    vals.push(v);
                                    if matches!(tokens.get(k + 1).map(|t| &t.kind), Some(TokenKind::Comma)) {
                                        k += 2;
                                    } else {
                                        break;
                                    }
                                }
                                match key.as_str() {
                                    "higherThan" => higher.extend(vals),
                                    "lowerThan" => lower.extend(vals),
                                    "associativity" => assoc = vals.into_iter().next(),
                                    _ => {}
                                }
                                j = k + 1;
                            } else {
                                j += 1;
                            }
                        }
                        out.groups.push((g, higher, lower, assoc));
                        i = j;
                    }
                }
                _ => {}
            }
            i += 1;
        }
        out
    }

    /// Adds `other`'s declarations.
    pub fn extend(&mut self, other: OperatorDecls) {
        self.infix.extend(other.infix);
        self.groups.extend(other.groups);
    }

    /// The declarations as Swift source (a library's interface carries them to its clients).
    pub fn render(&self) -> String {
        let mut out = String::new();
        for (g, higher, lower, assoc) in &self.groups {
            out.push_str(&format!("precedencegroup {} {{", escaped(g)));
            if !higher.is_empty() {
                out.push_str(&format!(" higherThan: {}", higher.iter().map(|n| escaped(n)).collect::<Vec<_>>().join(", ")));
            }
            if !lower.is_empty() {
                out.push_str(&format!(" lowerThan: {}", lower.iter().map(|n| escaped(n)).collect::<Vec<_>>().join(", ")));
            }
            if let Some(a) = assoc {
                out.push_str(&format!(" associativity: {a}"));
            }
            out.push_str(" }\n");
        }
        for (op, g) in &self.infix {
            match g {
                Some(g) => out.push_str(&format!("infix operator {op}: {}\n", escaped(g))),
                None => out.push_str(&format!("infix operator {op}\n")),
            }
        }
        out
    }

    /// Is there nothing declared?
    pub fn is_empty(&self) -> bool {
        self.infix.is_empty() && self.groups.is_empty()
    }

    /// Each declared operator's precedence and associativity.
    fn table(&self) -> std::collections::HashMap<String, (expr::Prec, expr::Assoc)> {
        use expr::Assoc;
        let mut groups: std::collections::HashMap<String, (expr::Prec, Assoc)> = std::collections::HashMap::new();
        // a group's level: between the groups it is higher and lower than. Groups may name
        // groups declared after them, so levels are recomputed until none changes (a chain of
        // n groups settles in n rounds; the cap only guards against a cycle).
        for _ in 0..=self.groups.len() + 1 {
            let mut changed = false;
            for (g, higher, lower, assoc) in &self.groups {
                let level = |n: &String, groups: &std::collections::HashMap<String, (expr::Prec, Assoc)>| expr::standard_group(n).or_else(|| groups.get(n).copied()).map(|(p, _)| p);
                let hi = higher.iter().filter_map(|n| level(n, &groups)).max();
                let lo = lower.iter().filter_map(|n| level(n, &groups)).min();
                let p = match (hi, lo) {
                    // between the two: the middle of the gap, so groups declared between it and
                    // either bound still fit
                    (Some(h), Some(l)) if l > h => h + (l - h) / 2,
                    (Some(h), _) => h.saturating_add(GROUP_STEP).min(MAX_LEVEL),
                    (None, Some(l)) => l.saturating_sub(GROUP_STEP).max(1),
                    (None, None) => expr::standard_group("DefaultPrecedence").map_or(25_000, |(p, _)| p),
                };
                let a = match assoc.as_deref() {
                    Some("left") => Assoc::Left,
                    Some("right") => Assoc::Right,
                    _ => Assoc::None,
                };
                if groups.get(g) != Some(&(p, a)) {
                    groups.insert(g.clone(), (p, a));
                    changed = true;
                }
            }
            if !changed {
                break;
            }
        }
        self.infix
            .iter()
            .map(|(op, g)| {
                let g = g.as_deref().unwrap_or("DefaultPrecedence");
                let info = expr::standard_group(g).or_else(|| groups.get(g).copied()).unwrap_or((25_000, Assoc::None));
                (op.clone(), info)
            })
            .collect()
    }
}

/// A name as Swift source: in backticks when it is a keyword (`precedencegroup `class``).
fn escaped(name: &str) -> String {
    if crate::token::Keyword::from_text(name).is_some() { format!("`{name}`") } else { name.to_string() }
}

thread_local! {
    /// the operator declarations of the other files of the module being parsed
    static MODULE_OPERATORS: std::cell::RefCell<OperatorDecls> = std::cell::RefCell::new(OperatorDecls::default());
}

/// Runs `f` (which parses files of one module) with `decls`, the operator declarations of the
/// whole module, known to the parser: an operator declared in one file is used in another.
pub fn with_module_operators<R>(decls: OperatorDecls, f: impl FnOnce() -> R) -> R {
    let saved = MODULE_OPERATORS.with(|m| std::mem::replace(&mut *m.borrow_mut(), decls));
    let r = f();
    MODULE_OPERATORS.with(|m| *m.borrow_mut() = saved);
    r
}

#[derive(Clone)]
struct Snapshot {
    pos: usize,
    split: Option<Token>,
    prev_span: Span,
    ndiags: usize,
    last_err_pos: Option<(usize, u32)>,
}

impl<'a> Parser<'a> {
    pub(crate) fn new(src: &'a str, base: u32, mut toks: Vec<Token>) -> Parser<'a> {
        if !matches!(toks.last(), Some(t) if t.kind == TokenKind::Eof) {
            let end = base + src.len() as u32;
            toks.push(Token { kind: TokenKind::Eof, span: Span::new(end, end), at_line_start: true, left_bound: false, right_bound: false });
        }
        Parser {
            src,
            base,
            toks,
            pos: 0,
            split: None,
            prev_span: Span::DUMMY,
            expected: Vec::new(),
            no_trailing_closure: false,
            in_binding_pattern: false,
            diags: Vec::new(),
            depth: 0,
            height: 0,
            heights: Vec::new(),
            too_tall_reported: false,
            last_err_pos: None,
            speculating: 0,
            custom_ops: std::collections::HashMap::new(),
            fn_names: Vec::new(),
            unchecked: None,
            config: crate::ifconfig::current(),
            if_config_depth: 0,
            inactive: Vec::new(),
            actor_fn_types: false,
        }
        .with_operators()
    }

    /// Fills `custom_ops` from the file's own operator declarations and the module's.
    fn with_operators(mut self) -> Self {
        if !self.toks.iter().any(|t| matches!(t.kind, TokenKind::CustomOp(..))) {
            return self;
        }
        let mut decls = MODULE_OPERATORS.with(|m| m.borrow().clone());
        decls.extend(OperatorDecls::scan(&self.toks));
        self.custom_ops = decls.table();
        self
    }

    /// A custom infix operator's precedence and associativity (an undeclared one has Swift's
    /// `DefaultPrecedence`; its use is reported when no function implements it).
    pub(crate) fn custom_infix(&self, name: &str) -> (expr::Prec, expr::Assoc) {
        self.custom_ops.get(name).copied().unwrap_or_else(|| expr::standard_group("DefaultPrecedence").unwrap_or((25_000, expr::Assoc::None)))
    }

    // ───────────────────────────────────────────────────────── cursor

    pub(crate) fn tok(&self) -> &Token {
        match &self.split {
            Some(t) => t,
            None => &self.toks[self.pos],
        }
    }

    /// Lookahead: `nth(0)` is the current token.
    pub(crate) fn nth(&self, n: usize) -> &Token {
        if n == 0 {
            return self.tok();
        }
        let i = (self.pos + n).min(self.toks.len() - 1);
        &self.toks[i]
    }

    pub(crate) fn span(&self) -> Span {
        self.tok().span
    }

    pub(crate) fn at_eof(&self) -> bool {
        self.tok().kind == TokenKind::Eof
    }

    /// Consume the current token and return it.
    pub(crate) fn bump(&mut self) -> Token {
        let tok = match self.split.take() {
            Some(t) => {
                self.pos += 1;
                t
            }
            None => {
                let t = self.toks[self.pos].clone();
                if t.kind != TokenKind::Eof {
                    self.pos += 1;
                }
                t
            }
        };
        self.prev_span = tok.span;
        self.expected.clear();
        tok
    }

    /// Position marker used for loop-progress checks.
    pub(crate) fn progress_marker(&self) -> (usize, bool) {
        (self.pos, self.split.is_some())
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot { pos: self.pos, split: self.split.clone(), prev_span: self.prev_span, ndiags: self.diags.len(), last_err_pos: self.last_err_pos }
    }

    fn restore(&mut self, s: Snapshot) {
        self.pos = s.pos;
        self.split = s.split;
        self.prev_span = s.prev_span;
        self.diags.truncate(s.ndiags);
        self.last_err_pos = s.last_err_pos;
        self.expected.clear();
    }

    pub(crate) fn with_ntc<T>(&mut self, ntc: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        let saved = self.no_trailing_closure;
        self.no_trailing_closure = ntc;
        let r = f(self);
        self.no_trailing_closure = saved;
        r
    }

    /// Enter a nesting level; returns false (after reporting) when nested too deeply.
    pub(crate) fn enter(&mut self) -> bool {
        self.heights.push(std::mem::take(&mut self.height));
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            if self.depth == MAX_DEPTH + 1 {
                let sp = self.span();
                self.diags.push(Diagnostic::error(sp, "expression or block is nested too deeply"));
            }
            return false;
        }
        true
    }

    pub(crate) fn leave(&mut self) {
        self.depth -= 1;
        let outer = self.heights.pop().unwrap_or(0);
        self.height = outer.max(self.height + 1);
    }

    /// Count one more level of the tree for a link of a chain; past `MAX_TREE_HEIGHT`, report
    /// once and return false (the caller drops the link, so the tree stays shallow).
    pub(crate) fn grow(&mut self) -> bool {
        self.height += 1;
        self.height_ok()
    }

    /// Whether `height` is within `MAX_TREE_HEIGHT`; if not, report once and start counting
    /// again (the caller drops what made the tree too tall).
    pub(crate) fn height_ok(&mut self) -> bool {
        if self.height <= MAX_TREE_HEIGHT {
            return true;
        }
        if !std::mem::replace(&mut self.too_tall_reported, true) {
            let d = Diagnostic::error(self.prev_span, format!("expression is too complex: nested more than {MAX_TREE_HEIGHT} levels deep"))
                .with_note("split it into several statements with intermediate `let`s");
            self.emit(d);
        }
        self.height = 0;
        false
    }

    /// Take the height of the tree so far, to parse a part that hangs below it and then
    /// `hang_below` it. A left-deep chain starts so: its links (`chain_link`) count from the
    /// height of its first operand, not from what was parsed before it at this nesting level,
    /// and it ends with `hang_below(outer, 0)`. (No closure for that: the chains are on the
    /// parser's recursion, and a closure would be one more stack frame per level of nesting.)
    pub(crate) fn take_height(&mut self) -> u32 {
        std::mem::take(&mut self.height)
    }

    /// The part just parsed hangs `at` levels below the top of the tree, whose height so far
    /// is `tree`.
    pub(crate) fn hang_below(&mut self, tree: u32, at: u32) {
        self.height = tree.max(self.height + at);
    }

    /// Run `f` one nesting level deeper; past `MAX_DEPTH`, report once and return `bail` at
    /// the current position instead (consuming nothing).
    pub(crate) fn nested<T>(&mut self, f: impl FnOnce(&mut Self) -> T, bail: impl FnOnce(Span) -> T) -> T {
        let r = if self.enter() { f(self) } else { bail(self.span()) };
        self.leave();
        r
    }

    /// Count one more link of a left-deep chain. Past `MAX_CHAIN`, report once and collapse
    /// `e` into an error node, so the rest of the chain is still consumed but the tree stays
    /// shallow.
    pub(crate) fn chain_link(&mut self, links: &mut u32, e: crate::ast::Expr) -> crate::ast::Expr {
        *links += 1;
        if !self.grow() {
            return crate::ast::Expr { kind: crate::ast::ExprKind::Error, span: e.span };
        }
        if *links <= MAX_CHAIN {
            return e;
        }
        if *links == MAX_CHAIN + 1 {
            let d = Diagnostic::error(self.prev_span, format!("expression is too long: more than {MAX_CHAIN} operators or postfix operations in a row"))
                .with_note("split it into several statements with intermediate `let`s");
            self.emit(d);
        }
        crate::ast::Expr { kind: crate::ast::ExprKind::Error, span: e.span }
    }

    // ───────────────────────────────────────────────────────── check / eat / expect

    fn record(&mut self, what: impl Into<String>) {
        let what = what.into();
        if !self.expected.contains(&what) {
            self.expected.push(what);
        }
    }

    /// Record an abstract expectation ("expression", "type", ...).
    pub(crate) fn expect_thing(&mut self, what: &str) {
        self.record(what);
    }

    pub(crate) fn at(&self, kind: &TokenKind) -> bool {
        &self.tok().kind == kind
    }

    pub(crate) fn check(&mut self, kind: TokenKind) -> bool {
        if self.tok().kind == kind {
            true
        } else {
            self.record(kind.describe());
            false
        }
    }

    pub(crate) fn eat(&mut self, kind: TokenKind) -> bool {
        if self.check(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn at_kw(&self, kw: Keyword) -> bool {
        self.tok().is_kw(kw)
    }

    pub(crate) fn check_kw(&mut self, kw: Keyword) -> bool {
        if self.at_kw(kw) {
            true
        } else {
            self.record(format!("`{}`", kw.as_str()));
            false
        }
    }

    pub(crate) fn eat_kw(&mut self, kw: Keyword) -> bool {
        if self.check_kw(kw) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn at_op(&self, op: Op) -> bool {
        self.tok().is_op(op)
    }

    pub(crate) fn check_op(&mut self, op: Op) -> bool {
        if self.at_op(op) {
            true
        } else {
            self.record(format!("`{}`", op.as_str()));
            false
        }
    }

    pub(crate) fn eat_op(&mut self, op: Op) -> bool {
        if self.check_op(op) {
            self.bump();
            true
        } else {
            false
        }
    }

    /// `sending` before a parameter's or a result's type (SE-0430).
    pub(crate) fn eat_sending(&mut self) -> bool {
        let at = self.at_contextual("sending")
            && !self.nth(1).at_line_start
            && matches!(self.nth(1).kind, TokenKind::Ident { .. } | TokenKind::LParen | TokenKind::LBracket | TokenKind::Keyword(Keyword::SelfType));
        if at {
            self.bump();
        }
        at
    }

    pub(crate) fn at_contextual(&self, text: &str) -> bool {
        self.tok().is_contextual(text)
    }

    pub(crate) fn check_contextual(&mut self, text: &str) -> bool {
        if self.at_contextual(text) {
            true
        } else {
            self.record(format!("`{text}`"));
            false
        }
    }

    pub(crate) fn expect(&mut self, kind: TokenKind) -> bool {
        if self.eat(kind) {
            true
        } else {
            self.error_expected();
            false
        }
    }

    pub(crate) fn expect_kw(&mut self, kw: Keyword) -> bool {
        if self.eat_kw(kw) {
            true
        } else {
            self.error_expected();
            false
        }
    }

    /// Expect a closing delimiter, pointing at the opening one on failure.
    pub(crate) fn expect_closing(&mut self, kind: TokenKind, open: Span) -> bool {
        if self.eat(kind.clone()) {
            return true;
        }
        if let Some(d) = self.build_expected_error() {
            let open_text = match kind {
                TokenKind::RParen => "(",
                TokenKind::RBracket => "[",
                _ => "{",
            };
            let d = d.with_label(open, format!("unclosed `{open_text}` starts here"));
            self.emit(d);
        }
        false
    }

    /// `>` that closes a generic argument/parameter list; splits `>>`, `>=`, `>>=`.
    pub(crate) fn eat_gt(&mut self) -> bool {
        let tok = self.tok().clone();
        let TokenKind::Op(op, _) = tok.kind else {
            self.record("`>`");
            return false;
        };
        let rest = match op {
            Op::Gt => {
                self.bump();
                return true;
            }
            Op::Shr => Op::Gt,
            Op::Ge => Op::Assign,
            Op::ShrEq => Op::Ge,
            _ => {
                self.record("`>`");
                return false;
            }
        };
        let gt_span = Span::new(tok.span.lo, tok.span.lo + 1);
        let rem = Token {
            kind: TokenKind::Op(rest, fixity_for(rest, true, tok.right_bound)),
            span: Span::new(tok.span.lo + 1, tok.span.hi),
            at_line_start: false,
            left_bound: true,
            right_bound: tok.right_bound,
        };
        // Replace the current token by its remainder without advancing.
        self.split = Some(rem);
        self.prev_span = gt_span;
        self.expected.clear();
        true
    }

    // ───────────────────────────────────────────────────────── diagnostics

    pub(crate) fn emit(&mut self, d: Diagnostic) {
        self.diags.push(d);
    }

    pub(crate) fn error(&mut self, span: Span, msg: impl Into<String>) {
        self.diags.push(Diagnostic::error(span, msg));
    }

    pub(crate) fn token_text(&self, tok: &Token) -> &'a str {
        self.text(tok.span)
    }

    /// The source text of `span` (spans start at `base`, the file's offset).
    pub(crate) fn text(&self, span: Span) -> &'a str {
        let lo = span.lo.saturating_sub(self.base) as usize;
        let hi = (span.hi.saturating_sub(self.base) as usize).min(self.src.len());
        self.src.get(lo..hi).unwrap_or("")
    }

    /// Describe the current token for "found X".
    fn found_desc(&self) -> String {
        let tok = self.tok();
        match &tok.kind {
            TokenKind::Ident { .. } | TokenKind::Keyword(_) | TokenKind::Op(..) | TokenKind::Unknown => {
                let text = self.token_text(tok);
                if matches!(tok.kind, TokenKind::Keyword(_)) {
                    format!("keyword `{text}`")
                } else if text.is_empty() {
                    tok.kind.describe()
                } else {
                    format!("`{text}`")
                }
            }
            other => other.describe(),
        }
    }

    fn build_expected_error(&mut self) -> Option<Diagnostic> {
        let key = (self.pos, self.span().lo);
        if self.last_err_pos == Some(key) {
            return None;
        }
        self.last_err_pos = Some(key);
        let mut exp = std::mem::take(&mut self.expected);
        exp.dedup();
        let found = self.found_desc();
        let list = |v: &[String]| -> String {
            match v.len() {
                0 => String::new(),
                1 => v[0].clone(),
                2 => format!("{} or {}", v[0], v[1]),
                n => format!("{}, or {}", v[..n - 1].join(", "), v[n - 1]),
            }
        };
        let (msg, label) = match exp.len() {
            0 => (format!("unexpected {found}"), "unexpected token".to_string()),
            1 => (format!("expected {}, found {found}", exp[0]), format!("expected {}", exp[0])),
            n => (
                format!("expected one of {}, found {found}", list(&exp)),
                if n > 6 { format!("expected one of {n} possible tokens") } else { format!("expected one of {}", list(&exp)) },
            ),
        };
        let tok = self.tok().clone();
        // (a list missing its `,` before what can start another element: Swift's "expected ','
        // separator"; a keyword such as `let` instead ends the list)
        let starts_element = match &tok.kind {
            TokenKind::Keyword(k) => matches!(k.as_str(), "true" | "false" | "nil" | "self" | "Self" | "super" | "try" | "await"),
            TokenKind::Ident { .. }
            | TokenKind::Dollar(_)
            | TokenKind::Backslash
            | TokenKind::Underscore
            | TokenKind::Int(_)
            | TokenKind::Float(_)
            | TokenKind::Str(_)
            | TokenKind::Char(_)
            | TokenKind::LParen
            | TokenKind::LBracket => true,
            _ => false,
        };
        let separator = exp.len() == 2 && exp[0] == "`,`" && matches!(exp[1].as_str(), "`)`" | "`]`") && starts_element;
        let msg = if separator { "expected `,` separator".to_string() } else { msg };
        let mut d = Diagnostic::error(tok.span, msg);
        if separator && tok.at_line_start && self.prev_span != Span::DUMMY {
            // what the line lacks is reported at its end, as Swift does
            let end = self.prev_span.shrink_to_hi();
            d = Diagnostic::error(end, d.message.clone()).with_label(end, label).with_label(tok.span, "unexpected token");
        } else if (tok.at_line_start || tok.kind == TokenKind::Eof) && self.prev_span != Span::DUMMY {
            d = d.with_label(self.prev_span.shrink_to_hi(), label).with_label(tok.span, "unexpected token");
        } else {
            d = d.with_label(tok.span, label);
        }
        Some(d)
    }

    /// A `.` with no member name after it, reported at the `.` as Swift does: "expected member
    /// name following `.`", or, when whitespace follows it, "extraneous whitespace after `.` is
    /// not permitted".
    pub(crate) fn error_member_name(&mut self, dot: Span) {
        let key = (self.pos, self.span().lo);
        if self.last_err_pos == Some(key) {
            return;
        }
        self.last_err_pos = Some(key);
        self.expected.clear();
        let found = self.found_desc();
        let msg = if self.span().lo > dot.hi && self.tok().kind != TokenKind::Eof {
            "extraneous whitespace after `.` is not permitted"
        } else {
            "expected member name following `.`"
        };
        // (Swift reports it at what directly follows the `.` when that opens something, `(`,
        // `[`, `{` or a string, else at the `.`)
        let opens = matches!(self.tok().kind, TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace | TokenKind::Str(_));
        let at = if self.span().lo == dot.hi && opens { self.span() } else { dot };
        let d = Diagnostic::error(at, msg).with_label(self.span(), format!("expected member name, found {found}"));
        self.emit(d);
    }

    /// Report "expected one of ..., found ..." at the current token.
    pub(crate) fn error_expected(&mut self) {
        if let Some(d) = self.build_expected_error() {
            self.emit(d);
        }
    }

    /// Report a generic error at the current token unless one was already reported there.
    pub(crate) fn error_here(&mut self, msg: impl Into<String>) {
        let key = (self.pos, self.span().lo);
        if self.last_err_pos == Some(key) {
            return;
        }
        self.last_err_pos = Some(key);
        let sp = self.span();
        self.error(sp, msg);
    }

    // ───────────────────────────────────────────────────────── recovery

    /// Skip to the end of the current statement: a `;`, a `}` closing the enclosing
    /// block, EOF, or a token starting a new line (outside of nested delimiters).
    pub(crate) fn recover_to_stmt_end(&mut self) {
        let mut depth = 0u32;
        loop {
            let t = self.tok();
            match t.kind {
                TokenKind::Eof => return,
                TokenKind::Semi | TokenKind::RBrace if depth == 0 => return,
                _ if depth == 0 && t.at_line_start => return,
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket | TokenKind::RBrace => depth = depth.saturating_sub(1),
                _ => {}
            }
            self.bump();
        }
    }

    /// Skip tokens until (not including) one of `stops` at nesting depth 0, or a `}`
    /// that would close an enclosing block, or EOF.
    pub(crate) fn recover_to(&mut self, stops: &[TokenKind]) {
        let mut depth = 0u32;
        loop {
            let t = self.tok();
            if t.kind == TokenKind::Eof {
                return;
            }
            if depth == 0 && stops.contains(&t.kind) {
                return;
            }
            // Never skip past the start of a new declaration, or (at depth 0) of a new
            // statement on its own line: the error is local to the current construct.
            if t.at_line_start && (starts_decl(t) || (depth == 0 && starts_stmt(t)) || self.directive_at(0).is_some()) {
                return;
            }
            match t.kind {
                TokenKind::LParen | TokenKind::LBracket | TokenKind::LBrace => depth += 1,
                TokenKind::RParen | TokenKind::RBracket => {
                    if depth == 0 {
                        // unbalanced closer of another kind: stop here
                        return;
                    }
                    depth -= 1;
                }
                TokenKind::RBrace => {
                    if depth == 0 {
                        return;
                    }
                    depth -= 1;
                }
                _ => {}
            }
            self.bump();
        }
    }

    // ───────────────────────────────────────────────────────── helpers

    /// Identifier (escaped or not) at the current position.
    pub(crate) fn at_ident(&self) -> bool {
        matches!(self.tok().kind, TokenKind::Ident { .. })
    }

    /// Parse an identifier, reporting "expected identifier" on failure.
    pub(crate) fn parse_ident(&mut self) -> Option<Ident> {
        if let TokenKind::Ident { name, .. } = &self.tok().kind {
            let id = Ident { name: name.clone(), span: self.span() };
            self.bump();
            Some(id)
        } else {
            self.record("identifier");
            if let TokenKind::Keyword(kw) = self.tok().kind {
                if let Some(d) = self.build_expected_error() {
                    let sp = self.span();
                    let d = d.with_suggestion(sp, format!("`{}`", kw.as_str()), "escape the keyword with backticks to use it as an identifier");
                    self.emit(d);
                }
            } else {
                self.error_expected();
            }
            None
        }
    }

    /// A name after `.` or as an argument label: identifiers and any keyword.
    pub(crate) fn at_name_like(&self) -> bool {
        matches!(self.tok().kind, TokenKind::Ident { .. } | TokenKind::Keyword(_))
    }

    pub(crate) fn bump_name(&mut self) -> Ident {
        let t = self.bump();
        let name = match &t.kind {
            TokenKind::Ident { name, .. } => name.clone(),
            TokenKind::Keyword(k) => k.as_str().to_string(),
            _ => self.token_text(&t).to_string(),
        };
        Ident { name, span: t.span }
    }

    // ───────────────────────────────────────────────────────── file

    fn parse_file(&mut self) -> File {
        let stmts = self.parse_stmt_list(stmt::ListEnd::Eof);
        let items = stmts
            .into_iter()
            .map(|s| match s.kind {
                StmtKind::Item(item) => *item,
                kind => {
                    let span = s.span;
                    Item {
                        attrs: vec![],
                        vis: crate::ast::Visibility::Default,
                        mods: Default::default(),
                        kind: ItemKind::Stmt(crate::ast::Stmt { kind, span }),
                        span,
                    }
                }
            })
            .collect();
        let mut inactive = std::mem::take(&mut self.inactive);
        // whole lines: a directive's indentation and line break go with it
        let src = self.src.as_bytes();
        for r in inactive.iter_mut() {
            let (mut lo, mut hi) = ((r.lo - self.base) as usize, ((r.hi - self.base) as usize).min(src.len()));
            let mut l = lo;
            while l > 0 && matches!(src[l - 1], b' ' | b'\t') {
                l -= 1;
            }
            if l == 0 || src[l - 1] == b'\n' {
                lo = l;
            }
            let mut h = hi;
            while h < src.len() && matches!(src[h], b' ' | b'\t' | b'\r') {
                h += 1;
            }
            if h < src.len() && src[h] == b'\n' {
                hi = h + 1;
            }
            *r = Span::new(lo as u32 + self.base, hi as u32 + self.base);
        }
        inactive.retain(|s| s.lo < s.hi);
        inactive.sort_by_key(|s| (s.lo, s.hi));
        inactive.dedup();
        File { items, span: Span::new(self.base, self.base + self.src.len() as u32), inactive, actor_fn_types: self.actor_fn_types }
    }
}

/// Tokens that (at line start) begin a type-level or top-level declaration.
fn starts_decl(t: &Token) -> bool {
    matches!(
        t.kind,
        TokenKind::Keyword(Keyword::Func | Keyword::Struct | Keyword::Enum | Keyword::Protocol | Keyword::Extension | Keyword::Import | Keyword::Typealias)
    )
}

/// Tokens that (at line start) begin a statement.
fn starts_stmt(t: &Token) -> bool {
    matches!(
        t.kind,
        TokenKind::Keyword(
            Keyword::Let
                | Keyword::Var
                | Keyword::Return
                | Keyword::If
                | Keyword::Guard
                | Keyword::While
                | Keyword::For
                | Keyword::Switch
                | Keyword::Do
                | Keyword::Repeat
                | Keyword::Throw
                | Keyword::Defer
                | Keyword::Case
                | Keyword::Default
                | Keyword::Init
        ) | TokenKind::At
    )
}
