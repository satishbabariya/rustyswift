//! Conditional compilation blocks: `#if <condition>` … `#elseif <condition>` … `#else` … `#endif`.
//!
//! A block is parsed where Swift allows one: around declarations (top level, type, extension and
//! protocol bodies), statements, switch cases, and postfix member accesses
//! (`x\n#if DEBUG\n.traced()\n#endif`). Every branch is parsed, so a syntax error in an inactive
//! branch is reported, as Swift does; the conditions are evaluated against the build
//! configuration (`crate::ifconfig`) as they are parsed, and only the active branch's results are
//! kept. The source ranges of the directives and the inactive branches are recorded
//! (`File::inactive`), for the module interface.

use super::Parser;
use crate::diag::Diagnostic;
use crate::ifconfig::{self, BuildConfig};
use crate::span::Span;
use crate::token::{Keyword, Op, Token, TokenKind};

/// The functions a condition can call, for the "invalid conditional compilation expression" note.
const FUNCTIONS: &str = "`os(…)`, `arch(…)`, `canImport(…)`, `targetEnvironment(…)`, `compiler(>=…)`, `swift(>=…)`, `hasFeature(…)`, `hasAttribute(…)`, `_endian(…)`, `_pointerBitWidth(…)`, `_runtime(…)`, `_hasAtomicBitWidth(…)`";

