# `rustyswift lsp`: a language server in the CLI (design)

Status: implemented in four pull requests (section 8): PR 1 (JSON-RPC, lifecycle, document
symbols, the session runner), PR 2 (diagnostics, `lsp/check.rs`), PR 3 (definition and hover:
`--ide-facts` in rustyswiftc, `lsp/nav.rs`) and PR 4 (the VS Code extension in `editors/vscode` and
the book page "Editor setup"). A second round added completion, signature help, references,
rename, workspace symbols, formatting and semantic tokens (section 11).

The review settled the open questions (section 10): `rustyswift-syntax` is the CLI's one dependency;
`ide.rs` joins the rustc-API allow-list, with `--ide-facts` under 20% of a check's time; the VS
Code extension commits `package.json` and `package-lock.json` only. A check that is killed or
superseded must leave no temporary files or metadata behind (section 2).

## Goal and v1 scope

`rustyswift lsp` speaks the Language Server Protocol over stdin/stdout, so any LSP editor can use
it. VS Code gets a small extension in `editors/vscode`. Version 1 provides:

1. **Diagnostics** when a file is opened or saved. They come from the real compiler in
   check-only mode, so they are exactly the errors and warnings of `rustyswift build`, worded in Swift
   terms.
2. **Document symbols** (outline, breadcrumbs, "go to symbol in file"), from the parser.
3. **Go to definition** and **hover with types**.
4. **VS Code**: a language definition, a TextMate grammar, and a client that starts
   `rustyswift lsp`.

Not in v1: completion, rename, find references, formatting, semantic tokens, workspace symbols,
diagnostics as you type, and code actions. The second round (section 11) added all of these but
diagnostics as you type and code actions.

## 1. Where the server lives

The server is in the `rustyswift` CLI crate (`crates/rustyswift/src/lsp/`), not in `rustyswiftc`, for three
reasons:
- `rustyswift` builds with stable Rust and has no dependencies. It already finds `rustyswiftc`, the
  runtime and the toolchain (`locate`), and it already plans package builds (`package::plan`).
- A long-lived process must not link `librustc_driver`. rustc sessions are not designed to be
  reused, and a compiler ICE must not kill the editor's server.
- The server runs `rustyswiftc` once per check, as a child process. A crash, a stack overflow or a
  hang in the compiler costs one check, not the session.

The CLI gains one dependency: `rustyswift-syntax`, the workspace's parser crate. It has no
dependencies and no rustc use, and it builds on stable. With it, the server parses files in
process for symbols and for a syntactic fallback (section 5). No crates.io dependency is added.

## 2. Diagnostics: check without producing a binary

**Command.** For each check the server runs:

    rustyswiftc <module files> --emit=metadata --error-format=json --out-dir <cache>/lsp/<hash> \
            [--crate-type lib] [--extern …] [-L dependency=…] [--ide-facts <file>]

- `--emit=metadata` is what `cargo check` uses. rustc runs the whole analysis (name resolution,
  type checking, borrow checking, lints) and writes only an `.rmeta`. It does no codegen and no
  linking.
- `--error-format=json` is already supported by `diagnostics::emitter`: the JSON emitter is
  wrapped by `SwiftEmitter`, so the JSON messages carry the same Swift wording, the same hidden
  std notes and the same rewritten suggestions as the terminal output. I checked this by hand: a
  `return "x"` in a `-> Int` function gives `"label":"expected `Int`, found `String`"`, with spans
  in the `.swift` file.
- No rustyswiftc change is needed for diagnostics.

**Measured** with the current debug `rustyswiftc` (its `librustc_driver` is the release build from
the toolchain), wall time per run:

