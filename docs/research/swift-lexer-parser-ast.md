# Swift lexer, parser and syntax tree: research notes for RustySwift

Source studied: `swift-syntax` at commit `6a7b5285c994` (2026-12-16). All citations
are `path:line` relative to the swift-syntax repo root. Abbreviations:

| Abbrev | Path |
|---|---|
| `Cursor` | `Sources/SwiftParser/Lexer/Cursor.swift` |
| `Expr` | `Sources/SwiftParser/Expressions.swift` |
| `Stmt` | `Sources/SwiftParser/Statements.swift` |
| `Decl` | `Sources/SwiftParser/Declarations.swift` |
| `Types` | `Sources/SwiftParser/Types.swift` |
| `Pat` | `Sources/SwiftParser/Patterns.swift` |
| `Top` | `Sources/SwiftParser/TopLevel.swift` |
| `Parser` | `Sources/SwiftParser/Parser.swift` |
| `Fold` | `Sources/SwiftOperators/OperatorTable+Folding.swift` |
| `OpDefaults` | `Sources/SwiftOperators/OperatorTable+Defaults.swift` |
| `*Nodes` | `CodeGeneration/Sources/SyntaxSupport/<X>Nodes.swift` |

RustySwift context: the language uses Swift syntax with Rust semantics. A hand-written Rust
lexer and parser build `rustc_ast` directly. So the parts of Swift's grammar that need
type checking (overloads, literal protocols, implicit members, existential boxing) are
the parts we have to change or drop.

---

## 0. TL;DR: what to copy and what to change

**Copy these from Swift:**
1. **Whitespace-bound operator classification.** For each operator token, compute
   `leftBound` and `rightBound` from the neighbouring characters. If both or neither
   side is bound, the operator is binary. If only the left side is bound, it is
   postfix. If only the right side is bound, it is prefix (`Cursor:1191-1261`,
   `Cursor:2555-2626`). This rule is what makes `x?`, `x!`, `&x`, `-x` and `a ? b : c`
   unambiguous without type information.
2. **The `isAtStartOfLine` flag on every token** (`Lexeme.swift:34`, `Cursor:630`). The
   parser does not use newline tokens. It checks this flag at about 60 places.
   The important ones: `(` and `[` do not continue a postfix expression across a newline
   (`Expr:918`, `Expr:958`), and contextual keywords need their operand on the same
   line (`Stmt:1021-1026`).
3. **Flat binary sequences folded afterwards by a precedence table**
   (`Expr:158-243`, `Fold:288-456`). For RustySwift, hard-code the table (§3) and fold with
   precedence climbing while parsing.
4. **Statement-condition expression flavor.** In `if`/`while`/`guard`/`for`/`switch`
   heads, a `{` is not taken as a trailing closure unless a bounded lookahead proves it
   is one (`Expr:2421-2498`). Swift has no struct-literal syntax (`Point(x:1)` is a
   call), so Swift does not need Rust's "no struct literal in condition" rule.
5. **Speculative parsing by copying the token cursor** (`Lookahead.swift:15-80`). In
   Rust this is `let save = self.pos; ...; self.pos = save;` over a pre-lexed
   `Vec<Token>`.

**Change these for rustyswift:**
- Parse patterns with their own pattern grammar. swift-syntax parses most `case`
  patterns as expressions and leaves the rest to semantic analysis (`Pat:216-272`).
  Rust patterns need a real pattern tree.
- Lex operators against a fixed set (no user-defined operators in v0). Keep Swift's
  boundness rule for `?`, `!`, `&`, `-`, `+`, `!`, `~` and `..<`/`...`.
- Drop regex literals, `#if`, macros, `@resultBuilder`, key paths, actors, classes,
  `fallthrough`, `defer` (v0), operator and precedencegroup declarations, and
  property wrappers.
- Labels, default arguments, computed properties and implicit members (`.foo`) need a
  small crate-wide symbol table in the RustySwift front end. §5.3 explains why. The same
  table also handles overloading by argument label, which Rust does not have.

---

## 1. Lexer

### 1.1 Architecture

- The lexer is lazy and pull-based. `Lexer.LexemeSequence` (`Lexer/LexemeSequence.swift:45`)
  wraps a `Cursor`, a value type (struct). `Cursor` holds a small state stack for string
  interpolation (`Cursor:92-137`). Lookahead works by copying the sequence
  (`Lookahead.swift:60-80`).
- Each call produces a `Lexeme` with these fields: `rawTokenKind`, `flags` (only
  `isAtStartOfLine`, `Lexeme.swift:34`), an optional `keyword`, `leadingTriviaByteLength`,
  `textByteLength` and `wholeTextByteLength` (`Lexeme.swift:46-75`).
- Main loop, `Cursor.nextToken` (`Cursor:581-680`):
  1. Lex the leading trivia in the mode the current state gives
     (`leadingTriviaLexingMode`, `Cursor:141-160`).
  2. Lex the token text for the current state (`Cursor:602-626`).
  3. Set `isAtStartOfLine` if the leading trivia had a newline, or if the previous
     token's trailing trivia had one (`Cursor:630-632`).
  4. Lex the trailing trivia. Its mode is `.noNewlines` in normal code
     (`Cursor:162-171`).
- **RustySwift recommendation:** lex the whole file into a `Vec<Token>` first. Each token
  has `kind`, `span`, `at_line_start: bool`, `leading_ws: bool` and `trailing_ws: bool`.
  The string-interpolation state machine is the only stateful part. Pre-lexing makes
  backtracking a saved index.

### 1.2 Trivia model

Trivia kinds (`CodeGeneration/Sources/SyntaxSupport/Trivia.swift:92-180`): `Space`, `Tab`,
`VerticalTab`, `Formfeed`, `Newline`, `CarriageReturn`, `CarriageReturnLineFeed`,
`LineComment` (`//`), `BlockComment` (`/* */`), `DocLineComment` (`///`),
`DocBlockComment` (`/** */`), `Backslash`, `Pound` and `UnexpectedText`.

How trivia is attached to tokens:
- **Trailing trivia** runs up to, but not including, the next newline: spaces, tabs and
  comments (`Cursor:162-164`, `.noNewlines`; the scanner stops at `\n`/`\r` in that
  mode, `Cursor:1590-1601`).
- **Leading trivia** is everything else, including all newlines. So every newline
  belongs to the leading trivia of the next token.
- Block comments nest (`Cursor:1077-1117`, `depth` counter). A block comment that
  contains a newline makes the next token "at start of line" (`Cursor:1613-1619`).
- For RustySwift, only three things matter: whitespace and comments are skipped; we
  record `at_line_start`; and we record whether whitespace or a comment touches each
  side of the token (for operator boundness). Doc comments `///` can later become
  `#[doc]` attributes.

### 1.3 Token kinds

From `TokenSpec.swift:123-173` (CodeGeneration):

| Group | Kinds |
|---|---|
| Names | `identifier` (includes `` `escaped` `` and every contextual keyword), `keyword` (reserved, lexer-classified), `dollarIdentifier` (`$0`), `wildcard` (`_`) |
| Literals | `integerLiteral`, `floatLiteral`, `stringQuote` `"`, `multilineStringQuote` `"""`, `singleQuote` `'` (recovery only), `stringSegment`, `rawStringPoundDelimiter` `#`, `regexSlash`, `regexPoundDelimiter`, `regexLiteralPattern` |
| Operators | `binaryOperator`, `prefixOperator`, `postfixOperator`, `prefixAmpersand` (`&x`), `exclamationMark` (postfix `!`), `postfixQuestionMark`, `infixQuestionMark`, `equal`, `arrow` `->`, `ellipsis`, `period`, `leftAngle`/`rightAngle` (parser only; see §2.6) |
| Punctuation | `( ) [ ] { }`, `,` `;` `:` `::` `@` `\` `` ` `` `#` |
| Pound | `poundIf/Else/Elseif/Endif`, `poundAvailable/Unavailable`, `poundSourceLocation`, `pound` (`#` before a macro name) |
| Other | `shebang`, `endOfFile`, `unknown` |

### 1.4 Keywords: reserved vs contextual

`KeywordSpec.swift` defines about 200 keywords. Only the ones marked
`isLexerClassified: true` are produced as `.keyword` tokens (`Cursor:2429-2448`). All
other keywords are lexed as `identifier`, and the parser matches them by text through
`TokenSpec(.keyword(...))`.

**Reserved (lexer-classified) keywords:** `Any as associatedtype break case catch class
continue default defer deinit do else enum extension fallthrough false fileprivate for
func guard if import in init inout internal is let nil operator precedencegroup private
protocol public repeat rethrows return self Self static struct subscript super switch
throw throws true try typealias var where while`.

**Contextual** (identifier unless the context makes it a keyword; rustyswift-relevant
ones): `async await some any borrowing consuming mutating nonmutating consume copy
borrow discard get set willSet didSet lazy weak unowned open package final override
convenience required indirect mutating sending each`, plus others.

The contextual-prefix check `atContextualKeywordPrefixedSyntax` (`Stmt:1015-1131`)
decides when a word like `consume`, `copy`, `borrow`, `each` or `discard` is a keyword.
It is a keyword only if the next token is on the same line and can start an
expression (an identifier, literal, prefix operator, or `self`). For `.`, `(` or `[`,
the decision depends on whitespace: `consume (x)` is a keyword plus an operand, and
`consume(x)` is a call (`Stmt:1100-1113`).

**rustyswift:** keep the same split. Reserve the Swift list minus `associatedtype`
(contextual is fine), `fallthrough`, `operator`, `precedencegroup`, `subscript` and
`rethrows` if they are not supported. Treat `some`, `any`, `borrowing`, `consuming`,
`mutating`, `consume`, `copy`, `async`, `await`, `get` and `set` as contextual.

### 1.5 Identifiers

- Identifier start is `[A-Za-z_]` or a Unicode XID-start character. Continuation is
  `[A-Za-z0-9_$]` or XID-continue (`Cursor:2429-2448`).
- A lone `_` is `wildcard`.
- `` `foo` `` is an escaped identifier; it lets keywords be used as names
  (`Cursor:2451`). Map it to a Rust raw identifier `r#foo` when the name is a Rust
  keyword (Swift `` `type` `` and Rust `r#type`).
- `$0`, `$1` and so on are `dollarIdentifier` only when every character after `$` is a
  digit. `$foo` is an identifier (`Cursor:2694-2721`).

### 1.6 Number literals (`Cursor:1693-1842`)