impl<'a> Parser<'a> {
    /// The directive (`if`, `elseif`, `else`, `endif`) whose `#` is the `n`th token ahead, if it
    /// is one (`#` directly followed by the name).
    pub(crate) fn directive_at(&self, n: usize) -> Option<&'static str> {
        let hash = self.nth(n);
        if hash.kind != TokenKind::Hash {
            return None;
        }
        let name = self.nth(n + 1);
        if name.span.lo != hash.span.hi {
            return None;
        }
        match &name.kind {
            TokenKind::Keyword(Keyword::If) => Some("if"),
            TokenKind::Keyword(Keyword::Else) => Some("else"),
            TokenKind::Ident { name, escaped: false } if name == "elseif" => Some("elseif"),
            TokenKind::Ident { name, escaped: false } if name == "endif" => Some("endif"),
            _ => None,
        }
    }

    /// At `#if`?
    pub(crate) fn at_if_config(&self) -> bool {
        self.directive_at(0) == Some("if")
    }

    /// At `#elseif`, `#else` or `#endif` inside a block's branch (where a list of declarations,
    /// statements or cases ends)?
    pub(crate) fn at_if_config_clause_end(&self) -> bool {
        self.if_config_depth > 0 && matches!(self.directive_at(0), Some("elseif" | "else" | "endif"))
    }

    /// At `#elseif`, `#else` or `#endif` outside any block?
    pub(crate) fn at_stray_directive(&self) -> bool {
        self.if_config_depth == 0 && matches!(self.directive_at(0), Some("elseif" | "else" | "endif"))
    }

    /// "unexpected conditional compilation block terminator" for a stray `#endif` (skipped).
    pub(crate) fn stray_directive(&mut self) {
        let hash = self.bump().span;
        let name = self.bump().span;
        self.error(hash.to(name), "unexpected conditional compilation block terminator");
    }

    /// The first token of the `#if` block's first branch (after its condition's line; nested
    /// `#if` lines are skipped): decides what the block holds (cases, `.member` suffixes).
    fn if_config_first_body_token(&self) -> &Token {
        let mut i = 2;
        loop {
            while !self.nth(i).at_line_start && self.nth(i).kind != TokenKind::Eof {
                i += 1;
            }
            if self.directive_at(i) == Some("if") {
                i += 2;
                continue;
            }
            return self.nth(i);
        }
    }

    /// At an `#if` block of switch cases (`#if DEBUG\ncase .trace: …`)?
    pub(crate) fn at_if_config_of_cases(&self) -> bool {
        if !self.at_if_config() {
            return false;
        }
        let t = self.if_config_first_body_token();
        matches!(t.kind, TokenKind::Keyword(Keyword::Case | Keyword::Default)) || t.kind == TokenKind::At
    }

    /// At an `#if` block of postfix member accesses (`#if DEBUG\n.traced()\n#endif`)?
    pub(crate) fn at_postfix_if_config(&self) -> bool {
        self.at_if_config() && self.if_config_first_body_token().kind == TokenKind::Period
    }

    /// Parse an `#if` … `#endif` block at the current `#if`, with `branch` parsing each branch's
    /// contents (it stops at the next directive). Returns the active branch's result, `None` when
    /// no branch is active.
    pub(crate) fn parse_if_config<T>(&mut self, mut branch: impl FnMut(&mut Self) -> T) -> Option<T> {
        let start = self.span();
        let mut active = None;
        // the active branch's text, between its directive line and the next directive
        let mut kept: Option<Span> = None;
        let mut seen_else = false;
        let end;
        loop {
            let hash = self.bump();
            let name = self.bump();
            let directive = hash.span.to(name.span);
            let value = if name.is_kw(Keyword::Else) {
                if seen_else {
                    self.error(directive, "further conditions after #else are unreachable");
                }
                seen_else = true;
                if self.at_kw(Keyword::If) && !self.tok().at_line_start {
                    let sp = self.span();
                    self.emit(
                        Diagnostic::error(sp, "unexpected 'if' keyword following '#else' conditional compilation directive; did you mean '#elseif'?")
                            .with_suggestion(directive.to(sp), "#elseif", "write `#elseif`"),
                    );
                    self.bump();
                    self.parse_cfg_condition()
                } else {
                    Some(true)
                }
            } else {
                if seen_else {
                    self.error(directive, "further conditions after #else are unreachable");
                }
                self.parse_cfg_condition()
            };
            if value.is_none() {
                // (the condition's error is enough)
                while !self.tok().at_line_start && !self.at_eof() {
                    self.bump();
                }
            }
            self.end_directive_line(!name.is_kw(Keyword::Else));
            let body_lo = self.prev_span.hi;
            self.if_config_depth += 1;
            let r = self.nested(|p| Some(branch(p)), |_| None);
            self.if_config_depth -= 1;
            if kept.is_none() && value == Some(true) {
                kept = Some(Span::new(body_lo, self.span().lo.max(body_lo)));
                active = r;
            }
            match self.directive_at(0) {
                Some("elseif" | "else") => continue,
                Some("endif") => {
                    self.bump();
                    self.bump();
                    end = self.prev_span.hi;
                    self.end_directive_line(false);
                    break;
                }
                _ => {
                    let sp = self.span();
                    self.emit(
                        Diagnostic::error(sp, "expected #else or #endif at end of conditional compilation block")
                            .with_label(start, "this `#if` block is not closed"),
                    );
                    end = self.prev_span.hi.max(start.hi);
                    break;
                }
            }
        }
        match kept {
            Some(k) => {
                self.inactive.push(Span::new(start.lo, k.lo));
                self.inactive.push(Span::new(k.hi, end));
            }
            None => self.inactive.push(Span::new(start.lo, end)),
        }
        active
    }

    /// After a directive (and its condition): the rest of the line must be empty.
    fn end_directive_line(&mut self, after_condition: bool) {
        if self.tok().at_line_start || self.at_eof() {
            return;
        }
        let sp = self.span();
        // (a statement on the directive's line is extra tokens; anything else continues the condition)
        let statement = matches!(self.tok().kind, TokenKind::Keyword(k) if !matches!(k, Keyword::True | Keyword::False));
        let msg = if after_condition && !statement { "expected '&&' or '||' expression" } else { "extra tokens following conditional compilation directive" };
        self.error(sp, msg);
        while !self.tok().at_line_start && !self.at_eof() {
            self.bump();
        }
    }

    // ───────────────────────────────────────────────────────── conditions

    /// A condition, evaluated; `None` after an error (reported).
    fn parse_cfg_condition(&mut self) -> Option<bool> {
        if self.tok().at_line_start || self.at_eof() {
            let sp = self.prev_span.shrink_to_hi();
            self.error(sp, "incomplete condition in conditional compilation directive");
            return None;
        }
        self.parse_cfg_binary(Op::OrOr)
    }

    /// `a || b` (`op` is `||`) or `a && b` (`op` is `&&`, which binds tighter).
    fn parse_cfg_binary(&mut self, op: Op) -> Option<bool> {
        let operand = |p: &mut Self| if op == Op::OrOr { p.parse_cfg_binary(Op::AndAnd) } else { p.parse_cfg_unary() };
        let mut v = operand(self);
        while self.at_op(op) && !self.tok().at_line_start {
            self.bump();
            if self.at_eof() {
                let sp = self.prev_span.shrink_to_hi();
                self.error(sp, "incomplete condition in conditional compilation directive");
                return None;
            }
            let r = operand(self);
            v = match (v, r) {
                (Some(a), Some(b)) => Some(if op == Op::OrOr { a || b } else { a && b }),
                _ => None,
            };
        }
        v
    }

    fn parse_cfg_unary(&mut self) -> Option<bool> {
        if self.at_op(Op::Bang) {
            let bang = self.bump();
            if !bang.right_bound {
                self.error(bang.span, "unary operator cannot be separated from its operand");
                return None;
            }
            return self.parse_cfg_unary().map(|v| !v);
        }
        self.parse_cfg_primary()
    }

    fn parse_cfg_primary(&mut self) -> Option<bool> {
        let tok = self.tok().clone();
        match &tok.kind {
            TokenKind::LParen => {
                self.bump();
                let v = self.parse_cfg_binary(Op::OrOr);
                if !self.eat(TokenKind::RParen) {
                    let sp = self.span();
                    self.emit(Diagnostic::error(sp, "expected ')' in conditional compilation expression").with_label(tok.span, "to match this `(`"));
                    return None;
                }
                v
            }
            TokenKind::Keyword(Keyword::True) => {
                self.bump();
                Some(true)
            }
            TokenKind::Keyword(Keyword::False) => {
                self.bump();
                Some(false)
            }
            TokenKind::Ident { name, .. } => {
                let name = name.clone();
                self.bump();
                if self.at(&TokenKind::LParen) && self.span().lo == tok.span.hi {
                    self.parse_cfg_call(&name, tok.span)
                } else {
                    // a custom condition: `-D NAME` (or `DEBUG`)
                    Some(self.config.flags.contains(&name))
                }
            }
            _ => {
                self.emit(Diagnostic::error(tok.span, "invalid conditional compilation expression").with_note(format!("a condition is `true`, `false`, a custom condition (`DEBUG`, `-D NAME`), one of {FUNCTIONS}, or `!a`, `a && b`, `a || b` and parentheses over them")));
                if !tok.at_line_start && tok.kind != TokenKind::Eof {
                    self.bump();
                }
                None
            }
        }
    }

    /// `os(Linux)`, `compiler(>=6.0)`, `canImport(std.collections)`: at the `(`.
    fn parse_cfg_call(&mut self, name: &str, name_span: Span) -> Option<bool> {
        let open = self.bump().span;
        let mut args: Vec<Token> = vec![];
        let mut depth = 0;
        loop {
            match self.tok().kind {
                TokenKind::Eof => break,
                TokenKind::LParen => depth += 1,
                TokenKind::RParen if depth == 0 => break,
                TokenKind::RParen => depth -= 1,
                _ => {}
            }
            args.push(self.bump());
        }
        if !self.eat(TokenKind::RParen) {
            let sp = self.span();
            self.emit(Diagnostic::error(sp, "expected ')' in conditional compilation expression").with_label(open, "to match this `(`"));
            return None;
        }
        let call = name_span.to(self.prev_span);
        let config = self.config.clone();
        // the argument as one plain name (`Linux`, `_64`)
        let single = || match args.as_slice() {
            [t] => match &t.kind {
                TokenKind::Ident { name, .. } => Some((name.clone(), t.span)),
                _ => None,
            },
            _ => None,
        };
        let requires = |p: &mut Self, what: &str| {
            p.error(call, format!("'{name}' requires a single unlabeled argument for the {what}"));
            None
        };
        match name {
            "os" | "arch" | "targetEnvironment" | "_endian" | "_pointerBitWidth" | "_runtime" | "_hasAtomicBitWidth" | "hasFeature" | "hasAttribute" => {
                let what = match name {
                    "os" => "operating system",
                    "arch" => "architecture",
                    "targetEnvironment" => "environment",
                    "_endian" => "endianness",
                    "_pointerBitWidth" | "_hasAtomicBitWidth" => "bit width",
                    "_runtime" => "runtime",
                    "hasFeature" => "feature",
                    _ => "attribute",
                };
                let Some((arg, sp)) = single() else { return requires(self, what) };
                Some(self.eval_platform(&config, name, &arg, sp))
            }
            "compiler" | "swift" => {
                let text: String = args.iter().map(|t| self.token_text(t)).collect();
                let parsed = text.strip_prefix(">=").map(|v| (">=", v)).or_else(|| text.strip_prefix('<').map(|v| ("<", v))).and_then(|(op, v)| {
                    let parts: Option<Vec<u32>> = v.split('.').map(|c| c.parse().ok()).collect();
                    parts.filter(|p| !p.is_empty() && p.len() <= 5).map(|p| (op, p))
                });
                let Some((op, version)) = parsed else { return requires(self, "version comparison (>= or < a version)") };
                let current = if name == "swift" { ifconfig::SWIFT_VERSION } else { ifconfig::COMPILER_VERSION };
                Some(ifconfig::compare_version(current, op, &version))
            }
            "canImport" => {
                // `canImport(A.B)`, `canImport(A, _version: 1.2)` (the version is not checked)
                let mut path = vec![];
                let mut i = 0;
                while let Some(TokenKind::Ident { name, .. }) = args.get(i).map(|t| &t.kind) {
                    path.push(name.clone());
                    if args.get(i + 1).map(|t| &t.kind) == Some(&TokenKind::Period) {
                        i += 2;
                    } else {
                        i += 1;
                        break;
                    }
                }
                let rest_ok = match args.get(i).map(|t| &t.kind) {
                    None => true,
                    Some(TokenKind::Comma) => {
                        matches!(args.get(i + 1).and_then(|t| t.ident_name()), Some("_version" | "_underlyingVersion"))
                            && args.get(i + 2).map(|t| &t.kind) == Some(&TokenKind::Colon)
                            && args.len() > i + 3
                    }
                    _ => false,
                };
                if path.is_empty() || !rest_ok {
                    self.error(call, "'canImport' requires a module name");
                    return None;
                }
                Some((config.can_import)(&path))
            }
            _ => {
                self.emit(
                    Diagnostic::error(name_span, "invalid conditional compilation expression")
                        .with_note(format!("`{name}(…)` is not a platform condition; the conditions that take an argument are {FUNCTIONS}")),
                );
                None
            }
        }
    }

    /// The value of `os(arg)`, `arch(arg)`, …; an unknown name is a warning (and false).
    fn eval_platform(&mut self, config: &BuildConfig, function: &str, arg: &str, sp: Span) -> bool {
        let unknown = |p: &mut Self, what: &str, known: &[&str]| {
            let mut d = Diagnostic::warning(sp, format!("unknown {what} for build configuration '{function}'"));
            if let Some(k) = ifconfig::did_you_mean(arg, known) {
                d = d.with_suggestion(sp, k, format!("did you mean '{k}'?"));
            } else if !known.is_empty() {
                d = d.with_note(format!("known values: {}", known.join(", ")));
            }
            p.emit(d);
        };
        match function {
            "os" => {
                if !ifconfig::KNOWN_OS.contains(&arg) {
                    unknown(self, "operating system", ifconfig::KNOWN_OS);
                }
                config.is_os(arg)
            }
            "arch" => {
                if !ifconfig::KNOWN_ARCH.contains(&arg) {
                    unknown(self, "architecture", ifconfig::KNOWN_ARCH);
                }
                config.is_arch(arg)
            }
            "targetEnvironment" => {
                if !ifconfig::KNOWN_ENV.contains(&arg) {
                    unknown(self, "target environment", ifconfig::KNOWN_ENV);
                }
                config.is_target_environment(arg)
            }
            "_endian" => match arg {
                "little" => config.little_endian,
                "big" => !config.little_endian,
                _ => {
                    self.emit(Diagnostic::warning(sp, "unknown endianness for build configuration '_endian' (must be 'big' or 'little')"));
                    false
                }
            },
            "_pointerBitWidth" | "_hasAtomicBitWidth" => match arg.strip_prefix('_').and_then(|n| n.parse::<u32>().ok()) {
                Some(bits) if function == "_pointerBitWidth" => bits == config.pointer_width,
                Some(bits) => bits.is_power_of_two() && bits >= 8 && bits <= config.pointer_width,
                None => {
                    self.emit(Diagnostic::warning(sp, format!("unknown bit width for build configuration '{function}' (such as '_32' or '_64')")));
                    false
                }
            },
            "_runtime" => arg == "_Native",
            // no upcoming or experimental features are switched on
            "hasFeature" => false,
            _ => ifconfig::SWIFT_ATTRIBUTES.contains(&arg),
        }
    }
}