| file | lines | `--emit=metadata` | `--emit=link` (today's build) |
|---|---:|---:|---:|
| `tests/run/01_hello.swift` | 5 | 37 ms | 112 ms |
| error case (one type mismatch) | 3 | 44 ms | – |
| `tests/run/globals.swift` | 135 | 80 ms | 295 ms |
| `tests/conformance/121_tiny_interpreter.swift` | 258 | 87 ms | 196 ms |
| `tests/robustness/corpus/many_functions_2000.swift` | 2001 | 204 ms | 303 ms |

- Check-only costs about 40 to 200 ms per save for modules of this size, which is fast enough to
  run on every save without batching.
- `-C incremental` saved little (225 → 190 ms on the 2000-line file). The lowering rebuilds the
  whole AST each time, so the incremental cache mostly misses. v1 does not use it.

**Which files form the module.** A check covers the module that contains the saved file, and it
uses the same rules as `rustyswift build`:
- In a package (a `rustyswift.toml` in an ancestor directory), the module is `src/`, or the test
  module for a file under `tests/`. The server uses `package::plan` for the flags. Dependencies
  must already be built: if a dependency's `lib<X>.rlib` and interface are missing or stale, the
  server builds them once with the normal build steps (with codegen, because clients need the
  rlib), and reports each with a `window/logMessage` ("Compiling Geo (…)"). A dependency that
  does not build gives one diagnostic at the top of the saved file.
- Outside a package, the module is the single file. A directory of loose files is not treated as
  a module. That would guess wrongly for folders of scripts, such as `tests/run`.

**Scheduling.**
- One check runs at a time per module.
- A save while a check is running kills the running child (`Child::kill`) and starts a new
  check. Only the latest result is published.
- Checks run on a worker thread, so the reader thread keeps answering symbol and hover requests.
- Each check writes into its own fresh directory under the cache (`.rmeta`, facts file). The
  directory is removed when the check ends, whether it finished, failed, timed out or was killed,
  so a superseded check leaves nothing behind. On start, the server also removes directories left
  by a server that was itself killed.

**Mapping to LSP.**
- Each JSON diagnostic becomes one LSP `Diagnostic`:
  - `level` gives the severity (`error`, `warning`, `note`/`help` → information).
  - `code.code` gives the code.
  - the primary span gives the range.
  - the secondary spans and the children become `relatedInformation`.
  - `message` is used as is.
- The `explanation` field is dropped.
- Ranges come from `byte_start`/`byte_end`, converted to the negotiated position encoding
  against the saved file's text. The JSON's `column_start` is in characters, so it is not used.
- Diagnostics are published for every file of the module, with an empty list for files that
  became clean.
- Spans in another file (a library's source) go to that file's URI.
- An ICE, a timeout (60 s, generous for loaded CI machines) or a non-JSON exit yields one
  diagnostic at the start of the saved file ("the compiler failed: …", with the compiler's
  non-JSON output) instead of silence.
- A test program in a package's `tests/` is its own module, checked with the package's flags
  and, for a library package, the library itself (built first), as `rustyswift test` does. A file
  outside `src/` and `tests/` is checked alone.

**Unsaved edits.** Diagnostics reflect the files on disk. The server works on saved files only,
so a dirty buffer keeps its last published diagnostics.

**Parse errors as you type.** Not in v1: mixing parser-only diagnostics of the buffer with the
compiler's diagnostics of the saved file would show two disagreeing lists. Left for the
unsaved-buffer checks of section 9.

## 3. JSON-RPC with std only

The server includes a small JSON module, `crates/rustyswift/src/lsp/json.rs`, of about 300 lines:
- `enum Json { Null, Bool, Num(f64), Str(String), Arr(Vec<Json>), Obj(Vec<(String, Json)>) }`
- a recursive-descent parser with a depth limit, which handles `\uXXXX` escapes and surrogate
  pairs;
- a writer that escapes control characters;
- accessors (`get("a")`, `as_str()`, `as_i64()`).

`Obj` is an ordered `Vec`, which keeps output deterministic for tests.

It is not vendored from a crate. A vendored dependency would be about as much code, plus a
license to track, and the LSP subset needs no serde. It has unit tests, including round trips and
malformed input.

**Transport** (`lsp/rpc.rs`):
- Read `Content-Length:` headers up to the blank line, then exactly that many bytes.
- Write the same framing to a locked `stdout`.
- Log to stderr only, and only when `RUSTYSWIFT_LSP_LOG=1`.

**Messages handled:**

| kind | messages |
|---|---|
| lifecycle | `initialize`, `initialized`, `shutdown`, `exit` (exit status 0 after `shutdown`, 1 otherwise) |
| documents | `textDocument/didOpen`, `didChange` (full sync), `didSave`, `didClose` |
| requests | `textDocument/documentSymbol`, `textDocument/definition`, `textDocument/hover` |
| notifications sent | `textDocument/publishDiagnostics`, `window/logMessage`, `$/progress` |
| other | `$/cancelRequest` is accepted and ignored (requests answer immediately); an unknown request gets `-32601 MethodNotFound`; an unknown notification is ignored |

**Position encoding.** The server offers `utf-8` when the client lists it in
`general.positionEncodings`, and uses `utf-16` otherwise. One `LineIndex` per document converts
byte offsets, which every span uses, to either encoding.

**Threads.** There are two threads:
- the main thread reads messages and answers requests from in-memory state;
- a check worker runs `rustyswiftc`.

Both write through one `Mutex<Stdout>`. No async runtime is used.

## 4. Document symbols (parser only)

`rustyswift_syntax::parse` runs on the buffer's current text, saved or not. Its items become a
`DocumentSymbol` tree:

| RustySwift item | LSP symbol kind | children |
|---|---|---|
| struct, enum, class, actor | Struct, Enum, Class | members |
| protocol | Interface | requirements |
| extension | Namespace, named `extension T` | members |
| func, init, subscript, operator | Function / Method / Constructor / Operator | – |
| var / let (top level, stored, static) | Variable / Field / Constant | – |
| enum case | EnumMember | – |
| typealias, associatedtype | TypeParameter | – |

- `range` is the item's span. `selectionRange` is its name's span.
- `detail` is the signature, with labels and types written as in the source, for example
  `(by: Int) -> Point`.
- The parser recovers from errors, so a half-typed file still gets an outline.

## 5. Go to definition and hover

There are two sources of answers, and the server uses the better one available.

### 5a. Compiler facts (precise; computed with the saved check)

The rustyswiftc flag `--ide-facts <file>` makes the check-only run also write a facts file. It is
written in `after_analysis`, from rustc's own results, by `crates/rustyswiftc/src/ide.rs`, one HIR
visitor (`nested_filter::OnlyBodies` over `hir_visit_all_item_likes_in_crate`, with each body's
`TypeckResults`):
- **References.** For every path (expressions and types), method call and field access:
  - the resolution (`qpath_res` or the path's `res`, `type_dependent_def_id`, the field's
    `DefId` from `field_index`) gives the definition: a local's binding pattern, or
    `def_ident_span`;
  - the lowering gives generated nodes the span of the Swift construct, so both spans already
    point into `.swift` files;
  - a use is kept only when its span is exactly an identifier in the source, which drops the
    generated glue that shares a larger span; the first (outermost) definition per use wins;
  - a stored property's field carries its whole declaration's span (`var x: Int`), so the
    definition is narrowed to the name (in `ide.rs` for local definitions, in the server for a
    library's, whose source rustc does not load);
  - definitions in a RustySwift library point into the library's source (rustc's metadata keeps those
    spans); definitions in Rust crates (`std`, `core`, `alloc`, `rustyswift_rt`, …) are skipped
    without decoding their spans.
- **Types.** For every binding pattern and every identifier-spanned path or field expression:
  - the type is printed with `with_no_trimmed_paths!(with_no_visible_paths!(…))` and passed
    through `diagnostics::text::rewrite_whole_type`, the Rust-to-Swift spelling the diagnostics
    use (`alloc::vec::Vec<i64>` → `[Int]`, a library type → `Geo.Pt`). Without
    `with_no_visible_paths!`, the first type printed computes the visible-path map over every
    crate, a fixed 5 ms;
  - `inout`/`borrowing` and an `indirect` payload's `Box<…>` are dropped (the binding holds the
    plain value), and types that are the lowering's own (`Global<…>`, `RefCell<…>`, `__…`) or
    that the rewrite does not handle are left out rather than shown in Rust.
- **Declarations** are not in the facts. Hover shows a declaration as written, which the server
  takes from the parser at the definition's location (the outline's `decl`: `func moved(by d:
  Int) -> Point`, `var x: Int`, `case circle(r: Double)`), so it is exact for library sources too.
  The index is not needed for this.