- Integer forms: `0x[0-9a-fA-F_]+`, `0o[0-7_]+`, `0b[01_]+` and `[0-9][0-9_]*`. There
  are no type suffixes (unlike Rust's `1u8`); Swift types literals by context.
- Float forms: `digits.digits`, with an optional `[eE][+-]?digits`. Hex floats with a
  `p` exponent also exist (`lexHexNumber`, `Cursor:1843`). A literal must have digits
  after the `.`: `1.foo` is a member access, and in `x.0.1` the `0.1` is not a float
  (`Cursor:1765-1776`). The parser also accepts `x.0` as a tuple index
  (`Expr:756-763`).
- There is no leading-dot float: `.5` is diagnosed and recovered as `0.5`
  (`Expr:1443-1470`).
- **rustyswift:** Rust uses the same `_` separators and prefixes. Emit `LitKind::Int` or
  `LitKind::Float` unsuffixed and let rustc infer the type. Hex floats can be dropped.

### 1.7 String literals and interpolation

The lexer splits a string literal into several tokens. For `"a\(x)b"`:
```
stringQuote  stringSegment("a")  backslash  leftParen  identifier(x)  rightParen  stringSegment("b")  stringQuote
```
- The state stack: `inStringLiteral(delimiterLength, kind)`, then
  `inStringInterpolationStart`, then `inStringInterpolation(parenCount)`
  (`Cursor:92-137`). Inside an interpolation the lexer runs `lexNormal` and counts
  parentheses; the `)` at depth 0 pops back into the string (`Cursor:1466-1500`).
  Interpolations can therefore hold any expression, including nested strings.
- An interpolation in a single-line string cannot contain a newline; the lexer ends
  the string at the newline (`Cursor:1493-1500`).
- Escapes are `\0 \n \r \t \" \' \\ \u{1-8 hex}`. Anything else is an error
  (`Cursor:2110-2150`). A multiline string also allows `\` followed by a newline to
  continue the line.
- **Multiline `"""`** (`Cursor:2225-2300`): the opening `"""` must be followed by a
  newline, which is not part of the content (`Cursor:2283-2292`). Each line becomes
  its own `stringSegment` (`Cursor:2343-2352`). The parser then removes indentation:
  the closing `"""` line's indentation is stripped from every line, and the final
  newline is dropped (`StringLiterals.swift:236-330`).
- **Raw strings** `#"..."#`, `##"..."##`: `advanceIfOpeningRawStringDelimiter`
  (`Cursor:1121`) counts the `#` characters. Inside, `\` is literal unless it is
  followed by the same number of `#` characters: `\#(x)` interpolates and `\#n` is an
  escape (`Cursor:2291-2300`).
- Swift has no character-literal syntax: `"a"` becomes a `Character` by type
  inference. `'a'` is lexed as `singleQuote` only so it can be diagnosed.
- **RustySwift lowering:** `"lit \(e1) and \(e2)"` becomes
  `{ let __a0 = &(e1); let __a1 = &(e2); ::std::format!("lit {} and {}", __a0, __a1) }`.
  We build `rustc_ast`, so a `MacCall` needs a `TokenStream`. Binding the
  sub-expressions to fresh identifiers first means the macro arguments are only
  identifier tokens, which avoids re-tokenizing arbitrary expressions. `{` and `}` in
  the literal text must be escaped as `{{` and `}}`. Interpolation uses `Display`,
  which matches Swift's `CustomStringConvertible`. Raw strings map to Rust raw strings
  `r#"..."#`.
- **Recommended deviation:** accept `'a'` as a `char` literal (the lexer already has
  the token). Otherwise every `Character` would need type-directed literal typing.

### 1.8 Operators and the role of whitespace

The lexer decides what an operator token is.

1. Operator characters are `/ = - + * % < > ! & | ^ ~ ? .` plus Unicode math and
   symbol ranges (`Lexer/UnicodeScalarExtensions.swift:123-160`). An operator is the
   longest run of these characters (maximal munch), with two exceptions:
   - A `.` can appear inside an operator only if the operator starts with `.`
     (`Cursor:2638-2643`). So `..<` and `...` are operators, but `a+.b` lexes as
     `a`, `+`, `.b`.
   - A `//` or `/*` inside the run starts a comment (`Cursor:2672-2685`).
   - Because of maximal munch, `a+-b` lexes as one operator `+-` (an error). Swift
     requires `a + -b`.
2. **Boundness** (`Cursor:1191-1261`):
   - The operator is *left-bound* unless the character before it is whitespace,
     `( [ {`, `, ; :`, the start of the file, or the end of a `/* */` comment.
   - It is *right-bound* unless the character after it is whitespace, `) ] }`,
     `, ; :`, the end of the file, or the start of a comment. If the next character is
     `.`, the operator is right-bound only when it is not left-bound
     (`Cursor:1234-1237`).
3. **Classification** (`classifyOperatorToken`, `Cursor:2555-2626`):
   - `=` is `equal`. If whitespace differs on the two sides it is an error
     ("'=' must have consistent whitespace", `Cursor:2569-2588`). `a =b` is rejected.
   - `&` is `prefixAmpersand` when only the right side is bound (`&x`, inout
     argument). Otherwise it is an ordinary operator.
   - `.` is `period`.
   - `?` is `postfixQuestionMark` when left-bound (`x?`, optional chaining or
     `T?`). Otherwise it is `infixQuestionMark` (ternary).
   - `->` is `arrow`.
   - Every other operator is binary if bound on both sides or on neither
     (`a+b`, `a + b`). It is postfix if only left-bound (`x++`) and prefix if only
     right-bound (`-x`, `!x`).
4. A `?` or `!` directly after an expression is lexed early by
   `lexPostfixOptionalChain` (`Cursor:2528-2552`). If the character before it is a
   bound character, the token is `postfixQuestionMark` or `exclamationMark`, even when
   more operator characters follow: `x!.y` and `a?.b`.

What this gives the grammar:
| Source | Tokens | Meaning |
|---|---|---|
| `a ? b : c` | `?` infix | ternary |
| `a? .b` / `a?.b` | `?` postfix | optional chain |
| `x!` | exclamationMark | force unwrap |
| `!x` | prefixOperator | logical not |
| `a != b` | binaryOperator | not equal |
| `f(&x)` | prefixAmpersand | inout or `&mut` argument |
| `a & b` | binaryOperator | bitwise and |
| `-x` vs `a - x` vs `a -x` | prefix / binary / prefix (two expressions) | `a -x` is an error in statement position |
| `x\n+ y` | `+` is unbound on both sides, so binary | **continues the expression** |
| `x\n-y` | `-` is prefix | **new statement** |

**rustyswift:** implement exactly this. The only change: after collecting the maximal run
of operator characters, check it against the fixed operator set and report an error if
it is not in the set.

### 1.9 Pound and other lexing

- `#if/#else/#elseif/#endif/#available/#unavailable/#sourceLocation` are special token
  kinds. Any other `#name` lexes as `pound` followed by an identifier (a macro)
  (`Cursor:1970-2022`). `#!` at the start of the file is `shebang` (`Cursor:1333-1351`).
- `<#placeholder#>` is an editor placeholder lexed as an identifier (`Cursor:2727`).
  RustySwift can ignore it.
- Regex literals `/.../` and `#/.../#` are lexed speculatively (`Cursor:2648-2670`,
  `RegexLiteralLexer.swift`). **Drop them in rustyswift.** They are the main reason `/`
  lexing is context-dependent.

---

## 2. Parser architecture

### 2.1 Overall shape

- **Recursive descent with one function per node** (`Parser:20-88`). Mutating
  functions consume tokens. Non-mutating `at(...)` and `peek()` checks give one token
  of lookahead. A `Lookahead` gives unbounded lookahead (`Parser:69-75`).
- **Token-matching primitives:**
  - `at(spec)` / `at(anyIn: TokenSpecSet)` return a handle; `eat(handle)` consumes
    the token. This makes the parser consume exactly what it checked.
  - `consume(if:)` consumes the token only if it matches.
  - `expect(spec)` consumes the token or, failing that, synthesizes a **missing**
    token, possibly after skipping lower-precedence tokens (`Parser:675-760`).
  - `TokenSpec` holds a `RawTokenKind` or `Keyword`, a `recoveryPrecedence`, and
    `allowAtStartOfLine` (`TokenSpec.swift:50-81`). The parser uses
    `allowAtStartOfLine: false` in 62 places.
- **Lookahead and backtracking:** `self.lookahead()` / `withLookahead { ... }` copy the
  lexer state, so nothing is undone afterwards. Functions named `canParseX()` on
  `Lookahead` are predicates that walk tokens without building nodes:
  `canParseType` (`Types:948`), `canParseClosureSignature` (`Expr:2880`),
  `canParseAsGenericArgumentList` (`Types:1322`), `canParsePattern` (`Pat:292`).
  `skipSingle()` skips one token, or a whole balanced `()`, `[]`, `{}` or `#if` group
  (`Lookahead.swift:321-431`). This is the main tool for bounded scanning.
- **Splitting tokens:** `consumePrefix` / `consume(ifPrefix: "<", as: .leftAngle)`
  (`Parser:894`, `Types:1381`) split an operator token such as `>>` or `<` into
  smaller tokens. This is how `Array<Array<Int>>` and `>` in generic argument lists are
  handled.
- **Recovery** (`Recovery.swift`, `TokenPrecedence.swift:21-50`): each token kind has a
  `TokenPrecedence`. In increasing order: `unknownToken < identifierLike < exprKeyword <
  weakBracketed < weakPunctuator < mediumPunctuator < weakBracketClose < openingBrace <
  strongPunctuator < closingBrace < stmtKeyword < declKeyword < #if`. `expect` and
  `canRecoverTo` may skip tokens of lower precedence than the expected one and wrap
  them in an `UnexpectedNodes` node. `expectRightBrace` uses indentation to decide
  which `}` closes a block when the `{` was missing (`Parser:835-890`).
- **Loop progress guards:** `LoopProgressCondition` asserts that each loop iteration
  consumed a token. RustySwift should add the same guard to every `while` loop in its
  parser.
- **Depth limit:** `maximumNestingLevel` stops parsing when brackets nest too deeply
  (`Parser:103-152`).

**RustySwift recommendation:** use the same structure in Rust:
`struct Parser { toks: Vec<Token>, pos: usize, diags: Vec<Diag> }`, with
`at`/`eat`/`expect`. Backtrack by saving `pos`. A missing token becomes an error
diagnostic plus a placeholder `ExprKind::Err`, `TyKind::Err` or `PatKind::Err` (all
three exist in rustc_ast), and parsing continues. Use a simplified recovery precedence:
skip to `;`, newline-at-start, `}`, or a statement or declaration keyword.

### 2.2 Code blocks and statement separation

`parseCodeBlockItemList` (`Top:76-104`) loops over `parseCodeBlockItem` (`Top:161-262`).
Each item is checked in this order (`Top:180-225`):
1. `#if`
2. `atStartOfDeclaration` → declaration (`Decl:61-136`; it skips attributes and
   modifiers, then looks for `let var func struct enum ...`)
3. `atStartOfStatement` → statement (`Stmt:1143-1193`)
4. `atStartOfExpression` → expression (`Expr:16-73`)
5. recovery cases

**Swift does not need newlines to separate statements while parsing.** It parses the
next item greedily. If the new item does not start a line and the previous item had no
`;`, it attaches a *missing* `;` to the previous item (`Top:86-98`). The diagnostics
pass then reports "consecutive statements on a line must be separated by newline or
';'" (`SwiftParserDiagnostics/ParseDiagnosticsGenerator.swift:1333`).

Newline sensitivity comes from postfix and binary continuation rules, not from
statement terminators:
- **Call `(` and subscript `[` must be on the same line**:
  `consume(if: TokenSpec(.leftParen, allowAtStartOfLine: false))` (`Expr:918`) and
  `.leftSquare` (`Expr:958`). So `a\n(b)` is two statements: `a` and the tuple `(b)`.
- **`.member` continues across newlines**, because the period check has no line
  condition (`Expr:850-853`). This is what makes method chains on new lines work.
- **Binary operators continue across newlines** when they are unbound on both sides
  (§1.8).
- **Trailing `{` after a newline still becomes a trailing closure** in basic
  expression contexts. `parsePostfixExpressionTrailingClosureSuffixIfPresent`
  (`Expr:997`) has no line check. It only warns when there is more than one line
  break (`Expr:2345-2360`). **RustySwift should require the `{` on the same line.**
- `return` takes the expression that follows even on the next line, unless that token
  ends the statement (`}`, `case`, `default`, `;`, `#if`, EOF) or starts a statement or
  declaration (`Stmt:736-808`). The type checker later warns about this. For RustySwift,
  require the return value to start on the same line as `return`; this avoids a
  well-known Swift trap.

### 2.3 Expression parsing pipeline

`parseExpression` → `parseSequenceExpression` → `parseSequenceExpressionElement` →
`parseUnaryExpression` → `parsePostfixExpression` → `parsePrimaryExpression`.

- `parseExpression(flavor:pattern:)` (`Expr:128-154`). `flavor` is one of:
  - `.basic`
  - `.stmtCondition`, for `if`/`while`/`guard`/`for`/`switch` heads, where trailing
    closures are restricted
  - `.poundIfDirective`
  - `.attributeArguments`

  `pattern` is `.none`, `.matching` or `.bindingIntroducer`; it lets `let x` inside a
  pattern parse as a binding.
- `parseSequenceExpression` (`Expr:158-243`) builds the flat list
  `[elem, op, elem, op, elem]`. It returns a single element when there is no operator,
  and a `SequenceExpr` otherwise. Operators come from `parseSequenceExpressionOperator`
  (`Expr:269-414`):
  - `binaryOperator` → `BinaryOperatorExpr`
  - `?` (infix) → parse the middle expression, expect `:`, and produce
    `UnresolvedTernaryExpr(then)`. The middle is a full sequence expression, so
    `a ? b = c : d` parses (`Expr:334-355`).
  - `=` → `AssignmentExpr`. In pattern context it is not an operator (`Expr:357-368`).
  - `is T` → `UnresolvedIsExpr`. The right side is parsed with `parseType`
    (`Expr:370-381`).
  - `as T`, `as? T`, `as! T` → `UnresolvedAsExpr` plus a `TypeExpr` (`Expr:245-265`).
  - `->`, `async ->`, `throws ->` → `ArrowExpr`; this only matters for types written
    in expression position (`Expr:392-410`).
  - In `.stmtCondition`, `&& let` stops the sequence so the condition list can
    recover it as a misspelled `,` (`Expr:188-194`).
- `parseSequenceExpressionElement` (`Expr:444-458`) and its prefix helper
  (`Expr:476-636`) handle effect and ownership keywords as prefixes:
  - `try`, `try?`, `try!` → `TryExpr` (`Expr:512-528`)
  - `await` → `AwaitExpr` (`Expr:498-510`)
  - `unsafe`, `consume`, `copy`, `borrow` → `ConsumeExpr`/`CopyExpr`/`BorrowExpr`
    (`Expr:549-600`). These are contextual: they need an operand on the same line
    (§1.4).
  - `repeat`/`each`: pack expansion
  - `some P`/`any P` → `TypeExpr`

  These prefixes apply to one sequence **element**. `try a + b` parses as
  `[try a, +, b]`; folding then hoists the `try` over the whole expression
  (`Fold:103-150`).
- `parseUnaryExpression` (`Expr:640-714`):
  - `if`, `switch` and `do` in expression position become `IfExpr`/`SwitchExpr`/`DoExpr`
    (`Expr:649-658`). Postfix suffixes are deliberately not allowed after them.
  - `&expr` → `InOutExpr` (`Expr:682-692`)
  - `\` → key path
  - `prefixOperator` → `PrefixOperatorExpr`. It recurses, so prefixes nest.
  - Recovery: a binary-classified operator followed by a space at the start of an
    operand, such as `- x`, is treated as prefix (`Expr:660-680`).
- `parsePostfixExpressionSuffix` (`Expr:837-910`) loops over suffixes:
  - `.name` or `.0` member access, with optional generic arguments
    (`Expr:732-800`). `.name` may be on a new line. `consumeMemberPeriod`
    (`Parser:971`) diagnoses whitespace after the period and stops at a newline after
    a trailing period.
  - `(args)` call with optional trailing closures. The `(` must be on the same line
    (`Expr:913-955`).
  - `[args]` subscript, same line only (`Expr:957-995`).
  - Trailing closure without parentheses, `f { }` (`Expr:997-1024`). After a trailing
    closure, the loop stops if another `{` follows (`Expr:886-889`).
  - `?` → `OptionalChainingExpr`, `!` → `ForceUnwrapExpr`, postfix operator →
    `PostfixOperatorExpr` (`Expr:1026-1060`).
- `parsePrimaryExpression` (`Expr:1346-1498`) handles:
  - literals (int, float, string, `nil`, `true`/`false`)
  - identifiers, `self`, `Self`, `init`, `super`, followed by optional generic args
    (`parseIdentifierExpression`, `Expr:1503-1522`)
  - `$n` (`Expr:1968`)
  - `_` → `DiscardAssignmentExpr`
  - `{` → closure
  - `.foo` → implicit member, `MemberAccessExpr` with base `nil` (`Expr:1443-1480`)
  - `(` → tuple or parenthesized expression; both are `TupleExpr`
  - `[` → array or dictionary literal (`Expr:1826`)
  - `#name` → macro expansion

### 2.4 Labeled arguments `f(x: 1)`

`parseArgumentListElements` (`Expr:2267-2333`) handles each argument:
- If the current token can be a label (`atArgumentLabel`: an identifier, most
  keywords, or `_`) and the next token is `:`, it is a label. `label: expr`
  (`Expr:2296-2299`).
- A bare operator in argument position, like `reduce(0, +)`, becomes a declaration
  reference (`Expr:2313-2318`).
- Trailing commas are allowed.
- Each argument becomes a `LabeledExpr { label?, colon?, expression, trailingComma? }`
  (`ExprNodes.swift`, `labeledExpr`).

On the declaration side, a parameter has `firstName` (the argument label, or `_`) and
an optional `secondName` (the local name), as in `func move(from a: Int)`
(`Parameters.swift:61-87`, `functionParameter` at `DeclNodes.swift:1083`).
`firstName` alone is both the label and the local name. A default value is
`= expr` (`Parameters.swift:150-155`). Variadics use `...` (`Parameters.swift:147`).

### 2.5 Trailing closures vs `if x { }`

- In a **basic** context, `{` after a callable postfix expression is a trailing
  closure (`Expr:2421-2448`). Exceptions:
  - the `{` starts a `get`/`set` accessor block
    (`atStartOfGetSetAccessor`, `Lookahead.swift:260`)
  - the token after `{` is `case`, which means a switch body
- In **`.stmtCondition`**, `if x {`, `while`, `guard`, `for ... in seq {` and the
  `switch` subject:
  - no trailing closure after a call `f(a) { ... }`
    (`if case .basic = flavor` at `Expr:932`, `Expr:976`)
  - a bare `name {` is a trailing closure only when all of these hold
    (`Expr:2455-2497`):
    1. the token after `{` is on the same line as the `{`
    2. the balanced `{ ... }` is followed by `{`, `where` or `,`, or, on the same
       line, by one of `[ ( . is as ? ! : = postfix-op binary-op`

  This keeps `for x in xs.filter { $0 > 1 } {` working.
- Labeled trailing closures: after the first closure, `label: { ... }` repeats
  (`Expr:2342-2388`, `atStartOfLabelledTrailingClosure` `Expr:2391-2419`).
  `default:` is excluded so it is not confused with a switch label.
- **rustyswift:** use the same two flavors. Simplification: in `.stmtCondition`, never
  allow a trailing closure. The user writes `xs.filter({ $0 > 1 })`. This removes
  the lookahead and gives a clear error.

### 2.6 `<` generic args vs less-than

- The lexer never produces `leftAngle`. `<` is lexed as an operator.
- In an expression, after an identifier or a member name, the parser calls
  `canParseAsGenericArgumentList` (`Types:1322-1335`). It checks that the current
  token text starts with `<` (and is not `<>`), then speculatively consumes
  `< (type|value) {, (type|value)} >`, splitting tokens like `>>` and `>=`
  (`consumeGenericArguments`, `Types:1379-1400`).
- The `<...>` is accepted only if the **next token** is one of
  `) ] { } . , ; EOF ! ? :` or `&`, or `(`/`[` on the same line, or the start of a
  statement or declaration (`atGenericTypeDisambiguatingToken`, `Types:1337-1361`).
  So `f<T>(x)` and `Array<Int>()` are generics, and `a < b, c > (d)` is ambiguous but
  parsed as generics (a known Swift corner case).
- In **type** context, `<` after a type name is always generic arguments
  (`Types:447`, `Types:622`).
- **rustyswift:** reuse this rule. Rust needs turbofish `::<>` in expressions and Swift
  does not; since we build the AST directly, a `GenericArgs` on a path segment works
  without turbofish.

### 2.7 `?` / `!` postfix

These are decided entirely in the lexer (§1.8):
- `x?` → `OptionalChainingExpr`
- `x!` → `ForceUnwrapExpr`
- `T?` and `T!` in types → `OptionalType` and `ImplicitlyUnwrappedOptionalType`
  (`Types:493-512`)
- `try?` and `try!` (`Expr:514`)
- `as?` and `as!` (`Expr:250`)

**RustySwift mapping:**
- `x!` → `x.unwrap()`
- `T?` → `Option<T>`
- `T!`: reject
- Optional chaining: Swift evaluates the whole postfix chain to `nil` if any `?`
  short-circuits. The exact Rust equivalent is a try block: `a?.b.c()` →
  `try { a?.b.c() }`, which needs `#![feature(try_blocks)]` internally. Without that
  feature, use `(|| Some(a?.b.c()))()` (closure capture issues) or a `match`/`and_then`
  chain.

### 2.8 Closures `{ a, b in ... }`, `$0`

- `parseClosureExpression` (`Expr:1984-2043`) parses `{`, then an optional signature,
  then `CodeBlockItemList`, then `}`.
- The signature is tried only when the first token is `@`, `(`, `[`, `_` or an
  identifier, **and** `canParseClosureSignature` (`Expr:2880-2962`) succeeds. That
  check scans:
  - attributes
  - an optional capture list `[...]` (skipped as a balanced group)
  - then either `( ... )` skipped until `->`, `in` or `}`, or `ident {, ident}` with
    optional `: Type`
  - optional `async`/`throws`/`throws(T)`
  - optional `-> Type`

  It returns true if `in` follows, or if a top-level `->` was seen.
- Parameter forms (`Expr:2134-2178`):
  - shorthand `a, b in` → `ClosureShorthandParameterList`
  - `(a: Int, b) -> R in` → `ClosureParameterClause`
  - capture list `[weak self, x = y]` → `ClosureCaptureClause` (`Expr:2063-2131`)
- `$0` is just a `DeclReferenceExpr` with a `dollarIdentifier` base (`Expr:1968-1977`).
  Semantic analysis infers the arity.
- **RustySwift lowering:**
  - `{ a, b in body }` → `|a, b| { body }`
  - `{ (a: Int) -> Int in ... }` → `|a: isize| -> isize { ... }`
  - `$0..$n`: scan the body, excluding nested closures, find the largest `$k`, and
    emit `|_0, ..., _k|`
  - capture lists: `[x = expr]` → `{ let x = expr; move |..| ... }`;
    `weak`/`unowned` → reject in v0
  - escaping closures: Rust infers; offer `move` via a capture-list syntax such as
    `[move]` or an attribute

### 2.9 Statements

| Swift | swift-syntax | Notes for RustySwift |
|---|---|---|
| `if c1, let x = o, case .a(y) = e { } else if ... { } else { }` | `parseIfExpression` `Expr:2530-2576`; conditions `Stmt:176-360` | `if` is an **expression** node (`IfExpr`) wrapped in `ExpressionStmt` (`Stmt:76-82`). Conditions are comma-separated `ConditionElement`s. |
| `if let x = opt` / `if let x` | `parseConditionElement` `Stmt:228-358`; shorthand `Stmt:315-329`: `OptionalBindingCondition` with `initializer == nil` | Binding specifiers can be `let`, `var`, `inout`, plus experimental `_mutating`/`_borrowing`/`_consuming` (`StmtNodes.swift:432`). |
| `guard conds else { ... }` | `Stmt:139-172` | `else` is expected with `openingBrace` recovery precedence. |
| `while conds { }` | `Stmt:589-616` | Conditions are the same as `if`. |
| `repeat { } while expr` | `Stmt:621-646` | The condition is a `.basic` expression. `repeat` followed by something other than `{` is a pack expansion (`Stmt:1162-1167`). |
| `for [try] [await] [case] pat [: T] in seq [where cond] { }` | `Stmt:650-723` | `seq` and `where` use `.stmtCondition`. A `case` pattern is a matching pattern; otherwise a typed (irrefutable) pattern. |
| `switch e { case p1, p2 where g: ...; default: ... }` | `Expr:2583-2850` | `switch` is an expression. Case bodies are statement lists that end at the next `case`/`default`/`}`. `@unknown default`. Each `SwitchCaseItem` has its own `where` (`Expr:2833-2850`). |
| `do { } catch pat where g { }` | `Stmt:492-585` | `do throws(E) { }` is allowed (`StmtNodes`, `doStmt.throwsClause`). |
| `return [e]`, `throw e`, `break [label]`, `continue [label]`, `fallthrough`, `defer { }`, `discard self` | `Stmt:396-1003` | Labels: `label: for ...` (`parseOptionalStatementLabel` `Stmt:943`). `break label` needs the label on the same line (`Stmt:990-994`). |

### 2.10 Patterns (`case` with `let` bindings)

- `parseMatchingPattern` (`Pat:216-272`):
  - `is T` → `IsTypePattern`
  - `let`/`var`/`inout`/`borrowing` followed by a pattern → `ValueBindingPattern`,
    whose sub-pattern is parsed with context `.bindingIntroducer`
  - **anything else is parsed as an expression** with `pattern: context` and wrapped
    in `ExpressionPattern`

  So `.some(let x)`, `Foo.bar(let a, _)`, `(1, let y)` and `0...9` are all expression
  trees. Inside them, an identifier becomes a binding (`PatternExpr` around an
  `IdentifierPattern`) only when the context admits bindings and the identifier is not
  followed by `.`, `(`, `[` or `<` (`isInBindingPatternPosition`, `Expr:2980-2996`;
  used at `Expr:1398-1408`).
- `case let .foo(x, y)` applies `let` to every identifier below it.
- Irrefutable patterns (`let`, `var`, `for`) use `parsePattern` (`Pat:17-117`): `_`,
  identifier, tuple, or `let`/`var` wrapped. `parseTypedPattern` handles `pat: Type`
  (`Pat:120-152`).
- `borrowing` as a pattern introducer is used only if an identifier or `_` follows on
  the same line (`Pat:276-290`).
- **rustyswift:** write a real pattern parser that produces rustc `PatKind` directly:

```
pattern      := binding_pat | "_" | literal_pat | range_pat | tuple_pat | enum_pat | ident_pat | "is" Type
binding_pat  := ("let"|"var") pattern          ; sets binding mode for idents below
enum_pat     := ["." | TypePath "."] ident ["(" [label ":"] pattern {"," [label ":"] pattern} ")"]
tuple_pat    := "(" pattern {"," pattern} ")"
ident_pat    := ident   ; binding only under let/var, otherwise a constant/path (error in v0)
range_pat    := literal ("..." | "..<") literal
```

  Swift's expression patterns (`~=` on arbitrary values) have no Rust equivalent.
  Restrict them to literals and ranges.

### 2.11 `where` clauses

There are three different `where`s:
1. **Generic** `where T: P, U == V` → `GenericWhereClause` (`Decl:716`, `GenericNodes`).
   It can follow `func ... -> R`, a type declaration head, an `extension T` head, or
   generic parameters inside `<...>`.
2. **Case or loop guard** `where expr` → `WhereClause` on `SwitchCaseItem`,
   `CatchItem` and `ForStmt` (`Expr:2836-2847`, `Stmt:689-700`).
3. In conditions, `where` instead of `,` is old Swift 2 syntax and is recovered as a
   missing comma (`Stmt:189-197`).

### 2.12 Types (`Types:17-1789`)

`parseType` handles `repeat T` (pack expansion), then `parseTypeScalar` (`Types:39-112`):
1. **Specifiers and attributes** (`parseTypeAttributeList`, `Types:1541-1622`):
   - `inout`, `borrowing`, `consuming`, `__shared`, `__owned`, `isolated`, `_const`,
     `sending` (`SimpleTypeSpecifier`, `TypeNodes.swift:741-760`)
   - `dependsOn(...)` (experimental)
   - `nonisolated(nonsending)`
   - `@escaping`, `@Sendable`, `@autoclosure` and other attributes

   The result wraps the base type in `AttributedType`.
2. **`parseSimpleOrCompositionType`** (`Types:135-318`):
   - optional `each`
   - optional `some`/`any`
   - a simple type, possibly `A & B & C` → `CompositionType`
   - `some`/`any` wraps the whole composition in `SomeOrAnyType`; trailing `?` then
     applies to that (`Types:268-276`)
3. **`parseSimpleType`** (`Types:324-342`):
   - optional `~` (contextual punctuator) → `SuppressedType`, as in `~Copyable`
   - then `parseUnsuppressedSimpleType` (`Types:344-519`):
     - `Ident<Args>` / `Self` / `Any` → `IdentifierType`
     - `( ... )` → `TupleType` (also a function parameter list)
     - `[T]` → `ArrayType`, `[K: V]` → `DictionaryType`, `[N of T]` → `InlineArrayType`
     - `_` → placeholder
     - postfix loop: `.Member<Args>` → `MemberType`, `.Type`/`.Protocol` →
       `MetatypeType`, `?` → `OptionalType`, `!` → IUO
4. **Function type**: if `canParseFunctionTypeArrow` (`Types:1289`), parse effects
   (`async`, `throws`, `throws(E)`) then `-> R`. The base must be a `TupleType`; its
   elements become parameters (`Types:42-97`).

Typed throws: `parseThrowsClause` (`Specifiers.swift:623-644`) parses
`throws ( Type )`. This works the same in function signatures, function types,
closures and `do throws(E)`.

### 2.13 Declarations

- `parseDeclaration` (`Decl:261-370`) parses attributes and modifiers, then dispatches
  on the keyword.
- Modifiers (`DeclModifier`, `DeclNodes.swift`): access levels, `static`, `class`,
  `mutating`, `nonmutating`, `borrowing`, `consuming`, `final`, `override`, `lazy`,
  `weak`, `indirect`, and others.

| Decl | Parser fn | Node shape (condensed) |
|---|---|---|
| `func f<T: P>(_ a: Int, to b: inout T) async throws(E) -> R where ... { }` | `parseFuncDeclaration` `Decl:1367`, `parseFunctionSignature` `Decl:1430` | `FunctionDecl{attrs, mods, name, genericParams?, signature{params, effects{async?, throwsClause?}, returnClause?}, genericWhere?, body?}` (`DeclNodes.swift:967`) |
| `let/var pat [: T] [= e] [{ get set }], ...` | `parseBindingDeclaration` `Decl:1552` | `VariableDecl{bindingSpecifier, bindings:[PatternBinding{pattern, typeAnnotation?, initializer?, accessorBlock?}]}` (`DeclNodes.swift:2588`, `:1792`) |
| `struct/enum/protocol/class/actor Name<G>: Inh where ... { members }` | `parseNominalTypeDeclaration` `Nominals.swift:207` | Members are `MemberBlockItem{decl, ;?}` |
| `case a, b(Int, label: String), c = 1` | `parseEnumCaseDeclaration` `Decl:1076` | `EnumCaseElement{name, parameterClause?, rawValue?}` (`DeclNodes.swift:742`) |
| `extension T: P where ... { }` | `Decl:549` | `ExtensionDecl{extendedType, inheritance?, where?, members}` (`DeclNodes.swift:857`) |
| `init?(...) throws { }` | `Decl:1234` | `InitializerDecl{optionalMark?, genericParams?, signature, where?, body?}` (`DeclNodes.swift:1420`) |
| `protocol P<A>: Q { associatedtype A; func f() }` | Nominals | `ProtocolDecl{primaryAssociatedTypeClause?, ...}`; `AssociatedTypeDecl` |
| `typealias X<T> = Y` | `Decl:1843` | `TypeAliasDecl` |
| `import A.B` | `Decl:405` | `ImportDecl` |

Accessor blocks `{ get { } set(v) { } }` and the shorthand getter `var x: T { expr }`
are parsed by `parseAccessorBlock` (`Decl:1800`). Which form applies is decided at
`Decl:1641-1650`.

---

## 3. Operator handling (SwiftOperators)

### 3.1 How Swift does it

1. The parser does not know precedence. It emits a `SequenceExpr`
   `[e0, op1, e1, op2, e2, ...]` (`Expr:158-243`). The operator elements are
   `BinaryOperatorExpr`, `AssignmentExpr`, `UnresolvedTernaryExpr` (which already
   contains the middle expression), `UnresolvedIsExpr`/`UnresolvedAsExpr` (whose
   following element is a `TypeExpr`), and `ArrowExpr`.
2. `OperatorTable.foldSingle` / `foldAll` (`Fold:458-560`) turns the sequence into a
   tree. Precedence comes from `lookupPrecedence` (`Fold:59-93`): binary operators are
   looked up by name; ternary is `TernaryPrecedence`, `=` is `AssignmentPrecedence`,
   casts are `CastingPrecedence`, and `->` is `FunctionArrowPrecedence`.
3. Folding (`Fold:288-456`) is precedence climbing over a partial order of precedence
   groups (`PrecedenceGraph.swift`). `associativity(firstGroup, secondGroup)`
   (`Fold:242-283`) returns left, right or none:
   - for the same group, the group's associativity
   - for different groups, higher binds tighter; unrelated groups are an error
     (`incomparableOperators`)
   - a cast's right side cannot extend past its type (`Fold:333-346`)
4. `makeBinaryOperationExpr` (`Fold:98-238`) builds `InfixOperatorExpr`,
   `TernaryExpr`, `IsExpr` or `AsExpr`. **It hoists `try`, `await` and `unsafe` from
   the left operand over the whole binary expression** (`Fold:103-150`): `try a + b`
   becomes `try (a + b)`.
5. Custom operators come from `operator`/`precedencegroup` declarations
   (`OperatorTable+Semantics.swift`). RustySwift does not need them.

### 3.2 Default precedence groups (`OpDefaults:63-137`), tightest first

| # | Group | Assoc | Operators (`OpDefaults:139-430`) | Rust equivalent / note |
|---|---|---|---|---|
| 1 | BitwiseShiftPrecedence | none | `<< >> &<< &>>` | `<< >>`; `&<<` → `wrapping_shl` |
| 2 | MultiplicationPrecedence | left | `* / % & &*` | `* / %`, **`&` is here** (Rust puts `&` below `+`) |
| 3 | AdditionPrecedence | left | `+ - \| ^ &+ &-` | **`\|` and `^` are here**; `&+` → `wrapping_add` |
| 4 | RangeFormationPrecedence | none | `..< ...` | `..` / `..=` (Rust ranges bind looser than `\|\|`) |
| 5 | CastingPrecedence | none | `is as as? as!` | `as` for numeric casts only |
| 6 | NilCoalescingPrecedence | **right** | `??` | `a.unwrap_or_else(\|\| b)` (rhs is lazy) |
| 7 | ComparisonPrecedence | none | `< <= > >= == != === !== ~=` | same; non-associative like Rust |
| 8 | LogicalConjunctionPrecedence | left | `&&` | `&&` |
| 9 | LogicalDisjunctionPrecedence | left | `\|\|` | `\|\|` |
| (9') | DefaultPrecedence | none | custom operators with no group | above Ternary, **unrelated to Logical\*** (partial order) |
| 10 | TernaryPrecedence | right | `?:` | `if c { a } else { b }` |
| 11 | FunctionArrowPrecedence | right | `->` | types only |
| 12 | AssignmentPrecedence | right, `assignment: true` | `= *= /= %= += -= <<= >>= &= ^= \|= &*= &+= &-= &<<= &>>=` | `ExprKind::Assign` / `AssignOp` |

Prefix operators: `! ~ + - ++ -- ... ..<`. Postfix operators: `++ -- ...`
(`OpDefaults:141-153`).

### 3.3 Hard-coding it in RustySwift

There are no custom operators, so fold while parsing with binding powers (Pratt). No
`SequenceExpr` is needed:

```rust
// (left_bp, right_bp); assoc none → error if the next op has equal precedence
fn infix_bp(op: &str) -> Option<(u8, u8, Assoc)> {
    Some(match op {
        "<<" | ">>"                       => (24, 25, None_),   // check non-assoc
        "*" | "/" | "%" | "&"             => (22, 23, Left),
        "+" | "-" | "|" | "^"             => (20, 21, Left),
        "..<" | "..."                     => (18, 19, None_),
        "as" | "as?" | "as!" | "is"       => (16, 17, None_),   // rhs = parse_type()
        "??"                              => (15, 14, Right),
        "<" | "<=" | ">" | ">=" | "==" | "!=" => (12, 13, None_),
        "&&"                              => (10, 11, Left),
        "||"                              => (8, 9, Left),
        "?"                               => (5, 4, Right),     // ternary: parse mid, expect ':'
        "=" | "+=" | "-=" | "*=" | "/=" | "%=" | "<<=" | ">>=" | "&=" | "|=" | "^=" => (3, 2, Right),
        _ => return None,
    })
}
```

Notes:
- We build `rustc_ast` nodes, which are already trees. Swift precedence takes effect at
  parse time; rustc never reparses, and its pretty-printer adds parentheses when
  printing. So **Swift and Rust precedence differences (for `&`, `|`, `^`, `<<` and
  ranges) cause no bugs** as long as we never emit source text.
- Assignment: Swift's `=` returns `()`. Rust `ExprKind::Assign` also has type `()`.
  Swift rejects `if x = y` at type check; RustySwift should reject it in the parser.
- `try` hoisting: implement the `try` prefix as "parse a whole binary expression at
  the current minimum precedence". Do not use Swift's per-element prefix plus hoisting.
- Non-associative groups: report an error when two operators of the same
  non-associative group are adjacent (`a < b < c`, `a ..< b ..< c`), matching
  `incomparableOperators`.
- Overflow: Swift traps on overflow always. Pass `-C overflow-checks=on` to rustc to
  match.

---

## 4. Node catalog (condensed, from `CodeGeneration/Sources/SyntaxSupport/*Nodes.swift`)

Legend:
- `?` optional child; `[X]` list of X; `A|B` choice
- tokens are shown as `'kw'` or `<kind>`; `unexpected*` slots are omitted
- Relevance for RustySwift v0: ✅ keep, 🟡 later or partial, ❌ drop

### 4.1 Declarations (`DeclNodes.swift`)

| Node | Children | v0 |
|---|---|---|
| SourceFile | `shebang?`, `[CodeBlockItem]`, EOF | ✅ |
| ImportDecl | attrs, mods, `'import'`, kind?, `[ImportPathComponent]` | ✅ (→ `use`) |
| FunctionDecl `:967` | attrs, mods, `'func'`, name (ident/operator), GenericParameterClause?, FunctionSignature, GenericWhereClause?, CodeBlock? | ✅ |
| FunctionSignature | FunctionParameterClause, FunctionEffectSpecifiers?{`async`?, ThrowsClause?}, yields?, ReturnClause? | ✅ |
| FunctionParameter `:1083` | attrs, mods, firstName, secondName?, `:`, type, `...`?, InitializerClause? (default) | ✅ (defaults 🟡) |
| VariableDecl `:2588` | attrs, mods, `let\|var\|inout\|...`, `[PatternBinding]` | ✅ |
| PatternBinding `:1792` | pattern, TypeAnnotation?, InitializerClause?, AccessorBlock? | ✅ (accessors 🟡) |
| AccessorBlock / AccessorDecl | `{ get/set/willSet/didSet/_read/_modify/init/... }` | 🟡 get only |
| StructDecl `:2288` | attrs, mods, name, GenericParameterClause?, InheritanceClause?, GenericWhereClause?, MemberBlock | ✅ |
| EnumDecl `:785` | same as struct | ✅ |
| EnumCaseDecl / EnumCaseElement `:742` | `'case'`, `[name, EnumCaseParameterClause?, rawValue?]` | ✅ |
| EnumCaseParameter | mods, firstName?, secondName?, `:`?, type, default? | ✅ (labels → struct variant fields) |
| ProtocolDecl `:2113` | name, PrimaryAssociatedTypeClause?, Inheritance?, Where?, MemberBlock | ✅ (→ trait) |
| AssociatedTypeDecl | name, Inheritance?, default type?, Where? | ✅ |
| ExtensionDecl `:857` | extendedType, Inheritance?, Where?, MemberBlock | ✅ (→ impl / ext trait) |
| InitializerDecl `:1420` | `'init'`, `?`/`!`?, GenericParams?, signature, Where?, body? | ✅ (failable 🟡) |
| DeinitializerDecl | `'deinit'`, effects?, body? | 🟡 (→ `Drop`) |
| TypeAliasDecl | name, GenericParams?, `= type`, Where? | ✅ |
| SubscriptDecl | params, `-> T`, accessors | 🟡 (→ `Index`/`IndexMut`) |
| ClassDecl, ActorDecl | like struct | ❌ |
| OperatorDecl, PrecedenceGroupDecl (+ attributes) | | ❌ |
| MacroDecl, MacroExpansionDecl, IfConfigDecl/Clause, PoundSourceLocation, EditorPlaceholderDecl, FileDefaultDecl | | ❌ |
| GenericParameterClause / GenericParameter | `<` [attrs, `each`/`let`?, name, `: Type`?] where? `>` | ✅ (`let N: Int` → const generic 🟡) |
| GenericWhereClause / GenericRequirement | `ConformanceRequirement{T : P}`, `SameTypeRequirement{T == U}`, LayoutRequirement | ✅ (conformance, same-type → assoc binding) |
| InheritanceClause / InheritedType | `: A, B, ~Copyable` | ✅ |
| DeclModifier | name (one of ~35 keywords), `(detail)`? | ✅ subset |
| MemberBlock / MemberBlockItem | `{ [decl ;?] }` | ✅ |

### 4.2 Statements (`StmtNodes.swift`)

| Node | Children | v0 |
|---|---|---|
| CodeBlock / CodeBlockItem (`CommonNodes`) | `{ [ (decl\|stmt\|expr) ;? ] }` | ✅ |
| ExpressionStmt | expr (holds if/switch/do expressions) | ✅ |
| GuardStmt `:349` | `'guard'`, `[ConditionElement]`, `'else'`, CodeBlock | ✅ |
| ConditionElement | `expr \| AvailabilityCondition \| MatchingPatternCondition{case pat [: T] = e} \| OptionalBindingCondition{let/var pat [: T] [= e]}`, `,`? | ✅ (no availability) |
| WhileStmt | `'while'`, conditions, body | ✅ |
| RepeatStmt | `'repeat'`, body, `'while'`, expr | ✅ |
| ForStmt `:266` | `'for'`, `try`?, `await`?, `unsafe`?, `case`?, pattern, TypeAnnotation?, `'in'`, sequence, WhereClause?, body | ✅ (no try/await/case in v0) |
| ReturnStmt / ThrowStmt / BreakStmt / ContinueStmt | keyword + expr? / label? | ✅ |
| LabeledStmt | label, `:`, stmt | ✅ |
| DoStmt | `'do'`, ThrowsClause?, body, `[CatchClause{catch [CatchItem{pattern?, where?}] body}]` | 🟡 |
| DeferStmt | `'defer'`, body | 🟡 (no Rust equivalent) |
| FallThroughStmt | | ❌ |
| DiscardStmt | `'discard' self` | 🟡 (`mem::forget`-like) |
| YieldStmt, ThenStmt | | ❌ |

### 4.3 Expressions (`ExprNodes.swift`)

| Node | Children | v0 / Rust target |
|---|---|---|
| IntegerLiteralExpr, FloatLiteralExpr, BooleanLiteralExpr, NilLiteralExpr | token | ✅ `Lit` / `None` |
| StringLiteralExpr | `#`?, quote, `[StringSegment \| ExpressionSegment{\ #? ( [LabeledExpr] )}]`, quote, `#`? | ✅ `format!` / str lit |
| DeclReferenceExpr | moduleSelector?, baseName (ident/self/Self/init/$n/operator), DeclNameArguments? (`f(x:y:)`) | ✅ `Path` |
| MemberAccessExpr | base?, `.`, DeclReferenceExpr (base nil means implicit member `.foo`) | ✅ `Field` / method; implicit 🟡 |
| GenericSpecializationExpr | expr, `<args>` | ✅ path generic args |
| FunctionCallExpr `:963` | callee, `(`?, `[LabeledExpr]`, `)`?, trailingClosure?, `[MultipleTrailingClosureElement]` | ✅ `Call` / `MethodCall` |
| LabeledExpr | label?, `:`?, expr, `,`? | ✅ |
| SubscriptCallExpr | callee, `[ args ]`, trailing closures | ✅ `Index` (single unlabeled arg) |
| TupleExpr | `( [LabeledExpr] )` (also parenthesized expressions) | ✅ `Tup`/`Paren` (labeled tuples 🟡) |
| ArrayExpr / DictionaryExpr | `[ [elem,] ]` / `[ k: v, ... ]` or `[:]` | ✅ `Vec::from([..])` / `HashMap::from([..])` |
| ClosureExpr `:526` | `{`, ClosureSignature?, statements, `}` | ✅ `Closure` |
| ClosureSignature `:597` | attrs, CaptureClause?, (ShorthandParams \| ParamClause)?, effects?, `-> T`?, `in` | ✅ |
| SequenceExpr `:1715` | `[expr]` (unfolded) | n/a (fold in parser) |
| InfixOperatorExpr | lhs, op, rhs (after folding) | ✅ `Binary`/`Assign`/`AssignOp` |
| BinaryOperatorExpr, AssignmentExpr, ArrowExpr, UnresolvedIs/As/TernaryExpr | operator placeholders inside a sequence | n/a |
| TernaryExpr | cond, `?`, then, `:`, else | ✅ `If` |
| PrefixOperatorExpr / PostfixOperatorExpr | op + expr | ✅ `Unary` (`-`, `!`, `~` → `Not`) |
| InOutExpr | `&` expr | ✅ `AddrOf(Mut)` |
| OptionalChainingExpr / ForceUnwrapExpr | expr `?` / expr `!` | ✅ try-block `?` / `.unwrap()` |
| TryExpr | `try` `?\|!`? expr | ✅ `?` / `.ok()` / `.unwrap()` |
| AwaitExpr | `await` expr | ✅ `.await` |
| ConsumeExpr / CopyExpr / BorrowExpr | `consume`/`copy`/`borrow` expr | ✅ move / `.clone()` / `&` |
| IsExpr / AsExpr | expr is T / expr as[?!] T | 🟡 `as` for numerics only |
| IfExpr `:1054` | `if`, conditions, body, `else`?, (IfExpr\|CodeBlock)? | ✅ |
| SwitchExpr `:2043` | `switch` subject `{ [SwitchCase] }` | ✅ `Match` |
| SwitchCase / SwitchCaseLabel / SwitchCaseItem / SwitchDefaultLabel | `@unknown`?, (`case [pattern where?,]` \| `default`) `:`, stmts | ✅ |
| DoExpr | `do` body catches (experimental) | ❌ |
| DiscardAssignmentExpr | `_` | ✅ `Underscore` (`_ = f()`) |
| SuperExpr | `super` | ❌ |
| TypeExpr | type in expression position | 🟡 |
| PatternExpr | pattern inside expression (binding in case pattern) | n/a (own pattern parser) |
| KeyPathExpr (+components), MacroExpansionExpr, RegexLiteralExpr, PackElement/PackExpansionExpr, PostfixIfConfigExpr, EditorPlaceholderExpr, UnsafeExpr, `_canImport*` | | ❌ |

### 4.4 Types (`TypeNodes.swift`)

| Node | Children | v0 / Rust target |
|---|---|---|
| IdentifierType | moduleSelector?, name (ident/Self/Any/_), `<args>`? | ✅ path type |
| MemberType | base `.` name `<args>`? | ✅ path / assoc type `T::Item` |
| ArrayType / DictionaryType | `[T]` / `[K: V]` | ✅ `Vec<T>` / `HashMap<K,V>` |
| InlineArrayType | `[N of T]` | 🟡 `[T; N]` |
| OptionalType | `T?` | ✅ `Option<T>` |
| ImplicitlyUnwrappedOptionalType | `T!` | ❌ |
| TupleType / TupleTypeElement | `(inout? name? name? : T, ...)` | ✅ tuple / `()` |
| FunctionType `:187` | `( [TupleTypeElement] )` effects? `-> R` | ✅ `impl Fn(..)->R` / `fn(..)` / `Box<dyn Fn>` |
| AttributedType `:42` | specifiers (`inout borrowing consuming sending ...`), attrs, lateSpecifiers, base | ✅ (specifiers → param mode) |
| SimpleTypeSpecifier `:741` | one of `inout __shared __owned isolated _const borrowing consuming sending` | ✅ inout/borrowing/consuming |
| SomeOrAnyType `:128` | `some`/`any` constraint | ✅ `impl P` / `dyn P` (boxed) |
| CompositionType | `A & B` | ✅ `impl A + B` / `dyn A + B` |
| SuppressedType `:441` | `~` T | ✅ (`~Copyable`: opt out of Copy derive; mostly a no-op) |
| MetatypeType | `T.Type` | ❌ |
| ClassRestrictionType, PackExpansionType, PackElementType, YieldType, Lifetime/Nonisolated specifiers | | ❌ |
| GenericArgumentClause / GenericArgument | `< (type\|expr), ... >` | ✅ |
| ThrowsClause (`CommonNodes:84`) | `throws\|rethrows` `( T )`? | ✅ |
| TypeEffectSpecifiers | `async`? ThrowsClause? | ✅ |

### 4.5 Patterns (`PatternNodes.swift`)

| Node | Children | v0 |
|---|---|---|
| IdentifierPattern | name | ✅ |
| WildcardPattern | `_` | ✅ |
| TuplePattern / TuplePatternElement | `( label? :? pattern, ... )` | ✅ |
| ValueBindingPattern `:215` | `let\|var\|inout\|borrowing\|...` pattern | ✅ (`var` → `mut` binding) |
| ExpressionPattern `:15` | expr (enum case patterns, literals, ranges, `~=` values) | replace with a real pattern grammar |
| IsTypePattern | `is` T | ❌ |
| TypeAnnotation (`:` T) | | ✅ |

---

## 5. RustySwift v0 grammar and semantic mapping

### 5.1 Lexical grammar

```
token        := ident | keyword | int_lit | float_lit | string_lit | char_lit
              | op | punct | dollar_ident
ident        := (XID_Start | "_") XID_Continue*  |  "`" ident_or_kw "`"
dollar_ident := "$" [0-9]+
int_lit      := "0x" [0-9a-fA-F_]+ | "0o" [0-7_]+ | "0b" [01_]+ | [0-9][0-9_]*
float_lit    := [0-9][0-9_]* "." [0-9][0-9_]* ([eE][+-]?[0-9_]+)?
              | [0-9][0-9_]* [eE][+-]?[0-9_]+
string_lit   := '"' (char | escape | "\(" expr ")")* '"'
              | '"""' NEWLINE lines '"""'               ; indentation stripped by closing """
              | "#"+ '"' ... '"' "#"+                    ; raw; interpolation "\#(" ... ")"
char_lit     := "'" (char | escape) "'"                  ; rustyswift extension
escape       := "\" ("0"|"n"|"r"|"t"|'"'|"'"|"\"|"u{" hex{1,8} "}")
op           := maximal run of [/=-+*%<>!&|^~?.] (a "." is allowed only at the start),
                checked against OPS
OPS          := + - * / % & | ^ ~ ! << >> == != < <= > >= && || ?? ..< ...
                = += -= *= /= %= &= |= ^= <<= >>= -> ? &
punct        := ( ) [ ] { } , ; : . @ #
trivia       := whitespace | newline | "//" ... | "/*" nested "*/"
```
Each token records `at_line_start`, `left_bound` and `right_bound` (§1.8). The
operator classes are `Binary`, `Prefix`, `Postfix`, plus the special cases `=`,
`?` (postfix or infix), `!` (postfix `ExclamationMark` or `PrefixOp`), `&`
(`PrefixAmp`) and `->`.

### 5.2 Syntactic grammar (EBNF; `[x]` optional, `{x}` repetition)

```
file          = { top_item [";"] | if_config<top_item> } EOF ;
top_item      = decl | stmt ;                         ; top-level statements: v0 only in main.swift

(* ---------- conditional compilation (each directive on its own line) ---------- *)
if_config<x>  = "#if" cfg NL { x } { "#elseif" cfg NL { x } } [ "#else" NL { x } ] "#endif" ;
                                                     ; every branch is parsed; only the active
                                                     ; one is kept (docs/design/decisions/if-config.md)
cfg           = cfg_and { "||" cfg_and } ;
cfg_and       = cfg_un { "&&" cfg_un } ;
cfg_un        = "!" NOWS cfg_un | "(" cfg ")" | "true" | "false" | ident
              | ident NOWS "(" cfg_arg ")" ;          ; os(Linux), compiler(>=6.0), canImport(A.B)

(* ---------- declarations ---------- *)
decl          = { attribute } { modifier } decl_body ;
attribute     = "@" ident [ "(" balanced ")" ] ;       ; @derive(Debug), @inline, ...
modifier      = "public" | "private" | "fileprivate" | "internal" | "package"
              | "static" | "mutating" | "borrowing" | "consuming" | "indirect" ;
decl_body     = import | func_decl | init_decl | var_decl | struct_decl | enum_decl
              | protocol_decl | extension_decl | typealias_decl ;

import        = "import" ident { "." ident } ;
func_decl     = "func" ident [generic_params] param_clause [effects] ["->" type]
                [where_clause] [block] ;
init_decl     = "init" ["?"] param_clause [effects] [where_clause] block ;
param_clause  = "(" [ param { "," param } [","] ] ")" ;
param         = [label] local_name ":" [param_mode] type [ "=" expr ] ;
label         = ident | "_" ;
local_name    = ident | "_" ;
param_mode    = "inout" | "borrowing" | "consuming" ;
effects       = ["async"] [ "throws" [ "(" type ")" ] ] ;

var_decl      = ("let" | "var") binding { "," binding } ;
binding       = pattern_irref [ ":" type ] [ "=" expr ] [ getter_block ] ;
getter_block  = "{" ( stmts | "get" block ) "}" ;     ; computed property (read-only, v0)

struct_decl   = "struct" ident [generic_params] [inheritance] [where_clause] member_block ;
enum_decl     = "enum" ident [generic_params] [inheritance] [where_clause]
                "{" { enum_case | decl } "}" ;
enum_case     = ["indirect"] "case" case_elem { "," case_elem } ;
case_elem     = ident [ "(" case_param { "," case_param } ")" ] [ "=" literal ] ;
case_param    = [ ident ":" ] type ;
protocol_decl = "protocol" ident [inheritance] [where_clause] "{" { proto_member } "}" ;
proto_member  = { modifier } ( func_sig | "associatedtype" ident [inheritance] ["=" type]
              | "init" param_clause [effects] ) ;
func_sig      = "func" ident [generic_params] param_clause [effects] ["->" type] [where_clause] [block] ;
extension_decl= "extension" type [inheritance] [where_clause] member_block ;
typealias_decl= "typealias" ident [generic_params] "=" type ;
member_block  = "{" { decl [";"] | if_config<decl> } "}" ;

generic_params= "<" gparam { "," gparam } [","] ">" ;
gparam        = ident [ ":" constraint ] ;
inheritance   = ":" constraint_elem { "," constraint_elem } ;
constraint    = constraint_elem { "&" constraint_elem } ;
constraint_elem = type_path | "~" type_path ;
where_clause  = "where" requirement { "," requirement } ;
requirement   = type ":" constraint | type "==" type ;

(* ---------- statements ---------- *)
block         = "{" stmts "}" ;
stmts         = { item [";"] | if_config<item> } ;    ; 2 items on one line need ";"
item          = decl | stmt | expr ;
stmt          = [ ident ":" ] loop_or_switch
              | if_stmt | guard_stmt
              | "return" [expr_same_line] | "throw" expr
              | "break" [ident_same_line] | "continue" [ident_same_line] ;
loop_or_switch= while_stmt | repeat_stmt | for_stmt | switch_expr ;
if_stmt       = if_expr ;
if_expr       = "if" cond_list block [ "else" ( if_expr | block ) ] ;
guard_stmt    = "guard" cond_list "else" block ;     ; block must diverge
while_stmt    = "while" cond_list block ;
repeat_stmt   = "repeat" block "while" expr ;
for_stmt      = "for" pattern_irref "in" expr_nc [ "where" expr_nc ] block ;
cond_list     = cond { "," cond } ;
cond          = ("let" | "var") pattern_irref [":" type] [ "=" expr_nc ]   ; shorthand: no "="
              | "case" pattern "=" expr_nc
              | expr_nc ;
switch_expr   = "switch" expr_nc "{" { case_clause | if_config<case_clause> } "}" ;
case_clause   = ( "case" case_item { "," case_item } | "default" ) ":" stmts ;
case_item     = pattern [ "where" expr ] ;

(* ---------- expressions ---------- *)
expr          = binary(0) ;                            ; Pratt with table §3.3
expr_nc       = expr with flag NO_TRAILING_CLOSURE ;   ; conditions, for-in sequence, switch subject
binary(p)     = prefixed { infix_op(bp>p) rhs } ;
rhs           = prefixed | type                        ; type after is/as
              | expr ":" binary(...)                   ; ternary middle then ':'
prefixed      = "try" ["?" | "!"] binary_rest
              | "await" prefixed
              | ("consume" | "copy" | "borrow") prefixed  ; contextual, operand on same line
              | unary ;
unary         = prefix_op unary | "&" unary | postfix ;
postfix       = primary { suffix | if_config<suffix> } ;   ; `x\n#if D\n.f()\n#endif`
suffix        = "." ( ident [generic_args] | int_lit )       ; may start a new line
              | NOLB "(" [ args ] ")" [ trailing_closure ]     ; NOLB: not at line start
              | NOLB "[" args "]"
              | trailing_closure                              ; only if !NO_TRAILING_CLOSURE,
                                                              ; "{" on the same line
              | POSTFIX_Q                                     ; optional chain
              | POSTFIX_BANG ;                                ; force unwrap
args          = arg { "," arg } [","] ;
arg           = [ ident ":" ] expr
              | "case" pattern ;                              ; a Rust macro's pattern argument (#427)
trailing_closure = closure { ident ":" closure } ;
primary       = int_lit | float_lit | string_lit | char_lit | "true" | "false" | "nil"
              | ident [generic_args] | "self" | "Self" | dollar_ident | "_"
              | "." ident                                    ; implicit member (§5.3)
              | "(" [ arg { "," arg } ] ")"                  ; paren / tuple
              | "[" [ expr { "," expr } [","] ] "]"          ; array
              | "[" ( ":" | expr ":" expr { "," expr ":" expr } [","] ) "]"  ; dict
              | closure | if_expr | switch_expr
              | pound ;
pound         = "#" NOWS ident { NOWS "." ident } ;          ; #427: a Rust macro called with
                                                             ; "(" args ")" (`#vec(1, 2)`,
                                                             ; `#std.vec(1)`), or Swift's own
                                                             ; `#line`, `#function`, … (one name);
                                                             ; `#available(…)` is an error
closure       = "{" [ closure_sig "in" ] stmts "}" ;
closure_sig   = [ "[" capture { "," capture } "]" ]
                ( ident { "," ident } | "(" [ cparam { "," cparam } ] ")" )
                [effects] [ "->" type ] ;
cparam        = ident [ ":" [param_mode] type ] ;
capture       = ident [ "=" expr ] | "move" ;           ; rustyswift: weak/unowned dropped

(* ---------- patterns ---------- *)
pattern_irref = "_" | ident | "(" pattern_irref { "," pattern_irref } ")" ;
pattern       = ("let" | "var") pattern
              | "_" | ident | literal_pat | range_pat
              | "(" pattern { "," pattern } ")"
              | [ type_path ] "." ident [ "(" [ident ":"] pattern { "," [ident ":"] pattern } ")" ] ;
literal_pat   = ["-"] int_lit | ["-"] float_lit | string_lit | char_lit | "true" | "false" | "nil" ;
range_pat     = literal_pat ("..<" | "...") literal_pat ;

(* ---------- types ---------- *)
type          = [param_mode] type_core ;               ; mode only in parameter position
type_core     = fn_type | non_fn_type ;
fn_type       = "(" [ type { "," type } ] ")" [effects] "->" type ;
non_fn_type   = simple_type { "?" } ;
simple_type   = type_path
              | "[" type "]" | "[" type ":" type "]" | "[" int_lit "of" type "]"
              | "(" [ type { "," type } ] ")"
              | ("some" | "any") constraint ;
type_path     = ident [generic_args] { "." ident [generic_args] } | "Self" ;
generic_args  = "<" type { "," type } [","] ">" ;      ; split >> / >= tokens
```

Disambiguation rules to implement (all taken from Swift):
1. **`<` in an expression**: speculatively parse `generic_args`. Accept them only if the
   following token is in the set from `Types:1337-1361`.
2. **`(` and `[` suffixes** require `!at_line_start` (`Expr:918`, `Expr:958`).
3. **Contextual keywords** (`consume`, `copy`, `borrow`, `some`, `any`, `async`) are
   keywords only if the next token starts an operand on the same line
   (`Stmt:1015-1131`).
4. **Closure signature**: when `{` is followed by `[`, `(`, an identifier or `_`,
   try to scan a signature up to `in` (`Expr:2880-2962`).
5. **`if let x` shorthand**: a binding without `=` means `= x` (`Stmt:315-329`).
6. **`expr_nc`**: no trailing closure (simplified from `Expr:2421-2498`).
7. **Declaration first**: decide declaration, then statement, then expression, using
   leading keywords after skipping attributes and modifiers (`Top:180-225`).

### 5.3 Where Swift semantics clash with Rust, and suggested mappings

Several clashes need information the parser does not have. For those, give the RustySwift
front end a **crate-wide declaration index**: a pre-pass over all files that records
function and method signatures by mangled name, struct fields, computed properties and
enum cases. This is much less than type inference. It is a symbol table keyed by
names that are visible in the syntax.

| Swift feature | Clash | Suggested RustySwift mapping |
|---|---|---|
| **Argument labels** `f(from: a, to: b)` | Rust has no labels | **Mangle labels into the item name.** `func move(from a: X, to b: Y)` → `fn move__from_to(a: X, b: Y)`. `_` labels mangle as `_`: `f(_:to:)` → `f___to`; if every label is `_`, keep the base name. The call site knows its labels, so this is purely syntactic and needs no type information. Method calls `x.move(from:to:)` → `x.move__from_to(..)`, which also works for trait methods. |
| **Overloading by label** | Rust has none | Works automatically through the mangling above. |
| **Overloading by type or arity** (all `_`) | Rust has none | Reject in v0 ("use a trait"). Arity can optionally be mangled as `f__2`. |
| **Default arguments** | Rust has none | Callee side: for each combination of omitted defaulted parameters (Swift allows omitting any of them; cap it, e.g. ≤ 3 defaulted parameters), generate a wrapper item whose mangled name drops those labels and which forwards the default expression. Because of mangling, the call site picks the right wrapper. Alternative: allow defaults only on trailing parameters. |
| **Struct init `Point(x: 1, y: 2)`** | Rust uses `Point { x: 1, y: 2 }` | Generate a memberwise `fn init__x_y(x, y) -> Self` per struct, and an `init` per `init` declaration. Lower `T(args)` to `T::init__labels(args)` when `T` is a known type (from the index) or a capitalized path. Initializer bodies: Swift assigns fields one by one (`self.x = ...`). Lower each `self.f = e` to `let __f = e;` and finish with `Self { f: __f, .. }`. v0 rule: every stored field must be assigned before any other use of `self`. |
| **Numeric conversions** `Double(x)` | Rust uses `x as f64` | Hard-code the primitive type names: a single unlabeled argument → `ExprKind::Cast`. |
| **Classes and ARC** | Rust has no implicit refcounting | **Drop `class` in v0.** Later options: reject, or `final class` → `Rc<RefCell<T>>` newtype with explicit `.borrow()`; no inheritance. |
| **Implicit copies of value types** | Rust moves | Use Rust semantics: types are move-only by default. A type conforming to `Copyable` (or `@derive(Clone, Copy)`) gets `#[derive(Clone, Copy)]`. `~Copyable` is accepted and does nothing. Swift 5.9 ownership expressions map directly: `consume x` → `x` (a move); `copy x` → `x.clone()`; `borrow x` → `&x`. |
| **Parameter conventions** | Swift params are implicitly borrowed; Rust params are owned | Default: an owned parameter `T` (Rust). `borrowing T` → `&T`, `consuming T` → `T`, `inout T` → `&mut T`. Swift already requires `&x` at the call site for `inout`; lower it to `&mut x` (`InOutExpr` → `AddrOf(Mut)`). For `borrowing` parameters the call site has no marker: use the declaration index to insert `&` (callee resolved by mangled name; for methods, require every method with that mangled name in the crate to agree on the convention at that position, otherwise ask for an explicit `borrow x`). |
| **Method receivers** | | Plain `func` → `&self`; `mutating func` → `&mut self`; `consuming func` → `self`; `borrowing func` → `&self`; `static func` → no receiver. |
| **`let`/`var`** | | `let` → `let`, `var` → `let mut`. A `var` stored field is a plain field; a `let` stored field is also a plain field (rustc has no per-field immutability; RustySwift can check it). |
| **Computed properties** `var area: Double { w*h }` | Rust uses methods; `s.area` is syntactically a field access | Lower to `fn area(&self) -> f64`. At the use site, `s.area` without `()` becomes a method call if the index says `area` is a computed property and no struct has a stored field of that name; if both exist, report an error. |
| **Optionals** | | `T?` → `Option<T>`; `nil` → `None`; `x!` → `.unwrap()`; `a ?? b` → `a.unwrap_or_else(\|\| b)`; `if let x = e` → `if let Some(x) = e`; `if let x` → `if let Some(x) = &x` (recommended: the shorthand borrows rather than moves the shadowed variable); `guard let x = e else {..}` → `let Some(x) = e else {..};` (Rust let-else; rustc enforces divergence); `guard cond else {..}` → `let true = cond else {..};`. Mixed condition lists → let-chains `if let Some(a) = x && cond { }` (Rust 2024 / 1.88+). Optional chaining → `try { }` blocks (§2.7). |
| **Implicit member expressions** `.red`, `case .some(x)` | Rust needs `Enum::Variant`; Swift infers the type | v0: allow `.case` only when the expected enum is known syntactically: the switch subject's declared type, a parameter or `let` type annotation, a function return type, or a built-in (`.some`/`.none` → `Some`/`None`, `.success`/`.failure` → `Ok`/`Err`). The declaration index knows every crate enum's cases; if a case name is unique across crate enums plus Option/Result, resolve it. Otherwise require `Enum.case`. **Never** fall back to a bare identifier pattern: in Rust it would silently become a catch-all binding. |
| **`switch` and `break`** | In Swift, `break` inside a `case` leaves the switch; in Rust it leaves the enclosing loop | Lower `switch` to `'sw: { match subject { ... } }` and rewrite unlabeled `break` directly inside case bodies to `break 'sw`. An empty case body needs `break` in Swift and becomes `{}` in Rust. `case a, b:` → `A \| B`; `where g` → match guard `if g` (Swift allows a `where` per item, Rust one per arm: split into several arms). `default` → `_`. Reject `fallthrough`. |
| **`repeat {} while c` and `continue`** | `continue` in Swift jumps to the condition | `'l: loop { 'b: { body } if !(c) { break 'l } }`, rewriting `continue` in the body to `break 'b`. |
| **`for x in xs where c`** | Swift iterates copies; Rust's `for` consumes | Keep Rust semantics (`IntoIterator`): `for x in xs` moves `xs`; users write `for x in xs.iter()` or `for x in borrow xs` (→ `&xs`). `where c` → `if !(c) { continue }` at the start of the body. |
| **`defer`** | No Rust equivalent | v0: reject. v1: a guard object with a `FnOnce` (conflicts with borrowck when the deferred code touches locals), or duplicate the code at each exit. |
| **Protocols** | | `protocol` → `trait`; `associatedtype` → `type`; `Self` → `Self`; protocol `init` → `fn init__..() -> Self`; protocol extensions with default methods → default methods inside the trait (only when the extension is in the same crate as the protocol). `mutating` requirements → `&mut self`. |
| **Existentials** `any P`, bare `P` as a type | Rust needs `dyn P` behind a pointer | `any P` → `Box<dyn P>` in owned positions and `&dyn P` under `borrowing`; `some P` in a parameter → `impl P` (or a generic), and in a return → `impl P`. Reject bare `P` as a type. |
| **Generics** `<T: P> where T.A == Int` | | `<T: P>`; `T.A` → `T::A` (or `<T as P>::A`); `T.A == X` → `T: P<A = X>`. Composition `P & Q` → `P + Q`. |
| **Extensions on foreign types** `extension Int { func double() }` | Orphan rule: no inherent impl on a foreign type | Generate a private extension trait `trait __Ext_Int_<hash> { fn double(&self) -> isize; } impl __Ext_Int_<hash> for isize {..}` and add `use` of it to every module of the crate. `extension Foreign: ForeignProto` is an orphan violation: report it (suggest a newtype). Extensions on local types → plain `impl`; `extension T: P` → `impl P for T`. |
| **Enums with associated values** | | Unlabeled payload → tuple variant `A(i64, String)`. Labeled payload `case a(x: Int)` → struct variant `A { x: i64 }`. Pattern `.a(x: let v)` → `A { x: v }`. Raw values `enum E: Int { case a = 1 }` → `#[repr(isize)]` with discriminants, plus a generated `rawValue`/`init?(rawValue:)`. `indirect case` → `Box` the payload. Case names: lowerCamel in Swift, UpperCamel in Rust; keep the Swift name with `#[allow(non_camel_case_types)]`, or capitalize deterministically. |
| **Errors** `throws`, `throws(E)` | Rust uses `Result` | `throws(E) -> R` → `-> Result<R, E>`; untyped `throws` → `Result<R, Box<dyn Error>>` (or a crate-wide `AnyError`). `throw e` → `return Err(e.into())`; `return v` in a throwing function → `return Ok(v)`, and the tail expression is wrapped in `Ok`. `try f()` → `f()?`; `try?` → `.ok()`; `try!` → `.unwrap()`. Swift's `try` covers a whole expression and Rust's `?` is per call: apply `?` to each call inside the `try` operand that the index marks as throwing; if the outermost call's callee is unknown (an external Rust function), apply `?` to the outermost call. `do { } catch E.x { } catch { }` → `match (try { ... }) { Ok(v) => v, Err(E::X) => .., Err(error) => .. }` (try-blocks feature). |
| **async/await** | | `async func` → `async fn`; `await e` → `e.await` (postfix). No executor in v0. |
| **Strings** | Swift `String` is a value type; literals are polymorphic | `"lit"` → `&'static str` when no interpolation; interpolated → `format!` → `String`. Swift `String` type → Rust `String`. `Character` → `char` (Swift characters are grapheme clusters; this is a documented deviation). |
| **Collections** | | `[T]` → `Vec<T>`; `[1,2]` → `Vec::from([1,2])`; `[]` → `Vec::new()`; `[K: V]` → `HashMap<K,V>`; `[k: v]` → `HashMap::from([(k, v)])`; `[:]` → `HashMap::new()`; `xs[i]` → `xs[i]`. |
| **Primitive types** | | `Int` → `isize` (Swift Int is pointer-sized; `i64` is also defensible); `Int8/16/32/64` → `i8..i64`; `UInt*` → `u*`; `Double` → `f64`; `Float` → `f32`; `Bool` → `bool`; `Void`/`()` → `()`; `Never` → `!`. |
| **Ranges** | | `a..<b` → `a..b`; `a...b` → `a..=b`; `..<b` → `..b`; `a...` → `a..`. |
| **Ternary, `if`/`switch` expressions** | | `ExprKind::If` / `ExprKind::Match`. Swift requires each branch of an `if`/`switch` expression to be a single expression; Rust allows blocks. |
| **Access control** | | `public` → `pub`; `internal` → `pub(crate)`; `fileprivate`/`private` → private (module = file). |
| **Wrapping operators** `&+` etc. | | `.wrapping_add()` etc. |
| **Tuples with labels** `(x: 1, y: 2)` | Rust tuples are unlabeled | v0: drop the labels (positional). Later: generate anonymous structs. |
| **`self` in closures, `[weak self]`** | | No ARC, so reject `weak`/`unowned`. Closures capture by Rust rules. |

### 5.4 Implementation checklist (ordered)

1. Lexer, with the boundness and `at_line_start` flags and the string-interpolation
   state machine. Test against the cases in §1.8.
2. Pratt expression parser with the precedence table in §3.3 and the postfix-suffix
   loop in §2.3, including `NOLB` for `(` and `[`.
3. Statements and conditions (`if`/`guard`/`while`/`for`/`switch`) using the
   `expr_nc` flavor.
4. Declarations and the type parser, including `<` splitting.
5. Pattern parser that produces Rust patterns directly.
6. Declaration-index pre-pass: mangled function names, struct fields, computed
   properties, enum cases, `throws` and parameter modes.
7. Lowering to `rustc_ast`: items first, then expressions. Use `ExprKind::Err` for
   recovery.
