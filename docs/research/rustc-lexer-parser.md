# rustc lexer & parser: design study for the RustySwift frontend

Sources studied: rustc nightly 2026-12-15 (`compiler/rustc_lexer`, `compiler/rustc_parse`,
`compiler/rustc_ast/src/{token,tokenstream}.rs`, `rustc_ast/src/util/{parser,classify}.rs`,
plus a few call sites in `rustc_expand` / `rustc_interface`).
All `file:line` citations are relative to `compiler/`.

TL;DR (the decisions this document argues for)

1. **Write our own lexer**, but copy `rustc_lexer`'s shape: a pure `Cursor` over `&str` that
   returns `(kind, len)` tokens with error *flags* instead of diagnostics, plus a second
   "cooking" layer that adds spans, interns symbols, and emits diagnostics. Do not reuse
   `rustc_lexer` itself. Swift's lexical grammar differs too much: string interpolation,
   `'` has no meaning, custom operators, `#`-directives, `` `ident` ``, `$0`, and hex floats.
2. **Keep the token-tree pre-pass.** Balance `()[]{}` once in the lexer with
   indentation-based mismatch heuristics. The parser can then rely on balanced delimiters,
   and `look_ahead` / "skip this group" become trivial.
3. **Parser = rustc's `Parser` pattern**: current/prev token, a `check/eat/expect` API that
   records "expected" token types into a bitset for free "expected one of ..." errors,
   a `Restrictions` bitset for context-dependent grammar (we need `NO_TRAILING_CLOSURE`
   exactly like `NO_STRUCT_LITERAL`), precedence climbing driven by an operator table,
   and clone-based snapshots for speculative parses (Swift generic-args-in-expressions).
4. **Errors produce `ExprKind::Err(ErrorGuaranteed)` nodes and parsing continues.** Recover
   at statement/item granularity with delimiter-depth-aware token skipping.
5. **Swift needs more lexical info per token than rustc keeps.** Record whitespace and
   newlines on *both* sides of every token. Swift's operator fixity and statement
   separation depend on them.

---

## 1. `rustc_lexer`: the pure, reusable layer

### 1.1 Why it is a separate crate

The crate doc states the goal: a reusable library that separates "pure lexing" from
"rustc-specific concerns, like spans, error reporting, and interning". It "operates directly
on `&str`, produces simple tokens which are a pair of type-tag and a bit of original text,
and does not report errors, instead storing them as flags on the token"
(`rustc_lexer/src/lib.rs:1-15`).

Constraints that enforce this:
- `#![deny(unstable_features)]`: it must build on stable (`lib.rs:23-25`).
- No rustc dependencies except `rustc_unicode` and `memchr`. The reason given is that
  rust-analyzer consumes it via auto-publishing (`rustc_lexer/Cargo.toml`, comment above
  `[dependencies]`).
- Size budget: `rustc_lexer::Token` is statically asserted to be 12 bytes
  (`rustc_parse/src/lexer/mod.rs:36`).

The consequence: one lexer serves rustc, rust-analyzer, and rustfmt-like tools. Each
consumer chooses its own error policy. A RustySwift lexer built the same way can be reused by a
future RustySwift LSP or formatter without dragging in `rustc_session`.

### 1.2 Token representation

```rust
pub struct Token { pub kind: TokenKind, pub len: u32 }   // lib.rs:42-45
```

- No span and no text. Only a length. The consumer tracks the absolute position
  (`rustc_parse/src/lexer/mod.rs:166-168`: `self.pos = self.pos + BytePos(token.len)`).
- `TokenKind` (`lib.rs:55-195`) is coarse:
  - Trivia is kept: `LineComment{doc_style}`, `BlockComment{doc_style, terminated}`,
    `Whitespace`, `Frontmatter`.
  - `Ident`, `RawIdent`, `ForcedKeywordIdent`, `InvalidIdent` (emoji),
    `UnknownPrefix`, `Lifetime`, `RawLifetime`, `GuardedStrPrefix`.
  - `Literal { kind: LiteralKind, suffix_start: u32 }`, where `LiteralKind`
    (`lib.rs:210-233`) carries validity flags such as `terminated`, `empty_int`,
    `empty_exponent`, and `n_hashes: Option<u8>`.
  - **Only single-character punctuation** (`Semi`, `Lt`, `Eq`, `Minus`, ...;
    `lib.rs:135-188`). `==`, `->`, `::`, `>>=` do *not* exist at this level. They are glued
    later (§2.3). This keeps the pure lexer simple and lets the consumer decide
    joint/alone semantics.
  - `Unknown` for unexpected characters, and `Eof`.
- Keywords are not distinguished from identifiers. Keyword-ness is decided by symbol
  comparison in the parser (`token.is_keyword(kw)`, `rustc_ast/src/token.rs:939`).

### 1.3 The `Cursor`

```rust
pub struct Cursor<'a> {
    len_remaining: usize,          // bytes left at start of current token
    chars: Chars<'a>,              // "slightly faster than a &str"
    frontmatter_allowed: FrontmatterAllowed,
    #[cfg(debug_assertions)] prev: char,
}                                  // lib.rs:407-414
```

Design points:
- **Peeking by cloning the `Chars` iterator.** `first()`, `second()`, and `third()` clone
  `chars` and call `next()` (`lib.rs:451-471`). EOF is the sentinel `'\0'`, so callers must
  also check `is_eof()` (`lib.rs:416`, `474-476`). There is no lookahead buffer.
- **Token length = bytes consumed since the last reset.** `pos_within_token()` and
  `reset_pos_within_token()` (`lib.rs:479-486`). `advance_token` computes `len` at the end
  and resets (`lib.rs:675-679`).
- Helpers: `bump`, `eat_while(pred)`, `eat_until(byte)` (memchr fast path, used by raw
  strings), and `bump_bytes` (`lib.rs:489-520`). `prev()` exists only for
  `debug_assert!`s that document each sub-lexer's precondition (e.g. `lib.rs:787`,
  `894`).
- **Re-lexing is done by building a fresh `Cursor` on a suffix.** The cooking layer can
  "un-consume" a token by building a new cursor over `&str_before[n..]`. Edition-dependent
  splitting of `k#foo`, `c"..."`, and `'r#a` uses this (`rustc_parse/src/lexer/mod.rs:244-246`,
  `301-302`, `454-455`). The cursor is cheap enough that this is the backtracking mechanism.