The file is JSON lines, one fact per line, offsets in bytes into the named (canonical) file:

    {"use":["/abs/main.swift",lo,hi],"def":["/abs/geo.swift",lo,hi]}
    {"type":["/abs/main.swift",lo,hi],"ty":"[Int]"}

**Errors.** rustc calls `after_analysis` only when analysis found no errors, so a module with
errors has no facts, and the server uses the fallback (5b) until a check succeeds. Such a check
keeps the facts of the last successful one: definition and hover ignore them (the text differs),
but completion maps them through the edit (section 11). Running the
facts earlier (forcing `typeck` from `after_expansion`) would change the order of diagnostics.

**Cost** (release `rustyswiftc`, medians of 15 interleaved runs, CPU time of the compiler process;
wall time in parentheses):

| file | lines | check | with facts | overhead | facts |
|---|---:|---:|---:|---:|---:|
| `tests/run/01_hello.swift` | 5 | 25 ms (36) | 24 ms (37) | ±0% | 6 |
| `tests/run/globals.swift` | 135 | 82 ms (72) | 81 ms (73) | ±0% | 230 |
| `tests/conformance/121_tiny_interpreter.swift` | 258 | 81 ms (83) | 83 ms (84) | +2.4% | 538 |
| `tests/conformance/122_json_codec.swift` | 212 | 73 ms (73) | 77 ms (74) | +5.8% | 457 |
| `tests/robustness/corpus/many_functions_2000.swift` | 2001 | 156 ms (158) | 161 ms (161) | +3.3% | 6001 |

