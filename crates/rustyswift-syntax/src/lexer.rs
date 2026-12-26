//! The rustyswift lexer.
//!
//! Lexes a whole file into a `Vec<Token>` ending with `Eof`. Whitespace and comments are
//! skipped; each token records `at_line_start` and its left/right boundness, from which
//! operator fixity is derived exactly as Swift does (see `docs/research`, §1.8).
//!
//! String literals become a single [`TokenKind::Str`] token whose interpolation segments
//! hold the (recursively lexed) tokens of the interpolated expression, with absolute spans.

use crate::diag::Diagnostic;
use crate::span::Span;
use crate::token::{Fixity, Keyword, Op, StrLit, StrSeg, Token, TokenKind};

/// Lex `src` into tokens (always terminated by `Eof`) and diagnostics.
pub fn lex(src: &str) -> (Vec<Token>, Vec<Diagnostic>) {
    let mut lx = Lexer { src, bytes: src.as_bytes(), pos: 0, diags: Vec::new(), trivia_end: usize::MAX, interp_depth: 0, too_deep_reported: false };
    lx.skip_shebang();
    let (tokens, _) = lx.lex_tokens(Mode::File);
    (tokens, lx.diags)
}

/// Move every token's span (an interpolation's tokens too) `by` bytes later.
pub fn shift_tokens(tokens: &mut [Token], by: u32) {
    for t in tokens {
        t.span = t.span.shifted(by);
        if let TokenKind::Str(lit) = &mut t.kind {
            for seg in &mut lit.segments {
                if let crate::token::StrSeg::Interp { tokens, span } = seg {
                    *span = span.shifted(by);
                    shift_tokens(tokens, by);
                }
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    File,
    /// Inside `\( ... )`; `multiline` is true inside a `"""` string.
    Interp { multiline: bool },
}

struct Lexer<'a> {
    src: &'a str,
    bytes: &'a [u8],
    pos: usize,
    diags: Vec<Diagnostic>,
    /// Byte offset where the most recent run of trivia ended (if it consumed anything).
    trivia_end: usize,
    /// Nesting of `\( … )` interpolations being lexed (each one recurses into `lex_tokens`).
    interp_depth: u32,
    /// "nested too deeply" is reported once per file.
    too_deep_reported: bool,
}

/// Maximum nesting of string interpolations (`"\("\(…)")"`): the lexer recurses once per
/// level (issue #82). Below the parser's `MAX_DEPTH`, which each level also costs at least
/// one of, so this is the error that is reported.
const MAX_INTERP_DEPTH: u32 = 64;

fn sp(lo: usize, hi: usize) -> Span {
    Span::new(lo as u32, hi as u32)
}

fn is_op_char(c: u8) -> bool {
    matches!(c, b'/' | b'=' | b'-' | b'+' | b'*' | b'%' | b'<' | b'>' | b'!' | b'&' | b'|' | b'^' | b'~' | b'?' | b'.')
}

/// A Unicode character that Swift allows in an operator (its `operator-head` ranges): math
/// symbols, arrows, box drawing, `•`, `√`, `×`, `÷` …
fn is_unicode_op_char(c: char) -> bool {
    matches!(c as u32,
        0xA1..=0xA7 | 0xA9 | 0xAB | 0xAC | 0xAE | 0xB0 | 0xB1 | 0xB6 | 0xBB | 0xBF | 0xD7 | 0xF7
        | 0x2016..=0x2017 | 0x2020..=0x2027 | 0x2030..=0x203E | 0x2041..=0x2053 | 0x2055..=0x205E
        | 0x2190..=0x23FF | 0x2500..=0x2775 | 0x2794..=0x2BFF | 0x2E00..=0x2E7F | 0x3001..=0x3003
        | 0x3008..=0x3020 | 0x3030)
}

fn is_ident_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

fn is_ident_continue(c: char) -> bool {
    c == '_' || c == '$' || c.is_alphanumeric()
}

/// Pieces of a multi-line string literal before indentation stripping.
enum MlPiece {
    /// leading whitespace of a content line, with its start offset
    Indent(String, usize),
    Text(String),
    Newline,
    Interp(Vec<Token>, Span),
}

impl<'a> Lexer<'a> {
    fn err(&mut self, lo: usize, hi: usize, msg: impl Into<String>) -> &mut Diagnostic {
        let d = Diagnostic::error(sp(lo, hi), msg);
        self.diags.push(d);
        let last = self.diags.len() - 1;
        &mut self.diags[last]
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn peek_at(&self, n: usize) -> Option<u8> {
        self.bytes.get(self.pos + n).copied()
    }

    fn peek_char(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump_char(&mut self) -> Option<char> {
        let c = self.peek_char()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn starts_with(&self, s: &str) -> bool {
        self.src[self.pos..].starts_with(s)
    }

    fn skip_shebang(&mut self) {
        if self.starts_with("#!") {
            while let Some(c) = self.peek() {
                if c == b'\n' {
                    break;
                }
                self.pos += 1;
            }
        }
    }

    /// Skip whitespace and comments; returns whether a newline was seen.
    fn skip_trivia(&mut self) -> bool {
        let start = self.pos;
        let mut newline = false;
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\r' | 0x0b | 0x0c) => self.pos += 1,
                Some(b'\n') => {
                    newline = true;
                    self.pos += 1;
                }
                Some(b'/') if self.peek_at(1) == Some(b'/') => {
                    while let Some(c) = self.peek() {
                        if c == b'\n' {
                            break;
                        }
                        self.pos += 1;
                    }
                }
                Some(b'/') if self.peek_at(1) == Some(b'*') => {
                    let lo = self.pos;
                    self.pos += 2;
                    let mut depth = 1u32;
                    while depth > 0 {
                        match self.peek() {
                            None => {
                                self.err(lo, lo + 2, "unterminated block comment")
                                    .with_note_mut("block comments nest; every `/*` needs a matching `*/`");
                                break;
                            }
                            Some(b'*') if self.peek_at(1) == Some(b'/') => {
                                depth -= 1;
                                self.pos += 2;
                            }
                            Some(b'/') if self.peek_at(1) == Some(b'*') => {
                                depth += 1;
                                self.pos += 2;
                            }
                            Some(b'\n') => {
                                newline = true;
                                self.pos += 1;
                            }
                            Some(_) => self.pos += 1,
                        }
                    }
                }
                _ => break,
            }
        }
        if self.pos > start {
            self.trivia_end = self.pos;
        }
        newline
    }

    /// Swift's left-boundness rule for a token starting at `lo`.
    fn is_left_bound(&self, lo: usize) -> bool {
        if lo == 0 || self.trivia_end == lo {
            return false;
        }
        !matches!(self.bytes[lo - 1], b' ' | b'\r' | b'\n' | b'\t' | b'(' | b'[' | b'{' | b',' | b';' | b':')
    }

    /// Swift's right-boundness rule for a token ending at `hi`.
    fn is_right_bound(&self, hi: usize, left_bound: bool) -> bool {
        match self.bytes.get(hi) {
            None => false,
            Some(b' ' | b'\r' | b'\n' | b'\t' | b')' | b']' | b'}' | b',' | b';' | b':') => false,
            Some(b'.') => !left_bound,
            Some(b'/') => !matches!(self.bytes.get(hi + 1), Some(b'/' | b'*')),
            Some(_) => true,
        }
    }

    fn make(&self, kind: TokenKind, lo: usize, hi: usize, at_line_start: bool) -> Token {
        let left_bound = self.is_left_bound(lo);
        let right_bound = self.is_right_bound(hi, left_bound);
        Token { kind, span: sp(lo, hi), at_line_start, left_bound, right_bound }
    }

    /// Lex tokens until EOF (file mode) or the `)` closing an interpolation.
    /// Returns the tokens (terminated by `Eof`) and whether the interpolation was closed.
    fn lex_tokens(&mut self, mode: Mode) -> (Vec<Token>, bool) {
        let mut toks: Vec<Token> = Vec::new();
        let mut paren_depth = 0u32;
        let mut first = true;
        loop {
            let newline = self.skip_trivia();
            let at_line_start = newline || (first && mode == Mode::File);
            first = false;
            let lo = self.pos;
            if let Mode::Interp { multiline } = mode {
                if self.peek().is_none() || (newline && !multiline) {
                    // unterminated; the string lexer reports it
                    toks.push(Token { kind: TokenKind::Eof, span: sp(lo, lo), at_line_start, left_bound: false, right_bound: false });
                    return (toks, false);
                }
                if self.peek() == Some(b')') && paren_depth == 0 {
                    toks.push(Token { kind: TokenKind::Eof, span: sp(lo, lo), at_line_start, left_bound: true, right_bound: false });
                    return (toks, true);
                }
            }
            let Some(c) = self.peek_char() else {
                toks.push(Token { kind: TokenKind::Eof, span: sp(lo, lo), at_line_start: true, left_bound: false, right_bound: false });
                return (toks, true);
            };
            match c {
                '(' => paren_depth += 1,
                ')' => paren_depth = paren_depth.saturating_sub(1),
                _ => {}
            }
            if is_op_char(c as u8) && c.is_ascii() {
                self.lex_operator(&mut toks, at_line_start);
                continue;
            }
            let kind = self.lex_one(c);
            let tok = self.make(kind, lo, self.pos, at_line_start);
            toks.push(tok);
        }
    }

    /// Lex a single non-operator token starting with `c`.
    fn lex_one(&mut self, c: char) -> TokenKind {
        let lo = self.pos;
        match c {
            '(' => self.punct(TokenKind::LParen),
            ')' => self.punct(TokenKind::RParen),
            '[' => self.punct(TokenKind::LBracket),
            ']' => self.punct(TokenKind::RBracket),
            '{' => self.punct(TokenKind::LBrace),
            '}' => self.punct(TokenKind::RBrace),
            ',' => self.punct(TokenKind::Comma),
            ';' => self.punct(TokenKind::Semi),
            ':' => self.punct(TokenKind::Colon),
            '@' => self.punct(TokenKind::At),
            '"' => self.lex_string(0),
            '#' => {
                let mut n = 0;
                while self.peek_at(n) == Some(b'#') {
                    n += 1;
                }
                if self.peek_at(n) == Some(b'"') {
                    self.lex_string(n)
                } else {
                    self.punct(TokenKind::Hash)
                }
            }
            '\'' => self.lex_char(),
            '`' => self.lex_escaped_ident(),
            '$' => {
                self.pos += 1;
                let start = self.pos;
                while self.peek().is_some_and(|b| b.is_ascii_digit()) {
                    self.pos += 1;
                }
                let digits_end = self.pos;
                if digits_end > start && !self.peek_char().is_some_and(is_ident_continue) {
                    match self.src[start..digits_end].parse::<u32>() {
                        Ok(n) => TokenKind::Dollar(n),
                        Err(_) => {
                            self.err(lo, digits_end, "closure parameter index is too large");
                            TokenKind::Dollar(0)
                        }
                    }
                } else {
                    while self.peek_char().is_some_and(is_ident_continue) {
                        self.bump_char();
                    }
                    if self.pos == start {
                        self.err(lo, self.pos, "expected a number or identifier after `$`");
                        return TokenKind::Unknown;
                    }
                    TokenKind::Ident { name: self.src[lo..self.pos].to_string(), escaped: false }
                }
            }
            '\\' => {
                self.pos += 1;
                TokenKind::Backslash
            }
            c if c.is_ascii_digit() => self.lex_number(),
            c if is_ident_start(c) => {
                while self.peek_char().is_some_and(is_ident_continue) {
                    self.bump_char();
                }
                let text = &self.src[lo..self.pos];
                if text == "_" {
                    TokenKind::Underscore
                } else if let Some(kw) = Keyword::from_text(text) {
                    TokenKind::Keyword(kw)
                } else {
                    TokenKind::Ident { name: text.to_string(), escaped: false }
                }
            }
            // a custom operator spelled with Unicode operator characters (`•`, `√`, `∪`, `⊕`)
            c if is_unicode_op_char(c) => {
                while let Some(c) = self.peek_char() {
                    if !(is_unicode_op_char(c) || (c.is_ascii() && is_op_char(c as u8) && c != '.')) {
                        break;
                    }
                    if c == '/' && matches!(self.peek_at(1), Some(b'/' | b'*')) {
                        break;
                    }
                    self.bump_char();
                }
                let left_bound = self.is_left_bound(lo);
                let right_bound = self.is_right_bound(self.pos, left_bound);
                let fixity = match (left_bound, right_bound) {
                    (true, false) => Fixity::Postfix,
                    (false, true) => Fixity::Prefix,
                    _ => Fixity::Binary,
                };
                TokenKind::CustomOp(self.src[lo..self.pos].to_string(), fixity)
            }
            other => {
                self.bump_char();
                self.err(lo, self.pos, format!("unknown character `{}`", other.escape_debug()));
                TokenKind::Unknown
            }
        }
    }

    fn punct(&mut self, kind: TokenKind) -> TokenKind {
        self.pos += 1;
        kind
    }

    fn lex_escaped_ident(&mut self) -> TokenKind {
        let lo = self.pos;
        self.pos += 1;
        let start = self.pos;
        if self.peek_char().is_some_and(is_ident_start) {
            while self.peek_char().is_some_and(is_ident_continue) {
                self.bump_char();
            }
        }
        let end = self.pos;
        if self.peek() == Some(b'`') && end > start {
            self.pos += 1;
            TokenKind::Ident { name: self.src[start..end].to_string(), escaped: true }
        } else {
            self.err(lo, self.pos.max(lo + 1), "expected an identifier followed by `` ` ``");
            TokenKind::Unknown
        }
    }

    fn lex_number(&mut self) -> TokenKind {
        let lo = self.pos;
        // A number directly after `.` (tuple index `t.0.1`) never has a fraction.
        let after_period = lo > 0 && self.bytes[lo - 1] == b'.' && !(lo > 1 && self.bytes[lo - 2] == b'.');
        let radix = match (self.peek(), self.peek_at(1)) {
            (Some(b'0'), Some(b'x')) => 16,
            (Some(b'0'), Some(b'o')) => 8,
            (Some(b'0'), Some(b'b')) => 2,
            _ => 10,
        };
        if radix != 10 {
            self.pos += 2;
            let start = self.pos;
            while self.peek().is_some_and(|b| b.is_ascii_hexdigit() || b == b'_') {
                self.pos += 1;
            }
            let digits = &self.src[start..self.pos];
            if let Some(bad) = digits.chars().find(|c| *c != '_' && !c.is_digit(radix)) {
                self.err(lo, self.pos, format!("invalid digit `{bad}` in base-{radix} integer literal"));
            } else if !digits.chars().any(|c| c != '_') {
                self.err(lo, self.pos, format!("expected base-{radix} digits after `{}`", &self.src[lo..lo + 2]));
            }
            self.check_number_suffix(lo);
            return TokenKind::Int(self.src[lo..self.pos].replace('_', ""));
        }
        while self.peek().is_some_and(|b| b.is_ascii_digit() || b == b'_') {
            self.pos += 1;
        }
        let mut is_float = false;
        if !after_period && self.peek() == Some(b'.') && self.peek_at(1).is_some_and(|b| b.is_ascii_digit()) {
            is_float = true;
            self.pos += 1;
            while self.peek().is_some_and(|b| b.is_ascii_digit() || b == b'_') {
                self.pos += 1;
            }
        }
        if !after_period && matches!(self.peek(), Some(b'e' | b'E')) {
            let sign = usize::from(matches!(self.peek_at(1), Some(b'+' | b'-')));
            if self.peek_at(1 + sign).is_some_and(|b| b.is_ascii_digit()) {
                is_float = true;
                self.pos += 1 + sign;
                while self.peek().is_some_and(|b| b.is_ascii_digit() || b == b'_') {
                    self.pos += 1;
                }
            }
        }
        self.check_number_suffix(lo);
        let text = self.src[lo..self.pos].replace('_', "");
        if is_float { TokenKind::Float(text) } else { TokenKind::Int(text) }
    }

    fn check_number_suffix(&mut self, lo: usize) {
        let start = self.pos;
        while self.peek_char().is_some_and(is_ident_continue) {
            self.bump_char();
        }
        if self.pos > start {
            let suffix = self.src[start..self.pos].to_string();
            self.err(start, self.pos, format!("invalid suffix `{suffix}` on numeric literal"))
                .labels
                .push((sp(lo, start), "numeric literal".into()));
        }
    }

    /// Decode an escape sequence; `self.pos` is just after the backslash (and `#`s).
    /// Returns `None` after reporting an error.
    fn lex_escape(&mut self, bs_lo: usize) -> Option<char> {
        let c = self.bump_char()?;
        Some(match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '0' => '\0',
            '\\' => '\\',
            '"' => '"',
            '\'' => '\'',
            'u' => {
                if self.peek() != Some(b'{') {
                    self.err(bs_lo, self.pos, "expected `{` in unicode escape: `\\u{1F600}`");
                    return None;
                }
                self.pos += 1;
                let start = self.pos;
                while self.peek().is_some_and(|b| b.is_ascii_hexdigit()) {
                    self.pos += 1;
                }
                let hex = &self.src[start..self.pos];
                if self.peek() != Some(b'}') {
                    self.err(bs_lo, self.pos, "expected `}` to end unicode escape");
                    return None;
                }
                self.pos += 1;
                if hex.is_empty() || hex.len() > 8 {
                    self.err(bs_lo, self.pos, "unicode escape must have between 1 and 8 hex digits");
                    return None;
                }
                match u32::from_str_radix(hex, 16).ok().and_then(char::from_u32) {
                    Some(ch) => ch,
                    None => {
                        self.err(bs_lo, self.pos, format!("invalid unicode scalar `\\u{{{hex}}}`"));
                        return None;
                    }
                }
            }
            other => {
                self.err(bs_lo, self.pos, format!("invalid escape sequence `\\{}`", other.escape_debug()))
                    .with_note_mut("valid escapes are `\\n`, `\\t`, `\\r`, `\\0`, `\\\\`, `\\\"`, `\\'`, `\\u{...}` and `\\(...)`");
                return None;
            }
        })
    }

    /// At `\` + hashes inside a string: is this an escape for a string with `hashes` `#`s?
    fn at_escape(&self, hashes: usize) -> bool {
        self.peek() == Some(b'\\') && (1..=hashes).all(|i| self.peek_at(i) == Some(b'#'))
    }

    fn at_closing_quote(&self, hashes: usize, multiline: bool) -> bool {
        let q = if multiline { 3 } else { 1 };
        (0..q).all(|i| self.peek_at(i) == Some(b'"')) && (0..hashes).all(|i| self.peek_at(q + i) == Some(b'#'))
    }

    /// Lex `\(` ... `)` with `self.pos` at the `(`. Returns the segment.
    fn lex_interpolation(&mut self, bs_lo: usize, multiline: bool) -> Option<(Vec<Token>, Span)> {
        if self.interp_depth >= MAX_INTERP_DEPTH {
            return self.skip_interpolation(bs_lo, multiline);
        }
        self.pos += 1; // (
        let saved_trivia = self.trivia_end;
        self.interp_depth += 1;
        let (tokens, closed) = self.lex_tokens(Mode::Interp { multiline });
        self.interp_depth -= 1;
        self.trivia_end = saved_trivia;
        if !closed {
            return None;
        }
        self.pos += 1; // )
        Some((tokens, sp(bs_lo, self.pos)))
    }

    /// An interpolation nested past `MAX_INTERP_DEPTH`: report it (once), then skip to its
    /// matching `)` by counting parentheses, without lexing (or recursing into) its contents.
    #[cold]
    fn skip_interpolation(&mut self, bs_lo: usize, multiline: bool) -> Option<(Vec<Token>, Span)> {
        if !self.too_deep_reported {
            self.too_deep_reported = true;
            self.err(bs_lo, self.pos + 1, "string interpolation is nested too deeply")
                .with_note_mut(&format!("at most {MAX_INTERP_DEPTH} levels of `\\( … )` can be nested"));
        }
        self.pos += 1; // (
        let mut depth = 0u32;
        while let Some(c) = self.peek() {
            match c {
                b'\n' | b'\r' if !multiline => return None,
                b'(' => depth += 1,
                b')' if depth == 0 => {
                    let at = self.pos;
                    self.pos += 1;
                    // a placeholder operand (`nil`) so the parser has nothing more to report
                    let tok = |kind| Token { kind, span: sp(at, at), at_line_start: false, left_bound: true, right_bound: false };
                    return Some((vec![tok(TokenKind::Keyword(crate::token::Keyword::Nil)), tok(TokenKind::Eof)], sp(bs_lo, self.pos)));
                }
                b')' => depth -= 1,
                _ => {}
            }
            self.pos += 1;
        }
        None
    }

    fn lex_string(&mut self, hashes: usize) -> TokenKind {
        let lo = self.pos;
        self.pos += hashes;
        if self.starts_with("\"\"\"") {
            self.pos += 3;
            return self.lex_multiline_string(lo, hashes);
        }
        self.pos += 1;
        let mut segs: Vec<StrSeg> = Vec::new();
        let mut text = String::new();
        loop {
            if self.at_closing_quote(hashes, false) {
                self.pos += 1 + hashes;
                break;
            }
            match self.peek() {
                None | Some(b'\n') | Some(b'\r') => {
                    self.err(lo, self.pos, "unterminated string literal")
                        .with_note_mut("use a multi-line string literal (`\"\"\"`) for text spanning several lines");
                    break;
                }
                _ => {}
            }
            if self.at_escape(hashes) {
                let bs_lo = self.pos;
                self.pos += 1 + hashes;
                if self.peek() == Some(b'(') {
                    match self.lex_interpolation(bs_lo, false) {
                        Some((tokens, span)) => {
                            if !text.is_empty() {
                                segs.push(StrSeg::Lit(std::mem::take(&mut text)));
                            }
                            segs.push(StrSeg::Interp { tokens, span });
                        }
                        None => {
                            self.err(lo, self.pos, "unterminated string literal")
                                .labels
                                .push((sp(bs_lo, bs_lo + 2 + hashes), "interpolation not closed by `)`".into()));
                            break;
                        }
                    }
                } else if let Some(ch) = self.lex_escape(bs_lo) {
                    text.push(ch);
                }
                continue;
            }
            if let Some(ch) = self.bump_char() {
                text.push(ch);
            }
        }
        if !text.is_empty() || segs.is_empty() {
            segs.push(StrSeg::Lit(text));
        }
        TokenKind::Str(Box::new(StrLit { segments: segs, raw: hashes > 0, multiline: false }))
    }

    fn lex_multiline_string(&mut self, lo: usize, hashes: usize) -> TokenKind {
        // The opening delimiter must be followed by a newline.
        while matches!(self.peek(), Some(b' ' | b'\t')) {
            self.pos += 1;
        }
        if self.peek() == Some(b'\r') {
            self.pos += 1;
        }
        if self.peek() == Some(b'\n') {
            self.pos += 1;
        } else {
            self.err(lo, self.pos, "multi-line string literal content must begin on a new line");
        }

        let mut pieces: Vec<MlPiece> = Vec::new();
        let mut closing_indent: Option<String> = None;
        let mut closing_lo = self.pos;
        'lines: loop {
            // start of a content line
            let ind_lo = self.pos;
            while matches!(self.peek(), Some(b' ' | b'\t')) {
                self.pos += 1;
            }
            let indent = self.src[ind_lo..self.pos].to_string();
            if self.at_closing_quote(hashes, true) {
                closing_lo = self.pos;
                closing_indent = Some(indent);
                self.pos += 3 + hashes;
                break;
            }
            pieces.push(MlPiece::Indent(indent, ind_lo));
            let mut text = String::new();
            loop {
                if self.at_closing_quote(hashes, true) {
                    if !text.is_empty() {
                        pieces.push(MlPiece::Text(std::mem::take(&mut text)));
                    }
                    self.err(self.pos, self.pos + 3, "multi-line string literal closing delimiter must begin on a new line");
                    closing_lo = self.pos;
                    closing_indent = Some(String::new());
                    self.pos += 3 + hashes;
                    // keep the content of this last line (no newline is dropped)
                    pieces.push(MlPiece::Newline);
                    break 'lines;
                }
                match self.peek() {
                    None => {
                        self.err(lo, lo + 3 + hashes, "unterminated multi-line string literal");
                        if !text.is_empty() {
                            pieces.push(MlPiece::Text(text));
                        }
                        break 'lines;
                    }
                    Some(b'\r') if self.peek_at(1) == Some(b'\n') => {
                        self.pos += 1;
                    }
                    Some(b'\n') => {
                        self.pos += 1;
                        if !text.is_empty() {
                            pieces.push(MlPiece::Text(std::mem::take(&mut text)));
                        }
                        pieces.push(MlPiece::Newline);
                        continue 'lines;
                    }
                    _ => {}
                }
                if self.at_escape(hashes) {
                    let bs_lo = self.pos;
                    self.pos += 1 + hashes;
                    // line continuation: `\` followed by optional spaces and a newline
                    let save = self.pos;
                    while matches!(self.peek(), Some(b' ' | b'\t')) {
                        self.pos += 1;
                    }
                    if self.peek() == Some(b'\r') {
                        self.pos += 1;
                    }
                    if self.peek() == Some(b'\n') {
                        self.pos += 1;
                        if !text.is_empty() {
                            pieces.push(MlPiece::Text(std::mem::take(&mut text)));
                        }
                        continue 'lines;
                    }
                    self.pos = save;
                    if self.peek() == Some(b'(') {
                        match self.lex_interpolation(bs_lo, true) {
                            Some((tokens, span)) => {
                                if !text.is_empty() {
                                    pieces.push(MlPiece::Text(std::mem::take(&mut text)));
                                }
                                pieces.push(MlPiece::Interp(tokens, span));
                            }
                            None => {
                                self.err(bs_lo, self.pos, "unterminated string interpolation");
                                break 'lines;
                            }
                        }
                    } else if let Some(ch) = self.lex_escape(bs_lo) {
                        text.push(ch);
                    }
                    continue;
                }
                if let Some(ch) = self.bump_char() {
                    text.push(ch);
                }
            }
        }

        // Drop the newline right before the closing delimiter.
        if closing_indent.is_some()
            && let Some(MlPiece::Newline) = pieces.last() {
                pieces.pop();
            }
        let closing_indent = closing_indent.unwrap_or_default();
        let mut segs: Vec<StrSeg> = Vec::new();
        let mut text = String::new();
        let n = pieces.len();
        let mut i = 0;
        while i < n {
            match &pieces[i] {
                MlPiece::Indent(ind, ind_lo) => {
                    let blank_line = matches!(pieces.get(i + 1), None | Some(MlPiece::Newline) | Some(MlPiece::Indent(..)));
                    if let Some(rest) = ind.strip_prefix(closing_indent.as_str()) {
                        if !blank_line {
                            text.push_str(rest);
                        }
                    } else if !blank_line {
                        let ind_lo = *ind_lo;
                        self.err(ind_lo, ind_lo + ind.len(), "insufficient indentation of line in multi-line string literal")
                            .with_label_mut(sp(closing_lo, closing_lo + 3), "closing delimiter determines the indentation")
                            .with_note_mut("every line must begin with the same whitespace as the closing `\"\"\"`");
                    }
                }
                MlPiece::Text(t) => text.push_str(t),
                MlPiece::Newline => text.push('\n'),
                MlPiece::Interp(tokens, span) => {
                    if !text.is_empty() {
                        segs.push(StrSeg::Lit(std::mem::take(&mut text)));
                    }
                    segs.push(StrSeg::Interp { tokens: tokens.clone(), span: *span });
                }
            }
            i += 1;
        }
        if !text.is_empty() || segs.is_empty() {
            segs.push(StrSeg::Lit(text));
        }
        TokenKind::Str(Box::new(StrLit { segments: segs, raw: hashes > 0, multiline: true }))
    }

    fn lex_char(&mut self) -> TokenKind {
        let lo = self.pos;
        self.pos += 1;
        let mut chars = Vec::new();
        loop {
            match self.peek() {
                Some(b'\'') => {
                    self.pos += 1;
                    break;
                }
                None | Some(b'\n') => {
                    self.err(lo, self.pos, "unterminated character literal");
                    return TokenKind::Char(chars.first().copied().unwrap_or('\0'));
                }
                Some(b'\\') => {
                    let bs = self.pos;
                    self.pos += 1;
                    if let Some(c) = self.lex_escape(bs) {
                        chars.push(c);
                    } else {
                        chars.push('\0');
                    }
                }
                Some(_) => {
                    if let Some(c) = self.bump_char() {
                        chars.push(c);
                    }
                }
            }
        }
        match chars.as_slice() {
            [c] => TokenKind::Char(*c),
            [] => {
                self.err(lo, self.pos, "empty character literal");
                TokenKind::Char('\0')
            }
            [c, ..] => {
                let text: String = chars.iter().collect();
                let c = *c;
                let end = self.pos;
                self.err(lo, end, "character literal may only contain one character")
                    .with_suggestion_mut(sp(lo, end), format!("\"{}\"", text.escape_debug()), "if you meant to write a string literal, use double quotes");
                TokenKind::Char(c)
            }
        }
    }

    /// Lex an operator (or `.`) and push one or more tokens.
    fn lex_operator(&mut self, toks: &mut Vec<Token>, at_line_start: bool) {
        let lo = self.pos;
        let first = self.bytes[lo];
        let left_bound = self.is_left_bound(lo);

        // `.` alone is a period; an operator may only contain `.` when it starts with one.
        if first == b'.' && self.peek_at(1) != Some(b'.') {
            self.pos += 1;
            let tok = self.make(TokenKind::Period, lo, self.pos, at_line_start);
            toks.push(tok);
            return;
        }

        // Postfix `?` / `!` directly after an operand (`x!.y`, `a?.b`, `as?`), except `x!=y`.
        if (first == b'?' || first == b'!') && left_bound {
            let is_ne = first == b'!' && self.peek_at(1) == Some(b'=') && self.peek_at(2) != Some(b'=');
            if !is_ne {
                self.pos += 1;
                let op = if first == b'?' { Op::Question } else { Op::Bang };
                let right_bound = self.is_right_bound(self.pos, true);
                toks.push(Token { kind: TokenKind::Op(op, Fixity::Postfix), span: sp(lo, self.pos), at_line_start, left_bound, right_bound });
                return;
            }
        }

        // Maximal munch.
        self.pos += 1;
        while let Some(c) = self.peek() {
            if !is_op_char(c) || (c == b'.' && first != b'.') {
                break;
            }
            // `//` or `/*` inside the run starts a comment
            if c == b'/' && matches!(self.peek_at(1), Some(b'/' | b'*')) {
                break;
            }
            self.pos += 1;
        }
        let hi = self.pos;
        let text = &self.src[lo..hi];
        if let Some(op) = Op::from_text(text) {
            let tok = self.classify(op, lo, hi, at_line_start);
            toks.push(tok);
            return;
        }

        // `>>>` closing nested generic argument lists: one `>` token per character
        // (the parser reports an error if they appear anywhere else). With whitespace before
        // it (`f >>> g`, `infix operator >>>`) the run is a custom operator instead.
        if text.bytes().all(|b| b == b'>') && text.len() <= 256 && (left_bound || text.len() < 3) {
            for i in lo..hi {
                let mut tok = self.classify_quiet(Op::Gt, i, i + 1, at_line_start && i == lo);
                if i > lo {
                    tok.left_bound = true;
                }
                toks.push(tok);
            }
            return;
        }

        // `W<Int>?`, `Array<W<Int>>!`: `>`s closing generic argument lists, then postfix `?`/`!`.
        let gts = text.bytes().take_while(|&b| b == b'>').count();
        if gts > 0 && text.len() > gts && text.bytes().skip(gts).all(|b| b == b'?' || b == b'!') {
            for i in lo..hi {
                let (op, fixity) = match self.bytes[i] {
                    b'>' => (Op::Gt, None),
                    b'?' => (Op::Question, Some(Fixity::Postfix)),
                    _ => (Op::Bang, Some(Fixity::Postfix)),
                };
                let mut tok = match fixity {
                    None => self.classify_quiet(op, i, i + 1, at_line_start && i == lo),
                    Some(f) => Token {
                        kind: TokenKind::Op(op, f),
                        span: sp(i, i + 1),
                        at_line_start: false,
                        left_bound: true,
                        right_bound: self.is_right_bound(i + 1, true),
                    },
                };
                if i > lo {
                    tok.left_bound = true;
                }
                toks.push(tok);
            }
            return;
        }

        // A custom operator (`<>`, `|>`, `**`): one token, like Swift's maximal munch. Its
        // declaration and functions give it a meaning (or the parser and the lowering report it).
        // (a long run is pasted junk or fuzzer output, reported below)
        if hi - lo <= 4 * Op::MAX_LEN {
            let right_bound = self.is_right_bound(hi, left_bound);
            let fixity = match (left_bound, right_bound) {
                (true, false) => Fixity::Postfix,
                (false, true) => Fixity::Prefix,
                _ => Fixity::Binary,
            };
            toks.push(Token { kind: TokenKind::CustomOp(text.to_string(), fixity), span: sp(lo, hi), at_line_start, left_bound, right_bound });
            return;
        }
        // Unknown operator: report, then split greedily into known operators for recovery.
        // (operator characters are ASCII, so any byte offset is a char boundary)
        let shown = if text.len() > 16 { format!("{}…", &text[..16]) } else { text.to_string() };
        let d = Diagnostic::error(sp(lo, hi), format!("`{shown}` is not a valid operator"))
            .with_note("rustyswift has no custom operators; operators that follow each other need whitespace between them, as in `a + -b`");
        self.diags.push(d);
        // A long run (pasted junk, fuzzer output) is one unknown token: splitting it would give
        // the parser thousands of operators to report one by one.
        if hi - lo > 4 * Op::MAX_LEN {
            toks.push(self.make(TokenKind::Unknown, lo, hi, at_line_start));
            return;
        }
        // Operators are at most `Op::MAX_LEN` bytes long, so only that many ends are tried at
        // each start: linear in the length of the run (issue #83).
        let mut start = lo;
        while start < hi {
            let mut end = hi.min(start + Op::MAX_LEN);
            while end > start + 1 && Op::from_text(&self.src[start..end]).is_none() {
                end -= 1;
            }
            match Op::from_text(&self.src[start..end]) {
                Some(op) => {
                    let mut tok = self.classify_quiet(op, start, end, at_line_start && start == lo);
                    if start > lo {
                        tok.left_bound = true;
                    }
                    toks.push(tok);
                }
                None => toks.push(self.make(TokenKind::Unknown, start, end, at_line_start && start == lo)),
            }
            start = end;
        }
    }

    fn classify_quiet(&self, op: Op, lo: usize, hi: usize, at_line_start: bool) -> Token {
        let left_bound = self.is_left_bound(lo);
        let right_bound = self.is_right_bound(hi, left_bound);
        let fixity = fixity_for(op, left_bound, right_bound);
        Token { kind: TokenKind::Op(op, fixity), span: sp(lo, hi), at_line_start, left_bound, right_bound }
    }

    fn classify(&mut self, op: Op, lo: usize, hi: usize, at_line_start: bool) -> Token {
        let tok = self.classify_quiet(op, lo, hi, at_line_start);
        if op == Op::Assign && tok.left_bound != tok.right_bound {
            let d = Diagnostic::error(tok.span, "`=` must have consistent whitespace on both sides")
                .with_label(tok.span, "add or remove whitespace around `=`");
            self.diags.push(d);
        }
        tok
    }
}

/// Swift's fixity classification for a known operator.
pub fn fixity_for(op: Op, left_bound: bool, right_bound: bool) -> Fixity {
    match op {
        Op::Assign | Op::Arrow => Fixity::Binary,
        Op::Question => {
            if left_bound {
                Fixity::Postfix
            } else {
                Fixity::Binary
            }
        }
        _ => match (left_bound, right_bound) {
            (true, false) => Fixity::Postfix,
            (false, true) => Fixity::Prefix,
            _ => Fixity::Binary,
        },
    }
}

/// Small helpers for mutating a diagnostic in place.
trait DiagExt {
    fn with_note_mut(&mut self, note: &str) -> &mut Self;
    fn with_label_mut(&mut self, span: Span, label: &str) -> &mut Self;
    fn with_suggestion_mut(&mut self, span: Span, replacement: String, msg: &str) -> &mut Self;
}

impl DiagExt for Diagnostic {
    fn with_note_mut(&mut self, note: &str) -> &mut Self {
        self.notes.push(note.to_string());
        self
    }
    fn with_label_mut(&mut self, span: Span, label: &str) -> &mut Self {
        self.labels.push((span, label.to_string()));
        self
    }
    fn with_suggestion_mut(&mut self, span: Span, replacement: String, msg: &str) -> &mut Self {
        self.suggestion = Some((span, replacement, msg.to_string()));
        self
    }
}