`advance_token` (`lib.rs:522-680`) is one big `match` on the first char:
- `/` → line comment, block comment, or `Slash` (`555-559`).
- `r`, `b`, `c`, `k` prefixes are checked *before* the generic identifier arm because
  `r"..."` and `r#ident` begin like identifiers (`565-607`). The comment at `608` says
  "this should be checked after other variant that can start as identifier".
- digit → `number()` then `eat_literal_suffix()`, and `suffix_start` is recorded
  (`612-618`).
- `'` → `lifetime_or_char()` (`654`). This needs up to 3 chars of lookahead (`966-1024`).
- `"` → `double_quoted_string()`. The suffix is eaten only if the string is terminated
  (`657-665`).
- An emoji start becomes `InvalidIdent`, lexed only for graceful recovery (`667`).
  Everything else is `Unknown` (`668`).

### 1.4 Literals, raw strings, comments, whitespace

- **Numbers** (`lib.rs:893-964`): the base prefix is `0b`/`0o`/`0x`. Digits are validated
  loosely: `eat_decimal_digits` accepts any `0-9`/`_` even in binary. Base-correct digit
  checks happen during cooking (`rustc_parse/src/lexer/mod.rs:923-937`). A `.` is consumed
  only if the next char is neither `.` nor an identifier start (`lib.rs:940`). That keeps
  `0..2` as a range and `1.foo()` as a method call. RustySwift needs the same rule for `0..<n`,
  `0...n`, and `1.description`.
- **Strings**: `double_quoted_string` only skips `\\` and `\"`. It does no escape
  validation and returns `terminated: bool` (`lib.rs:1069-1084`). Escape checking happens in
  the cooking layer via `rustc_literal_escaper::check_for_errors`, and each error gets a
  precise sub-span (`rustc_parse/src/lexer/mod.rs:1259-1301`).
- **Raw strings** (`lib.rs:1142-1213`): count opening `#`s, require `"`, then repeatedly
  `eat_until(b'"')` and count up to `n` closing `#`s. While doing this it remembers the
  *best near-miss* (`possible_terminator_offset`, `max_hashes`). Diagnostics can then say
  "you probably meant to close it here". More than 255 hashes gives
  `TooManyDelimiters`. The token stores `n_hashes: Option<u8>`, where `None` means invalid.
  Callers re-run `validate_raw_str` (`lib.rs:300-308`) to get the detailed `RawStrError`
  only on the error path. This is cheap on the happy path and detailed on the error path.
  Swift's `#"..."#` raw strings map onto this algorithm almost directly.
- **Block comments nest** with a depth counter (`lib.rs:799-819`). An unterminated comment
  is a flag (`terminated: depth == 0`), and the cooking layer reports it. Swift block
  comments also nest, so we copy this.
- **Doc comments** are classified by the pure lexer (`///` vs `////`, `/**` vs `/***`;
  `lib.rs:770-797`), but only cooking turns them into `DocComment` tokens. Plain comments
  and whitespace are dropped there.
- **Whitespace** is `Pattern_White_Space`, hard-coded (`lib.rs:330-355`). Identifiers use
  `XID_Start`/`XID_Continue` plus `_` (`lib.rs:376-386`).

### 1.5 Could RustySwift reuse `rustc_lexer` directly?

Availability: we link against rustc via `rustc_private`, so `extern crate rustc_lexer;` is
free. It is also published on crates.io as `ra-ap-rustc_lexer` (0.190.0 as of 2026-12-13)
and `rustc-ap-rustc_lexer` (727.0.0). Neither has stability guarantees
(Cargo.toml: "No stability guarantees are provided").

**Recommendation: do not reuse it. Write our own using the same architecture.**
Specific mismatches with Swift lexical structure:

| Swift feature | rustc_lexer behaviour |
|---|---|
| `"a \(expr) b"` interpolation (arbitrary nested expressions, parens, even strings) | `double_quoted_string` just looks for `"`. Interpolation needs a *recursive, mode-switching* lexer. |
| `"""` multi-line strings with indentation stripping | Lexed as an empty string `""` followed by an unrelated `"...` string, so the token boundaries are wrong. |
| `#"raw"#`, `##"..."##` | Edition-2024 `GuardedStrPrefix` (`lib.rs:620-623`). The semantics differ (Rust reserves it). |
| `'` is not a Swift token | `'a` lexes as `Lifetime`, `'a'` as `Char`. |
| Custom operators: runs of `/ = - + ! * % < > & \| ^ ~ ?` plus Unicode operator chars | Single-char tokens only. Gluing is a fixed table (`token.rs:1025+`). |
| `` `class` `` escaped identifiers | `` ` `` → `Unknown`. |
| `$0`, `$x` | `Dollar` + `Literal`/`Ident`. |
| `#if`, `#selector`, `#available` | `Pound` + `Ident`. The parser can cope, but `#if` must be handled before or around parsing. |
| `@attr` | `At` + `Ident`. This is fine. |
| hex floats `0x1p-3` | `0x1` + suffix `p`, then `-`, `3`. Wrong. |
| `1.0e5` vs member access `1.e` | Similar rule, fine. |
| Unicode identifier set (Swift's is wider than XID) | XID only. |

The interpolation row alone forces our own lexer. What we *should* copy:
- The two-layer split: pure `Cursor` → `(kind, len, flags)`, then a cooking layer → spans
  and symbols plus diagnostics.
- `terminated`/`empty_*` flags instead of errors in the pure layer.
- `Chars`-clone peeking, `eat_while`, and `memchr` for scanning string bodies.
- Near-miss tracking for unterminated raw strings.
- The 12-byte token size discipline. Keep `kind` a small `Copy` enum.
- `expect-test` snapshot tests over token dumps (`rustc_lexer/src/tests.rs`,
  `Cargo.toml` dev-dep).

For interpolation: lex `"abc \(` as `StringSegmentStart`, then lex normal tokens while
tracking paren depth, and on the matching `)` resume string mode. Alternatively, lex the whole
literal into one token holding a list of `(segment, expr-token-range)`. Either way the
balancing interacts with §2.3's delimiter pass, so decide this early.

---

## 2. `rustc_parse::lexer`: spans, cooking, token trees

### 2.1 Entry point

`lex_token_trees(psess, src, start_pos, override_span, strip_tokens) -> Result<TokenStream,
Vec<Diag>>` (`rustc_parse/src/lexer/mod.rs:67-123`). It strips the shebang, builds a
`Cursor`, and lexes the **whole file into a `TokenStream` of token trees before any
parsing**. If any delimiter is unbalanced it returns `Err(diags)`.
`new_parser_from_source_file` → `unwrap_or_emit_fatal` then aborts compilation
(`rustc_parse/src/lib.rs:36-47`, `186-198`). **rustc never parses a file whose
delimiters do not balance.** It reports the best delimiter diagnostics it can and stops.
This is a deliberate trade-off: brace errors cascade horribly in a parser, so one good
error beats 50 bad ones.

Spans: `BytePos` is absolute in the `SourceMap` (each file gets `start_pos`).
`mk_sp(lo, hi)` = `Span::with_root_ctxt(lo, hi)` (`mod.rs:156-158`). **For rustyswift:**
register `.swift` files with `psess.source_map()` (`new_source_file` / `load_file`, as
`rustc_parse/src/lib.rs:54-61`, `71+` do). Then our `BytePos` values are real, and every
rustc diagnostic (type errors, borrowck) will point into the Swift source for free.

### 2.2 Cooking: `next_token_from_cursor`

`mod.rs:162-546` loops over raw tokens:
- **Trivia is skipped** and sets `preceded_by_whitespace = true`. This covers whitespace,
  non-doc comments, and frontmatter (`187-195`, `206-212`, `219-226`). That bool is the
  *only* whitespace information that survives.
- Identifiers are NFC-normalized and interned (`nfc_normalize`, `1303-1312`; `ident`,
  `548-553`).
- Literals: `cook_lexer_literal` (`820-974`) validates escapes and digits and produces
  `token::Lit { kind, symbol, suffix }` (`token.rs:206-210`). The symbol is the **raw
  source text between the quotes**. Unescaping is deferred to AST lowering
  (`ast::LitKind`). On error the kind becomes `LitKind::Err(ErrorGuaranteed)` and the
  token is *still produced*. Parsing continues and later passes stay silent
  (`cook_quoted`, `1259-1301`).
- Unterminated string, char, or block comment is **fatal** (`struct_span_fatal`, e.g.
  `828-899`, `report_unterminated_block_comment` `1062`). The remainder of the file is
  meaningless at that point.
- Unknown characters (`497-541`): repeated identical bad chars are reported once
  (`swallow_next_invalid`). A **Unicode confusables table** (`unicode_chars.rs`) suggests
  ASCII substitutes (`“` → `"`, `；` → `;`, NBSP) and returns the substituted token so
  parsing continues. After the first NBSP error, later NBSPs are treated as whitespace
  (`nbsp_is_whitespace`, `507-516`).
- Heuristic state for diagnostics: `last_lifetime` lets "unterminated char literal" suggest
  using `"` (`172-183`, `828-838`).

### 2.3 Token trees, gluing, spacing

`tokentrees.rs` is a recursive-descent pass over cooked tokens:
- `lex_token_trees(is_delimited)` (`tokentrees.rs:14-52`) loops. An open delim recurses,
  a close delim returns (or errors at top level), `Eof` returns (or errors inside a
  delimiter), and anything else is pushed as `TokenTree::Token`.
- **Gluing happens here**, in `bump()` (`167-182`). If the next token is not preceded by
  whitespace, it tries `self.token.glue(&next)` (`token.rs:1025+`, e.g. `(Eq, Eq) => EqEq`,
  `(Lt, Le) => ShlEq`, `(Colon, Colon) => PathSep`) and loops. Multi-char operators are
  therefore built from single chars plus adjacency.
- `Spacing` (`tokenstream.rs:559-615`) records whether a token is followed immediately by
  punctuation (`Joint`), by a non-punct token (`JointHidden`), or by whitespace/EOF
  (`Alone`) (`calculate_spacing`, `tokentrees.rs:196-204`).
- Data types: `TokenTree::{Token(Token, Spacing), Delimited(DelimSpan, DelimSpacing,
  Delimiter, TokenStream)}` (`tokenstream.rs:30-36`). `TokenStream(Arc<Vec<TokenTree>>)`
  (`tokenstream.rs:621`). Open and close delimiters are *not* tokens inside the tree. They
  are synthesized again by the cursor (§3.2).

### 2.4 Delimiter balancing & unmatched-delimiter recovery

State: `TokenTreeDiagInfo` (`lexer/diagnostics.rs:11-30`) holds a stack of open delimiters
with spans, the collected `UnmatchedDelim`s, empty `{}` block spans (often editor
auto-inserted), and matching brace pairs.

On a close delimiter that doesn't match (`tokentrees.rs:104-150`):
1. Report only once per close-token span (`last_unclosed_found_span`).
2. Record the innermost unclosed opener as the culprit ("conservative: only report the
   last unclosed delimiter", `112-114`).
3. **Indentation heuristic:** scan the open stack for an opener of the same kind at the
   *same indentation column* as the stray closer (`same_indentation_level`,
   `diagnostics.rs:32-37`). That becomes `candidate_span`, i.e. "this is probably the brace
   you meant to close".
4. Pop the innermost opener. **Only consume the bad closer if it doesn't match any outer
   opener** (`144-149`). So in `fn f() { bar(baz( }`, the `}` closes the function body.

At EOF inside delimiters, `eof_err` (`206-243`) labels up to 5 unclosed openers and calls
`report_suspicious_mismatch_block`. That function uses the matching brace pairs and
indentation to point at the block whose braces look wrong. A stray closer at top level
uses `close_delim_err` (`245-263`), with a special "missing `(`/`[`" help
(`report_missing_open_delim`, `diagnostics.rs:41+`).

**Lesson:** brace-error quality comes almost entirely from (a) indentation comparison and
(b) remembering all open/close spans. Swift code is brace-heavy (closures, trailing
closures, `switch`), so this matters even more for us.

---

## 3. Parser architecture (`rustc_parse/src/parser/`)

### 3.1 The `Parser` struct (`parser/mod.rs:189-249`)

Key fields:
- `token`, `prev_token: Token`, and `token_spacing`. The parser is a **one-token window**.
  `prev_token.span` is used everywhere to close spans: `lo.to(self.prev_token.span)`.
- `token_cursor: TokenCursor`: the source of tokens.
- `restrictions: Restrictions`: a context bitset (§3.5).
- `expected_token_types: TokenTypeSet`: a bitset of what was checked for (§3.4).
- `break_last_token`, `unmatched_angle_bracket_count`, `angle_bracket_nesting`: support
  for splitting `>>` into `>` `>` in generics (§3.3).
- `last_unexpected_token_span`: prevents reporting the same unexpected token twice and
  prevents infinite loops (`expect_one_of`, `mod.rs:441-446`: if we already complained
  about this exact span, `FatalError.raise()`).
- `recovery: Recovery`: global switch. Every recovery is gated on `may_recover()`
  (`mod.rs:388-397`). This is disabled when parsing macro arguments, where speculative
  "fixes" would change meaning.
- `current_closure`, `in_fn_body`, `fn_body_missing_semi_guar`: ad-hoc diagnostic
  context.
- Token-capture state (`capture_cfg`, `capture_state`, `num_bump_calls`), which exists for
  macros and attributes (`collect_tokens`). RustySwift doesn't need it (see §5.10).

The struct is `Clone` and statically asserted at 288 bytes (`mod.rs:254`). Cloning *is*
the snapshot mechanism (§3.6), so size matters.

### 3.2 Token cursor

`TokenCursor` (`rustc_ast/src/tokenstream.rs:938-1052`) walks the tree as a flat sequence.
It keeps `curr: TokenTreeCursor` plus a `stack` of parents. `inlined_next_and_bump`
(`1010+`) synthesizes `OpenParen`/`CloseParen` etc. tokens from `Delimited` nodes with the
right `DelimSpan` halves. Cloning a cursor is cheap because streams are `Arc`'d.

`Parser::bump()` (`mod.rs:1145-1163`) pulls the next token, shifts `token` → `prev_token`,
and **clears `expected_token_types`** (`inlined_bump_with`, `1134-1142`).

**Lookahead:** `look_ahead(dist, |tok| ...)` (`mod.rs:1168-1220`) takes a closure.
- `dist == 0` is the current token.
- `dist == 1` (about 98% of calls) has a fast path that peeks the next tree in the
  current stream. If that is a `Delimited` it returns its open delim. At the end of the
  stream it returns the parent's close delim.
- Otherwise it **clones the whole cursor and steps it**. The comment says "Slow but simple".
- `tree_look_ahead` (`1222-1228`) skips by *trees*, so a whole `(...)` group counts as one
  unit. This is useful for "is the thing after this parenthesized group a `->`?"
  (Swift closure signatures `{ (a, b) -> Int in ... }`).
- `parse_token_tree` (`mod.rs:1409+`) skips an entire delimited group in O(1) via
  `bump_to_end`. This is the cheap way to skip over junk during recovery.

### 3.3 Splitting glued tokens

Because the lexer glues greedily, the parser sometimes has to *unglue*:
`break_and_eat(exp)` (`mod.rs:763-791`) uses `break_two_token_op` (`token.rs:555-591`) to
split `>>` into `>` + `>`, `>>=` into `>` + `>=`, `&&` into `&` + `&`, and `||` into
`|` + `|`. It fixes up the spans with `source_map().start_point` and pushes the remainder
back as the current token via `bump_with`. Used by `eat_lt`/`expect_gt` (`810-840`), with
a running `unmatched_angle_bracket_count`.

**Swift implication:** with custom operators, `Array<Array<Int>>` lexes `>>` as one operator
token. Swift's own parser splits `>` off operator tokens when parsing generic argument
lists. We need exactly `break_and_eat`, generalized to split an operator token of *any*
length at its first char.

### 3.4 `check`/`eat`/`expect` and `expected_token_types`

The core API (`mod.rs:415-640`):
- `check(exp)`: is the current token X? **If not, record X's `TokenType` in
  `expected_token_types`** (`486-493`).
- `eat(exp)`: `check` + `bump` (`530-537`).
- `expect(exp)`: eat or produce an error (`415-428`).
- `check_keyword`, `eat_keyword`, `expect_keyword`: the same for keywords (`542-632`).
- `*_noexpect` variants (`496-527`, `618`): test *without* recording. Use these for
  speculative or recovery-only checks so they don't pollute the "expected" list.
- `exp!(Comma)` / `exp!(If)` (`token_type.rs:457+`) builds an `ExpTokenPair {tok,
  token_type}` / `ExpKeywordPair` at compile time.

`TokenType` is a C-like enum with at most 128 variants (punctuation, keywords, plus
`Ident`, `Path`, `Type`, `Operator`, ...) so the set is a `u128` bitset (`token_type.rs:1-17`,
`594-644`). It is cleared on every `bump`. **The effect: at any error point, the bitset
holds exactly the alternatives that the grammar functions tried at this token position.**
`expected_one_of_not_found` (`diagnostics.rs:359+`) sorts the set, dedups it, and formats
"expected one of `,`, `.`, `;`, or an operator, found `foo`". With more than 6 entries the
label says "N possible tokens" (`diagnostics.rs:475-494`). No hand-written expected-lists are
needed anywhere.

`expect_one_of(edible, inedible)` (`mod.rs:431-451`): *edible* tokens are consumed if
present. *Inedible* tokens are accepted but left in place, e.g. after an expression
statement, `;` is edible and `}` is inedible (`stmt.rs:1028`).

Before the generic message, `expected_one_of_not_found` runs many special cases:
- **Missing `;`**: if `;` was expected and the current token begins on a *new line* and can
  start a statement or is `}`, emit "expected `;`" pointing *after the previous token*
  with a machine-applicable fix, and return `Ok` (recovered) (`diagnostics.rs:394-450`).
  A `,` or `:` at end of line that looks like a mistyped `;` is replaced.
- `==` where `=` was expected, `=>` where `>=` was meant, `def`/`fun`/`func`/`function`
  → suggest `fn` (`diagnostics.rs:516-525`; fun for us), `prev`+`cur` identifiers that
  concatenate to a keyword, and so on.
- **Misspelled keyword**: `check_for_misspelled_kw` (`diagnostics.rs:688-736`). If the
  current token is an identifier and keywords were among the last expected types, it does
  an edit-distance match against those keywords (e.g. `esle` → `else`). It also checks
  `prev_token` against all keywords (`Struct Foo` → `struct`).

### 3.5 Restrictions: context-sensitive grammar without grammar duplication

`Restrictions` bitflags (`mod.rs:70-131`): `STMT_EXPR`, `NO_STRUCT_LITERAL`, `CONST_EXPR`,
`ALLOW_LET`, `IN_IF_GUARD`, `IS_PAT`, `IN_LET`. They are set via
`with_res(r, |p| ...)`, which saves and restores (`mod.rs:1480-1486`).

**`NO_STRUCT_LITERAL`, the `if x {` problem.** `if Foo { ... }` can mean the struct literal
`Foo{...}` or the condition `Foo` followed by a block. Rust's rule (RFC 92) is that struct
literals are not allowed in `if`/`while`/`match`/`for` heads.
- Set by `parse_expr_cond` → `parse_expr_res(NO_STRUCT_LITERAL | ALLOW_LET)`
  (`expr.rs:2398-2412`). The same applies to `match` scrutinees and `for` iterators.
- Checked at the **one** place a struct literal can start: after a path, when `{` follows
  (`parse_expr_path_start` → `maybe_parse_struct_expr`, `expr.rs:1413-1419`,
  `3324-3346`).
- **Propagation rules are where the real design is:**
  - Binary operators: the RHS inherits restrictions, minus `STMT_EXPR`
    (`expr.rs:199`). For assignment-like ops only `NO_STRUCT_LITERAL` survives
    (`expr.rs:161-165`). So `if a == Foo {}` still refuses the literal.
  - **Parentheses clear it.** `parse_expr_tuple_parens` parses elements with
    `restrictions.intersection(ALLOW_LET)` (`expr.rs:1318-1325`). Brackets, call arguments,
    and blocks also clear it, because they call `parse_expr()`, which resets to
    `Restrictions::empty()` (`expr.rs:58-61`). Rule: *any delimiter re-opens the full
    grammar.*
  - Ranges: in `for i in 0.. {`, `{` is not taken as the range end when
    `NO_STRUCT_LITERAL` is set (`is_at_start_of_range_notation_rhs`, `expr.rs:293-302`).
- **Recovery:** if the restriction blocked a literal but the lookahead strongly suggests one
  (`{ ident :` or `{ ident ,`, `is_likely_struct_lit`, `expr.rs:3318-3322`), it parses the
  literal anyway and emits "struct literals are not allowed here; surround with
  parentheses" (`maybe_parse_struct_expr` `(false, true)` arm →
  `recover_from_non_shorthand_struct_literal`). `parse_if_after_cond` also recovers when the
  condition itself swallowed the block (`if {}` missing condition, `if a + {}` unfinished
  condition; `expr.rs:2273-2300`).

**Swift mapping:** Swift has the same ambiguity with *trailing closures*:
`if foo.contains { $0 > 1 } { ... }` and `guard let x = f { ... } else`. Swift's rule is
the same as Rust's: no trailing closures in `if`/`while`/`guard`/`for-in`/`switch` heads
unless parenthesized. Implement `Restrictions::NO_TRAILING_CLOSURE` with exactly rustc's
propagation (set in condition parsing, kept through binary-operator RHS, cleared by any
`(`/`[`/`{` group). The postfix loop then checks the restriction before treating `{` as a
trailing closure. Swift is *also* likely to need struct-literal-style recovery
("trailing closure in condition requires parentheses").

**`STMT_EXPR`.** In statement position, block-like expressions (`if`, `match`, `loop`,
block, ...) end the statement (`classify::expr_is_complete`,
`rustc_ast/src/util/classify.rs:40-52`). `parse_expr_assoc_rest` returns immediately if
the LHS is complete (`expr.rs:153-155`), and the postfix loop stops before `(`/`[`
(`expr.rs:604-605`). So `if c {} (a, b)` is two statements and `match x {} - 1` is not a
subtraction. Swift has the same issue in a different form: `if` is a statement, and the
newline rule (§5.3) ends statements. We will still want an equivalent "complete
expression" check so that `}` followed by `(` on the next line is not a call.

### 3.6 Snapshots / backtracking

- `create_snapshot_for_diagnostic()` = `self.clone()` wrapped in `SnapshotParser`
  (`diagnostics.rs:171-203`). `restore_snapshot` = `*self = snapshot.parser` (`195-197`).
- Diagnostics are values (`Diag`) returned in `PResult<'a, T> = Result<T, Diag<'a>>`.
  A `Diag` must be `.emit()`ted or `.cancel()`led, or it panics on drop
  (`rustc_parse/src/lib.rs:50-53`, `65-67`). So **speculative parsing doesn't leak errors**: you
  try, and on failure `cancel()` and restore.
- Policy: rustc mostly backtracks **on error paths only** (the "for_diagnostic" name),
  to keep the happy path LL(k). Examples:
  - Chained-comparison/turbofish recovery (`check_no_chained_comparison`,
    `diagnostics.rs:1357+`): on seeing `a < b >`, snapshot, skip `<...>` with
    `consume_tts`, and look for `(` or `::`. If found, suggest `::<`. Otherwise restore.
  - Struct body without a path (`maybe_suggest_struct_literal`, `diagnostics.rs:885-940`):
    parse the block both as a struct-literal body (on the snapshot) and as statements.
    Then decide from the `(Ok, Err)` combination which interpretation to keep.
  - Call arguments: a snapshot is taken before `(` in case `Foo(a: 1)` was meant as
    `Foo { a: 1 }` (`expr.rs:934-959`).
  - Labeled-loop recovery `foo: loop {` → `'foo:` (`stmt.rs:1060-1088`).

**Swift implication:** Swift *needs* backtracking on the happy path for one central
construct: generic arguments in expressions (`Array<Int>()`, `Foo<T>.bar`). The Swift
compiler's rule is: at `<` after an identifier, speculatively parse a generic-argument
list. If it closes with `>` *and* the next token is one of `( ) ] } , ; : . ?` / `!`
(postfix) / `==` / newline / EOF, commit. Otherwise roll back and treat `<` as an
operator. With rustc's design that is `let snap = self.clone(); match try_parse_generic_args
{ Ok(a) if follows_ok() => commit, other => { cancel diag; *self = snap } }`. Make sure the
speculative branch runs with `Recovery::Forbidden` (`with_recovery`, `mod.rs:380-386`) so it
never emits or fixes anything.

### 3.7 Expression precedence (`expr.rs` + `rustc_ast/src/util/parser.rs`)

Layering, from lowest binding to highest:
1. `parse_expr` → `parse_expr_res(restrictions)` → `parse_expr_assoc_after_attrs(Unbounded)`
   (`expr.rs:58-145`).
2. **Prefix:** `parse_expr_prefix` (`expr.rs:343-371`). `!`, `-`, `*`, `&`/`&&` recurse via
   `parse_expr_prefix_common`. It also recovers `~x`, `+1`, `++x`, and `not x`.
3. **Postfix:** `parse_expr_dot_or_call` → `parse_expr_bottom` (primary) then a loop over
   `?`, `.field`/`.method()`/`.0`/`.await`, `(args)`, and `[idx]` (`expr.rs:583-621`).
   Tuple-index `x.0.1` comes from the lexer as float `0.1` and is broken up by
   `break_up_float` (`expr.rs:625-687`, `730+`). Swift tuple access `t.0.1` has the same
   problem and needs the same fix.
4. **Primary:** `parse_expr_bottom` (`expr.rs:1132-1305`) is a big if-chain on the current
   token: literal, `(`, `{`, closure `|`, `[`, path, `if`, `for`, `while`, label, `loop`,
   `match`, `unsafe`, `return`, `break`, ... It uses `check`/`check_keyword` so that each
   alternative tried is recorded for "expected expression" errors.
5. **Binary: precedence climbing** in `parse_expr_assoc_rest` (`expr.rs:147-230`):
   ```text
   while let Some(op) = check_assoc_op():          // token -> AssocOp (no bump)
       prec = op.precedence()
       if prec < min_prec (Included) / prec <= min_prec (Excluded): break
       bump()
       next_min = Right-assoc ? Included(prec) : Excluded(prec)   // expr.rs:193-196
       rhs = with_res(restrictions - STMT_EXPR, parse_expr_assoc(next_min))
       lhs = mk_binary(op, lhs, rhs)
       if op is Range: break                       // non-associative
   ```
   `min_prec: Bound<ExprPrecedence>` encodes left- and right-associativity neatly.
   - `AssocOp` (`parser.rs:8-19`) = `Binary(BinOpKind) | AssignOp | Assign | Cast | Range`.
     `from_token` maps tokens (`parser.rs:33-72`). **`as` is a binary operator whose RHS is
     a type** (special-cased: `parse_assoc_op_cast`, `expr.rs:405+`). Swift's
     `as`/`as?`/`as!`/`is` fit here the same way.
   - `ExprPrecedence` (`parser.rs:118-149`) is an ordered enum:
     `Jump < Assign < Range < LOr < LAnd < Compare < BitOr < BitXor < BitAnd < Shift < Sum
     < Product < Cast < Prefix < Unambiguous`. The same enum drives pretty-printing and
     paren insertion.
   - `check_assoc_op` consults restrictions. In `CONST_EXPR`, `>` ends the expression. In
     `IS_PAT`, `=`/`|`/`..` end it (`expr.rs:233-263`). That is how one expression parser
     serves several contexts.
   - Comparisons are non-associative via an explicit error rather than the precedence
     table: `check_no_chained_comparison` (`expr.rs:181-185`).
   - Recovery hooks inside the loop: `===` → `==`, `<>` → `!=`, `<=>`, `x++`, `x--`
     (`expr.rs:187-191`), and `and`/`or` → `&&`/`||` (`recover_from_alpha_logic_bin_op`).

**Swift mapping:** Swift precedence is *data* (precedence groups with
`higherThan`/`lowerThan`/`associativity`/`assignment`), user-extensible via
`precedencegroup` and `infix operator` declarations. Keep rustc's loop shape, but replace
`AssocOp::from_token` + the `ExprPrecedence` enum with a lookup in an operator table built
before parsing bodies (Swift resolves operator declarations file-wide, which requires
either a pre-pass over top-level `operator`/`precedencegroup` decls or folding sequences
after parsing as Swift's own compiler does, see §5.5). `Bound::Included/Excluded` maps
directly onto Swift's `associativity: right/left/none`. Ternary `?:` is just another
right-associative infix operator in the table whose "RHS" parse is
`expr ':' expr`. Lower it to `ExprKind::If`.

### 3.8 Statements vs expressions (`stmt.rs`)

`parse_stmt_without_recovery` (`stmt.rs:52-202`) decides by leading token: `let` →
`parse_local`; recovery for `mut x`, `auto x`, **`var x`** ("use `let`", `stmt.rs:121-128`);
path start → `parse_stmt_path_start` (macro call or expression); item keywords →
`parse_item_common`; `;` → `Empty`; otherwise an expression with `STMT_EXPR`.

`parse_full_stmt` (`stmt.rs:980+`) then handles semicolons. If
`expr_requires_semi_to_be_stmt` (`classify.rs:78-83`) and the next token is not `;`/`}`,
it calls `expect_one_of([], [Semi, CloseBrace])`, which runs the missing-`;` heuristic.
On error it emits and `recover_stmt()`s, and the statement becomes `ExprKind::Err`
(`stmt.rs:1022-1108`).

Block loop: `parse_block_tail` (`stmt.rs:746-823`). `while !eat('}')`: parse a full stmt.
On `Err` it emits, skips to a likely statement boundary (`recover_stmt_`), pushes
`mk_stmt_err`, and **continues with the next statement**. The block's last
`StmtKind::Expr` without `;` becomes the tail value.

**Swift mapping:** Swift statements end at newline or `;` (§5.3), `var`/`let` declare
locals (`var` → `Local` with `mut` binding mode), `if`/`switch` are statements (and
expressions in Swift 5.9+). Rust's tail-expression semantics matter for lowering:
a Swift function with an implicit single-expression return lowers to a block with a tail
expression, and an explicit `return x` lowers to `ExprKind::Ret`.

### 3.9 Error recovery strategies (catalogue)

| Strategy | Where | Use for RustySwift |
|---|---|---|
| Error nodes carrying `ErrorGuaranteed` (`ExprKind::Err`, `mk_stmt_err`, `LitKind::Err`, `mk_expr_err` `expr.rs:3774`) | everywhere | Yes. Downstream passes (resolve, typeck) skip them, so there are no cascades. |
| Skip to statement boundary tracking `{}`/`[]` depth (`recover_stmt_`, `diagnostics.rs:1943-2020`) | block loop | Yes. Add "newline at depth 0" as a boundary. |
| Skip a balanced group (`consume_block`, `diagnostics.rs:2232-2262`; `recover_seq_parse_error` `1926-1937`) | after failing inside `(...)` | Yes. Because trees are balanced, skipping is safe. |
| Sequence parser with separator recovery (`parse_seq_to_before_tokens`, `mod.rs:854-1001`) | every comma list | Yes. On a missing `,`, try parsing the next element. If it parses, report "missing `,`" and continue. Accept `similar_tokens()` (`.`, `;` for `,`; `token.rs:592-603`) as typos. |
| Edible/inedible expect | stmt end | Yes. |
| Lookahead-based typo detection (`;` vs `:`, `=` vs `==`, `else if` typo, misspelled keyword) | `expected_one_of_not_found` | Yes. Add Swift-specific ones: `fn`→`func`, `let mut`→`var`, `match`→`switch`, `=>` in case. |
| "while parsing this `X`" labels via `map_err` (`expr.rs:1234-1249`) | compound exprs | Cheap context, so yes. |
| Recover then continue (`Recovered::Yes(guar)`) vs give up (`Err`) | APIs return `Recovered` | Yes. |
| `last_unexpected_token_span` guard (`mod.rs:441-446`) | expect | **Must have**: guarantees progress, no infinite loops. |
| `Recovery::Forbidden` mode | macro args | Needed for speculative generic parsing. |
| `seal_suggestions()` (`diagnostics.rs:165`, `710`, `732`) | when one suggestion is clearly right | Nice-to-have. |

---

## 4. Diagnostics patterns

- **Spans.** Every token has a `Span`. Nodes get `lo.to(self.prev_token.span)`, with `lo`
  captured before parsing (ubiquitous; e.g. `expr.rs:1318-1344`). Zero-width spans for
  insertion points: `prev_token.span.shrink_to_hi()` ("expected `;` here",
  `diagnostics.rs:439`). Sub-token spans: `source_map().start_point(span)` (`mod.rs:770`),
  and literal escape errors map an offset in the content to `content_start + BytePos(off)`
  (`lexer/mod.rs:1268-1274`).
- **Labels and primary messages.** The primary span is the offending token. The "expected
  X" label is placed *after the previous token*, not on the bad token
  (`diagnostics.rs:475-494`). This is what makes rustc's missing-`;` errors readable.
- **Suggestions** carry `Applicability` (`MachineApplicable`, `MaybeIncorrect`,
  `HasPlaceholders`, `Unspecified`): `span_suggestion_verbose`, `span_suggestion_short`,
  `multipart_suggestion` (e.g. `lexer/mod.rs:829-836`, `diagnostics.rs:516-525`).
  `MachineApplicable` is reserved for fixes that are surely right (missing `;`). That gives
  us `rustfix`/IDE quick-fixes for free if RustySwift uses the same machinery.
- **Structured diagnostics.** `#[derive(Diagnostic)]` structs in
  `rustc_parse/src/diagnostics.rs` with **inline message strings**
  (`#[diag("missing condition for `if` expression")]`, `diagnostics.rs:547-557`;
  `UnknownTokenStart` `2812-2828`). Fluent files are no longer used in this tree. RustySwift can
  define its own `#[derive(Diagnostic)]` structs (via `rustc_macros`, `rustc_private`) or
  build `Diag`s ad hoc with `dcx().struct_span_err(...)`. Start ad hoc and move to structs
  once messages stabilize.
- **Lifecycle.** `Diag` is must-use: `emit()` (returns `ErrorGuaranteed`), `cancel()`,
  `delay_as_bug()` (`stmt.rs:1044`: "a nicer error was already emitted, but if not, ICE"),
  or `stash(span, key)` for a later pass to augment (`lexer/mod.rs:389`). The
  `ErrorGuaranteed` token is the proof that an error was emitted. Put it in error nodes.
- **Fatal vs recoverable.** Fatal (`struct_span_fatal`, `FatalError.raise()`) is used only
  when continuing is pointless: unterminated literals, unbalanced delimiters, and repeated
  errors on the same token.
- **Lints from the lexer** are buffered (`psess.buffer_lint(...)`, `lexer/mod.rs:248-258`)
  because lint levels aren't known until attributes are parsed.

---

## 5. Recommendations for the RustySwift lexer/parser

### 5.1 Pipeline

```
.swift file
  └─ SourceMap::new_source_file  (real BytePos → rustc diagnostics point at Swift source)
  └─ rustyswift_lexer::Cursor        (pure: &str → (kind, len, flags); no deps; own crate)
  └─ cook + tree pass            (spans, Symbol interning, escape validation, interpolation,
                                  delimiter balancing w/ indentation heuristics, op splitting)
  └─ rustyswift Parser               (rustc-style: token/prev_token, check/eat/expect + bitset,
                                  Restrictions, Pratt/precedence-climbing, snapshots)
  └─ rustc_ast::Crate            (DUMMY_NODE_ID ids, tokens: None, spans from Swift source)
```

Return `ast::Crate` from wherever `rustc_interface::passes::parse` would run
(`rustc_interface/src/passes.rs:56-75` calls `new_parser_from_file(...).parse_crate_mod()`).

### 5.2 Token design

Make the token richer than rustc's in exactly one dimension, whitespace context:
```rust
struct Token { kind: TokenKind, span: Span, flags: u8 }  // LEADING_WS, LEADING_NEWLINE, TRAILING_WS, ...
```
rustc keeps only "preceded by whitespace" and turns it into `Spacing`
(`tokentrees.rs:167-204`). Swift needs:
- **Operator fixity from whitespace on both sides.** `a+b` / `a + b` → infix, `-a` →
  prefix, `a!` → postfix, `a ?b` vs `a? b`. Compute this in the cook pass and store it in the
  token kind (`PrefixOp(sym)` / `PostfixOp` / `InfixOp`), as Swift's lexer does.
- **Statement separation by newline** (`LEADING_NEWLINE`).
- **`(` / `[` on a new line is not a call or subscript**, and `.foo` on a new line
  continues the chain. Both are checked in the postfix loop.

Keep operator tokens *maximal-munch* (Swift custom operators). Do not use rustc's
single-char-plus-glue scheme. Provide `split_first_char()` for the generic `>` case (§3.3).
Interpolated strings: either one token with segments, or `StrStart/StrMid/StrEnd`
around ordinary tokens. Decide before writing the tree pass, because `\(` `)` must not
unbalance delimiters.

### 5.3 Newlines

rustc has no newline sensitivity, so we must design this ourselves. Suggested rule (close to
Swift's actual rule): in the block/statement loop, a statement ends at `;`, `}`, or when the
next token has `LEADING_NEWLINE` *and* the expression parser's postfix/binary loops refused
to continue. Postfix `(`/`[`/`{`(trailing closure) require `!LEADING_NEWLINE` (trailing
closure on the next line is allowed by Swift; decide explicitly). Binary operators continue
across newlines if they have whitespace on both sides (Swift's rule: `a\n+ b` is infix).
Make the "missing separator" heuristic from `diagnostics.rs:394-450` the error path for two
statements on one line ("consecutive statements on a line must be separated by `;`").

### 5.4 Parser skeleton to copy almost verbatim

- `token`, `prev_token`, `cursor`, `restrictions`, `expected: u128` bitset,
  `last_unexpected_token_span`, `recovery`.
- `bump()` clears `expected`. `check()` and `check_keyword()` record. `*_noexpect` variants
  exist for speculation.
- `look_ahead(n, |t| ..)` with an n=1 fast path. `tree_look_ahead` for skipping groups.
- `with_res(r, f)` / `with_recovery(r, f)` save/restore helpers.
- `parse_seq_to_before_tokens` with separator recovery. Reuse it for every comma list
  (arguments, tuples, generic params, enum cases, closure captures).
- `expected_one_of_not_found` with sorted "expected one of ..." formatting plus a Swift
  typo table.
- A `TokenType` enum ≤ 128 variants. Swift keywords and punctuators fit; add pseudo-types
  `Ident`, `Operator`, `Type`, `Pattern`, `Expr`.

### 5.5 Expressions

- Pratt/precedence climbing exactly like `parse_expr_assoc_rest`, with `Bound` for
  associativity, but driven by an **operator table** (`Symbol` → `(PrecedenceGroup,
  Assoc)`). Swift's own compiler parses binary operator chains as flat sequences and
  *folds* them after operator declarations are known. For RustySwift, if user-defined
  `precedencegroup`s are in scope (even v1), do the same: parse `SequenceExpr[e0, op1, e1,
  op2, e2...]`, then fold with the table before AST emission. If only built-in operators
  are supported initially, fold during parsing as rustc does.
- `as`/`as?`/`as!`/`is` are infix with type RHS (rustc's `Cast` pattern, `expr.rs:405`).
- `try`/`await` are prefix keywords. `!`/`?` postfix are force-unwrap and optional-chaining.
  These live in the postfix loop like rustc's `?` (`expr.rs:598`), and are disambiguated by
  `TRAILING_WS` / `LEADING_WS`.
- Ternary: treat `?` with whitespace on both sides as an infix operator at its precedence.
  Note that rustc has `maybe_recover_from_ternary_operator` (`diagnostics.rs:1546`) as an
  error path, whereas for us it is real syntax.
- `Restrictions::NO_TRAILING_CLOSURE` (§3.5). Also consider a `STMT_EXPR` analogue so that a
  newline after `}` stops the postfix loop.
- Generic arguments in expressions: speculative parse plus a follow-set check (§3.6),
  lowering to `PathSegment { args: Some(AngleBracketed) }`. Rust needs turbofish in
  expressions, but the AST does not care. `PathStyle::Expr` is a *parser* concept
  (`path.rs:26-57`), so we can emit generic args on expression paths directly.

### 5.6 Statements, blocks, items

- Copy `parse_block_tail`'s loop shape: on statement error, emit, `recover_stmt_` (add
  newline-at-depth-0 as a stop condition), push an `Err` stmt, and continue.
- Item-level loop like `parse_mod` (`item.rs:56-114`): on an unknown token, emit "expected
  declaration". Consider skipping to the next line that starts with a declaration keyword
  (`func`, `struct`, `class`, `enum`, `extension`, `protocol`, `let`, `var`, `import`, `@`).
  rustc doesn't do this at module level; it bails. We should do better because Swift files
  are long top-level sequences.
- `guard cond else { ... }` lowers to `let ... else` or `if !cond { ...diverge }`. Parse
  `guard let x = e else {}` with the condition restriction set.

### 5.7 Error recovery checklist

1. Every loop must make progress. Use the `last_unexpected_token_span` guard plus "if
   position did not advance, bump".
2. Error node + `ErrorGuaranteed`, never `None`/panic.
3. Recovery is gated by `may_recover()` and disabled during speculation.
4. Diags are values. Speculative branches `cancel()` theirs.
5. Delimiter errors are reported in the tree pass with indentation heuristics. Decide whether
   to abort (rustc's choice) or synthesize closers and continue. Recommendation: abort like
   rustc for v1, because the quality of everything else depends on balanced trees.

### 5.8 Identifiers & keywords hitting rustc semantics

AST `Ident`s are plain `Symbol`s. Swift names that collide with Rust *path-segment keywords*
or special idents (`self`, `Self`, `super`, `crate`, `_`, `$crate`) change resolution
semantics. Map Swift `self`/`Self` intentionally, and mangle the others (e.g. a Swift variable
named `crate`). Rust-only keywords (`fn`, `match`, `impl`) are harmless as AST idents, but
pretty-printing (used by `-Zunpretty` and by fake token streams, §5.10) would produce invalid
Rust. Use `IdentKind::Raw`-aware printing, or mangle.

### 5.9 Testing

- Lexer: `expect-test` snapshot of the token dump (rustc_lexer's approach).
- Parser: snapshot the AST via `rustc_ast_pretty::pprust` (Rust syntax). This doubles as a
  readable "what Rust did my Swift become" check. Use UI-style tests (`.swift` +
  `.stderr`) for diagnostics.

### 5.10 Gotcha: AST nodes without tokens

rustc-parsed items carry `tokens: Option<LazyAttrTokenStream>` for macros. We will set
`tokens: None`. Consequences in `rustc_expand`:
- **Proc-macro derives** call `item.to_tokens()` → `TokenStream::from_ast`, which
  **panics** on missing tokens (`rustc_expand/src/proc_macro.rs:109`,
  `rustc_expand/src/base.rs:119-128`, `rustc_ast/src/tokenstream.rs:652-653`).
- **Attribute proc macros** on token-less items fall back to *pretty-print the item as
  Rust and re-lex it* (`fake_token_stream_for_item`, `rustc_parse/src/lib.rs:251-263`,
  called from `rustc_expand/src/expand.rs:797-802`).
- Built-in derives (`Clone`, `Debug`, ...) operate on the AST and are fine.

So either forbid proc-macro derives/attributes in RustySwift v1, or synthesize Rust-syntax token
streams for annotated items (pretty-print → `source_str_to_stream`, as rustc's fallback
does).