Well under the 20% limit. The first version cost +15% to +43%: the visible-path map, a
`canonicalize` system call per fact, and decoding the spans of `std` definitions. Each was fixed
as described above.

**Validity.** Facts belong to the checked text of each file. The server uses them while a
document's text equals the text that was checked, and ignores them from the first edit until the
next check.

### 5b. Syntactic fallback (always available; unsaved buffers)

Used when there are no facts: a dirty buffer, a failed check, or a span with no fact.
- **Definition.** Resolve the identifier at the cursor by scope over the parsed file:
  1. locals and parameters of the enclosing bodies, innermost first, before the use;
  2. members of the enclosing type and its extensions (implicit `self`);
  3. top-level declarations of the module's files (open buffers, else the files on disk);
  4. for `x.name`, every member named `name` in the module, as a list of locations (LSP allows
     several, and the editor shows a picker).

  Imported libraries are not searched by the fallback; their definitions come from facts.
- **Hover.** The declaration's signature text, from the parser's span of its header, plus the
  annotated type if there is one. Where nothing is annotated, the hover shows no type rather than
  guessing.

**Why not `tyenv`.** `lower/tyenv.rs` is the best-effort type view that the lowering uses. It
needs an `Lcx`, which holds a rustc `Session`, so it cannot run in the CLI process. Moving it out
would mean separating the type environment from the lowering. That is a large refactor, and it
would still give partial answers where rustc's typeck gives exact ones in the same check run.

## 6. VS Code extension (`editors/vscode`)

- `package.json`:
  - a language `rustyswift` (extension `.swift`, aliases `rustyswift`, `RustySwift`);
  - the grammar;
  - `language-configuration.json`: comments `//` and `/* */`, brackets, auto-closing pairs,
    indentation rules for `{`/`}`;
  - one setting, `rustyswift.path`, the path to the `rustyswift` binary (default: `rustyswift` on `PATH`).
- `extension.js`, about 30 lines, uses `vscode-languageclient` (the extension's only npm
  dependency; nothing in the Rust build depends on it) to start `rustyswift lsp` over stdio.
- `syntaxes/rustyswift.tmLanguage.json` (scope `source.rustyswift`) covers:
  - keywords and contextual keywords, taken from `rustyswift-syntax`'s keyword table;
  - string literals with `\(…)` interpolation (nested scopes), multi-line `"""` strings and raw
    `#"…"#` strings;
  - comments, including nested `/* */`;
  - numbers (`0x`, `0b`, `0o`, `_` separators, floats);
  - attributes (`@main`, `@escaping`, `@rust(…)`);
  - type names (capitalized identifiers);
  - function names at declarations;
  - `#if`-like directives are not in the language and are not highlighted.
- The extension is not published in v1. A README explains `npm install` and
  `code --install-extension`, or running from source with F5.

Contextual keywords are identifiers elsewhere, so the grammar highlights them only where they act
as keywords: a modifier (`final`, `mutating`, …) before another word, an accessor (`get`, `set`,
…) before `{` or `(`, `copy`/`consume`/`borrow` before an operand, `actor` and `associatedtype`
before a name. `escaping`, `unknown` and `Sendable` only follow `@` and are attributes. Raw
strings are highlighted without interpolation (a TextMate pattern cannot refer to the opening
`#`s inside the string).

The grammar is checked in the gate, by `editors/vscode/test.sh`, which never runs npm:
- every JSON file parses, `package.json` points at files that exist, and `package-lock.json`
  matches its dependencies;
- the `reserved-*` rules list exactly the lexer's keywords, and the `contextual-*` rules list
  exactly the words the parser matches by text (`at_contextual`, `is_contextual`,
  `CONTEXTUAL_MODIFIERS`, …) minus the attribute-only ones, so a new keyword cannot be forgotten;
- after `npm install` (the dev dependencies `vscode-textmate` and `vscode-oniguruma`), it
  tokenizes `test/sample.swift` and checks the scopes listed in `test/tokenize.js`. Without
  them that step is skipped, and the script says so.

## 7. Tests: scripted LSP sessions

The sessions live in `tests/lsp/<name>/`:
- `session.lsp` is the script;
- the `.swift` files (or a package) it opens.

The runner, `tests/lsp/run.sh`, builds the workspace, starts `target/debug/rustyswift lsp` with
`RUSTYSWIFTC=target/debug/rustyswiftc`, and plays the script over the child's stdin and stdout. The
script format:

    # comments
    -> {"method":"initialize","params":{"rootUri":"$ROOT","capabilities":{}}}
    <- {"id":1,"result":{"capabilities":{"documentSymbolProvider":true}}}
    -> {"method":"textDocument/didSave","params":{"textDocument":{"uri":"$ROOT/main.swift"}}}
    <- {"method":"textDocument/publishDiagnostics","params":{"diagnostics":[{"message":"cannot find 'x' in scope"}]}}

- `->` lines are sent. The runner adds `jsonrpc`, numbers the requests with `id`, and adds the
  framing.
- `<-` lines are expected messages, matched as a subset: every given field must be present and
  equal, extra fields are ignored, and arrays match element by element, prefix only.
- Messages arrive in order, except that notifications may come between responses. Each `<-`
  waits up to 30 s for its match.
- `$ROOT` expands to the test directory as a `file://` URI. `$TEXT(file)` expands to a file's
  contents, for `didOpen`.
- The matcher and framing are in a Rust test binary (`crates/rustyswift/tests/lsp_sessions.rs`), so
  they reuse `lsp/json.rs` and run on every platform. The shell script only builds and calls it.

Planned sessions:
- lifecycle (initialize, shutdown, exit status);
- framing edge cases (a split header, two messages in one read, a non-ASCII body length);
- diagnostics for:
  - a type error
  - a parse error
  - a warning
  - a two-file module, where an error in the other file is published to its URI
  - a package with a library dependency
  - a fix that clears the diagnostics
- an outline of a file with every item kind;
- go to definition:
  - of a local, a member through an inferred type, and a library function
  - the fallback on a dirty buffer
- hover:
  - a type on an inferred `let`, a signature on a call, and nothing on a keyword
- UTF-16 positions after `é` and an emoji;
- a compiler crash, simulated with a `RUSTYSWIFTC` script that aborts, which gives one diagnostic;
- `$/cancelRequest` and an unknown method.

`tests/lsp/run.sh` and `editors/vscode/test.sh` join the gate. The JSON module and the position
conversion get unit tests in `cargo test -p rustyswift`.

## 8. Implementation plan (separate PRs)

1. `lsp/json.rs`, `lsp/rpc.rs`, lifecycle, document store, document symbols, the session runner,
   and the first sessions. Add `rustyswift lsp --help` to `help.rs`.
2. Diagnostics: running the check, scheduling, the JSON-to-LSP mapping, package and dependency
   handling, and the sessions for them.
3. `--ide-facts` in rustyswiftc (`ide.rs`, plus the API allow-list and the bump doc), definition and
   hover from facts, the syntactic fallback, and the sessions. Measure the facts overhead here.
4. `editors/vscode`: the grammar, the configuration, the client, and `test.sh`. This is
   independent of 2 and 3 and can land in any order after 1.

PR 4 adds the book page "Editor setup" (`docs/book/editors.md`).

## 9. Later

- Checks of unsaved buffers: write the buffers to a shadow directory and check that.
- Members of Rust interop types in completion (they would need a facts entry per member).
- Semantic tokens from facts, to tell types from values where the parser cannot.
- Code actions (fix-its from the diagnostics).

## 10. Questions settled in review

Answered yes to 1 and 2; for 3, `package.json` and `package-lock.json` are committed, never
`node_modules`, and the gate never runs `npm install`.

1. Should `rustyswift-syntax` become a dependency of the CLI? It is the only new dependency, and it
   keeps symbols and the fallback in process. The alternative is a `rustyswiftc --ide-outline` mode,
   which costs a process per request.
2. The `--ide-facts` flag puts one more file under the rustc API allow-list. Is that acceptable
   for precise hover and definition? Without it, hover has no inferred types, only annotations.
3. Should the VS Code client's npm dependency (`vscode-languageclient`) be committed as a
   `package-lock.json` only, with no `node_modules`, and kept out of the gate except for the
   JSON and keyword checks?

## 11. Editing features (second round)

All of these run in the server process, from the parser (`rustyswift-syntax`), the outline
(section 4), the fallback's scopes (5b) and the facts of the last check (5a). None of them starts
`rustyswiftc`, so they answer at typing speed.

**Completion** (`lsp/complete.rs`, trigger `.`):
- After `x.`, the members of `x`'s type. The type comes from, in order: the facts' type of the
  receiver, mapped through the edits since the check (`nav::diff_bounds`/`map_span`: one common
  prefix and suffix, so a span outside the edited range moves with it); an annotation; the
  binding's initializer, `if let`, or `for … in` element, typed by a small expression typer over
  the AST (literals, calls of type names, member and method result types, subscripts, `!`, `?`).
- Members are the module's declarations of that type, its extensions and the protocols it
  adopts, plus the standard library: `lsp/stdapi.rs` holds a table of Swift declarations per
  area (`Sequence`, `Collection`, `Array`, `Dictionary`, `String`, `Int`, `Optional`, …), and
  the core library's `stdlib/*.swift` is parsed for its public extension members. A test checks
  that every name in the table is a member listed in `docs/book/reference/stdlib-coverage.md`, so
  completion offers only what is tested to compile. Generic parameters (`Element`, `Key`,
  `Wrapped`, …) are substituted, so `xs.first!.` on `[String]` lists `String`'s members.
- After `Type.`, static members and enum cases; after a bare `.`, the cases and static members
  of every type (the expected type is not known).
- Elsewhere: locals and parameters in scope, members of the enclosing type, the module's
  top-level declarations, the standard library's global functions and type names, and keywords.
- At the start of a line in a type body that adopts protocols: a stub for every requirement not
  yet implemented (the module's protocols and the core ones: `Equatable`, `Hashable`,
  `Comparable`, `CustomStringConvertible`, `Identifiable`, …), then the declaration keywords.
- Nothing in comments and strings (outside interpolations). Items are filtered by a
  case-insensitive prefix of the word before the cursor.

**Signature help** (triggers `(` and `,`): the call around the cursor is found by matching
brackets backwards; the callee is a function, a method (typed as in completion), a type's
initializers (or the synthesized memberwise one), or a standard library function. The active
parameter is the number of top-level commas before the cursor.

**References and rename** (`lsp/refs.rs`), within a package: the files under the package's root,
or the file alone outside a package. The definition at the cursor comes from the facts when
the file is unchanged since its check, else from the fallback, which must find exactly one.
Every identifier token with that name in the package's files (the lexer's tokens, so comments
and strings do not match, but interpolations do) is then resolved the same way, and the ones
whose definition is the target are the references. A struct's memberwise initializer labels
count as references of its stored properties. Rename checks that the new name is an identifier
and not a keyword, refuses names declared outside the package (`prepareRename` returns null)
and edits every reference. Limits: without facts, `a.name` where several types declare `name`
is ambiguous and not renamed; argument labels other than the memberwise ones are not renamed.

**Workspace symbols**: the outline of every `.swift` file under the workspace folders (open
buffers use their text), cached by modification time; at most 5000 files are read and 1000
symbols returned. The query matches a symbol's name as a case-insensitive subsequence.

**Formatting** (`lsp/format.rs`): indentation only, since there is no formatter. Each line's
indentation is its bracket depth in the lexer's tokens, where a closing bracket returns to the
level of the line that opened it; `case` and `default` sit one level out in a `switch`, and a
line starting with `.` or a binary operator is a continuation (one level in). Lines inside
multi-line strings and block comments are left alone, and whitespace-only lines are emptied.
`tabSize` and `insertSpaces` choose the unit.

**Semantic tokens** (`lsp/semtok.rs`, full document only): from the lexer, the outline and the
fallback's bindings. A name is classified by its declaration (type kinds, function, method,
property, enum case, parameter, variable, with the `declaration` and `static` modifiers), else
by the module's type names, else by context (a call is a function, a name after `.` a
property). Keywords, contextual keywords where they act as keywords, comments, strings
(split around interpolations), numbers and operators are included.

**Tests**: one session per feature in `tests/lsp` (`complete`, `complete_facts`,
`signature_help`, `refs`, `refs_facts`, `workspace_symbols`, `formatting`, `semantic_tokens`);
the `_facts` ones need the compiler. Session lines starting with `<~` match an array as a
subsequence, for lists whose full contents the test should not pin.
