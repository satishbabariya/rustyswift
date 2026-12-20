# RustySwift design (v0)

**Swift syntax, Rust semantics.** `rustyswiftc` is a second frontend for rustc. It runs inside
rustc through `rustc_driver`: our own lexer and parser read `.swift` source, then we build
`rustc_ast::Crate` **in memory**, with spans pointing into the `.swift` file. From that
point rustc does all the remaining work: macro expansion, name resolution, type checking,
the borrow checker and LLVM codegen. No Rust source text is ever generated.

Background research: `docs/research/*.md`.

## Pipeline

```
file.swift
  └─ rustyswift-syntax::lexer   → Vec<Token>  (each token records at_line_start, left_bound, right_bound)
  └─ rustyswift-syntax::parser  → rustyswift_syntax::ast::File  (Swift-shaped tree, spans = byte offsets)
  └─ rustyswiftc::index         → crate-wide declaration index (labels, fields, enum cases, throws, modes)
  └─ rustyswiftc::lower         → rustc_ast::Crate  (spans = SourceMap base + offset)
  └─ rustc                  → expansion, resolve, typeck, borrowck, MIR, LLVM → binary
```

Parse errors and lowering errors are reported through rustc's own diagnostic context
(`sess.dcx()`), so they render exactly like rustc errors, showing the `.swift` source.

## Diagnostics in Swift terms

rustc's own errors describe the lowered Rust program. `rustyswiftc/src/diagnostics/` installs a
wrapping emitter that rewrites each diagnostic just before rendering, so users see rustyswift:

| rustc says | RustySwift shows |
|---|---|
| `std::vec::Vec<i64>`, `Option<i64>`, `HashMap<String, i64>`, `HashSet<i64>` | `[Int]`, `Int?`, `[String: Int]`, `Set<Int>` |
| `Rc<dyn Fn(i64) -> i64>`, `impl FnMut(i64)`, `Box<dyn P>`, `impl P` | `(Int) -> Int`, `(Int) -> Void`, `any P`, `some P` |
| `i64` `f64` `i32` `u8` `char` `bool` `()` `!` `{integer}` | `Int` `Double` `Int32` `UInt8` `Character` `Bool` `Void` `Never` `Int` |
| `&T`, `&mut T`, `&str` | `borrowing T`, `inout T`, `String` |
| `Copy`, `PartialEq`, `Hash`, `Display`, `Ord` | `Copyable`, `Equatable`, `Hashable`, `CustomStringConvertible`, `Comparable` |
| `ts_count`, `ts_removeFirst_1`, `insert___at`, `init__x_y`, `__dollar0`, `__self_n`, `::rustyswift_rt::Promote` | `count`, `removeFirst`, `insert(_:at:)`, `init(x:y:)`, `$0`, `self.n`, `Promote` |
| "cannot assign twice to immutable variable `x`" | "cannot assign to value: `x` is a `let` constant" |
| "the trait bound `T: P` is not satisfied" | "type `T` does not conform to protocol `P`" |
| "`Rc<C>` cannot be sent between threads safely", noted "required because `c` is used within this closure" | "capture of 'c' with non-Sendable type 'C' in a '@Sendable' closure" |
| "cannot assign to `x`, as it is a captured variable in a `Fn` closure" | "mutation of captured var 'x' in concurrently-executing code" |

How it works:
- **Hook.** `Config::psess_created` calls `DiagCtxtHandle::set_emitter`. The emitter that is already
  installed is private and cannot be wrapped, so `diagnostics::emitter` builds the same
  `AnnotateSnippetEmitter` (or `JsonEmitter`) that `rustc_session` would build from the options, and wraps it.
  This toolchain has no `Translator` hook. Messages arrive as `DiagMessage::Str` or as Fluent
  `Inline` plus args, so each message is formatted eagerly with `format_diag_message` and then rewritten.
- **Text.** `diagnostics/text.rs` is pure and unit-tested. Code between backticks is tokenized
  and parsed as a Rust type or path, then printed in Swift form. When the parse fails, tokens pass through with
  identifiers demangled, so expressions such as `xs.clone()` survive unchanged. A few
  prose phrases are rephrased afterwards. Styled message parts are joined first, because rustc splits
  `Vec<` / `i64` / `>` into separately highlighted parts. Span labels that are a bare type
  (operand labels) are rewritten too.
- **Suggestions.** Each suggestion is mapped, turned into a plain `help:`, or dropped:
  `let mut x` → replace `let` with `var`; `&mut self` → "mark the method `mutating`";
  `x.clone()` → `copy x`; `x.to_string()` → `String(x)`; `x.into()` / `try_into` → `Int32(x)`;
  `x.expect(..)` / `.unwrap()` on Optional → `x!`; `Some(x)` / `Ok` / `Err` → `.some(x)` / `.success` / `.failure`;
  `&xs` → a help about `borrowing` parameters or `copy xs`; trait-bound insertions become a
  help that states the constraint, because the insertion point comes from Rust generics.
  A renamed callee (`insert(_:at:)`) also becomes a help. Anything else is kept only if,
  once rewritten, it contains no Rust-only syntax (`::`, `&`, `mut`, `Box`, `.clone()`, …).
- **Hidden.** Notes, labels and suggestions whose spans are outside the `.swift` file
  (std, core, alloc, the runtime) are removed. Macro spans map to their call site first.
  Rust-only notes are removed too: lint-attribute notes, doc.rust-lang.org links,
  deref coercions, lists of std impls and operator traits (`Add<…>`).
- **Explain.** Error codes stay in the header (`error[E0308]`), but `should_show_explain` is
  false, so the `rustc --explain` footer is gone.
- **Special cases.** `"\(x)"` on an unconstrained generic fails inside the runtime's
  `Describe<T>` autoref trick. It is reported as "cannot print or interpolate a value of type `T`"
  with a `T: CustomStringConvertible` hint. A mismatch that found `Result<…>` gets
  "calls to a `throws` function must be marked with `try`".
- `RUSTYSWIFT_RUST_DIAGNOSTICS=1` disables the rewriter, for debugging the lowering.
- `tests/fail/*.swift` assert Swift spellings with `// error: <text>`, and assert that no Rust
  spelling leaks with `// not-error: <text>`.

More rewrites:
- A `.clone()` suggestion on the sequence of a `for … in xs` loop becomes `for … in borrow xs`
  ("loop over a borrow to keep the collection"); on the operand of `consume` it becomes the help
  "use `copy` instead of `consume`".
- rustc's `let ref w` pattern suggestion becomes a help to switch over `borrow x`.
- Integer range patterns in code spans (`i64::MIN..=0_i64`, `2_i64..`) print as Swift ranges
  (`Int.min...0`, `2...`), and a suffixed literal loses its suffix. `*xs` in a code span is `xs`.
- E0434 ("can't capture dynamic environment in a fn item") is reworded for nested functions that
  stay `fn` items.

**Warnings.** A program that Swift compiles without warnings compiles without warnings here:
- generated code gives rustc nothing to warn about. Struct-like payload patterns that bind a field's
  own name are emitted in shorthand, and the compiler's rebindings of pattern bindings
  (`Unref` rebinds in arm, `if` and `guard` bodies, the copies in `where` guards) carry
  `#[allow(unused_mut)]`, and `#[allow(unused_variables)]` only where the binding is read outside
  the body (#202, below);
- the warnings rustc still gives about the user's own code are worded as Swift words them:
  ``unused variable: `x` `` becomes "immutable value 'x' was never used; consider replacing with
  '_' or removing it" ("variable 'x'" when it is declared with `var`, #228), and ``variable `x` is assigned to, but never used`` becomes "variable 'x' was
  written to, but never read"; rustc's "prefix it with an underscore" help is dropped;
- `tests/conformance/run.sh` fails a program that compiles with a warning unless it contains
  `// expect-warning`.

**Unused pattern bindings (#202).** A pattern binding that nothing reads (`if let x`,
`guard let q`, `case .one(let z)`, `case let .pow(a, n) where n == 0` with `a` unused,
`for case .one(let w) in xs`) gets Swift's unused-value warning at the binding's name. A binding
read only outside the body (by the case's `where` guard, or by a later condition of the same
`if`/`guard`) counts as used, as in Swift. Each binding is rebound in the body
(`let x = Unref::new(x).ts_unref();`) with the binding's own span, so rustc's `unused_variables`
fires on the rebinding when the body does not read it. `Lcx::rebind_in` gives `rebind_stmts` the
other parts of the construct (the `where` clauses of the `switch` case, of a `for case` or a
`catch`; the other conditions of an `if` or `guard`); the lint is allowed only when the name occurs
there as an identifier (`dump_mentions` over the `Debug` dump). `unused_mut` stays allowed. The
copies made for a `where` guard (`guard_expr`) keep both allows, so the arm's rebinding reports the
binding once.

**"immutable value" or "variable" (#228).** rustc's lint does not say whether the binding was a
`let` or a `var`, so the diagnostics layer reads the source just before the binding's span: after
the word `var` (`var b = 2`, `if var y`, `case .some(var z)`) the warning says "variable 'b'",
otherwise "immutable value 'x'".

**Deviations.**
- The read-elsewhere check (#202) is syntactic: a shorthand `if let x` in another condition, or a
  name shadowed inside a later condition's closure, counts as a read, so no warning is given.
- A binding inside a `var` tuple pattern (`var (p, q) = t`) is called an "immutable value". For a
  `let` declaration with an initializer Swift says "initialization of immutable value 'x' was never
  used; consider replacing with assignment to '_' or removing it"; RustySwift uses the shorter
  pattern-binding wording for all bindings.

## Crates

| crate | role | depends on rustc_private |
|---|---|---|
| `rustyswift-syntax` | lexer, parser, AST, syntax diagnostics. Pure and unit-testable. | no |
| `rustyswiftc` | driver, declaration index, lowering to `rustc_ast` | yes (nightly pinned) |
| `rustyswift-rt` | Swift-named methods (`append`, `count`, `isEmpty`, `map`…) as extension traits over Rust std. The compiler links it with `--extern rustyswift_rt` and injects `use rustyswift_rt::prelude::*`. | no |
| `rustyswift_core` (`stdlib/*.swift`) | the part of the standard library written in RustySwift (free functions such as `min`, `max`, `zip` and `stride`, the numeric protocols and their extensions, the `Set` algebra, and the first `Sequence` algorithms). Not a Cargo crate: `rustyswiftc` embeds the sources and compiles them with itself on first use, into `<runtime dir>/core-<key>/`; programs get `--extern rustyswift_core` and `use ::rustyswift_core::*`. See [the proposal](design/proposals/stdlib-in-rustyswift.md). | no |
| `rustyswift` | the CLI: finds `rustyswiftc` and the toolchain, builds packages, and runs `rustyswift lsp`. Builds with stable Rust; its one dependency is `rustyswift-syntax`. | no |

**Editor support.** `rustyswift lsp` is a Language Server Protocol server in the CLI, designed in
[`docs/design/lsp.md`](design/lsp.md). It never links rustc: outlines come from `rustyswift-syntax`
in process, and diagnostics and navigation from a check-only `rustyswiftc` run per save
(`--emit=metadata --error-format=json`, whose JSON the Swift-terms emitter already rewrites), as
a child process. A newer save of the module kills a running check; each check's directory is
removed however it ends (`lsp/check.rs`). The same run writes `--ide-facts` (`rustyswiftc`'s
`ide.rs`, the one rustc-API file outside the driver, lowering and diagnostics): rustc's
resolution and types, spelled the Swift way, for definition and hover; a syntactic fallback
covers edited buffers and modules with errors (`lsp/nav.rs`). JSON-RPC is handled with std only (`lsp/json.rs`,
`lsp/rpc.rs`). Scripted sessions in `tests/lsp` test it over stdin and stdout. The VS Code
extension in `editors/vscode` is a TextMate grammar plus a 30-line client; `editors/vscode/test.sh`
keeps the grammar's keyword lists equal to the lexer's and the parser's.

## Settled decisions (v0)

Types
- `Int` → `i64` (Swift's Int is 64-bit on every platform it ships on). `Int8..64`, `UInt` → `u64`, `UInt8..64`
- `Double` → `f64`, `Float` → `f32`, `Bool` → `bool`, `String` → `String`, `Character` → `::rustyswift_rt::Character` (an extended grapheme cluster, see [Unicode strings](#unicode-strings))
- `Void` → `()`, `Never` → `!`
- `[T]` → `Vec<T>`, `[K: V]` → `std::collections::HashMap<K, V>`, `T?` → `Option<T>`, tuples → tuples
- `(A) -> B` in a parameter → `impl FnMut(A) -> B` (bound `mut`); elsewhere → `Rc<dyn Fn(A) -> B>` (Swift closures are reference types: copying one shares it, so arrays of closures can be copied and mapped). A closure in such a stored position (annotated `let`, struct field, array element, enum payload) is lowered to `(Rc::new(move |a: A| …) as Rc<dyn Fn(A) -> B>)`, with its parameter and return types spelled out. Calling a function-typed field is `(s.f)(x)`; calling an element is `(*ts_at(&fs, i))(x)`.
- `Set<T>` → `std::collections::HashSet<T>`. An array literal (or `[]`) whose expected type is a `Set` builds a `HashSet`; `[]` against a Dictionary builds a `HashMap`.
- `some P` → `impl P + Clone`; `any P` → `Box<dyn P>` (`Rc<dyn P>` for a class-constrained `P`)
- Generic `T.Assoc` → `T::Assoc`

Ownership (Rust core)
- Values **move**, as in Rust. Copy behavior comes from `@derive(Clone, Copy)` or conforming to `Copyable`.
- Parameters are owned by default. `borrowing T` → `&T`, `inout T` → `&mut T` (call site `&x` → `&mut x`), `consuming T` → `T`.
- Method receivers: plain → `&self`, `mutating` → `&mut self`, `consuming` → `self`, `static` → none.
- `consume x` → `x`, `copy x` → `x.clone()`, `borrow x` → `&x`.
- `for x in xs` follows Rust `IntoIterator`: it borrows `xs` when `xs` is used again (C1, below), and consumes it otherwise. `for x in borrow xs` or `xs.iter()` always borrows.

Names
- Argument labels are mangled into the Rust item name. `func move(from a: P, to b: P)` → `fn move__from_to`.
  Unlabeled (`_`) parameters contribute `_`. If every label is `_`, or there are no params, the base name is kept.
  A call site always shows its labels, so resolving a call needs no type information.
- Swift names are kept as written (camelCase methods, lowerCamel enum cases). The crate gets
  `#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code, unused_parens, unused_mut)]`.
- `x.name` with no call is a stored-field access if `x`'s type (from the local type environment, below) has a stored field `name`, or if `name` is a tuple index.
  Otherwise it is a computed-property / zero-argument method call `x.name()`. This covers `xs.count`, `s.isEmpty` and user computed properties.
  When `x`'s type is unknown, the fallback is the crate-wide table: any crate struct with a stored field `name`.

Values and expressions
- An integer literal is `Int` (`i64` suffix) unless its context is another numeric type; see "Local type environment" below. A float literal falls back to f64 anyway.
- `"text"` → `String::from("text")`. `"a \(x) b"` → `format!` (arguments bound to temporaries first).
- `print(a, b)` → `println!("{} {}", …)`. `print(x, terminator: "")` → `print!`.
- `nil` → `None`. `x!` → `x.unwrap()`. `a ?? b` → `a.unwrap_or_else(|| b)`. `a ? b : c` → `if`.
- Implicit promotion to Optional: when the expected type is known to be optional (annotation, parameter, return, field type, the target of an assignment, or the other operand of a comparison: `opt == 3`, `c == prev`) and the value is a literal, a constructor call, or has a type the environment knows is not optional, it is wrapped in `Some`.
- `T(args)` where `T` is a crate struct with no explicit `init` → struct literal `T { f: a, … }` (memberwise).
  With explicit `init(labels…)` → `T::init__labels(…)`. Primitive `Int(x)`, `Double(x)` and the like → `as` cast. `String(x)` → `(&&&::rustyswift_rt::StringInit(&x)).ts_string()` (joins a sequence of characters, else describes like `print`); `String(describing: x)` → the `Describe` hook. `Array(seq)`/`Set(seq)` → `::rustyswift_rt::ts_array(&seq)`/`ts_set(&seq)`. `E(rawValue: v)` for a raw-value enum is a synthesized failable init in the index, so `v` is typed by the raw type.
  An unknown capitalized `T()` → `T::new()`; an unknown `T(x)` → `T::from(x)`; an unknown `T(a: x)` → `T::init__a(x)`.
- Subscript `a[i]` → `*rustyswift_rt::Subscript::ts_at(&a, i)`. As an assignment or inout target, it goes through `ts_at_mut(&mut a, i)`. This lets an `Int` (i64) index a `Vec`.
- Ranges: `a..<b` → `a..b`, `a...b` → `a..=b`.

Control flow
- `if`/`guard`/`while` condition lists → let-chains (edition 2024). `if let x = e` → `if let Some(x) = e`. `if let x` → `if let Some(x) = x`.
- `guard let x = e else { … }` → `let Some(x) = e else { … };`. `guard cond else { … }` → `if !(cond) { … }`.
- `switch` → `'__sw: { match … }`. An unlabeled `break` inside a case → `break '__sw`. `default` → `_`. `case a, b` → or-pattern. `where` → guard.
  A `switch` whose cases are `as`/`is` patterns over a class value (`case let b as Box where …`, `case is A, is B`) is rewritten first (`Lcx::cast_switch_chain`) to the `if let b = x as? Box, … else if x is A || x is B … else` chain and lowered as an `if`, inside the same labeled block. The subject must be a name or member path, since it is cast once per case, and other patterns cannot be mixed in.
- `repeat { } while c` → `loop { body; if !(c) { break } }`, with `continue` rewritten so it still reaches the condition.
- `for x in seq where c` → `for x in seq { if !(c) { continue } … }`.

Enums
- Unlabeled payload → tuple variant. Labeled payload → struct variant.
- `.case` / `.case(x)` expressions and patterns resolve through the declaration index. A case name unique across crate enums wins; `.some`/`.none`/`.success`/`.failure` map to `Some`/`None`/`Ok`/`Err`. Anything ambiguous is an error asking for `Type.case`.
- A bare identifier in a pattern is an **error** unless it is under `let`/`var`. This prevents Rust's silent catch-all binding.

Types and protocols
- `struct` → struct plus an inherent impl. Methods matching a requirement of a conformed crate protocol go into `impl Proto for T`.
- `protocol` → trait (`associatedtype` → `type`). A protocol extension in the same file → default methods.
- `extension T` → impl. `extension T: P` → `impl P for T`. Extensions on foreign types → a generated extension trait.
- Built-in conformances:
  - `Equatable` → `derive(PartialEq)`; `Hashable` → `derive(PartialEq, Eq, Hash)`. A struct with `Double`/`Float` (or optional ones) stored properties gets written-out `Eq` and `Hash` impls instead. They hash each float with `rustyswift_rt::HashFloat` (its bits, with `-0.0` as `0.0`, so values that are `==` hash alike).
  - `Copyable`/`Clone` → `derive(Clone, Copy)` / `derive(Clone)`
  - `CustomStringConvertible` → `impl Display` using `description`. This also applies through a
    crate protocol that refines it (`protocol Named: CustomStringConvertible`), and the type's
    `SwiftDescription` impl forwards to that `description` in both cases. As a generic bound, it
    is `Display + SwiftDescription`, so a `[T]` or `T?` of such a `T` prints too. On a value whose
    type is a generic parameter or `some P` bound to it, `x.description` is
    `ToString::to_string(&x)` (#306). A closure over the elements of a `[T]` (`xs.map { … }`)
    gets `T` as its parameter type, so `$0.description` works there too.
  - `Error` → `derive(Debug)` + `Display` + `std::error::Error`

Errors
- `throws(E)` → `Result<R, E>`. Untyped `throws` → `Result<R, Box<dyn std::error::Error>>`.
- `throw e` → `return Err(From::from(e))`. Inside a throwing function, `return v` → `return Ok(v)`, and falling off the end yields `Ok(())`.
- `try e` → `?` applied to each call inside `e` whose callee the index marks as throwing. An unknown callee applies `?` to the outermost call. `try?` → `.ok()`, `try!` → `.unwrap()`.
- `do { } catch { }` → labeled-block `Result` plus a `match` on it (see "Errors" below).

Classes (`Rc` to the storage, a `Field` per `var` property) are specified in `docs/design/classes.md` and lowered by `lower/class.rs`.

Not in v0
- macros (key paths are values of `::rustyswift_rt::KeyPath`, see `docs/design/decisions/key-paths.md`; custom operators are supported: a use is a call of the operator's function, `a <> b` is `__op_lt_gt(a, b)`, with precedence from the module's `operator`/`precedencegroup` declarations). Concurrency is described in "Concurrency" below.

Program shape
- Lowered parameters (functions and closures) carry `#[allow(unused_variables)]`, since Swift does not warn about them; the injected prelude `use` carries `#[allow(unused_imports)]`.
- A file with only declarations gets an empty `fn main() {}`, unless rustc was asked only for library crate types (`--crate-type lib`), in which case none is synthesized.

## Rejected alternatives

- **Generating Rust source (transpiling)** was rejected by design. Errors would point at generated code, and reparsing loses information.
- **Hooking in at HIR** is not possible: HIR `DefId`s come from rustc's resolver, so the AST is the stable entry point.
- **An independent backend** (Cranelift or LLVM plus our own borrow checker) would lose all Rust crates, because Rust has no stable ABI and generics only exist as rustc metadata.

## Risks

- Nightly `rustc_private` APIs drift. Mitigation: a pinned toolchain (`rust-toolchain.toml`) and all rustc AST construction kept in `rustyswiftc/src/lower/build.rs`, so a toolchain bump touches one file.
- Diagnostics are rewritten by string surgery on rustc's rendered text (see "Diagnostics in Swift terms"). New rustc wording can slip through untranslated. The `// not-error:` tests catch regressions in the common cases.
- Proc-macro derives need token streams, and we emit `tokens: None`. Only built-in derives are supported in v0.

## Decisions made while building the lowering

- **The runtime is built by `rustyswiftc`'s build script.** It uses the same rustc and the same flags, and the path is baked in. The fallbacks are `RUSTYSWIFT_RT_DIR`, then next to the exe, then `../lib/rustyswift`. Cargo no longer puts rlibs in `target/debug`.
- **The RustySwift-written core (`stdlib/`) is built by `rustyswiftc` itself, on first use** (`stdlib_core.rs`): the build script cannot run the compiler it is building. The sources are embedded; the result goes to `<runtime dir>/core-<key>/` (else `~/.cache/rustyswift/`), where the key hashes the compiler's, the runtime's and the core's sources. `scripts/install.sh` builds it once with `rustyswiftc --build-core`; `RUSTYSWIFT_CORE_DIR` names a prebuilt one.
  While compiling it (`--rustyswift-core`, `Lcx::with_core` false) three rules differ: `@_silgen_name("ts_min_3")` gives a top-level function the Rust name the call lowering uses (`FREE_ARITY_RENAMES`), as it does an extension's method or computed property, and a protocol's requirement and each witness (`@_silgen_name("ts_max") static var max: Self { get }`, #481); an extension trait with public members is `pub` and named `__CoreExt_…`, so a program's glob import brings it in scope and a program's own `__Ext_…` traits cannot shadow it; and `extension Array` is implemented for `[Element]`, one autoderef step past `Vec`, so a program's own member of the same name wins, as in Swift.
- **Implicit `self`:** a bare name that is a member of the enclosing type and not a local becomes `self.name`.
- **Optional promotion** (`T` → `T?`): a value whose type is not known statically goes through `::rustyswift_rt::Promote` (autoref specialisation). If it is already an `Option`, it passes through; anything else gets wrapped in `Some`. Literals get `Some(..)` directly.
- **`Unref` rebinding:** pattern bindings in `if`/`guard`/`switch`/`for` that come out of match ergonomics as `&T` are re-bound by value when `T: Copy`, so Swift code that treats them as values works.
- **Value subscripts:** reads go through `SubscriptGet::ts_get` (by value, cloned), writes through `ts_set`, and in-place mutation through `ts_at_mut`.
- **Runtime method renames:** `count`, `first`, `map`, … become `ts_*`, so Swift names never collide with inherent Rust methods. `f(_:x:)` mangles to `f___x`.
- **Extension members named like std methods (#347):** a program's member of an extension of a type or protocol it does not declare (`extension Collection`, `extension Array`, `extension Int`) whose name is a Rust std method on such types (`sum`, `product`, `find`, `any`, `len`, `rev`, `pow`, `abs`, …; `STD_METHOD_NAMES` in `lower/mod.rs`) is declared and called as `ts_<name>`. Otherwise Rust would pick `Iterator::sum` on a range, or `Vec::len`, over the extension trait. Calls on a receiver of a program type keep the name, since an inherent method wins there anyway; a call whose receiver type is unknown takes the `ts_` name when the program declares such a member.
- **Copying is `Clone`:**
  - Every nominal type without function-typed fields derives `Clone`, so `copy x` works.
  - Every generic parameter gets an implicit `Clone` bound. This mirrors Swift's implicit `Copyable`, and it is what lets runtime algorithms hand elements out by value.
  - It also gets `'static` (#293). A Swift value never borrows, so every Swift type satisfies it.
    - A class object (`Rc<C<T>>`) and a shared closure already required it.
    - Before this, a generic struct holding `Node<T>?` failed with E0310, because the class storage declares `T: 'static` and the struct did not.
    - Removing `'static` from class storage instead broke methods like `func map<U>() -> Ref<U>`. There, the class storage's bound had been the source of `U: 'static`.
  - An optional `var` field with no initializer defaults to `nil` in the memberwise initializer. Swift gives it that implicit default, so `Queue<Int>()` works with `var head: Node<T>?`.
  - A plain assignment still **moves** (Rust core).
- **Conditional extensions** (`extension T where …`) become separate `impl` blocks that carry the predicates.
- **Escaping closures:** a returned function type becomes `impl FnMut(..)`, and the returned closure becomes `move`. Swift's shared capture boxes do not exist, which is deliberate. See "Closures and captures" below.
- **Numeric conversions trap** (`ts_convert`, `#[track_caller]`) and never use `as`. `as` is reserved for the explicit `x as T`.
- **Labeled tuples:** `t.label` resolves to `t.N` for locals initialised from a labeled tuple literal.
- **`drop` is `ts_drop` (#257).** A function or method whose base name is `drop` and whose parameters are all unlabeled is mangled to `ts_drop`; otherwise `obj.drop(n)` on a class reference (`Rc<C>`) resolves to `Drop::drop`, an explicit destructor call (E0040). Rust code calling such a method uses `ts_drop`.
- **Std trait method names are `ts_<name>`.** The same holds for the other method names of the std traits that every value has or that the lowering calls with method syntax (`index::RESERVED_METHOD_NAMES`: `clone`, `to_string`, `eq`, `cmp`, `hash`, `fmt`, `into`, `deref`, `borrow`, `as_ref`…), for methods and computed properties without argument labels. An inherent `clone()` would otherwise be called for each implicit copy of a struct (a silent miscompile), and a class's `clone()` would be ambiguous with `Rc::clone`. A call of such a name on a Rust or standard value keeps Rust's method.

## Response to docs/REVIEW.md

The review's verdict is that this is a Rust dialect with Swift-flavoured syntax, not Swift. That **matches the premise**: the goal was always a "Rust core with Swift syntax". So we keep the positioning and drop any implied promise of Swift source compatibility.

**Fixed:**
- Fresh checkouts could not find the runtime (build.rs now builds it). A fresh clone passes all tests.
- Numeric conversions silently wrapped or saturated. They now trap.
- An escaping closure needed `Box` and could not capture locals.
- Generic code could not use element-by-value algorithms.

**Accepted as open problems, in priority order:**
1. **Untyped integer literals fall back to `i32`** (rustc). Plan: suffix every literal whose type the lowering cannot see as `i64`, *unless* a numeric annotation, parameter or field type is in reach. This needs a local type environment. *Done:* see "Local type environment" below.
2. **Name-based member resolution** (a field `count` shadowing `Array.count`, throws-by-name). Plan: route ambiguous cases through runtime traits that rustc resolves by type, and report a hard error instead of guessing. *Partly done:* members of receivers with a known type resolve by type (see below); unknown receivers still use the name tables.
3. **Diagnostics speak Rust.** Done for the common cases: a wrapping emitter (`rustyswiftc/src/diagnostics/`) rewrites type and mangled names, maps or drops suggestions, hides std/runtime notes and drops the `rustc --explain` footer. See "Diagnostics in Swift terms". It is a permanent maintenance cost: new rustc messages need new rules.
4. **String semantics** (grapheme `count`, canonical `==`). The runtime side is done (see [Unicode strings](#unicode-strings)); the lowering follow-ups listed there remain.
5. **Distribution** (pinned nightly + rustc-dev). Plan: a Kani-style `setup` installer. A proc-macro front end is the documented fallback if we ever need stable Rust.
6. **Proc-macro derives** (serde) need token streams on items. Plan: attach `tokens` built by pretty-printing the lowered item.

## Local type environment (issues #1, #2)

The lowering keeps a best-effort map from names to Swift types (`lower/tyenv.rs`): parameter
types, annotations, the type of an initializer, `for` elements, `if let`/`guard let` payloads,
pattern bindings against a known subject, closure parameters from an expected function type,
`self` and its fields, and return types from the index. `type_of(expr)` propagates them through
literals, operators, members, calls, subscripts and constructors (including `Wrapper(value: 1.5)` →
`Wrapper<Double>`). It is not inference: when it does not know, it says so, and the old rule applies.
Scopes follow blocks, so an inner `let n: UInt8` does not leak out.

`type_of` is memoized per function context (`FnCtx::ty_cache`, issue #85): the lowering asks for
the type of a node at every level of a chain and `type_of` recurses into operands, so without the
cache `x[0][0]…` was exponential and `"a" + "a" + …` cubic. An entry is keyed by the node's
address, span and kind plus the sizes of the scopes it can depend on (bound names, tuple labels,
enclosing type and generic scopes); `bind_var` and `scope_restore` clear the cache, synthesized
nodes (empty span) are never cached, and neither is anything computed while looking into a
closure body under assumed parameter types.

**Integer literals.** Every literal is lowered against an expected type:
- a numeric type (annotation, parameter, field, return, the other operand, the array element or dictionary key) → that type's suffix; `Double`/`Float` turn `2` into `2.0`;
- no context at all → `i64` (`print(1 << 31)`, `[4, 8, 15]`, `{ _ in 0 }`);
- a sibling whose type rustc knows and we don't (the other operand of `x * 2` when `x` is unknown, an argument to a runtime or foreign function, a pattern) → unsuffixed, so rustc unifies it with the sibling. That never falls back to `i32`, because every sibling is itself typed by these rules.
- Element-generic runtime methods (`append`, `contains`, `insert`, `firstIndex(of:)`, `reduce`'s initial value) take the receiver's element type, else `Int`. `max(1, 2)` and friends are `Int` unless an argument says otherwise; `sqrt`/`pow`/`floor`/`ceil` take `Double`.

**Member resolution.** Where the receiver's type is known, members resolve against that type:
- field vs method: the struct's own stored fields; a builtin receiver never has crate fields;
- method calls: the type's own methods and those of protocols it conforms to (and, for a builtin, only crate extensions of it). The resolved declaration decides parameter conventions, the mangled name, runtime renames, and whether `try` applies `?` (`try a.load() + b.load()` with only one throwing `load`);
- `.none`/`.some` against an `Optional` (expected type, `switch` subject, `if case` subject) are always Optional's, even when a crate enum has a case `none`;
- `x = v` lowers `v` against `x`'s type, so `best = 5` into an `Int?` becomes `Some(5)`;
- `String + String` lowers to `a.clone() + &b` (`+` does not consume either operand, as in Swift), and `s += t` to `s += &t`.

When the receiver's type is unknown (generic parameters, protocol-typed values, results of unknown calls), the previous name-based fallback stays, with one change: a receiver that is certainly a builtin value (a literal, or a runtime method's result on a builtin receiver, like `xs.dropFirst(1)`) never takes a crate field or a crate method of the same name.

**What it types beyond declarations.** Generic calls: a call of a generic crate function or
method (`recv.m(args)` with `m<U>`) has a known type when the receiver's type arguments and the
arguments bind every type parameter its result mentions, including through a closure argument's
result type. The name of a crate function used as a value is its function type, and a call of a
call (`curry(add)(1)`) is typed by the callee's function type; a `callAsFunction` call by the
method's return type. Collections: `first(where:)`, `last(where:)`, `min(by:)`, `max(by:)` are
`Element?`; `enumerated()` is `[(offset: Int, element: T)]`; empty collections with written types,
`[T](repeating:count:)` and `Dictionary<K, V>(…)` are typed; a range expression is
`ClosedRange<T>`/`Range<T>`. Stored properties written without a type get one before lowering
(see Initializers).

**Optional promotion in ternaries and comparisons.** `c ? x : nil` is `T?`, and the non-`nil`
branch is lowered against `T?`; comparing a `T?` with a `T` lowers the `T` side against `T?`. A
`$0` of unknown type in an optional slot goes through `Promote`. `reduce`'s initial value takes the
call's expected type when there is one (`var total: Double { items.reduce(0) { … } }`). A numeric
conversion `Int(x)` of a named value borrows it (`ts_convert::<i64, _>(&x)`), and `Int(s)` with a
`String` argument is an `Int?`.

**Typing gaps found by the scale test (#256, #258, #262, #263).**
- In `opt == name`, the non-optional side is promoted as `Some(name.clone())` when it is a place,
  so the comparison only reads it, like every other comparison operand (#256).
- A Dictionary's `keys` and `values` are `[K]` and `[V]`, what the runtime's `ts_keys`/`ts_values`
  return, so closures over them (`d.values.filter { … }`) get typed parameters (#258).
- `split` on a String is `[String]`, so `parts.last == "*"` lifts
  the literal to an optional (#262).
- In `c ? 0 : x / 2.0` with no expected type, a numeric literal branch takes the other branch's
  numeric type, as in Swift (#263).

**`withTaskGroup`'s result (#272).** `withTaskGroup` and `withThrowingTaskGroup` are typed unless a
user function has the name. With `returning: T.self` the type is `T`; otherwise it is the trailing
closure's result type (`body_result_type`): a declared return type, a single expression's type, or
the first `return` of known type in a walk of the statements. The walk types each local
`let`/`var` into an overlay (annotation or initializer), goes into loops, `do`/`catch` and
`guard … else`, and not into nested closures, so an `addTask { … }` body's value does not count.
Untyped, a member access on the result fell back to the name-based guess, and a name that is a
stored property somewhere (`results.count` with an `Order.count`) became a field access (E0609).

## Unicode strings

Swift's `String` is a collection of `Character`s, and a `Character` is an **extended grapheme
cluster** (UAX #29). Equality, ordering and hashing use **canonical equivalence** (UAX #15).
RustySwift keeps Rust's `String` as the storage type (UTF-8, values move) and gets the Swift
semantics from the runtime.

**Decision: `Character` is a runtime type, `::rustyswift_rt::Character`, not `char`.**
A `char` is one Unicode scalar, so `"🇨🇭"`, `"e\u{301}"` and `"👨‍👩‍👧"` could not be a `Character`,
and `first`, `last`, `removeLast()` and iteration would have to split clusters or trap.
The runtime type is:
- a 24-byte `Copy` value, so it behaves like `char` under move semantics. Clusters up to 22 UTF-8
  bytes are stored inline, which covers every single scalar, flags, skin tones, keycaps and most ZWJ
  sequences. Longer clusters are interned once per process and leaked. Memory grows only with the
  number of *distinct* long clusters ever made into a `Character`.
- canonical in `==`/`<`/`Hash`, so `Set<Character>` and `[Character: V]` behave as in Swift.
- interoperable with `char`: `From<char>` (`const fn Character::from_char`), `PartialEq`/`PartialOrd`
  in both directions with `char`, `str`, `&str` and `String`, and `SwiftCharacter` (`isLetter`,
  `asciiValue`, …) implemented on both. So `'x'` literals, `c == "x"` and the `char` lowering
  keep compiling.

**What the runtime does now** (`crates/rustyswift-rt/src/{unicode,string,character,compare}.rs`):
- `count`, iteration (`ts_elems`, `forEach`, `map`, `enumerated`, …), `first`, `last`, `reversed()`,
  `prefix`, `suffix`, `dropFirst`, `dropLast`, `removeFirst/Last`, `popLast`, `filter`,
  `firstIndex(of:)` and `lastIndex(of:)` work in grapheme clusters. Elements are `Character`. Integer offsets count `Character`s.
- `contains`, `hasPrefix`, `hasSuffix`, `split` and `replacing`
  match whole clusters under canonical equivalence. So `"cafe\u{301}".hasPrefix("cafe")` is false and
  `.hasPrefix("caf\u{E9}")` is true, as in Swift.
- `unicodeScalars`, `utf8` and `utf16` (as Arrays) are the escape hatches.
  `precomposedStringWithCanonicalMapping` and `decomposedStringWithCanonicalMapping` give NFC and NFD.
- Text with only scalars below U+0300 and no `\r` (all ASCII and Latin-1) takes byte-level fast
  paths. Unit tests verify against the tables that these paths give the same answers.

**Comparison lowering (done, `Lcx::compare` in `lower/expr.rs`).** Rust's `==` on `String` is inherent and
byte-wise, so the compiler must stop emitting Rust operators for Swift's comparison operators:

```
a == b  →  ::rustyswift_rt::Cmp(&a, &b).ts_eq()        a != b  →  ::rustyswift_rt::Cmp(&a, &b).ts_ne()
a <  b  →  ::rustyswift_rt::Cmp(&a, &b).ts_lt()        a <= b  →  …ts_le()   a > b → …ts_gt()   a >= b → …ts_ge()
```

The prelude imports the four traits involved. Autoref specialization, as used by `Describe` and
`Promote`, picks the canonical comparison when both static operand types are text (`String`,
`str`, `Character`, `char`, references to them, and for `==` also `Option`/`Vec` of text).
Otherwise it falls back to exactly `PartialEq`/`PartialOrd`, so numbers, user types and tuples are
unchanged. Untyped literals work (`Cmp(&1, &1)` falls back). An operand whose type is still a bare
inference variable at that point may need an annotation. `x == nil` keeps its current special
case. Inside generic code (`T: Equatable` → `T: PartialEq`) the operands are not known to be text,
so `T = String` compares bytes there.

**Dictionary and Set keys.** `[String: V]` stays `HashMap<String, V>`, and `Set<String>` stays
`HashSet<String>`. **String keys are byte-exact**: `"caf\u{E9}"` and `"cafe\u{301}"` are two
different keys, as they are for derived `Equatable`/`Hashable` on structs with `String` fields.
Reasons:
- `HashMap` uses the key's own `Eq`/`Hash`, which a custom `BuildHasher` cannot change.
- Normalizing keys at the runtime entry points would miss the other construction paths
  (`HashMap::from` for literals, `insert`, `collect`). A literal key in NFD would then miss a
  lookup with the very same bytes.
- Wrapping every key type would change the element types users see.
- NFD text is rare in practice: it comes from macOS file names and some input methods.

Where it matters, a program can use `::rustyswift_rt::StringKey`. It wraps a `String` (deref to
`String`), has canonical `Eq`/`Ord`/`Hash`, and keeps the original spelling. Or it can normalize
explicitly with `precomposedStringWithCanonicalMapping`. `Character` keys are canonical. A future
`[String: V]` → `HashMap<StringKey, V>` lowering is possible, but it would change the key types
users see.

**Lowering** (all done; tested by `tests/run/29_characters_text_compare.swift`):
1. Type `Character` → `::rustyswift_rt::Character`.
2. A double-quoted literal whose expected type is `Character` (annotation, parameter, field,
   return, ternary branch, array element, dictionary key, enum payload) → the const
   `::rustyswift_rt::Character::from_char('x')` for one scalar, `::rustyswift_rt::Character::from("e\u{301}")`
   otherwise (it traps unless the text is one cluster); `""` is a compile error. The non-Swift
   `'x'` literal is a `Character` too. Other values are not converted: the runtime's String API
   already returns `Character`s, and comparisons accept `char`, `str` and `String` on either side.
   `enum E: Character` stores `Character` raw values; `init(rawValue:)` matches them with
   `ts_matches` guards (a `Character` has no literal patterns).
3. `for x in e` → `for x in ::rustyswift_rt::ForIn::new(e).ts_iter()`. A `String`, `&String` or `&str`
   yields `Character`s, and everything else keeps `IntoIterator`. The type environment types the
   element of a `String` as `Character` and of a `Set<T>` as `T`.
4. Patterns with a string or char literal, or a range of them (`case "a":`, `case "a"..."z":`), become
   guards: `x if ::rustyswift_rt::ts_matches(&PATTERN, &x)`, which is Swift's `~=`. (The `~=` operator
   written in an expression is `::rustyswift_rt::ts_pattern_match(&range, &x)` when its left operand
   is a range, and `==` otherwise.) This works on `char`,
   `Character` and `String` subjects (string `switch` included), with canonical equivalence and
   cluster order (`lower/pat.rs`, `text_pattern`). A string literal anywhere in a pattern, and a
   range of text literals, lower to a binding plus that guard. The binding is `ref __pN` at the
   top of the pattern (the subject is not moved) and a plain binding when nested (it follows the
   default binding mode). In a `switch`, a case with several such alternatives becomes one arm per
   alternative; `if case`/`guard case`/`for case` add the guard after the `let`. A range of
   one-scalar literals is `('a'..='z')` inside the guard.
5. `String(cs)` → the runtime's `StringInit` hook, which joins `[Character]` whether or not the
   type environment knows the argument's type. To type more such arguments, the environment
   looks into single-expression closures: `xs.map { … }` / `compactMap` on an Array or String is
   `[R]` where `R` is the closure body's type with `$0` (or the named parameters) bound to the
   element type.

**Unicode data.** The runtime is built as one dependency-free rlib, so the tables are vendored:
- grapheme break properties from `unicode-segmentation` 1.14.0;
- canonical combining classes, canonical decompositions, compositions and NFC quick-check from
  `unicode-normalization` 0.1.26.

Both crates are Unicode 18.0.0 and MIT/Apache-2.0. The tables are regenerated by
`crates/rustyswift-rt/tools/vendor_unicode.py`, and attribution is in `NOTICE`. The segmentation and
normalization algorithms are RustySwift's own. They pass every case of `GraphemeBreakTest.txt`,
vendored as test data. NFC and NFD also matched Python's `unicodedata` for every assigned scalar and
for 20,000 random combining sequences. That was a one-off check: the stability policy guarantees
these results for scalars assigned before Unicode 15.1.

Cost: about 75 KB of read-only tables and about 25 KB of code, linked only into programs that use
the string operations. An optimized (`-C opt-level=2`), stripped binary using `count`, `reversed()`
and `hasPrefix` grows from 348 KB to 449 KB. `print("hi")` grows by under 1 KB. The tables are
`static`s, so they are stored once and are not copied into the rlib's metadata.

**Fast paths (#328, #331).** Scalars below U+0300 (UTF-8 lead byte `< 0xCC`) are never Prepend,
Extend, SpacingMark, ZWJ, Regional_Indicator, Hangul or InCB, and a string of them is already NFC
(`is_trivial`, checked against the tables by unit tests). Two hot paths decide such text inline
and leave the rest to an out-of-line slow function:
- `next_boundary` ends a cluster at once when it starts with such a scalar, the next scalar is one
  too, and the pair is not CR LF (#328). Every rule that joins two scalars (GB3, GB6–GB9c,
  GB11–GB13) needs one of the categories above or CR LF, and the ones that look further back
  (GB9c, GB11, GB12/13) all need the next scalar at U+0300 or above. So ASCII and Latin-1 text
  ("café", "Straße") never reaches the rule machine (`next_boundary_slow`). Before, only ASCII did.
- `canonical_eq`, behind every `String`/`Character` `==`, `switch` over characters and string
  patterns, returns true for equal bytes and false for different bytes when both sides are such
  text; only the rest runs the NFC quick check and normalization (`canonical_eq_slow`) (#331).

`Character::from_cluster`, `as_char`, `first_scalar`, the first-scalar classifiers (`isLetter`, …),
`wholeNumberValue` and `Character`'s `PartialEq` impls are `#[inline]`, so `s.filter { $0.isLetter }`
and `switch c { case "+": … }` compile to tight loops. Semantics are unchanged; canonical
equivalence still decides (`"e\u{301}" == "é"`).

## Printing user types

Swift prints a value with no `CustomStringConvertible` conformance by reflection. RustySwift gets the
same text from a `::rustyswift_rt::SwiftDescription` impl that the lowering generates for each struct
and enum. The runtime side is in `crates/rustyswift-rt/src/describe.rs`, and
`crates/rustyswift-rt/tests/describe.rs` contains the impls below verbatim, so they compile.

**What Swift prints** (`print(x)`; `debugDescription` is how a value looks inside an Array,
Optional, Dictionary, tuple, struct field or enum payload):

| value | `print` | inside a container |
|---|---|---|
| `Point(x: 1, y: 2)` | `Point(x: 1, y: 2)` | `main.Point(x: 1, y: 2)` |
| `Wrapper(value: 1)` (generic) | `Wrapper<Int>(value: 1)` | `main.Wrapper<Swift.Int>(value: 1)` |
| `Shape.dot` | `dot` | `main.Shape.dot` |
| `.circle(radius: 2.0)` | `circle(radius: 2.0)` | `main.Shape.circle(radius: 2.0)` |
| `.word("hi")`, `.triangle(1.0, 1.0, 1.0)` | `word("hi")`, `triangle(1.0, 1.0, 1.0)` | `main.Token.word("hi")` |
| `Money` with `description` | `$5` | `$5` |
| `Optional(Point(…))`, `nil` | `Optional(main.Point(x: 1, y: 2))`, `nil` | the same |

Field and payload values always use `debugDescription`: strings and characters are quoted,
optionals show as `Optional(…)` or `nil`, and nested user types are module-qualified. This is
what real Swift does: `print([p])` gives `[main.Point(x: 1, y: 2)]`. The module is
`::rustyswift_rt::MODULE_NAME` (`"main"`), which is what `swiftc file.swift` uses when the file name
is not an identifier.

**How it plugs in.** `SwiftDescription` is already priority 1 of the `Describe` hook used by
`print` and interpolation, so a user type with an impl beats `Display` and `Debug`. The same goes
for `[Point]`, `Point?`, `[String: Point]` and tuples, because their impls need
`T: SwiftDescription`. The trait has defaults, so a user type overrides either `ts_reflect` or
`description`, never both:

```rust
pub trait SwiftDescription {
    fn description(&self) -> String { Mirror::render(self, false) }
    fn debugDescription(&self) -> String { Mirror::render(self, true) }
    fn ts_reflect(&self, m: &mut Mirror) { m.opaque(self.description()) }
    fn ts_type_name(n: &mut TypeName) where Self: Sized { n.name("_") }
}
```

### What the lowering emits

Implemented in `lower/describe.rs`: `compute_printable` runs once per file over every struct and
enum declaration (nested ones included) and computes the printable set as a greatest fixed point;
`description_impl` emits the impl after the type's `Display` impl. A memberwise argument for a
field typed by the struct's own parameter (`Wrapper(value: 1)`) is lowered without context, so
the literal is `Int` (it was an unsuffixed literal, which rustc made `i32`).

Emit **one** extra impl next to the derives for every `struct` and `enum` that already derives
`Debug`, that is, every type without a function-typed field. Paths are always global
(`::rustyswift_rt::…`). Labels are the Swift names, as written.

**Struct** `struct Point { var x: Int; var y: Int }`: list the stored properties in declaration
order, including `let` properties and properties with defaults. Leave out computed and `static`
ones.

```rust
impl ::rustyswift_rt::SwiftDescription for Point {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) { n.name("Point"); }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_struct::<Self>();
        m.field("x", &self.x);
        m.field("y", &self.y);
    }
}
```

A struct with no stored properties emits only `m.ts_struct::<Self>();`, which prints `Empty()`.

**Enum** `enum Shape { case circle(radius: Double); case rectangle(width: Double, height: Double); case triangle(Double, Double, Double); case dot }`:
- emit one arm per case, binding the payloads by reference (match ergonomics on `&self`);
- a labeled payload passes its label, and an unlabeled one passes `""`;
- `indirect` payloads (`Rc<…>`) are passed as the value inside (`&**x`);
- raw-value enums are the same, because Swift prints the case name, not the raw value.

```rust
impl ::rustyswift_rt::SwiftDescription for Shape {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) { n.name("Shape"); }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_enum::<Self>();
        match self {
            Shape::circle { radius } => { m.case("circle"); m.field("radius", radius); }
            Shape::rectangle { width, height } => { m.case("rectangle"); m.field("width", width); m.field("height", height); }
            Shape::triangle(__0, __1, __2) => { m.case("triangle"); m.field("", __0); m.field("", __1); m.field("", __2); }
            Shape::dot => { m.case("dot"); }
        }
    }
}
```

**Generic struct or enum** `struct Wrapper<T> { var value: T }`:
- the impl gets the type's own generics and where-clauses, including the implicit `Clone`;
- add `::rustyswift_rt::SwiftDescription` to **every** type parameter;
- `ts_type_name` adds one `n.arg::<P>()` per parameter, in order.

If a parameter is not printable, the impl simply does not apply, and printing falls back to
`Debug` as before.

```rust
impl<T: Clone + ::rustyswift_rt::SwiftDescription> ::rustyswift_rt::SwiftDescription for Wrapper<T> {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) { n.name("Wrapper"); n.arg::<T>(); }
    fn ts_reflect(&self, m: &mut ::rustyswift_rt::Mirror) {
        m.ts_struct::<Self>();
        m.field("value", &self.value);
    }
}
```

**`CustomStringConvertible`.** The type keeps its `impl Display`. The `SwiftDescription` impl
forwards to it, uses the type's own generics with no extra bounds, and gives the type name
without arguments:

```rust
impl ::rustyswift_rt::SwiftDescription for Money {
    fn ts_type_name(n: &mut ::rustyswift_rt::TypeName) { n.name("Money"); }
    fn description(&self) -> String { ::std::string::ToString::to_string(self) }
}
```

`debugDescription` defaults to `description`, so `[Money(cents: 5)]` prints `[$5]` and
`Optional(Money(…))` prints `Optional($5)`, as Swift does. The generated `Display` calls
`Self::description(self)`, which resolves to the user's inherent `description` before the
trait's.

For a type that also conforms to `CustomDebugStringConvertible`, add
`fn debugDescription(&self) -> String { Self::debugDescription(self) }`. For one that conforms
**only** to `CustomDebugStringConvertible`, also add
`fn description(&self) -> String { Self::debugDescription(self) }`, because `print` falls back
to `debugDescription`.

**When to emit nothing.** Emit the impl only when every stored property and payload type is
printable:
- builtin value types;
- `Array`, `Optional`, `Dictionary`, `Set` and tuples of up to 6 elements of printable types;
- generic parameters, which get the bound;
- crate structs and enums that get this impl themselves. Compute this as a fixed point, assuming
  the types being checked are printable, so recursive and `indirect` types work.

An `any P` field, a class reference or an unknown foreign type means no impl, and the `Debug`
fallback stays. `Error` enums get the impl too, so `print(error)` shows the case as Swift does.

**Errors held as `any Error` (#193).** An error type without its own `description` gets
`impl Display` = `::rustyswift_rt::SwiftDescription::description(self)` (it used Rust `Debug` before),
so `print(error)` shows `Oops(code: 1, msg: "x")` like Swift. Types that cannot have a
`SwiftDescription` impl keep the `Debug` text; `CustomStringConvertible` errors use their
`description`.

**Printing a generic value (#216, #233).** Swift prints any value; a Rust generic `T` only has the
methods its bounds give it. So a generic function that prints or interpolates a value whose type is
rooted in one of its own parameters (`T`, `[T]`, `T?`, or the associated type `C.Item` of a
requirement called on `c: C`, as in `c.item(at: i)` or `c.first`) gets the implied bound
`where T: ::rustyswift_rt::SwiftDescription`, which every printable std and user type implements. Each
printed expression is typed while the function is lowered.
- A pre-pass over the free generic functions finds the parameters printed directly, then follows
  calls that pass such a parameter on by name (`func twice<T>(_ x: T) { show(x) }`) to a fixpoint,
  so callers get the bound too.
- In the inherent impl of a generic struct or enum (#233), `Lcx::inherent_type_params` holds the
  type's parameters without a `CustomStringConvertible` constraint, and `func` adds them to the
  method's `own` set, so the bound goes on the method, not the impl (`Box<SomeClosure>` keeps its
  other methods). The syntactic pre-pass `describe::describe_methods` finds the methods that print a
  stored property or parameter rooted in `T`, and iterates over their callers (`show()`,
  `self.show()`) to a fixpoint.
- A parameter already constrained to `CustomStringConvertible` is left alone and uses `Display`.

**Deviations (printing generic values).**
- Implementations of protocol requirements cannot add bounds (a Rust trait impl method cannot be
  stricter than the trait); they still need `T: CustomStringConvertible`, and the diagnostic says
  so. A type's own `description` / `debugDescription` gets its bounds like any method (#397):
  `func` records them in `Lcx::description_bounds`, and `nominal` puts the same `T:
  SwiftDescription` predicates on the generated `Display` and `SwiftDescription` impls, which call
  it. A conditional `extension Box: CustomStringConvertible where …` puts its `where` clause there
  too. Its members go to the conditional inherent impl, as other conditional members do. Outside
  the condition the type has no `SwiftDescription` impl and prints through `Debug`.
- A method that calls only a printer the syntactic pre-pass did not find does not inherit the
  bound. Propagation through free functions covers parameters passed on by name.
- A type with no `SwiftDescription` impl (a struct with a function-typed field) cannot be passed to
  a generic function that prints its parameter.

**Caveat.** A user protocol with a `description`, `debugDescription`, `ts_reflect` or
`ts_type_name` requirement makes `x.description` ambiguous on a type that implements both traits,
unless the method is inherent. This is the same rule as for every runtime trait method name.

## Runtime API reached through the lowering (issues #17, #19, #22, #23, #24, #29, #46, #50)

The runtime implements the APIs below. Where the current lowering does not reach one yet, the
required emission is listed here and in a comment on the issue.

| Swift | emission | status |
|---|---|---|
| `Int(s)`, `Double(s)` (text) | `::rustyswift_rt::ts_convert::<i64, _>(s)`, unchanged; the result is `Option<i64>` for a `String`/`&str`/`Character` source (`ConvertFrom::Output`). Pass a place argument as `&x` so a `String` is not moved; `&number` converts too | works |
| `Int(s, radix: 16)`, `Int8(exactly: x)`, `Int(truncatingIfNeeded:)`, `Int(clamping:)`, `Double(exactly:)` | `i64::init___radix(s, 16)`, `i8::init__exactly(x)`, … (the lowering already emits these) | works |
| `String(255, radix: 2)`, `String(v, radix: 16, uppercase: true)` | `String::init___radix(…)`, `String::init___radix_uppercase(…)` | works |
| `x.rounded(.down)`, `x.round()`, `x.round(.up)` | arity renames `rounded`/1 → `ts_rounded_1`, `round`/0 → `ts_round`, `round`/1 → `ts_round_1`; `.down` → `::rustyswift_rt::FloatingPointRoundingRule::down` | works (a `.rule` argument of `rounded`/`round` resolves to `FloatingPointRoundingRule` unless a crate enum has that case) |
| `min(a, b, c)`, `max(a, b, c, d)` | `ts_min_3`, `ts_max_4` (free-function arity renames, 3 and 4 arguments) | works |
| `a &+ b`, `&-`, `&*`, `&<<`, `&>>`; `a &+= b` | `::rustyswift_rt::ts_wrapping_add(a, b)`, …; `::rustyswift_rt::ts_wrapping_add_assign(&mut a, b)` | works (`&<<`/`&>>` → `ts_masking_shl`/`ts_masking_shr`) |
| `x.addingReportingOverflow(y).overflow`, `.partialValue`, `quotientAndRemainder(…).quotient` | methods; tuple labels → `overflow()`/`partialValue()`/`quotient()`/`remainder()` (`SwiftPair`) | works |
| `Array(seq)`, `[T](seq)` | `::rustyswift_rt::ts_array(&seq)` (borrows; for a slice, `ts_array(&*ts_at(&xs, r))`); today `collect::<Vec>()` fails with "missing generics" | works (`[T](…)`/`[K: V](…)` construct like `Array<T>(…)`/`Dictionary<K, V>(…)`) |
| `Set(seq)`, `let s: Set = [..]` | `::rustyswift_rt::ts_set(&seq)`; a bare `Set` annotation → `HashSet<_>` (literals in a `Set<T>` slot already lower to `HashSet::from`) | works (a bare `Set` local takes its element type from the literal) |
| `s.insert(x)`, `s.union(t)`, `s.intersection(t)` | renames `insert`/1 → `ts_insert`, `union` → `ts_union`, `intersection` → `ts_intersection` (inherent `HashSet` methods win otherwise; `remove` → `ts_remove` is already renamed) | works |
| `subtracting`, `symmetricDifference`, `isSubset(of:)`, `isSuperset(of:)`, `isDisjoint(with:)`, `formUnion`, … | method calls (`SwiftSet`), arguments: any sequence of `T`/`&T` | works |
| `Dictionary(uniqueKeysWithValues:)`, `Dictionary(grouping:by:)`, `Dictionary(_:uniquingKeysWith:)` | `HashMap::init__uniqueKeysWithValues(…)` etc. (already emitted) | works |
| `d.merge(o, uniquingKeysWith: f)`, `merging` | `merge___uniquingKeysWith`; with a trailing closure it needs #26 | works |
| `xs.prefix(while:)`, `drop(while:)`, `split(separator:)`, `split(whereSeparator:)`, `chunks(ofCount:)`, `joined()` on `[[T]]`, `last(where:)` | method calls | works |
| `xs.reduce(into: 0) { $0 += $1 }` | the accumulator is `&mut U`: `$0 += $1` must lower to `*__0 += __1` | works (the closure's first parameter is in `deref_names`) |
| `xs + ys`, `xs += ys` (Arrays) | `::rustyswift_rt::ts_concat(xs, ys)`, `::rustyswift_rt::ts_concat_assign(&mut xs, ys)`; when an operand type is unknown: `(&&::rustyswift_rt::Plus::new(a, b)).ts_plus()` / `(&&::rustyswift_rt::PlusAssign::new(&mut a, b)).ts_plus_assign()`, which pick concatenation or `Add`/`AddAssign` | works for a known Array operand or an array literal (also nested in `+`); a named operand is passed as `&xs`. The `Plus` hook for two unknown operands is not emitted |
| `s + t`, `s += t` (String, `t` not a literal) | as above, or `a + &t` / `a += &t` | works |
| `String(chars)` | `(&&&::rustyswift_rt::StringInit(&chars)).ts_string()` for an unlabeled single argument: a sequence of `Character`/`char` is concatenated, anything else is described as before (`String(describing:)` stays on `Describe`); `String::from_iter(cs)` also works | lowering |
| `print(p)` for user types | the generated impl above (`lower/describe.rs`) | works |

**Later additions.**
- `SwiftArray::removeSubrange` (`Vec::drain`) and `replaceSubrange___with` (`Vec::splice`) take any
  `Range`/`ClosedRange`/one-sided range of indices; a range outside the array traps with
  `Fatal error: Array index is out of range` (#195). `String.removeSubrange(_:)` is a
  `SwiftStringMut` method on any range of character offsets, implemented as
  `replaceSubrange(r, with: "")`, and traps as that does (#210).
- `abs` on a borrowed value (#208): `SwiftAbs` has an associated `Output`, and
  `abs<T: SwiftAbs>(x: T) -> T::Output`. A blanket `impl SwiftAbs for &T` (`T: Copy`) returns the
  referent's `Output`, so `abs($0)` on the `borrowing Int` parameters of a `sort(by:)` comparator
  is an `Int`. Value impls keep `Output = Self`, so `abs(-7)` is still an `Int`.
- `nonzeroBitCount`, `leadingZeroBitCount`, `trailingZeroBitCount` (#214) are `SwiftInteger`
  methods on every integer type (`count_ones`, `leading_zeros`, `trailing_zeros`), returning `Int`;
  an unknown property of a builtin type already lowers as a method call. For zero,
  `trailingZeroBitCount` is the bit width, as in Swift.

## Values, copies and places

**`self` is a reference.** Inside a non-static, non-`consuming` method `self` is `&self` or
`&mut self`, so a `self` expression lowers to `(*self)`. Member access, comparisons and calls then
work as on a value: `self == .red`, `0..<self`, `self.x`. Where Swift copies `self` as a whole
(a `let`/`var` initialiser, a return value, an argument, an assignment's right side), the
lowering emits `(*self).clone()`. A value type is `Clone`, so this is the Swift copy.
A result that is a stored property of a borrowed `self` (`var title: String { name }`, a
subscript `{ i == 0 ? a : b }`, `return self.inner.label`, a branch of an `if`/`switch`
expression) is likewise `copy`, since it cannot move out from behind the reference (#348);
values of `Copy` types are left as they are (`copy_self_result`).
`self = …` in a `mutating` method assigns through the reference. Closures inherit this rule from
the enclosing method, since they capture the same reference.

**`consume x` always moves.** `consume` of a place (a variable, property or element) lowers to
the block `{ x }`, not to `x`. Rust's `_ = x` and `let _ = x` only read a place, so
`_ = consume r` used to leave `r` alive until the end of the scope. The block forces the move,
and the value is dropped at the end of the statement, as in Swift.

**The standard library does not consume.** Swift's standard library never consumes its
arguments, but a Rust call by value moves them. So a named argument (`w`, `self.items`) to a call
that is not a crate function (a runtime or std method, free function or initializer) is copied
with `.clone()` (`foreign_copy`) when its known type is one Rust moves: `String`, an Array, a
Dictionary, a `Set`, a `Range`/`ClosedRange`, a crate type, a generic parameter (which carries the
implicit `Clone` bound), or an Optional or tuple containing one. `seen.insert(w); unique.append(w)`,
`primes.union(odds)` and `out.append(x)` with `x: T` then work as in Swift. The index of a
standard-library subscript is copied the same way (`d[key]` and `s[range]` do not move `key` and
`range`). The search methods `contains`, `firstIndex(of:)` and `lastIndex(of:)` take
`Q: Borrow<Element>`, so a generic-typed argument to them is lent (`&x`) instead. Calls of crate
functions keep RustySwift's move semantics, so the user writes `copy x` there; a `for x in xs` loop
also still consumes `xs`.

**A forced optional in place position borrows.** `opt!` where `opt` is a place lowers, as a
place, to `(*opt.as_ref().unwrap())` (`as_mut` for a mutation), so it does not move the value
out of the optional. This covers:
- the callee of a call: `f!(x)` is `(*f.as_ref().unwrap())(x)`, and the stored closure stays in `f`;
- the receiver of a member access or method call: `opt!.member` reads in place, and a mutating
  call through such a chain (`best!.items.append(3)`) mutates the stored value;
- assignment targets: `x!` is place-like when `x` is (`is_place_like`), so `p!.best!.hours *= 7`
  is the place `(*(*p.as_mut().unwrap()).best.as_mut().unwrap()).hours`;
- `d[k]!.prop` on a dictionary of class references, which is `&(*ts_at(&d, k))`: the
  dictionary's trapping `ts_at` already reaches the stored reference, so reads, writes and `===`
  go through it.

`opt!` as a value (`let g = f!`) still moves, as every value does.

**Optional chaining.** The parser produces `Member(OptionalChain(a), b)` for `a?.b`. The
outermost postfix expression whose spine (members, calls, subscripts, `!`) contains an
`OptionalChain` is the *chain*. It lowers to a labeled block, and each `a?` on its spine to a
`match` that leaves it:

```
p.address?.zip?.count  →  'oc: { Some(match &(match &p.address { Some(v) => v, None => break 'oc None }.zip)
                                        { Some(v) => v, None => break 'oc None }.ts_count()) }
```

- The optional is matched by reference, so nothing is moved out of `p`. When the chain ends in a
  stored field, the value is `.clone()`d out (Swift copies).
- The result is wrapped in `Some` unless the last step is already optional (Swift flattens
  `a?.b` with `b: T?` to `T?`). With an unknown type it goes through `Promote`.
- The type environment types `a?` as the unwrapped type inside the chain, and the chain as
  optional (`type_of` vs `type_of_plain`). While a chain is being lowered (`Lcx::chain_tops`),
  its own steps are typed without the chain rule, and those lookups bypass the `type_of` cache,
  so the struct behind `a?[0]` is visible to field access.
- Every spine node of a chain is recorded in `Lcx::chain_tops`, so lowering a sub-expression of
  the spine (the receiver of `a?.b.f()`) does not start a new chain.

**Mutation through `?` and `!`.** An assignment target or a mutating call may go through
optional chaining or a force unwrap, as in Swift: `a?.b = v`, `a?.b += v`, `xs?.append(1)`,
`d[k]?[0].x *= 10`, `d[k]?.removeFirst()`, `x? += 1`, `x! += 10`.
- The assignment is lowered inside `'oc: { …; Some(()) }`, with the optionals matched as
  `&mut` places. A chain ending in a mutating method call (a standard-library mutating method or a
  crate `mutating func`) is lowered the same way.
- `d[k]?` in such a chain is `match d.get_mut(&k) { Some(v) => v, None => break 'oc None }`. A
  missing key skips the whole statement, as in Swift.
- `a?` as a place is `(*match …)`: the chain's match yields a reference to the payload, so
  `counter? += 1` assigns through it and `a?[0]` and `a?.f` project from it.

**Mutating calls through a subscript** (`a[i].append(x)`, `d[k, default: []].append(x)`,
`d[k]!.sort()`, `a[i].field.mutate()`): the receiver is lowered as a mutable place
(`(*::rustyswift_rt::Subscript::ts_at_mut(&mut a, i))`, `ts_at_default`, and for `d[k]!` the
dictionary's trapping `ts_at_mut`) instead of a `ts_get` copy, when the method is mutating. That
means a crate `mutating func`, or one of the standard library's mutating methods (`append`,
`insert`, `remove…`, `sort`, `reverse`, `formUnion`, `merge`, `toggle`, …).

**Generic values.** `some P` lowers to `impl P + Clone` in parameters and results, matching
generic parameters (implicitly `Copyable`); a `~Copyable` in the bounds suppresses the `Clone`.
Associated types get the implicit `Clone + 'static` bounds too (#305), so that an element of
`[C.Item]` can be copied out by index. This covers a crate protocol's `associatedtype`s and the
runtime `Sequence`/`AsyncSequence` `Element`. The runtime's blanket `Sequence` impl therefore
covers only `IntoIterator`s whose items are `Clone + 'static`; Swift values always are.
`Array(s)` for a generic `S: Sequence` is `ts_sequence_array(&s)`, which collects a copy of `s`.

**`d[k, default: v]` reads (#259).** Reading `d[k, default: v]` copies a named key, as `d[k]` does,
so the key stays usable. The place form, `d[k, default: v] += 1`, still takes the key, because it
may insert it.

**Appending an element (#334).** `s += words[i]`, with `s` a plain name and `words` a different
local `[String]` indexed by an `Int`, is `{ let __h = i; s += &*Subscript::ts_at(&words, __h) }`:
the element is borrowed, not copied first. The hoisted index is unobservable (a plain name has no
side effects), and the borrows cannot overlap. Other shapes keep `s += &ts_get(…)`.

**Liveness for implicit copies (`liveness.rs`).** Step 1 of the
[implicit copies proposal](design/proposals/implicit-copies.md). It changes no generated code;
`rustyswiftc --emit-implicit-copies` prints each copy the proposal would insert, as
``file:line:col: copy `x` (used later | not owned)``. It works on the syntax tree, in two passes:
- **Resolve.** A forward walk maps each identifier use to its binding. A property named without
  `self.` (`items` in a method) is a use of `self`; a local shadows it, and it shadows a
  top-level variable. A top-level variable read by a function is a global and is not tracked.
  It also records what each closure and local function captures, and what a `defer` reads.
- **Analyze.** A backward walk over each function, closure and the top-level code keeps the
  set of live bindings. Loops iterate to a fixed point. `break`, `continue`, `return`,
  `throw`, `guard … else`, `fallthrough` and `do`/`catch` take their target's live set. A
  `defer`'s reads and a local function's captures are live throughout; a `catch` body's are
  live throughout its `do` body.

A move is a by-value argument (not `print`'s), a binding, a `return`, a stored or assigned
value, an element of a tuple or collection literal, an operand of an arithmetic operator, a
`for` sequence (not `borrow xs`), a `switch` subject with an arm that binds (not a cast), an
`if let` initializer, `x!` as a value, and a subscript key. Each move is classified:
- *used later*: the binding is live after it (or in the next iteration), or it is the receiver
  of the same call (`b = b.combine(b)`);
- *not owned*: `self` in a non-consuming method (and its properties), an `inout` parameter, a
  captured variable inside the closure, a `for … in borrow` element;
- *last use*: the value moves.

`borrowing`/`consuming` parameters, a `consuming` method's `self` and `consume x` are never
reported (SE-0377). The analysis has no types, so it also reports moves of `Copyable` values
and of computed properties; the lowering filters those.

**Implicit copies (`lower/copies.rs`), on by default.** Steps 2 and 4 of the proposal. The
compiler runs the analysis over the file and makes the lowering copy a moved expression
(`.clone()`, as `copy x`) when it is used later or not owned. `rustyswiftc --no-implicit-copies`,
or `RUSTYSWIFT_IMPLICIT_COPIES=0` (which reaches `rustyswift build`), turns this off, with C1 and
C2 below: nothing here runs, every move is explicit, and a use after a move is rustc's E0382
(`--implicit-copies` is still accepted, and the last of the two flags wins). Explicit `copy`,
`consume`, `borrowing` and `consuming` mean the same in both modes. The lowering uses the types
it knows to decide:
- a `Copyable` value (a number, `Bool`, a `Copyable` struct) is not copied;
- a `~Copyable` value is never copied, so its move stays an error, as in Swift;
- a function value is copied only from a stored property (an `Rc<dyn Fn>`), or as an `@escaping`
  parameter, which is then held as a shared closure (`ts_shared_fn`, as for `copy f`, #396). An
  `impl Fn` cannot be cloned;
- a computed property returns a new value, so reading one copies nothing;
- a class reference passed from a variable to a call is copied even at its last use. The
  variable keeps its reference until its scope ends or it is reassigned, as Swift's lexical
  lifetimes do; a `weak` reference elsewhere would otherwise see the object freed early
  (`148_observer_weak_box`);
- an argument for a `borrowing` parameter is not moved, and an expression the lowering copies
  already (`Clone::clone(&self.left)`) is not copied twice;
- a `move` closure (an escaping closure, a task) gets `let x = x.clone()` before it for each
  capture used after it is created, in a later iteration of a loop included. A captured
  function value is copied too: an `Rc`/`Arc<dyn Fn>` handle, or a closure left unboxed, which
  is `Clone` when its captures are. An unannotated local closure (`let f = { … }`) that reads a
  local and that a task the rest of its block starts uses is itself a `move` closure that copies
  what it captures, since the task outlives the block (`stmt.rs`, `closure_for_task`). `async
  let x = e` is a child task's closure too: what `e` reads and is used afterwards is copied
  (`liveness.rs`, `async_let_copies`).

A `switch` or `if case` over a place the function does not own (`switch self`) matches it in place
and copies each binding that is moved, not the whole value. A tuple subject (`switch (a, b)`) is
matched element by element: an element the function does not own binds borrows. With an unknown
type the move is copied, unless it is a function value (an `impl Fn` cannot be cloned) or its
last use. A payload-less enum and an `Error` existential are not copied (the first is `Copyable`,
the second is not `Clone`). A `Sequence`'s `self` in its own iterator methods is never copied.
An argument borrowed for a `borrowing` parameter of a call that also passes its root `inout`
(`f(&xs, xs.count)` with `xs` borrowed) is a copy, as Swift's exclusivity requires.

**The `implicit-copy` lint.** Allowed by default. `-W implicit-copy` reports each inserted copy
as a warning (`-D implicit-copy` as an error, and `-A`, `--warn=`, `--deny=` and `--allow=` are
accepted too; `RUSTYSWIFT_IMPLICIT_COPY_LINT=warn|deny|allow` reaches `rustyswift build`). The
diagnostic points at the copied expression, says why (`xs` is used again later; it is not owned here; it is a class reference the variable
keeps; a closure gets its own copy; a loop iterates a copy) and suggests
`copy xs`, which makes the copy explicit and silences it. It covers the copies of moved
expressions, the copies a borrowed `for` loop makes of its elements, the copies made before
an escaping closure for its captures, and the borrow-and-copy of an argument passed with its
root `inout`. Copies the lowering makes in either mode (a `Copyable` value, the copies it
writes for its own reasons, such as `Clone::clone(&self.left)`) are not reported. Only the
final lowering reports; the C2 trial lowerings do not.

**The `unneeded-copy` lint.** Allowed by default, with the same flags (`-W unneeded-copy`, …,
`RUSTYSWIFT_UNNEEDED_COPY_LINT`). It reports an explicit `copy x` that copies nothing the program
needs, with a fix that removes `copy`:
- `copy x` passed to a `borrowing` parameter, declared or inferred (C2). The lowering lends `x`
  itself (`f(&x)`, not `f(&x.clone())`), unless `x` is a global or the same call passes `x`
  `inout`, where the copy keeps the borrows apart;
- `copy x` of an owned local at its last use (`liveness::Analysis::last_copies`): `x` could
  move. The copy is still made, so a class object's lifetime does not change.

It exists to clean up code written for `--no-implicit-copies`. A `copy` that the `implicit-copy`
lint suggests is never reported: that copy is needed.

**Borrowed `for` loops (C1).** By default, `for x in xs` borrows `xs`, as
`for x in borrow xs`, when all of these hold:
- `xs` is used again after the loop, in the loop, or is not owned (`self.items` in a method);
- the body does not change it: no assignment into it, no `&xs`, and no mutating method called on
  it (the program's own `mutating func`s, and the standard library's: `append`, `remove`, `sort`,
  …);
- it is a place of its own: a `let`/`var`, a parameter, or a stored property of `self` (a pattern
  binding may already be a reference into its matched value). A computed property returns a new
  value, which the loop may as well consume;
- it is not a variable a closure captured. An async closure's future cannot borrow from the
  closure, so the loop iterates a copy.

The loop's element is then a borrow, and a move of the element is a copy. The liveness analysis
decides in two runs: the first finds these loops, and the second treats them as borrowing, which
makes their elements borrowed. Borrowing a sequence rather than moving it only adds a use of it,
so the second run does not change the decision. A generic collection and a range are not consumed
by a loop anyway, so they iterate as before. `--emit-implicit-copies` prints these loops as
``borrow `xs` (for loop)``.

**`switch` in place.** A `switch` over an owned local variable that is used again after it is
matched in place (`match &s`), as a borrowed loop's sequence is, instead of matching a copy of the
whole value (`match s.clone()`): its bindings are borrows, and each binding that is moved is
copied. The same two runs decide it (the subject is in `borrowed_fors`), with the loop's
conditions: the variable is a `let`/`var` or parameter of the same function, and no arm changes
it. A `switch` with a `var` binding or a cast pattern matches a copy, as before. A `switch` at
the variable's last use moves it, and the bindings own their parts.

**Inferred `borrowing` parameters (C2).** By default, a parameter that the function only
reads is lowered as if it were declared `borrowing` (`&T`), so its callers pass a borrow, not a
copy. The inference asks the lowering itself rather than repeating its rules:
1. `param_candidates` (`copies.rs`) picks the owned parameters that could be borrowed (below).
2. Each candidate is declared `borrowing` in a copy of the file, and the liveness analysis treats
   it as borrowed but not explicit: a move of it, of a part of it (`p.name`), or of a binding
   that borrows from it (a `switch` over it, a `for` loop over it) is a copy, marked with the
   parameter it comes from.
3. A trial lowering of that file records each candidate it had to copy (`param_copies`): one
   that is stored, returned, captured by an escaping closure, or passed to an owned parameter.
   Those become owned, and the trial repeats, since a newly owned parameter can turn an argument
   of its callers into a copy. It stops when no candidate is copied, or after
   `MAX_INFER_ROUNDS` trials (the copies left are correct, only slower).
4. The real lowering compiles the file with the remaining candidates declared `borrowing`.

A parameter can then be passed on to another inferred one without a copy. The candidates are the
owned parameters of functions and of struct and enum methods, with no default value and not
variadic, whose type is copied by `clone()`: a `String`, an array, a dictionary, a `Set`, or the
program's own non-`Copyable` struct or enum. These stay owned, as declared:
- initializers (they store their arguments), subscripts and accessors;
- members of classes, actors and protocols, and methods named like a protocol requirement (a
  witness's signature is the protocol's);
- `public` and `open` functions: a library's interface keeps its declared conventions, so its
  clients agree with it;
- `async` functions, operators, and functions used as values (`xs.map(f)`).

`tests/implicit_copies/run.sh`, run by `tests/run.sh`, checks the default mode on Swift as
written. It rewrites each conformance program that uses an ownership spelling as plain Swift
(`strip.py`), compiles it, and compares the output with Swift's. Known failures are in its
`xfail.txt`. The conformance corpus and `tests/run` keep their explicit spellings and run in
the default mode too; `tests/fail` programs that test the explicit model's errors pass
`--no-implicit-copies` in a `// flags:` header, and so do book samples marked
`swift,fail,explicit` (`swift,fail,lint` passes `-D implicit-copy`).

## Evaluation order

Swift evaluates operands left to right, and evaluates a call's arguments, and an assignment's
index and value, before the write access to the receiver begins. Rust evaluates the right-hand
side of a primitive compound assignment before the place, and its two-phase borrows cover only
some autoref method calls (not calls through `DerefMut` such as `Vec` → `[T]`, nor the explicit
`&mut a` of `SubscriptSet::ts_set`). The lowering restores Swift's order by binding operands to
`let __hN = …;` temporaries first (*hoisting*):

- **Arguments that read the receiver.** When a mutating method's argument, or a subscript
  assignment's index or value, reads the receiver's root (`a.swapAt(0, a.count - 1)`,
  `a[1] = a[0]`, `memory[0] = pop()` and `out.append(pop())` in a `mutating` method), those
  operands are hoisted. The check (`expr_mentions`) is syntactic and conservative: any mention of
  the root name, a member name on the path, or `self` counts, and a call of a lower-case bare name
  counts as a possible read of `self` (an implicit-self method). A free function call in that
  position is hoisted too, which does not change the order of evaluation. Closure arguments are
  never hoisted, because their parameter types come from the call.
- **The index before the value.** A subscript assignment whose index mentions the root of the
  (place) value it moves hoists the index first (`items[p.sku] = p`). In a class property
  assignment (`self.items[k] = v` in a class) the indices are hoisted before the value in every
  case.
- **Indices on the spine of a target.** `a[index()] += value()` binds the index first when it is
  not a literal or a plain name (`is_simple_index`):
  `{ let __hN = index(); (*ts_at_mut(&mut a, __hN)) += value() }`. The same holds for a target
  that is a member access whose spine holds a subscript with a computed index
  (`runs[runs.count - 1].count += 1` goes through `hoist_indices`), and for nested subscripts.
  Indices that read nothing (literals, negated literals, labeled arguments such as `default:`)
  are left in place. Plain `=` through `ts_set` already evaluates its arguments left to right.
- **A call of a function-typed parameter whose arguments mention it again** (`f(f(x))`) binds the
  arguments first, since an `FnMut` call borrows `f` mutably.
- **`return v` under `defer`.** `return v` is `{ let __ret = v; deferred…; return __ret }`, so the
  value is computed first. When the root name of the returned place (`log`, `self`, `x.field`'s
  `x`) appears in a pending deferred block of the function, the value is lowered as `copy v`, so
  the deferred code sees the variable, as in Swift (which returns a copy). The check is a
  syntactic over-approximation; an extra copy is never observable.

- **An `inout` argument and a read of the same variable in one call (#213).** Swift evaluates
  every argument before any `inout` access begins, so `reverse(&a, 1, a.count - 1)` is legal; Rust
  takes `&mut a` first and keeps it while the later arguments run. When a call has an `inout`
  argument rooted at `a`, every other argument that reads `a` (and is not a closure) is hoisted:
  `match (a.count - 1,) { (__arg0_2,) => reverse(&mut a, 1, __arg0_2) }`. The `match` keeps
  temporaries alive for the whole call; nested calls hoist into their own `match`. The hoisted
  arguments run before earlier non-hoisted ones, but they only read the variable, so nothing
  visible changes.

**Computed indices of mutating accesses (#264).** `rows[rows.count - 1].append(x)` is
`(*{ let __h = rows.ts_count() - 1; Subscript::ts_at_mut(&mut rows, __h) })`: the index is
evaluated before `&mut rows` is taken, as Swift evaluates it. An explicit `&mut` argument is not a
two-phase borrow, so reading `rows` in the call's arguments conflicted. Integer literals and plain
names are passed directly.

## Closures and captures

**Two representations.** A function type in parameter or return position is an
`impl FnMut(A) -> B`; everywhere else (a variable, property, array element, dictionary value,
enum payload, or the result of a lowered function type inside a closure) it is a shared
`Rc<dyn Fn(A) -> B>`. Swift closures are reference types, so copying a stored closure shares it,
and arrays of closures can be copied and mapped.

**Parameters are `FnMut`.** A function-typed parameter is `impl FnMut(A) -> B`, and its binding is
`mut` (stripped again on declarations without a body: protocol requirements and the signatures of
an extension trait). A non-escaping closure argument may then change what it captured
(`runTwice { hits += 1 }`), as in Swift. Every runtime method already takes `FnMut`, so a
parameter can be passed on to them.

**Passing a parameter on lends it.** A function-typed parameter `f` passed on is lent, not moved:
to a crate function's function-typed parameter as `(&mut f as &mut dyn FnMut(A) -> B)`, to a
standard-library method (`xs.map(f)`) as `&mut f`. `&mut f` alone would make a recursive function
(`walk(l, f); walk(r, f)`) instantiate itself with `&mut F`, `&mut &mut F`, … forever. The cast
gives every level the same type, so it instantiates once, at the cost of one dynamic call per
forwarding level. A parameter passed to a generic parameter (`compose(f, g)`) still moves.

**`let` closures.** An unannotated `let` whose value is a closure literal, or whose type the
environment knows is a function type, or that is initialized by a call of a crate function whose
declared result is a function type (`let add2 = makeAdder(2)`, `let h = compose(f, g)`), is an
`impl FnMut` bound `let mut` (`FnCtx::impl_fns`). Swift's `let` constant closures that mutate
their captures then work; `unused_mut` is allowed. An annotated `let f: (Int) -> Int` is an
`Rc<dyn Fn>`, unless its initializer is a closure literal that changes a variable it captures
(`let incr: () -> Int = { counter += 1; return counter }`, `Lcx::closure_mutates_captures`): an
`Rc<dyn Fn>` owns its captures and cannot change them, so that one is lowered like the
unannotated form, with the annotation typing its parameters.

**From one form to the other.** A *Rust closure value* (`Lcx::impl_fn_value`) is a
function-typed parameter, such an `impl FnMut` local, the name of a crate function, a call of a
crate function whose declared return type is a function type, or a function-typed property read
through its getter (`Lcx::fn_property_getter`: a computed property, or a protocol requirement read
from `any P`, a generic `T: P` or `self` in a protocol extension; #395).
- Lowered against a stored function type (`Rc<dyn Fn>`, also inside `T?`), it becomes
  `::rustyswift_rt::ts_shared_fn<N>(v)` (runtime `shared_fn.rs`; N = 0…6 parameters), which moves the
  closure into a `RefCell` and returns an `Rc<dyn Fn>` that calls it. A returned closure that
  changes its captures (`makeCounter`) keeps its state after it is stored.
- A closure literal in a stored position is `(Rc::new(move |a: A| …) as Rc<dyn Fn(A) -> B>)`, with
  its parameter and return types spelled out. Inside a closure literal, a function-typed result is
  the stored form, so a closure that returns a closure literal boxes its tail expression or
  `return` value (`FnCtx::boxed_ret`).
- A stored closure passed to an `impl FnMut` parameter or as the closure argument of a
  standard-library method (`xs.map(square)`) is wrapped as the Swift closure `{ square($0, …) }`
  (arity from the expected type, else from the value's type). The same goes for a stored closure
  reached through implicit `self` (`staff.filter(filter)`). An identifier naming a stored closure,
  lowered against a stored function type, is `Clone::clone(&f)`, a second reference.
- `sorted(by:)`, `sort(by:)`, `min(by:)` and `max(by:)` with a function value (not a literal or
  operator) get an adapter, because the runtime passes `&T`:
  `{ let mut __cmp = v; move |__a: &_, __b: &_| __cmp(Clone::clone(__a), Clone::clone(__b)) }`.
  A Rust closure in a local is borrowed (`&mut v`), so it stays usable after the call.
- `xs.reduce(initial) { acc, f in … }` over an array of closures lowers the initial value as a
  stored closure and passes the combining closure unboxed, with expected type `(F, F) -> F`, so
  its result is stored through `ts_shared_fn<N>`.

**`@escaping`.** An escaping function-typed parameter is `impl FnMut(A) -> R + 'static`. A closure
literal passed for it is a `move` closure, a Rust closure value moves in as it is, and a stored
closure is copied into a `move` closure: `{ let __f = Clone::clone(&v); move |__a0| __f(__a0) }`.
This holds for generic and non-generic parameters alike. A returned function type is an
`impl FnMut(..) + 'static` and the returned closure is `move` (#395). Captures are copied, so the
closure owns them, and the `'static` bound lets the caller keep the closure after the borrows the
call took end: edition 2024 return-position `impl Trait` captures `&self`, and the alias bound
releases it. A function that returns such a value it did not create (`return listener.accepts`,
`return f.negated()`, `Lcx::borrowed_fn_value`) returns it boxed as `Box<dyn FnMut(..) + 'static>`.
The unsizing cast drops the lifetime that the getter's opaque type names. A stored property that
witnesses a function-typed requirement has a getter returning `{ let f = copy self.p; return { a
in f(a) } }`, which does not borrow `self`. An `@escaping` parameter the body copies (`copy
change`) is shared at function entry, as below (#396).

**Captures.** A closure borrows its captures if it does not escape and moves them into itself if
it does; there are no shared capture boxes. A stored closure can run many times, so it must not
give away what it captures:
- A boxed closure literal created inside another closure body (`{ a in { b in f(a, b) } }`)
  captures copies: `{ let f = Clone::clone(&f); let a = Clone::clone(&a); move |b| … }`. Inside
  it, a read of a captured non-function value is `Clone::clone(&a)` (`FnCtx::clone_caps`).
- An `@escaping` function-typed parameter that a closure inside a closure reads is shared at
  function entry (`let f = ::rustyswift_rt::ts_shared_fn<N>(f);`), and each inner closure clones the
  `Rc`. The function's type parameters get a `'static` bound, as the shared closure owns what it
  holds.
- A struct or enum with function-typed stored properties or payloads derives `Clone` (stored
  closures are `Rc`s) but not `Debug`, so nested closures copy such captures like any other value.
- Capture-list entries are always captured. `{ [r] in 42 }` binds `let r = r.clone();` before the
  closure, and the body starts with `let _ = &r;` for every entry (including `__self`,
  `__weak_self`, `__unowned_self`), so a `move` closure owns the entry even when the body never
  names it. This is the statement rustc's own edition-2021 migration inserts for the same purpose.
- `[weak s]` / `[unowned s]` captures are tracked per closure. A pattern binding of the same name
  (`if let s`, `guard let s`) makes `s` the strong local; `scope_save`/`scope_restore` save the
  table, so after an `if let s { … }` scope `s` is the weak reference again, while `guard let s`
  shadows it for the rest of the closure, as in Swift. A shorthand `guard let s` types the binding
  with `type_of(s)` (`S?` for a weak capture).

**Closure parameter types.** A closure's parameter types come from its expected function type.
Beyond that:
- The closure argument of a standard-library method on an Array whose element is a class, a
  labeled tuple or a crate value type (`books.map { $0.title }`, `rows.map { $0.name }`,
  `path.map { $0 * $0 }`) has its parameters typed as the element (`Lcx::closure_param_hint`).
  For other value elements the runtime passes `&T` to some closures, so no hint is given.
- For a closure passed to a generic crate function, the type parameters are bound from the other
  arguments' types (an `inout` argument counts as its value's type), and from the call's expected
  result type; the bound types are substituted into the closure's parameter types, which are then
  spelled out (`|__dollar0: String|`). Unbound parameters stay `_` for rustc.
- Each closure without named parameters starts without the enclosing closure's `$0` types, so in
  `{ $0.map { $0 + 1 } }` the inner `$0` is not the outer array.
- A closure over a sequence of tuples may name the components separately
  (`zip(a, b).map { $1 - $0 }`, `dict.forEach { (k, v) in … }`). For the standard-library methods
  that pass one element at a time (`ELEMENT_CLOSURE_METHODS`) a closure with two or more parameters
  lowers to one tuple pattern `|(x, y)| …`. Methods whose closure really takes two arguments
  (`sorted(by:)`, `reduce`) and closures passed to user functions are left alone.
- `reduce(into:)`'s accumulator is `&mut U`, so `$0 += $1` lowers to `*__0 += __1`.
- A one-expression body whose closure returns `Void` discards its value (`{ v; }`), as Swift
  does: where the expected function type says `Void` and the call's type is known not to be, and
  where the closure's type comes from the standard library rather than from an index entry
  (`Lcx::closure_void_ret`: the closure of `forEach`, and a task group's `addTask` when the
  group's children are `Void`): `xs.forEach { continuation.yield($0) }`.

**Operator references** (`reduce(0, +)`, `sorted(by: <)`) are `|__lhs, __rhs| __lhs + __rhs`; the
callee's signature types the closure (comparators receive `&T`, which compare as `T`).

**Nested functions that capture.** A nested `func` whose body names a local or parameter of the
enclosing function is lowered as `let name = { (params) -> R in body }`, a closure, and calls go
through the local-function path. Generic, variadic, `inout` and default-argument functions stay
`fn` items. A recursive one cannot be a closure, so it is lifted (`lifted.rs`): it stays a nested
`fn` item that takes each captured variable as one more parameter (`inout` when its body changes
the variable, `borrowing` otherwise), declares the enclosing scopes' generic parameters again when
it names one, and every call passes the captures on (`visit(m)` → `visit::<G>(m, borrow g, &seen,
&out)`). The extra parameters keep the captured names, so the body is lowered unchanged. A
captured function value (a closure parameter, a local closure) is lent `inout`, since calling a Rust
closure takes `&mut`. Functions that use `self` are not lifted; an `async` one is (an `async fn`
that takes its captures `inout`). A call passes the captures
by name, so it checks that each still means the captured declaration (`FnCtx::binding_gen`, a
number per binding, saved and restored with the scope): a local of the function's own name declared
later is called instead, and a local that shadows a capture at the call is an error. A nested
function or closure that calls a lifted one captures what it passes on.

**`callAsFunction`.** A call whose callee is not a type or member, and whose value's type is a
crate type with a `callAsFunction` member (its own or a protocol's), lowers as the method call
`f.callAsFunction(args)`, labels included.

**Function-type aliases.** Generic `typealias`es expand in `norm_ty`
(`Comparator<Int>` → `(Int, Int) -> Bool`), so an alias in parameter or return position is an
`impl FnMut`, like the type it names. The `type_alias_bounds` lint is allowed, because aliases carry
the implicit `Clone` bounds.

**Closure parameter types from the receiver (#197, #209).** The parameter-type hint for closures
passed to element-wise standard-library methods (`map`, `filter`, `sorted`, `reduce`, …) covers
every known element type, so `["q"].map { $0 + $0 }` knows `$0: String` and `+` concatenates. A
`String` receiver hints `Character` (`w.map { $0.isLetter ? $0 : " " }`); the emitted parameters
stay `_`. Closures over an Array of existentials (`animals.map { $0.intro() }`) know their
parameter's type too (#198).

**Closures inside tuples (#207).** `norm_ty` normalizes tuple elements, so a function-type alias
inside a tuple (`[(String, Rule)]`) is a closure. A struct with such a field derives only `Clone`,
like one with a closure field. Calling a tuple element that holds a closure (`r.1(x)`, or
`r.apply(x)` on a `(name: String, apply: Rule)`) is `(r.1)(x)`, since Rust would read `r.1(x)` as a
method call.

**Initializers storing a closure parameter (#215).** A function-typed parameter of a method is an
`impl FnMut` listed in `FnCtx::fn_params`, so storing it (`self.f = f`, `handlers.append(f)`) wraps
it with `ts_shared_fn<N>` into the stored `Rc<dyn Fn>`. Struct, enum and class initializers now fill
that list too.

**Closure fields over a struct's parameter (#234).** In the memberwise initializer, a
function-typed field that mentions the struct's parameters (`f: (K) -> Int`) is lowered against the
field type with the parameters substituted by the explicit arguments (`S<String>(f:)`) or `_`. The
closure is wrapped as a stored closure, and rustc infers `K` from an annotated closure
(`S(f: { (x: Int) in … })`).

**Returning different closures (#218).** A function whose result is a function type returns
`impl FnMut(A) -> R`, one opaque type, but Swift lets each `return` hand back a different closure.
When the body has more than one `return`, each returned value is
`Box::new(v) as Box<dyn FnMut(A) -> R + '_>`: one type that still implements `FnMut`, so the
signature and callers are unchanged. A body with one `return` or one expression allocates nothing.
As for a shared closure parameter (#163), the function's own type parameters get a `'static` bound,
since a boxed closure owns its captures; the `'_` lets a method's closure keep the receiver's
lifetime. `return` sites are counted syntactically: closures and nested functions are not counted;
`if`, `switch`, `guard`, loops and `do`/`catch` are.

**Deviations.**
- Captured variables are not shared between the closure and its context; a closure that mutates
  its captures borrows them mutably while it is alive.
- Calling a shared closure while that same closure is running (direct recursion through a stored
  closure) traps with an exclusivity message. Swift allows it.
- A captured value whose type is not `Clone` (one holding an `any P`) in a nested stored closure is
  a compile error.

## Errors

**Representation.** `throws(E)` is `Result<R, E>`; untyped `throws` and `rethrows` are
`Result<R, Box<dyn std::error::Error>>`. `Error` written as a type (with no crate type of that
name) means `any Error`, `Box<dyn Error>`, so `Result<Int, Error>` is
`Result<i64, Box<dyn Error>>`. `throw e` is `return Err(From::from(e))`.

**`try`.** `try e` applies `?` to each call inside `e` that is known to throw, not to the whole
expression: a crate function or method declared `throws`, a method called through implicit `self`
that throws (`try -eval(3)` is `-(self.eval(3)?)`), or a local of a throwing function type. With an
unknown callee `?` goes on the outermost call. Under `try!` each such call is `.unwrap()`ed; under
`try?` the operand is a labeled block `'try: { Some(…) }` and each call is
`match call { Ok(v) => v, Err(_) => break 'try None }`. A `try!`/`try?` over a single call keeps
`.unwrap()` / `.ok()`. Top-level code (the synthesized `main`, `FnCtx::top_level`) lowers a `try`
outside a `do` to `::rustyswift_rt::ts_try_top(call)`, which traps with Swift's
`Fatal error: Error raised at top level: …`.

**`rethrows` and throwing closures.** A `rethrows` function lowers like `throws`, and the index
records `FuncInfo::rethrows`. A call of one outside any `try` operand (`FnCtx::any_try`) is
`.unwrap()`ed: Swift only allows that when the closure arguments cannot throw, so it never traps.
A closure literal lowered against a throwing function type is a throwing closure even without
`throws` in its signature: its value is `Ok(…)` and `throw` inside it returns `Err`. A crate
function that does not throw, passed for a throwing function type, is wrapped as `{ double($0) }`,
which the closure lowering turns into `Ok(double(…))`. A standard-library algorithm with a throwing
closure inside `try` either wraps the closure in a runtime adapter (`map`, `filter`, …:
`try_closure_shape`, `ts_try_*`) or calls the algorithm's throwing twin in the core
(`sorted(by:)`, `reduce`, …: `rethrows_twin`, `stdlib/Rethrows.swift`); see
[decisions/rethrowing-closures.md](design/decisions/rethrowing-closures.md).

**`do`/`catch`.** A `do` is a labeled block producing a `Result`, plus a `match` on it.
- **Its error type.** A `do` whose clauses match error cases (`catch E.bad(let n)`, `catch .bad`)
  passes the errors of its `try`s through unchanged, so its error type is the callee's. A `do`
  whose clauses are all catch-alls is typed `E` when every plain `try` in the body covers at least
  one call declared `throws(E)` (the same `E`) and no untyped or `rethrows` call, and the body has
  no `throw` statement outside closures. The catch-all `error`, or `catch let e`, is then bound
  with type `E`, so `switch error { … }` resolves its implicit members and is exhaustive.
  Otherwise the `do` catches `any Error`.
- **The catch chain.** Each run of clauses of one enum type `E` (the pattern's type, or the enum
  that owns a `.case`) lowers to
  `match (&::rustyswift_rt::Catch::<_, E>::new(err)).ts_catch() { Ok(P) if where => …, __o => rest }`.
  The runtime picks the method by autoref specialization: for an `E` it is `Ok(e)` (`CatchSame`),
  for a `Box<dyn Error>` a `downcast` (`CatchDyn`). `rest` turns the error back into the `do`'s
  error type (`ts_uncatch`) and continues with the next clauses: another type, a catch-all, and
  finally a rethrow to the enclosing `do` or function. With nowhere to rethrow, the end of the
  chain is `ts_unhandled(err)`, a trap; a typed `do` with exhaustive clauses never reaches it.
- **`catch let e as T` and `catch is T`** on crate types join the same chain: each clause in order
  downcasts the untyped error with `Catch::<_, T>`; `let e as T` binds the downcast value and
  `is T` is a wildcard. They can be mixed with case patterns of named error types and catch-alls.
- `catch .a, .b` lowers to one arm per pattern, each with a copy of the body.
- When the `do` body ends in `return` or `throw`, its block's `Ok` type is
  `std::convert::Infallible` and its arm is `Ok(n) => match n {}`, so a `do`/`catch` whose clauses
  all return can be a function's last statement.

**`Result`.** `Result { try f() }` and `Result(catching: { … })` lower to
`::rustyswift_rt::ts_result_catching(|| …)`, whose closure is `() throws -> _`. `Result<Int, E>.success(v)`
and `.failure(e)` are `Result::<i64, E>::Ok(v)` and `Err(e)`. `.success(v)` and `.failure(e)`
against an expected `Result<T, E>` lower their payload against `T` or `E`, so with `E = any Error`
a concrete error is boxed. The runtime implements `SwiftDescription` for `dyn Error` using
`Display`, so a `Result<T, any Error>` prints.

**`try` over a throwing initializer's member chain (#192).** A call of a type whose initializer
with the call's labels throws is a known throwing call. `try`/`try!`/`try?` over an expression that
contains one marks that call (`?`, `.unwrap()`, or a labeled block yielding `nil`), not the whole
expression, so `try! Name(parsing: s).text` unwraps the initializer's result, then reads `.text`.

**Protocols that refine `Error` (#227).** A struct or enum conforms to `Error` when any protocol it
conforms to has `Error` among its transitive conformances (`owners_for`), as with
`struct NotFound: HTTPError`, `protocol HTTPError: AppError`, `protocol AppError: Error`. It then
gets the `Debug`/`Display`/`std::error::Error` impls, as with a direct `: Error`.

**Deferred initialization through `do`/`catch` (#255).** A `do` whose body completes leaves the
whole `do`/`catch` at once (`break 'done`, the user's label if the `do` has one) instead of
yielding `Ok(())` to the error match, so the inner labeled block only produces errors. When every
clause leaves the scope (`return`, `fatalError`, `throw`), the match diverges and rustc sees that a
deferred `let` assigned in the body is initialized after the `do`
(`let x: [Int]; do { x = try load() } catch { return }; print(x)`). A `break` to the user's label
from the body still leaves the same block.

**Generic error types (#260).** `Display` for a generic error type carries
`where Self: SwiftDescription + Debug`, and `std::error::Error` carries `where Self: Debug + Display`,
so `enum E<T>: Error` is an error for every printable `T` (every RustySwift type). `catch E.case` builds
its matcher as `Catch::<_, E<_, …>>`, one inferred argument per generic parameter
(`Index::enum_generics`); with typed throws they come from the thrown type, with untyped `throws`
from the patterns, and a clause that leaves them unknown is a rustc inference error.

**`Error` as a type (#271).** `norm_ty` maps the bare `Error` (no crate type of that name) to
`any Error`, so every expected-type path boxes a concrete error as for `any P`: `let e: Error? = E.a`,
`errs.append(E.a)` into `[Error]`, `E.a` passed to an `Error` or `Error?` parameter. Before, only the
spelled-out `any Error` was boxed. `foreign_copy` no longer copies `T.member` when `T` names a type
(a new value, not a place; the copy landed on the boxed result). A `var` with an optional
annotation and no initializer starts as `nil`, as in Swift: locals get `None` (`stmt.rs`), and the
driver gives top-level variables a `nil` initializer before indexing so a global cell gets one. A
`let` gets no implicit `nil`.

**Deviations.**
- A boxed error prints its description, `failure(timeout)`; Swift prints the dynamic type,
  `failure(main.NetError.timeout)`.
- Typed `do` inference is narrower than Swift's: a body that throws `E` from its own `throw`
  statement, or calls an unknown callee, catches `any Error`.
- A `where` on an `as` clause reads the owned binding in place. A case pattern whose type cannot
  be named (`catch .x` when several enums have `x`) cannot be mixed with `as` clauses; write
  `catch E.x`.
- A generic error type requires its parameters to be printable (`SwiftDescription + Debug`);
  Swift requires `Sendable` (#260).

## Protocols, extensions and dispatch

**Traits and impls.** A protocol is a trait (`associatedtype` → `type`); a protocol extension's
members are default methods. A type's members that witness a requirement of a conformed protocol
go into `impl P for T`; the rest stay in the inherent impl. Conforming to a refined protocol
(`struct E: Greeter`, `protocol Greeter: Named`) also implements every crate protocol it
inherits, transitively, for structs and classes alike.

**Static dispatch of extension-only members.** A method or computed property declared only in a
protocol extension (not a requirement) is dispatched statically, as in Swift. It stays a default
method of the trait; the index records it in `ProtocolInfo::ext_only`, and
`ProtocolInfo::is_witness(key)`, which every place that routes members into `impl P for T` asks,
is true only for requirements. A conforming type's member of the same name stays in the inherent
impl and shadows the extension's on the concrete type (`Pirate().farewell()`), while
`g.farewell()` on `any Greeter` or a `G: Greeter` runs the extension's body. A requirement with a
default in the extension is dynamic, as before.

**Shadowing extension members (#198).** With `protocol Pet: Animal`, both `extension Animal` and
`extension Pet` may declare `func intro()`. Decided per member key:
- *The parent member is a requirement* (declared in `protocol Animal { … }`): the refined
  extension's member is a more specific default, which Swift uses as the witness. It goes into
  `impl Animal for T` for each `T: Pet`, as below.
- *Both are extension-only members:* dispatch is static. `Animal`'s `intro` stays a default method
  of `trait Animal`; `Pet`'s is declared in `trait Pet` as `ts_ext__Pet__intro`
  (`item::ext_member_name`) and never injected into impls. At a call `recv.intro(…)` (implicit
  `self` too), `lower/dispatch.rs` takes the receiver's static type and the protocols it is known to
  conform to, transitively: a concrete type's conformances, a generic parameter's bounds (tracked
  by `Lcx::push_generics`), `any P` / `some P`, or `Self`/`self` inside a type or protocol
  extension. Among the protocols that declare a shadowing member it calls the most refined one's
  renamed member; if none applies, the root's. A type that declares `intro` itself keeps its own.
  If the receiver's type cannot be told, or two applicable protocols do not refine each other, the
  call is an error, `ambiguous use of 'intro'`, with a note to add a type annotation (a
  non-protocol type with a method of that name leaves the call to rustc). Diagnostics show
  `ts_ext__P__name` as `name` (`diagnostics::text::demangle`).

**Refined protocols.** A member declared in an unconditional extension of `Pet: Animal`, not a
requirement of `Pet`, that is a requirement of `Animal`, is not emitted in `trait Pet` (Rust would
report both as applicable). It is emitted in `impl Animal for T` for every type conforming to `Pet`,
overriding `Animal`'s default. With several refining protocols, the most refined one wins; a
member the type declares itself wins over all. `Rc<C>` forwarders forward such members too.

**Implicit `self` and inherited members.** Implicit `self` looks up the type's own members, then
those of every protocol it conforms to, transitively (`Index::owners_for`), so a protocol
extension can use a requirement of a parent protocol. Inside an extension of a standard type, a
bare name that is not a local, a crate function or type, a generic parameter, a capitalized name
or a Swift free function (`SWIFT_FREE_FUNCTIONS`) is a member of `self`. A raw-value enum's
synthesized `rawValue` is a computed member in the index, so a bare `rawValue` is `self.rawValue`.

**Stored properties as witnesses.** A stored property that satisfies a property requirement stays
a field, and the protocol impl gets a generated getter, lowered from the Swift computed property
`var name: T { copy self.name }`. On a generic parameter, a protocol or an existential, `x.name`
is never a field access, so it calls the getter.

**Associated types.** Inside a protocol and its extensions, a bare associated type name `Item`
means `Self::Item`. A conformance without a `typealias` infers it from the witnesses
(`infer_assoc_type`): each requirement's types are matched structurally against the conforming
type's member of the same name. A primary associated type (`protocol P<Element>`) in a constraint
(`some P<Int>`, `T: P<Int>`) is `P<Element = i64>`.

**Conditional extensions.**
- An extension with a `where` clause of a struct or enum becomes its own `impl` block carrying the
  predicates. A conditional extension of a generic class is its own `impl<…> C<…> where …` block
  next to the inherent impl, with the same `'static` bounds; one that adds conformances is an
  error.
- A conditional extension of a struct or enum that only adds `Equatable` or `Hashable` and has no
  members is treated as a conformance: the derive gives the conditional impl.
- A protocol extension with a `where` clause lowers its members as default methods with the
  clause's predicates (`Self::Item: Ord`) appended to each method's own `where` clause.

**`Sequence`.** `S: Sequence` lowers to the runtime trait `::rustyswift_rt::Sequence`
(`trait Sequence: IntoIterator<Item = <Self as Sequence>::Element>`, with a blanket impl for every
`IntoIterator`), so `S.Element` is `S::Element` and `for x in s` works.

`extension Sequence { … }` (#372) is lowered like `extension Collection`: an extension trait
`Ext<Element>` with one blanket impl,
`impl<Element, __S: ::rustyswift_rt::SequenceView<Element = Element>> Ext<Element> for __S`
(`where Element == Int` is `SequenceView<Element = i64>`). `SequenceView` is the runtime's
by-reference view of a sequence: `ts_elems(&self)` yields the elements by value, and `lazy`,
`joined` and `ts_to_array` are provided methods. It is not in the prelude.
It has no algorithms of its own: a view is a receiver of the one kind `kind::View` (below), through
the wrappers `SeqRef` and `ViewRef`, so the algorithms have one source (#470).

The prelude's sequence algorithms on concrete receivers (#470) read one element source,
`SwiftElements<K>` (`type Element`, `ts_elems(&self)`, the `first`/`last`/`dropLast()` reads
a receiver may do more directly, and `ts_underestimated_count()`, the size hint behind
`underestimatedCount`). `K` is a kind marker (`kind::Slice` for `[T]`, `kind::Iter` for
every cloneable iterator, `kind::Set`, `kind::Dictionary`, `kind::Text` for `str`,
`kind::Custom` for the program's sequences and `AnySequence`): a blanket impl over iterators beside
impls for `HashSet` or `str` is refused by coherence (std could make them iterators), but impls of
`SwiftElements<kind::Iter>` and `SwiftElements<kind::Set>` do not overlap, and a method call
infers the kind because a receiver has one. `SwiftSequence<K>` (`seq_core!`) is implemented for
every `SwiftElements<K>`; the standard library's `@_arrayLike extension Sequence`
(`stdlib/Sequence.swift`) is for the array-like kinds only (`kind::ArrayLike`), so Sets,
Dictionaries and Strings keep their own `contains`, `filter` and slicing. Autoderef is unchanged: `Vec<T>` has no kind, so `xs.map` resolves on `[T]` as before.
`kind::View` is a sequence seen through `SequenceView`: `SeqRef<'_, S>` (a value of a generic
`S: Sequence`) and `ViewRef<'_, S>` (`self` in an `extension Sequence`, `__S: SequenceView`) are
`SwiftElements<kind::View>`, so the algorithms reach them as plain method calls. Wrapping is what
keeps the kind unique: a blanket `SwiftElements<kind::View>` over every `SequenceView` would give
a range or a Set two kinds (every `Collection` is a `SequenceView`), and `r.map(f)` could not infer
one.

The standard library's own `extension Sequence` (`stdlib/Sequence.swift`, `Lcx.core_sequence_self`)
is implemented for every receiver: `impl<__K, Element, __S: ?Sized +
::rustyswift_rt::SwiftElements<__K, Element = Element>> __CoreExt_…<__K, Element> for __S`, the
kind a parameter of the trait so that the impl is coherent. A call on an Array, a range, a Set, a
`SeqRef` or a `ViewRef` infers the kind as it does for the prelude's traits; in its bodies `self`
is a receiver already (no `ViewRef`), and `for e in self` is `SwiftElements::ts_elems(self)`, by
value (`liveness`'s `owned_elem_fors`). Such a loop that leaves only by `return` iterates
internally, `if let ControlFlow::Break(r) = Iterator::try_for_each(&mut it, |e| { …;
ControlFlow::Continue(()) }) { return r }`, with `return v` in the body lowered as
`return ControlFlow::Break(v)` (`FnCtx.break_returns`), so it steps a closed range or a Set with
their own `try_fold`, as `any` and `all` do (#470).

- Implementations: every `Collection` (Arrays, `ArraySlice`, Strings, integer ranges, Sets,
  Dictionaries, the program's own collections, `&C`, `Rc<C>`), `AnySequence`, `AnyIterator`,
  `RangeFrom`, `Lazy` (reading it consumes it, as `for … in` does), `ClassSeq`, and each of the
  program's own sequences (a glue impl in `sequence_conformance_impls`). A member reads the
  receiver in place: nothing is copied into an Array.
- In a body (`Lcx.sequence_self`): a standard algorithm on `self` (`map`, `reduce`, `max()`, …)
  is `::rustyswift_rt::ViewRef(&(*self)).ts_map(f)`, and so is `underestimatedCount` (the standard
  library's); `lazy` and `joined` resolve through the `__S` bound. `for x in self` is `SequenceView::ts_elems(self)`; `Array(self)`
  and `Set(self)` are `SequenceView::ts_to_array(self)`; `self` as a value (`zip(self, xs)`,
  `f(self)`, `Dictionary(grouping: self, …)`) is a copy of its elements, `ts_to_array(self)`; a
  member that returns (or takes) `Self` gets `where Self: ::rustyswift_rt::SeqCopy` and returns
  `SeqCopy::ts_seq_copy(self)` (#384): `Clone` for most sequences; a `Lazy` copies by reading
  its remaining elements into a fresh lazy sequence (`take_ref`), so the receiver is read.
  `self.count` and other collection members are Swift's "value of type 'Self' has no member"
  (`diagnostics`), `self[i]` is "has no subscripts".
- A call on a value of a generic `S: Sequence` (any cloneable `IntoIterator`) wraps the receiver:
  `::rustyswift_rt::SeqRef(&s).total()`. A standard algorithm on it (`s.max()`, `s.contains(x)`,
  `s.map { … }`) is a method call on the same wrapper, `SeqRef(&s).ts_max()` (#470); the view's
  own members (`lazy`, `joined`) are the UFCS call
  `::rustyswift_rt::SequenceView::lazy(&SeqRef(&s))`, since `SequenceView` is not in scope (#384). `S.Element` is typed (`TyEnv::generic_seq_elem`) for
  `for x in s`, closure parameters and algorithm results, so interpolating one adds
  `where S::Element: SwiftDescription`. `C: Collection` reaches the blanket impl directly.
- A String passed where a sequence is generic (`S: Sequence`, `some Sequence`, a `ClassSeq`-bounded
  type argument, `zip`, `AnySequence(…)`) is wrapped as `::rustyswift_rt::ts_str_seq(s)`: `StrSeq` is
  a String whose `IntoIterator` yields `Character`s (a Rust `String` is not `IntoIterator`).
  `IntoStrSeq` makes the wrap idempotent; diagnostics print `StrSeq` as `String`.
- A member that both an `extension Sequence` and an `extension Collection` declare (same name and
  labels, `sequence_twin`): both traits apply to a collection. When every twin is non-mutating,
  non-static and does not mention `Self` (`twin_probe`), the twins go into a separate trait
  `<Ext>twin` implemented for a crate-local `__TsTwinProbe<'a, T>(&'a T)` (Collection one:
  `impl … for __TsTwinProbe<'_, __C>`; Sequence one: `impl … for &__TsTwinProbe<'_, __S>`), and a
  call is `(&crate::__TsTwinProbe(&x)).m()`: autoref method resolution picks the Collection
  member when `x` is a collection and the Sequence one otherwise, as Swift's static dispatch picks
  the more specific extension, whether or not RustySwift knows `x`'s type. The probe is local because
  a runtime type would overlap (E0119: an upstream crate may add impls). Otherwise the Sequence
  one is lowered as `ts_seq_<name>`, used when the receiver is known not to be a collection
  (`known_collection`). A call on `self` in an `extension Sequence` names the Sequence member
  even when an `extension Array` declares one of the same name.
- A lazy sequence's `count` and `isEmpty` (`Lazy::ts_count`, `Lazy::isEmpty`) use the iterator's
  exact `size_hint` when it has one, so `xs.lazy.map(f).count` does not call `f`, as in Swift;
  otherwise they read the sequence.

A member of an extension of a standard type (`extension String { func describe() }`) whose name
an `extension Collection`/`Sequence` member also has is declared and called as
`ts_String_describe` (`shadowing_ext_name`): both extension traits apply to a String, and Swift
picks the more specific type's member, while generic code over `C: Collection` keeps the
protocol's (#358).

**The collection protocols (#330).** `Collection`, `BidirectionalCollection`,
`RandomAccessCollection`, `MutableCollection` and `RangeReplaceableCollection` lower to runtime
traits of the same names (`crates/rustyswift-rt/src/collection.rs`):

```rust
pub trait Collection {
    type Element: Clone + 'static;
    type Index: Copy + PartialOrd + 'static;
    fn startIndex(&self) -> Self::Index;
    fn endIndex(&self) -> Self::Index;
    fn index__after(&self, i: Self::Index) -> Self::Index;
    fn ts_subscript(&self, i: Self::Index) -> Self::Element;
    // provided: ts_elems, ts_count, isEmpty, ts_first, indices, index___offsetBy,
    // distance__from_to, ts_map, ts_filter, ts_reduce, firstIndex__of, sorted, …
}
pub trait BidirectionalCollection: Collection { fn index__before(&self, i: Self::Index) -> Self::Index; … }
pub trait RandomAccessCollection: BidirectionalCollection {}
```

- `Collection` is not a subtrait of `Sequence`: a `String` is not an `IntoIterator`. Generic code
  iterates with `ts_elems()`, which walks the indices: `for x in c` with `C: Collection` is
  `for x in ::rustyswift_rt::Collection::ts_elems(&c)`, and `c[i]` is
  `::rustyswift_rt::Collection::ts_subscript(&c, i)`. `C.Element` and `C.Index` are
  `<C as ::rustyswift_rt::Collection>::Element`/`Index`.
- Impls: `Vec<T>` and `ArraySlice<T>` (Index `i64`, also `MutableCollection`, and
  `RangeReplaceableCollection` for `Vec`); `String` (Element `Character`, Index the `i64`
  Character offset); `HashMap<K, V>` (Element `(K, V)`) and `HashSet<T>` (Index the `i64` offset
  in iteration order); `Range<T>` (Index the element) and `RangeInclusive<T>` (Index `i128`, so
  `endIndex` can be one past `T::MAX`) for every integer type; and `&C` and `Rc<C>` for any
  `C: Collection`, so a `borrowing c: C` parameter and a class's object are ones too.
- `Index: Copy`: generic code uses an index many times, as Swift's copyable indices allow.
- The traits are not in the prelude, so a concrete Array or String keeps its own extension
  traits' methods (`ts_count`, `ts_map`, …) without ambiguity; generic code reaches the trait's
  methods through the bound.
- A program's own type declaring `Collection` (directly, or in an extension) gets
  `impl ::rustyswift_rt::Collection` forwarding to its `startIndex`, `endIndex`, `index(after:)` and
  one-parameter subscript (`stream.rs`, `collection_conformance_impls`), plus `IntoIterator`
  (`IndexingIterator`) and `ToSwiftArray`. `index(before:)` adds `BidirectionalCollection` (and
  `RandomAccessCollection` when declared); a settable subscript adds `MutableCollection`; `init()`
  (or stored properties that all have defaults) and `mutating func replaceSubrange(_:with:)` add
  `RangeReplaceableCollection`, whose `ts_rrc_empty()` is the type's own `Self()` lowered in place
  and whose other members (`ts_append`, `insert___at`, `remove__at`, `removeAll__where`,
  `removeLast`, …) are defaults built on `replaceSubrange___with` (`Vec` and `String` override them).
  An element argument of such a call (`bag.append(1)`, `line.append("h")`) is typed by the
  collection's subscript result. `C()` with `C: RangeReplaceableCollection` is
  `C::ts_rrc_empty()`. A missing
  requirement is an error naming it. Calls of the protocols' algorithms on such a value (`ring.count`,
  `ring.map { … }`) are path calls, `::rustyswift_rt::Collection::ts_count(&ring)`, since the traits are
  not imported; `for x in borrow ring` iterates `ts_elems(&ring)`.
- `extension Collection { … }` (and the refined protocols) lowers to an extension trait
  implemented for every `__C: ::rustyswift_rt::Collection<Element = Element>` (plus the refined
  trait), with `self` as the `__C`. So its members reach every collection above and the program's
  own, with `Element` the element type; a `where Element: Equatable` clause bounds `Element`.
- `Array(c)` for a generic `C: Collection` is `ts_collection_array(&c)`.
- The type environment knows the standard collections' `Element`/`Index` (`assoc_of`), so a
  generic call's `C.Element` result or parameter is typed (`middle("abc")` is a `Character?`).

**Your own sequences (#359).** A program's own type declaring `Sequence` or `IteratorProtocol`
(directly, or in an extension) gets std and runtime impls forwarding to its members
(`stream.rs`, `sequence_conformance_impls`):

- `IteratorProtocol` with `mutating func next() -> E?`: `impl Iterator` (`Item = E`), calling the
  inherent `next`.
- `Sequence` with `func makeIterator() -> It`: `impl IntoIterator` by value (`IntoIter = It`) and
  for `&Self` (`for x in borrow s`, and what the algorithms read). A `consuming` or `mutating`
  `makeIterator()` is called on a copy for `&Self`. A type that declares both protocols is its own
  iterator; it is an `IntoIterator` already, and `&Self` iterates a copy.
- `ToSwiftArray` (`Array(s)`, `Set(s)`) and `SequenceView` (`extension Sequence` members);
  `SwiftElements<kind::Custom>`, whose `ts_elems()` gives it the runtime's algorithms
  (`SwiftSequence`: `map`, `reduce`, `first(where:)`, `sorted()`, `min()`, `enumerated()`, …;
  and the standard library's `extension Sequence`: `filter`, `contains`, `prefix`, …), plus the marker `UserSequence`, which adds
  `joined(separator:)` without overlapping the arrays' impl. A type that is its own iterator gets
  the algorithms as every cloneable iterator does (`SwiftElements<kind::Iter>`); `lazy` comes from
  `SwiftLazy` (every cloneable `IntoIterator`), and `zip` takes any `IntoIterator`.
- A missing or mistyped `next()`/`makeIterator()` is an error naming the protocol.
- A class implements the impls on its storage `C`, plus `SwiftClassSequence`
  (`ts_class_iter(this: &Rc<Self>) -> Self::Iter`). `Rc<C>` cannot be a Rust `IntoIterator`
  (orphan rule), so:
  - `for x in object` goes through `ForInObject` (priority 1, by value), which calls
    `ts_class_iter`. A class collection implements it too (`IndexingIterator<Rc<C>>`).
  - The runtime's newtype `ClassSeq<C>(Rc<C>)` is an `IntoIterator` (and `Clone`). The lowering
    wraps a class's object in it where a Rust sequence is needed: an argument for a callee's
    generic parameter constrained to `Sequence` (`FuncInfo.generic_bounds`, inline or `where`;
    also `some Sequence`), each argument of `zip`, the receiver of `.lazy`
    (`ClassSeq(Rc::clone(&obj)).lazy()`), and `AnySequence(object)`. A `borrowing` parameter
    gets `&ClassSeq(Rc::clone(&obj))`.
  - A field typed by a type parameter constrained to `Sequence` (`struct W<S: Sequence> { let s: S }`)
    holds the object wrapped too: a memberwise argument is wrapped (`StructInfo.generic_bounds`),
    an explicit init's arguments see its type's bounds, and the type `W<Bag>` is lowered as
    `W<ClassSeq<Bag>>` (`ty.rs`, `type_path`). `ClassSeq` (and `ClassIter`) deref to the `Rc<C>`,
    so the field still reads as the object (`w.s.add(1)`), and forward `ToSwiftArray`.
  - An object nested inside such a parameter's type (`[S]` given `[Bag]`, `S?`, a tuple) is not
    wrapped; it is an error that says so (`check_nested_class_seq`) rather than rustc's "does not
    conform".
  - The algorithms reach `C` by autoderef, and the runtime forwards `ToSwiftArray` for `Rc<C>`.
- A class that is an iterator also implements `SwiftClassIterator` (`ts_next(&self)`: a class's
  `next()` reads `&self`). The newtype `ClassIter<C>(Rc<C>)` is a Rust `Iterator` that steps the
  object, so copies share the iteration as in Swift; `AnyIterator(object)`, an
  `I: IteratorProtocol` argument and a field typed by such a parameter wrap the object in it.
  `IteratorProtocol` as a constraint is the runtime trait of that name, implemented for every
  `Iterator` with `I.Element` its `Item`. A class that is its own iterator
  (`Sequence, IteratorProtocol`) iterates `ClassIter(Rc::clone(this))`; its storage's algorithms
  and `ToSwiftArray` step `&self` with `iter::from_fn`.
- In the type's own body and extensions, an unresolved bare name is an implicit-`self` member
  (`map { … }` is `self.map { … }`), as in an extension of a standard type; a member
  `typealias` (`typealias Element = Int`) is its target in member signatures.
- `IndexingIterator<C>` is the runtime alias `IndexingIter<C>`, `std::vec::IntoIter<C::Element>`,
  which is what `makeIterator()` returns for an Array, a String or a collection of the program.
- `AnyIterator<T>` is the runtime's `Rc<RefCell<Box<dyn Iterator<Item = T>>>>`: copies share the
  state, as Swift's reference does, and `next()` needs no `var`. `AnyIterator { … }` is
  `AnyIterator::from_fn(move || …)`, its closure typed `() -> T?`; `AnyIterator(base)` is
  `AnyIterator::new(base)`. `AnySequence<T>` holds `Rc<dyn Fn() -> AnyIterator<T>>`: built from a
  sequence (iterating a copy each time) or an iterator factory closure. Both get the algorithms,
  `ToSwiftArray` and `SequenceView`.

**Existentials (`any P`).** `any P` is `Box<dyn P>`; a class-constrained protocol's existential is
`Rc<dyn P>` (see `docs/design/classes.md`). Wherever the expected type is `any P` (an annotated
`let`, an array literal element, an argument, a `return`, an assignment, a tuple element) and the
value's type is known and is not itself an existential, the value is boxed:
`(Box::new(v) as Box<dyn P>)`. A `borrowing any P` parameter is `&dyn P` and takes no box. A
struct whose fields contain an `any P` or a function type (`underivable_ty`) derives none of
`Clone`, `Debug`, `PartialEq` (function types now allow `Clone`, see Closures). `reduce` over
`[any P]` never types its initial value as the element type.

**Copying `any P`.** The runtime's Array and Dictionary methods (`map`, `forEach`, `filter`,
`reduce`, `removeAll`, subscript reads, dictionary lookups) are generic over `Element: Clone`, the
counterpart of Swift's implicit `Copyable`. So `Box<dyn P>` is made `Clone` when every value it may
hold is known to be copyable. For such a protocol `P`, `protocol()` emits a hidden supertrait that
clones through the vtable:

```rust
#[doc(hidden)] trait __TsClone_P { fn __ts_clone_P(&self) -> Box<dyn P>; }
impl<__T: P + Clone + 'static> __TsClone_P for __T { fn __ts_clone_P(&self) -> Box<dyn P> { Box::new(Clone::clone(self)) } }
impl Clone for Box<dyn P> { fn clone(&self) -> Self { (**self).__ts_clone_P() } }
```

These items are parsed from source text (`tokens::parse_items`), since they hold nothing from the
program but the protocol's name. The method carries `where Self: 'static` (not a `'static` bound on
the blanket impl), so generic conformers (`struct W<T>: P`, whose impl has no `'static` bounds)
implement it.

Since #201, `Box<dyn P>` is `Clone` for every protocol `P` that `any P` can be formed from, whatever
its conformers: Swift requires every conformer to be `Copyable`, so RustySwift requires it to be
`Clone`, which every struct, enum and class reference is. This replaced #123's whole-module
condition.
- *Which protocols* (`Lcx::compute_clone_protocols`, a fixed point over the module and the
  interfaces it imports): not class-constrained (that existential is an `Rc`, already `Clone`); no
  `Self`, static, generic or associated-type requirements, in the protocol or its unconditional
  extensions; no primary associated types or `where` clause; refining only such protocols, or
  `Error`, `CustomStringConvertible`, `CustomDebugStringConvertible`, `Sendable`. The answer depends
  only on declarations, so a library and its clients compute the same set.
- *Classes.* The object type `C` implements `P` and is not `Clone`, so the class lowering adds
  `impl __TsClone_P for C` (with the class's generics) whose method is `unreachable!()`. An `any P`
  holds the `Rc<C>`, which the forwarder `impl<T: P + Class> P for Rc<T>` makes a `P` and the blanket
  impl covers. A public protocol always gets that forwarder, so a client module's classes can
  conform and be used as `any P`.
- *Derives.* A struct or enum holding an `any P` of such a protocol (or of a class protocol) derives
  `Clone`, still no `Debug`.
- The hidden trait is a Rust item like the others, so the module splitter imports it into the other
  files of a module, and a library's glob import gives it to clients.

**Deviations.**
- A conditional default for a protocol requirement is an error (Rust has no specialization). A
  conditional `Equatable`/`Hashable` conformance requires every type parameter to conform, not
  only those the `where` clause names.
- *Same-type requirements.*
  - On an associated type of a constrained parameter: `where C.Item == Int` becomes
    `C: P<Item = i64>`.
    - Either side may be the associated type (`where T == S.Element`).
    - Both sides may be associated types: `where A.Element == B.Element` becomes
      `A: Sequence<Element = B::Element>` (#296).
  - On a function's own type parameter, `where T == U` and `where T == Int` are removed before
    indexing (`same_type.rs`, #296). Rust has no type-equality bound, so:
    - the later parameter is replaced by the other side throughout the function: its
      signature, its `where` clause and its body;
    - its bounds move to the parameter that replaces it.

    Only a simple name can replace a parameter. `where T == [Int]` is not supported.
  - On an extension's parameters (#304): `extension Box where T == String`, `extension Box<String>`,
    `extension [Int]`, `extension Array where Element == Int`, `extension Pair where First ==
    Second`.
    - `same_type.rs` turns the generic-argument spellings into the `where` form, and puts the
      fixed type into the members and the other requirements.
    - The lowering (`same_type::ext_substitution`) then builds an impl for that instantiation:
      `impl Box<String>`, or the extension trait for `Vec<i64>`.
    - Overload sets are per constraint, so `[Int]` and `[String]` extensions may both declare
      `describe()`.
    - `extension Sequence where Element == Int` is the bound `SequenceView<Element = i64>`, so
      it reaches every sequence of `Int`s, and `where Element == Character` reaches Strings.
  - In a protocol extension, `where Item == Int` is `Self: P<Item = i64>` on each default method.
  - A member's own `where` on its type's parameters (`func both() where First == Second`)
    moves the member into such an extension (`member_where.rs`; see
    `design/decisions/member-where-clauses.md`).
- `Sequence` extension members reach every sequence through `SequenceView` (#372). A member
  that returns `Self` on a lazy sequence reads it (the copy is a fresh lazy sequence of the
  remaining elements). A call on a generic `S: Sequence` reads a copy of `s`.
- A member that both an `extension Sequence` and an `extension Collection` declare, and that is
  mutating, static or mentions `Self`, is called as the Collection one on a receiver whose type
  RustySwift does not know; on a sequence that is not a collection, that is a rustc error where Swift
  compiles. Other such twins are chosen by `__TsTwinProbe` and need no known type.
- Every conformer of a protocol used as `any P` must be `Clone`; one holding an `any Error` or
  a composition `any P & Q` cannot conform (#201). Swift accepts it, since those are copyable there.
- A shadowing extension member called on a receiver that RustySwift's type environment does not type
  (a destructured `zip` element, an `Optional.map` closure's parameter) is an ambiguity error where
  Swift compiles (#198).

## Initializers and stored properties

**Memberwise and declared initializers.** `T(args)` on a crate struct with no matching `init`
is a struct literal; with one it is `T::init__labels(…)`; `E(args)` on an enum with a matching
user `init` is `E::init__labels(args)`. `StructInfo::body_init` records whether an `init` is
declared in the struct's body; if not, a call whose labels match no declared `init` uses the
memberwise initializer, as in Swift.

**Delegation and `self = v`.** An initializer that delegates (`self.init(…)`) or assigns
`self = v`, and every initializer of an enum, is lowered in *value style*: it starts with
`let mut __self_value: Self;`, `self` in the body reads that local, `self.init(args)` assigns
`__self_value = <construct Self with args>` (same overload resolution as `Self(args)`), and the
implicit result is `__self_value`. A failable delegate becomes a `match` that returns `None` (or
`Ok(None)`), a throwing delegate propagates with `?`. Rust's definite-initialisation check
enforces Swift's rule that every path assigns `self`. Detection is syntactic; classes have their
own init model.

**Stored properties without a type.** A Rust field needs a type, so `lower/infer.rs` runs between
indexing and lowering: for each unannotated, non-static, single-name stored property of a struct
or class whose initializer is not a plain literal, it asks `type_of` (with the type's `Self` and
generic parameters in scope) and writes a fully known type into the AST, as if annotated, then
rebuilds the index. When `type_of` does not know, the error is "cannot infer the type of stored
property `x` from its initializer", with the note "add a type annotation". Swift infers from any
expression; RustySwift only from what the type environment knows.

**Plain field assignment in a class init.** `value = v` with an implicit `self` assigns the
field's phase-1 local in place.

**`OptionSet`.** A struct conforming to `OptionSet` derives `PartialEq, Eq, Hash, Clone, Copy` and
implements the runtime trait `SwiftOptionSet`. The compiler generates only `ts_raw` and
`ts_from_raw` (which calls a user `init(rawValue:)` if there is one); the runtime's provided methods
implement the set algebra (`contains`, `insert`, `remove`, `update(with:)`, `union`, the `form…`
mutators, `isSubset(of:)`, …). An array literal against an option set is
`SwiftOptionSet::ts_from_elems([..])`, and the arguments of the algebra methods are lowered
against the receiver's type. An implicit member expression whose expected type is a struct or
class names a static property (`.read`) or static method call (`.at(5)`) of that type.

**Unannotated statics (#194).** The stored-property inference pass (#124) also annotates stored
statics on structs, classes, enums and extensions whose type the environment can tell
(`static let fav = Color(rawValue: 2)` → `Color?`), so they are typed wherever they are read and
`Color.fav == .green` resolves its implicit member as for locals.

**Inference to a fixed point (#267).** The driver runs stored-property inference (#124) until a
round changes nothing (at most 8 rounds), rebuilding the index after each. A property whose
initializer reads a static that is itself inferred (`var balance = Money.zero` with
`static let zero = Money(cents: 0)`) failed when it was walked before `Money`: `zero` had no type in
the first round. Each round only annotates properties that had none, so the loop ends; the bound
only limits chains of statics that reference each other.

## Statics and top-level constants

**Statics.** A `static let` stays an associated `const` when its initializer is a constant
expression: a numeric or Boolean literal, or a call `T(args)` with constant arguments where `T` is
a struct whose memberwise initializer the call uses. This is decided after the whole file is
indexed. Anything else (a `String`, an Array, a function call, a user-written `init`, an enum's
`init(rawValue:)`, a class) lowers to an associated function `fn names() -> T { init }`, recorded
in `lazy_statics`, and `Type.names` / `Self.names` lower to the call. The type is the annotation
if there is one, otherwise the initializer's `type_of`. A `static var` is a lazy global cell
(#241, see "Global variables" below), and so is a `static let` whose initializer is `C(…)` for a
class or actor `C` of the module (`static let shared = Ledger()`): an object has an identity, so
it is made once, not at each access.

**Top-level constants that functions use** (`lower/globals.rs`, #68). A top-level `let name =
init` that a declaration names without binding the name itself, and that is no type's member, is
lowered to `fn __g_name() -> T { init }`, and every use, in `main` too, is the call
`__g_name()`. Only an initializer built from literals, operators, interpolation, arrays,
dictionaries, tuples, ranges, enum cases, memberwise initializers, numeric conversions and other
such `let`s is hoisted, so evaluating it at each use is not observable. Uses are found in a
`Debug` dump of each declaration's AST. Assigning such a constant, or a part of it, is the error
"cannot assign to value: 'x' is a 'let' constant".

**Global variables** (#220, `lower/globals.rs`, `rustyswift-rt/src/global.rs`). Every other top-level
`var` or `let` (one simple binding, with an initializer) that a declaration uses is a *global
cell*, with Swift's `main.swift` semantics. A variable that only top-level code uses stays a local
of `main` and costs nothing.

- *Representation.* A module's cells are the fields of one struct, in one thread-local static:

  ```rust
  #[doc(hidden)] pub(crate) struct __TsGlobals { counter: ::rustyswift_rt::Global<i64>, names: ::rustyswift_rt::Global<Vec<String>> }
  #[doc(hidden)] #[thread_local] pub(crate) static __tsG_app: __TsGlobals =
      __TsGlobals { counter: ::rustyswift_rt::Global::new(), names: ::rustyswift_rt::Global::lazy(__gi_names) };
  ```

  `#[thread_local]` (`#![feature(thread_local)]`, added to the crate only when there are cells)
  rather than `thread_local!`: a field access is a TLS offset, with no `LocalKey::with` closure,
  and a `static` would need `T: Sync` (globals often hold `Rc`). `Global<T>` is a
  `RefCell<State<T>>` (`Uninit`, `Initializing`, `Init(ManuallyDrop<T>)`) plus an optional
  initializer function, with the accessors of `Field<T>`: `get`, `set`, `replace`, `read`,
  `modify`, each taking the variable's name for trap messages.
- *Lowering.* A use of the name `counter` (not shadowed by a local) is lowered as the member
  `__tsG.counter`, a marker that `as_member`/`class_prop_of` resolve to a `ClassProp` with an
  empty class name. The whole class-property lowering of `docs/design/classes.md` section 4.1
  then applies unchanged: a value read is `get` (a copy), `counter = v` is `set`, `counter += v`,
  `xs.append(v)`, `xs[i] = v` and `f(&counter)` are one `modify` with the hoisting rule, a
  non-mutating member is a `read` projection. Calling a function-typed global calls its `get`
  copy. Top-level code, closures and functions all go through the cell, so a closure never
  captures a global; it shares it, as in Swift. The type is the annotation or the initializer's
  `type_of`; otherwise the error is "cannot infer the type of global variable `x`, which
  functions use" with "add a type annotation".
- *Initialization.* A global of `main.swift` (or of a one-file program) in a binary with
  top-level code is *eager*: its declaration statement lowers to `__tsG.counter.init("counter",
  v)`. Any use before it traps: "global variable 'counter' used before its declaration ran"
  (Swift reads zeroed storage; a deviation, a safer one). A global of another file, or of a
  library, is *lazy*: its initializer becomes `fn __gi_x() -> T`, the declaration statement lowers
  to `()`, and the first access runs it, once. An initializer that reaches its own global traps
  ("is used by its own initializer").
- *Exclusivity.* As for class properties, and as in Swift: a read copies out and releases the
  flag before the rest of the expression is evaluated, so `counter = counter + bump()`,
  `print(counter, bump())` and `xs.append(next())` (where the called function changes the
  global) do not conflict. Only `modify` (compound assignment, a mutating call, an `&global`
  argument) holds the cell for its duration; an overlapping access traps with "Simultaneous
  accesses to counter, but modification requires exclusive access. Previous access (…), current
  access (…)".
- *Threads.* The first initialization (eager or lazy) records the main thread. Another thread
  that uses a global finds its own thread-local copy uninitialized and traps: "global variable
  'x' used from a thread other than the main thread". Swift 6 makes top-level variables
  `@MainActor` and rejects this at compile time. A lazy global never silently gets a second
  copy on another thread. With `--threads N` (§2.3.1 of "Concurrency") the cells are one plain
  `static` instead (`global/mt.rs`): a cell of a `Send + Sync` value is shared by every thread
  (a `RwLock` that traps on overlap, uncontended since its accesses hold the global's actor),
  and a cell of another type is kept by the thread that initialized it and traps on any other.
- *Exit.* The value is in `ManuallyDrop`, so a global is never destroyed at exit (as in Swift,
  whatever the platform does with thread-local destructors). `set` drops the old value after the
  access ends, so a `deinit` it runs may use the global.
- *Errors.* `consume counter` is "'consume' can only be applied to a local binding", as in Swift.
  Assigning or mutating a global `let` is the usual "'x' is a 'let' constant" error (a `let`
  cell has the storage of a `var`; `global_lets` forbids the writes). Two files that declare
  internal globals with the same name are an "invalid redeclaration"; `private` ones are renamed
  per file first (#240).
- *Static variables* (#241). A `static var` of a non-generic struct, class or enum (or of its
  extension) is a lazy cell of the same struct, with the field `Type__static__name`
  (`Lcx::static_cells`). Its initializer runs with `Self` = the type. `Type.name`, `Self.name`
  and an implicit `name` in the type's members are rewritten to the marker member, so the
  class-property lowering applies as for globals. Labels read `Type.name`. A generic type's
  `static var` is Swift's error "static stored properties not supported in generic types".
- *Libraries* (#241). Each crate's static is `__tsG_<crate>`, so a client's own cells and a
  library's do not collide. In a library, every `public` top-level variable or constant is a lazy
  cell, so the client never has to repeat the #68 purity decision. It is a `pub` field of a `pub`
  static, which the crate root re-exports. The interface lists each one as `public var x: T`,
  with the type the library inferred (`type_source`). The client registers the interface's public
  globals and `public static var`s as cells whose base is the library's static
  (`Lcx::cell_base`), reached through the `use ::Lib::*` import. Rust allows a `#[thread_local]`
  static to be used from another crate, and only the defining crate enables
  `#![feature(thread_local)]`. The initializer is not exported; it runs in the library, on first
  use. Exclusivity and the main-thread rule hold across crates (one `rustyswift_rt`, one main thread).
  Rejected: accessor functions (`pub fn __tsx_name() -> &'static Global<T>` cannot return a
  reference to a thread-local, and a closure-taking accessor would change every lowering path),
  and exporting a library's pure `let`s as `__g_x()` functions (the client would have to make the
  purity decision from the interface alone).
- *Selection* is per module: names are found as for #68, and only globals a declaration names
  become cells, so programs without such globals are unchanged. Measured on the `tests/run` and
  conformance programs when this landed: no change in total run time.

**Inferred types in library interfaces (#252).** An interface is sliced from source, so
`public static var table = defaults()` reached clients without a type, and a client cannot infer it
when the initializer calls internal code; the static was dropped silently and a use failed with an
unrelated rustc error. The interface now writes the type the library's own inference found after
each stored property written without one (`public static var table: [String: Int] = defaults()`),
from `module::inferred_annotations` (an inferred type is the one whose span is the pattern's span),
inserted at the end of the name. A static whose type cannot be inferred is already an error in the
library build. Clients also register the statics of an extension of a public type and of a public
non-generic enum; before, only those in a struct or class body were reachable.

**The initialized check is inlined (#323).** Each access to a `Global<T>` first checks that the
value is there. That check shared a function with the whole initialization path (thread claim,
traps, the initializer call), which was too big to inline, so every global access paid a call.
`ensure` is now an `#[inline]` fast path (a `try_borrow` and a tag test) in front of a `#[cold]`
`ensure_slow` with the old body; `shared`, `exclusive` and `value_mut` are `#[inline]`. The fast path
returns only where the old code returned at once (initialized, or an access in progress), so the
same states trap in the same order.

**Deviations.** Swift evaluates a static once, lazily; RustySwift evaluates a non-constant one on
each access, which is the same for a pure initializer. Using a
global before its declaration ran, or from another thread, traps (see above). A top-level
variable that no declaration uses is a local of `main` and is destroyed when `main` returns;
Swift never destroys globals.
In a library, a `public let` built from literals is a cell rather than a constant, so each access
is checked like a variable's. A library type's `public static var` that a client uses needs a type
the client can infer from the initializer as the interface writes it (a literal, a type's
initializer, or an annotation); otherwise clients cannot use it. It is not an error at import,
which would also stop clients that never use it.

## Statements and patterns

**`defer` is duplicated at every exit, not a `Drop` guard.** A guard holding a closure would
borrow the locals the deferred block uses for the rest of the scope, so the common
`defer { count += 1 }` next to code that also uses `count` would not borrow-check. Instead each
statement list is a *defer scope* (`FnCtx::defers`). A `defer { B }` registers `B` with the
innermost scope; from then on, `B` is lowered again (a fresh copy) at:
- the end of the list (unless its last statement already left it);
- `return v` (see Evaluation order);
- `break`/`continue`: the scopes inside the targeted loop or `switch`;
- `throw` and `try` (`?`): the scopes inside the targeted `do`, or all of them when the error
  leaves the function. A `?` with pending defers becomes
  `match e { Ok(v) => v, Err(e) => { B…; return Err(From::from(e)) } }`.

Blocks run innermost first and, within a scope, in reverse order of registration. Limits: a name
shadowed between the `defer` and the exit refers to the new binding; a trap does not run deferred
blocks; code size grows with the number of exits.

**Loops.** `while true { … }` (the literal `true` as the only condition) is Rust `loop`, whose
type is `!` without a `break`, so a function ending in one whose exits all `return` type-checks.
`repeat { } while c` is `loop { body; if !(c) { break } }`, with `continue` rewritten to reach the
condition. `for x in seq where c` is `for x in seq { if !(c) { continue } … }`.
`for case P in seq [where c]` is `for __el in seq { let P = __el else { continue }; … }`.

**Enum case patterns on an optional subject (#312).** `case .number(let n)` against a `Token?`
matches as `.number(let n)?` (Swift's Optional promotion): `pat_enum_case` lowers it as
`Some(<pattern against Token>)`, recursively for `Token??`. `.none` and `.some` stay Optional's
own cases.

**`switch`.** `fallthrough` must be the last statement of a case: the case's arm gets its own body
followed by a copy of the next case's body (which may not bind names, as in Swift).
- **Borrowed subjects.** `switch self`, `if case … = self`, a `borrowing` parameter subject, and
  in a tuple-literal subject an element that is a stored property of a value-type `self`
  (`switch (state, input)` lowers `state` as `&self.state`) are matched by reference, so match
  ergonomics bind their payloads by reference. Other elements of a tuple subject move.
- **Pattern bindings are values.** Bindings that come out of match ergonomics as `&T` are rebound
  in the arm body (`let x = Unref::new(x).ts_unref();`): `T: Copy` gives the value. A `where`
  guard cannot move a binding, so it rebinds each one from a borrow,
  `Unref::new(Unref::new(&w).ts_unref()).ts_unref().clone()`, a copy as a Swift binding is.
- **`indirect` payloads.** A payload that could hold the enum is stored as `Rc<T>` (`Box<T>` for an
  enum with an `any P` payload, which cannot be copied); scalars, strings and collections are
  stored inline (#311). A plain binding of it is rebound to the
  payload by `Unref` (and typed with the payload type); a sub-pattern that looks inside it
  (`.neg(.neg(let x))`, `.add(.num(0), let x)`) matches through the `Rc` with a deref pattern,
  `Expr::neg(deref!(Expr::neg(inner)))`. A by-value match that binds names beneath such a deref
  matches through a reference instead (`match_subject_for`, `binds_inside_rc`), since a
  name cannot be moved out of an `Rc`; its bindings are made owned again with
  `Owned::new(x).ts_owned()` (which clones a `&T`), and their patterns drop `mut`, which the
  rebinding supplies. An unboxed payload of an `indirect` case is bound the same way, so it stays
  a copy. Copying an enum value copies pointers and copying a payload out is shallow; enum values
  are immutable, so the sharing cannot be observed. Before, every payload was a `Box`, and binding
  one through a reference cloned it deeply (quadratic tree walks). `@derive(Serialize)` on an
  `indirect` enum needs serde's `rc` feature. The generated crate enables
  `#![feature(deref_patterns)]` (rustyswiftc drives a nightly rustc) and allows `incomplete_features`.
- Inside a generic enum's own methods, a payload binding whose declared type mentions the enum's
  generic parameters is typed (`CaseInfo::declared_payload_types`).

- **`if let p = …, let a = p.address` (#212).** An optional binding whose initializer is a part (a
  member or subscript place) of a name bound earlier in the same condition chain is copied
  (`p.address.clone()`), as an `if let` binding is in Swift. Moving it out left `p` partly moved,
  and the body's rebinding of `p` failed. A part of a binding from outside the chain is moved or
  borrowed as before.

## Enums, operators and subscripts

**Enums.** Unlabeled payloads are tuple variants, labeled payloads struct variants. An enum
without associated values derives `PartialEq, Eq, Hash, Clone, Copy`. A struct-like payload
pattern whose sub-pattern binds the field's own name is emitted in shorthand (`Case { pc }`).

**Operator functions** (`static func + (lhs: V, rhs: V) -> V`, in a type, an extension or at top
level) keep their body in a static function `ts_op_add` (parameters unlabeled), and implement the
std operator trait by calling it:
- `+ - * / % & | ^ << >>` → `Add<R> for L` … `Shr<R>` (`type Output` = the return type);
- `+=` … `>>=` (left operand `inout`) → `AddAssign<R>` … with `&mut self`;
- `prefix -` / `prefix !` → `Neg` / `Not`;
- `==` → `PartialEq` (`eq` clones both sides into the static function), replacing the derived one;
- `<` → `PartialOrd::partial_cmp`, replacing the derived one; `>`, `<=`, `>=` follow from it.
  Defining `!=`, `>`, `<=`, `>=` directly is an error.

The impl is for the left operand's type (`static func * (lhs: Double, rhs: V)` → `impl Mul<V> for
f64`, allowed by the orphan rule because `V` is local). Overloads of one operator differ by
operand types, which the trait impls already encode: the first body function keeps its name
(`ts_op_mul`), later ones are numbered in declaration order (`ts_op_mul_1`, `Lcx::op_fn_names`).
When a binary operator resolves to exactly one user operator function, its parameter types type
the operands (`v * 3` with `* (V, Double)` makes `3` a `Double`). Like Swift's, an operator does
not consume its operands: a named operand (variable, field, element, `$0`) of a crate type that
declares operators is cloned first. A value whose type the environment does not know still moves.

**Overflow operators.** `&+`, `&-`, `&*`, `&<<`, `&>>` and `&+=`, `&-=`, `&*=` have the precedence
of `+`, `*` and `<<`, and lower to the runtime functions `::rustyswift_rt::ts_wrapping_add(a, b)`,
`ts_masking_shl(a, b)`, `ts_wrapping_add_assign(&mut a, b)`, also through a subscript place.

**Subscript declarations** `subscript(i: Int) -> T { get set }` become inherent methods
`ts_subscript_get{n}(&self, i)` / `ts_subscript_set{n}(&mut self, i, newValue)`, and the type
implements `::rustyswift_rt::SubscriptGet<I>` and, with a setter, `SubscriptSet<I, T>` by calling them.
Several indices are one tuple index; labels follow function rules. Reads are `ts_get` (a copy),
writes `ts_set`, and `x[i] op= v` is `{ let mut __v = x.ts_get(i); __v op= v; x.ts_set(i, __v) }`.
Calling a mutating method through a user subscript is not supported (the getter returns a copy).

**Computed setters and observers** become a `&mut self` method `ts_set_<prop>(newValue)`. For
`willSet`/`didSet` on a stored property it is
`{ willSet…; let oldValue = self.p.clone() (only if didSet uses it); self.p = newValue; didSet… }`.
Every assignment to the property calls it, except inside the property's own accessors and in
initializers, as in Swift.

**Variadic parameters** `xs: Int...` are `[Int]` inside the function; a call collects the
arguments into `Vec::from([…])`.

**`@Sendable` function types** are `Fn + SwiftSendable`: `impl Fn(A) -> R + SwiftSendable` as
a parameter or result, `Arc<dyn Fn(A) -> R + SwiftSendable>` when stored (stage 2 of
[multithreaded-concurrency.md](design/proposals/multithreaded-concurrency.md)). An `async` one is
lowered as a plain async closure until the threaded runtime.

**Accepted and ignored:** `private(set)` / `fileprivate(set)` (Rust has no per-accessor
visibility).

**`borrowing` operands of operator functions (#211).** An operator's body is a static `ts_op_*`
function with the Swift parameter modes, so a `borrowing` operand is `&V`. The `std::ops` forwarder
lends it (`V::ts_op_add(&self, &__rhs)`); for `==` and `<` the trait already holds `&V`, which is
passed instead of a clone. Call sites already copy a named operand (`a + a` →
`a.clone() + a.clone()`), so operands are never consumed, as in Swift.

**Subscript requirements (#206).** A concrete subscript lowers to inherent accessors plus
`impl ::rustyswift_rt::SubscriptGet<I>` (and `SubscriptSet<I, R>`), and `x[i]` calls those traits. A
protocol requirement `subscript(i: I) -> R { get }` is therefore a supertrait,
`trait P: SubscriptGet<I, Value = R>`; `{ get set }` (`SubscriptDecl::settable_requirement`) adds
`SubscriptSet<I, R>`. An associated type in `R` is `Self::Element`. `c[i]` with `C: P` resolves
through the bound and every conformer's own impl satisfies it, with no forwarding methods.
Associated-type inference also matches a conformer's subscript; `Box<dyn P>` gets forwarding
`SubscriptGet`/`SubscriptSet` impls, so `items[0][i]` works on existentials.

**Generic, class and multi-index subscripts (#235).**
- `Lcx::user_subscript` resolves `m[r, c]` on a generic parameter, `some P` or `any P` through the
  protocol's requirement (`dispatch::static_protocols`, transitively); the indices form the tuple
  index type of `SubscriptGet<(I, J)>`.
- `Index::subscript_on` matches index labels, so `s[key: k]` and `s[i]` coexist; it falls back to
  the first subscript with that many indices, keeping the "expected label" diagnostic. The trait
  impls call the accessor by its mangled name (`ts_subscript_get2__key`).
- A generic subscript (`subscript<K: Hashable>(_ k: K) -> Int`) gets no trait impls, since blanket
  impls for two would overlap. Call sites call the accessors (`s.ts_subscript_get0(k)`,
  `s.ts_subscript_set0(k, v)` for an assignment or compound assignment). An index whose parameter
  type mentions the subscript's own parameters is lowered without context.
- A subscript whose index types an earlier subscript of the type already has
  (`subscript(row r: Int)` beside `subscript(i: Int)`) is reached the same way, through its
  accessors, since a second `SubscriptGet<i64>` impl would conflict (`SubscriptInfo::direct`, #357).
- In a class, the accessors and computed-property setters take `&self`, because the fields are
  cells. The runtime traits are implemented for `C`, and `SubscriptSet` also for `&C`; an object
  receiver is reached as `Deref::deref(&obj)` (`&mut Deref::deref(&obj)` for a set), so
  `g[1, 2] = 5` and `self[i, i] = v` work.

**Deviations (subscripts).** A protocol cannot require a generic subscript ("a protocol cannot
require a generic subscript yet"), and a generic subscript cannot witness a requirement. Two
non-generic subscripts with the same index types but different labels would need distinct trait
impls and are not supported.

## Collections and sequences

**`ArraySlice`** is a runtime type, `::rustyswift_rt::ArraySlice<T>` (`rustyswift-rt/src/slice.rs`): an
owned `Vec<T>` copied out of the base, plus `start`, the base index of the first element, so a
slice keeps its base's indices (`xs[2...].startIndex == 2`). Slices come from `xs[r]` read as a
value (every range kind), `dropFirst`, `dropLast`, `prefix(_:)`, `suffix(_:)` (through
`SwiftSliceOps`, implemented for `Vec<T>` and `ArraySlice<T>` so method resolution finds it before
the standard library's Array-returning methods of `[T]`), and `slice[r]`. It derefs to `Vec<T>`, so every Array method
that does not involve indices works; inherent methods take precedence for the index-based ones
(`startIndex`, `index(after:)`, `firstIndex(of:)`, `insert(_:at:)`, `remove(at:)`, `removeFirst`,
`popFirst`, …), and `Subscript`/`SubscriptGet`/`SubscriptSet` take absolute indices. It iterates,
converts (`Array(slice)` is 0-based), compares with slices and Arrays, prints like an Array, and
concatenates. The type environment treats `ArraySlice<T>` as `[T]`, so every lowering decision for
an Array applies, and rustc sees the real type.

**Lazy sequences** (`rustyswift-rt/src/lazy.rs`). `Lazy<I>` wraps a Rust iterator. Its sources are
`.lazy` on any clonable `IntoIterator` and `sequence(first:next:)`; the adapters `map`, `filter`,
`compactMap`, `prefix`, `prefix(while:)` and `dropFirst` build new lazy sequences and run nothing;
reading the sequence (`Array(seq)`, `first(where:)`, `first`, `contains(where:)`, `reduce`,
`forEach`, `for … in`) runs the closures. A type's inherent methods take precedence over the eager
`SwiftSequence` methods, so the existing renames reach them. `swap(&a, &b)` is `std::mem::swap`, and
`repeatElement(_:count:)` returns an Array.

**Sets.** `insert` with one argument, `union` and `intersection` are renamed to the runtime's
`ts_insert`, `ts_union` and `ts_intersection` when the receiver is known to be a `Set`, because the
inherent `HashSet` methods would otherwise win; `ts_insert` returns Swift's
`(inserted:, memberAfterInsert:)`. An empty collection with a written type (`Set<Int>()`,
`[String: Int]()`) has a known type. A bare `Set` annotation is `HashSet<_>`, with the element type
taken from the literal.

**Trailing closures to standard-library methods** keep the label of the closure parameter
(`trailing_closure_label`): `sorted`/`sort`/`min`/`max`/`partition` → `by:`,
`first`/`last`/`firstIndex`/`lastIndex`/`contains`/`removeAll`/`count` → `where:`, `prefix`/`drop`
→ `while:`, `split` → `whereSeparator:`, `merge`/`merging`/`Dictionary(_:)` → `uniquingKeysWith:`,
`Dictionary(grouping:)` → `by:`. Crate methods resolve by their own labels first.

**Ranges.** `Range<T>` and `ClosedRange<T>` name `std::ops::Range<T>` and `RangeInclusive<T>`. A
closed range with no upper bound (`2...`) lowers to `2..`; a range bound in a pattern may be a
static member path (`case Int.min..<0:`). `r.contains(x)` on a range is
`::rustyswift_rt::ts_range_contains(&r, &x)`, which compares with the bounds (`RangeBounds::contains`,
needing only `PartialOrd`), as Swift does. Ranges are values: a range subscript borrows its range,
`for i in r` over a named range iterates a clone, and a named range passed to a standard-library
or owned parameter is copied.

**Deviations.**
- A slice is an O(n) copy; Swift's is O(1) and shares storage until written. `split`,
  `prefix(while:)` and `drop(while:)` return Arrays. Where the lowering spells a type it inferred
  (a hoisted top-level `let`, a lazy `static let`), a slice is spelled `[T]` and fails to compile.
- A lazy sequence is single-pass: reading it consumes it, and a second read traps, because its
  closures are `FnMut` and the iterator cannot be cloned. A lazy sequence does not print directly.

## Strings, characters and tuples

**`String.Index` is an `Int` character offset**, the value `firstIndex(of:)` returns. The runtime
(`SwiftStringIndex` on `str`) gives `startIndex`, `endIndex`, `index(after:)`, `index(before:)`,
`index(_:offsetBy:)`, `index(_:offsetBy:limitedBy:)` and `distance(from:to:)`, trapping like Swift
outside the string. `s[i]` is a `Character` and `s[range]` a `String` (there is no separate `Substring`: the type name `Substring` is
`String`, #356).
Each operation walks the grapheme clusters from the start, O(n); an opaque byte-offset index would
be O(1) but would not print or compare like Swift's either. `firstRange(of:)` and `ranges(of:)`
return `Range<Int>`s of character offsets; `replacing`, `replace`, `replaceSubrange` and
`String(decoding:as:)` (the codecs `UTF8`, `UTF16`, `UTF32` are prelude unit structs; `T.self` on a
type lowers to the type's path) are runtime methods.

**Unicode scalars.** `UnicodeScalar` (`Unicode.Scalar`) is Rust's `char`. `UnicodeScalar(v)` is
`::rustyswift_rt::ts_unicode_scalar(v)`: `UInt8` gives `char`, a wider integer `Option<char>`.
`s.unicodeScalars` is an Array copy, so `s.unicodeScalars.append(c)` lowers to `s.push(c)` and
`append(contentsOf:)` to `s.extend(…)`. `wholeNumberValue` is the scalar's Unicode Numeric_Value
when it is whole (`"٣"` → 3, `"万"` → 10000), from a table generated by `tools/gen_numeric.py`.

**`Character` from context.** A double-quoted literal is a `Character` wherever the type
environment knows the context expects one, so the environment types more collections:
`Array(x)` is `[Element of x]`, a range subscript of an array is an array of the element,
`Dictionary(grouping:by:)` is `[Key: [Element]]`, and `String(slice)` joins an
`ArraySlice<Character>`.

**Text operators.** `String + String` is `a.clone() + &b` and `s += t` is `s += &t`. These also
apply when the target's type is unknown or a type parameter, when the left operand is
`uppercased()`/`lowercased()` of an unknown receiver (typed `String` unless a crate method has
that name), and with `$0` operands, which are treated as named values (copied on the left,
borrowed on the right) so `$0 + $0` does not move `$0` twice.

**`debugPrint`** is `print` with a second hook, `DebugDescribe`. Ranges and `Result` implement
`SwiftDescription` (`0..<3`, `1...3`, `success(3)`); a `Result` with a `Box<dyn Error>` error
prints through `dyn Error`'s `Display`.

**Tuple labels live in the type.** `TypeKind::Tuple` carries the element labels, and `t.min`
lowers to `t.0` whenever `type_of(t)` is a labeled tuple: a function's return value (including a
generic crate function whose arguments bind its return type's parameters, `generic_ret_of`), an
element of `[(key: K, value: V)]`, `xs.enumerated()` (typed `[(offset: Int, element: T)]`), a loop
variable. A labeled-tuple member used as a place (`g.paths(from: a).dist[k]`) is `.N` before the
crate-wide field fallback. `print(t)` for a labeled tuple of 2 to 6 elements uses the runtime hook
`Labeled` (`rustyswift-rt/src/labeled.rs`) and prints `(min: 1, max: 3)`; labels inside a collection
are not printed yet.

**Tuple comparisons.** `(a.team, a.n) < (b.team, b.n)`, with two tuple literals of one arity,
compares element pairs that are places on both sides through borrows:
`Cmp(&(&a.team, a.n), &(&b.team, b.n))`. Swift compares copies; Rust's tuple `PartialOrd` over
`&String` gives the same order without moving out of a borrowed closure parameter.

**Character literals by context (#196, #209).** A double-quoted literal passed to a `Character`
parameter takes the parameter's type (free functions, methods, static and class methods, defaults,
extensions). A ternary with no expected type whose one branch is a string literal and the other a
non-literal `Character` (`c ? "." : ch`) lowers the literal as a `Character`, like
`let c: Character = "."`; two literal branches stay `String`.

**Element-typed arguments (#217).** `contains`, `firstIndex` and `lastIndex` give their first
argument the receiver's element type, so `ys.contains(nil)` over `[Int?]` types `nil` and
`xs.contains(1)` over `[UInt8]` types the literal. A closure argument (the `where:` predicate) is not
given that type; before, `ys.contains { $0 == nil }` wrapped the closure in `Some(...)`.

**`split(separator:maxSplits:omittingEmptySubsequences:)` (#261)** on a String, with a `Character`
separator, joins the other `split` overloads in the runtime.

**Splitting without intermediates (#338).** Matching streams through `for_each_match`, which calls
a closure per match and stops when it returns false (`find_all` wraps it). `split(separator:)`
allocates only the pieces it keeps; before, it collected the matches, allocated every piece, empty
ones included, and filtered into a second `Vec`.

**Counting a string's views (#315).** `s.utf8`, `s.utf16` and `s.unicodeScalars` are arrays built by
the runtime, so `s.utf8.count` copied the string to count it (and a loop checking a growing buffer
was quadratic). `X.utf8.count`, `X.utf16.count` and `X.unicodeScalars.count` with `X` a `String` lower
to `ts_utf8_count` (the byte length), `ts_utf16_count` and `ts_unicodeScalars_count`, which do not
allocate. Other uses of the views are unchanged.

**No Foundation (#278, #427).** The runtime's Foundation-style subset (`CharacterSet`,
`trimmingCharacters(in:)`, `capitalized`, `padding(toLength:withPad:startingAt:)`, `range(of:)`,
`components(separatedBy:)`, `replacingOccurrences(of:with:)` and `String(format:)`) was deprecated
and then removed: Rust's std is the standard library. `String(format:)` is a RustySwift error whose
note names `"\(x, format: ".2")"` (`lower/format.rs`); the other names are ordinary unknown
methods. `reference/strings.md` ("Coming from Foundation") lists the replacements.

**Deviations.** An `Int` is accepted where Swift requires a `String.Index`. `wholeNumberValue`
follows the UCD data of the generator's Python. Text inside a tuple is compared byte-wise.

## Concurrency (async/await, tasks, actors)

Swift's structured concurrency on one thread with a deterministic executor in `rustyswift-rt`, using
only `std`, so programs print the same output on every run and the tests are stable.

**Status.** Built in five steps (§6):
- **done:** the executor, top-level `await`, `@main` (sync and `async`, throwing or not),
  `try await`, `FuncInfo::is_async`; tasks (`Task {}`, `Task.detached`, `value`, `cancel`,
  `isCancelled`, `Task.sleep`/`yield`/`checkCancellation`) and `async let`; the diagnostics of
  §7 for these; task groups (`withTaskGroup`, `withThrowingTaskGroup`, `addTask`, `next`,
  `for await` / `for try await` over a group, `waitForAll`, `cancelAll`, `isEmpty`); actors
  (isolation checks, `nonisolated`), `@MainActor` (accepted) and `MainActor.run`; async
  protocol requirements and `AsyncFnMut` parameters; the book chapter
  (`docs/book/reference/concurrency.md`); v1.1 (§1.6): `for await` over `AsyncSequence`
  conformances (by shape), `AsyncStream`/`AsyncThrowingStream`, checked continuations;
- **not yet:** everything listed as deferred in §6.

**Async requirements and parameters as built.** A protocol's `async` requirement stays an
`async fn` in the trait (equivalent to `fn … -> impl Future`), which a conformer's `async fn`
meets; the class forwarder (`impl P for Rc<T>`) awaits the object's method. Such a protocol
has no `any P` (`Box<dyn P>` is not possible): it is left out of the copyable-existential glue,
and `any P` is reported before rustc sees it. A parameter `() async -> T` is
`impl AsyncFnMut() -> T`; a closure literal passed for it is an `async` closure that borrows
its captures; a call of the parameter is awaited like any async call.

**Stored and returned async closures as built.** An `async` function type anywhere but a
parameter (a variable, property, element, optional, or a function's result) is
`Rc<dyn Fn(A) -> ::rustyswift_rt::AsyncFnFuture<R>>`, where `AsyncFnFuture<R>` is
`Pin<Box<dyn Future<Output = R>>>` (`ty.rs`). A call is `f(a).await` (with `?` for a throwing
one), for a local, a property (`(s.op)(x)`), an element (`ops[i](x)`) or any other callee whose
type is known to be async (`expr.rs`).
- A closure literal stored as one is `ts_shared_async_fn<N>(async move |a: A| -> R { body })`:
  the runtime keeps the async closure in an `Rc` and each call boxes a future that holds its own
  `Rc`, so calls may overlap. A variable the body changes lives in a `RefCell` the closure owns,
  as for a stored synchronous closure, and the body holds it for the whole call (overlapping
  calls trap).
- An unannotated closure that awaits outside its nested closures is `async`, as Swift infers
  (`task::closure_is_async`); `let f = { await g() }` is stored with its inferred type.
- An `@escaping` async parameter is `impl AsyncFn` (not `AsyncFnMut`): it may be stored with
  `ts_shared_async_fn<N>`, and one the body also names as a value is shared from the start.
- A stored one passed for an async parameter is wrapped: a name as `async |a| f(a).await`
  (`fn_value_wrapper`), any other expression with `ts_async_fn_ref<N>(v)`.
- A task body (and `async let`) that names a stored async closure clones the `Rc` when it starts,
  as for a shared parameter; `let g = f` is a second reference.

**Tasks as built** (`lower/task.rs`). A task body is lowered as an escaping closure (it owns
its captures) and turned into `async move { … }`; a `copy x` in the body copies `x` when the
task starts, so the enclosing scope keeps `x`. Swift infers `throws` from a `try` in the body;
a throwing body is a `Task<Result<_, Box<dyn Error>>>`. `t.value` is `t.value().await`
(`T: Clone`: every reader gets the value) or `t.try_value().await?`: a failed task hands its
error out once, and a second read traps (an error is not copyable). `async let x = e` is
`let x = AsyncLet::spawn(async move { [try] await e })`, a child of the current task; each use
of `x` awaits the value. When the scope ends, an `async let` that was not awaited is cancelled,
but not waited for (Swift waits). A cancelled `Task.sleep` drops its timer, so it never delays
the program. A program whose code starts a task anywhere runs `main` on the executor.

**Task groups as built.** `withTaskGroup(of: T.self) { group in body }` is
`with_task_group(async |group: TaskGroup<T>| body).await`: the body is an `async` closure that
*borrows* what it captures (the group awaits it in place, so, unlike a task body, it may update
the enclosing function's variables). `group.addTask { … }` lowers its closure like a task body.
`for await v in group` is `while let v = await group.next()`, and `for try await` is the same
with `try`; a `where` clause becomes a `guard … else { continue }`. `for await` over anything
else goes through `makeAsyncIterator()` (§1.6). A throwing group's first child
error comes out of `next()`; when the body throws, the children are cancelled and awaited
before the error propagates, and when it returns, children still running are awaited.

**Actors as built** (`lower/actor.rs`). The parser reads `actor A { … }` as a class marked
`is_actor`, and `nonisolated` as a modifier; the lowering is the class lowering, unchanged.
The isolation rules are checked on each expression before it is lowered, for a receiver of
actor type that is not `self`:
- reading a `var` (or a computed property) needs `await`;
- a synchronous method call needs `await`, which then emits nothing (an `async` method is
  checked like any async call);
- assigning to a property, compound-assigning it, or passing it `inout` is an error;
- `let` properties, `nonisolated` members and statics need nothing.

From a synchronous function, the errors say "nonisolated context" as Swift does. Top-level code
counts as asynchronous, since it may always `await`. Re-entrancy works as in Swift: a method
suspended at an `await` lets other tasks run on the same actor, and `balance += await f()` reads
`balance` after the suspension, so no update is lost; `run/actor_counter` shows both this and a
stale read across an `await`. No `Field` access is held across an `.await` (the rule above).

**Rule: no cell borrow across a suspension point.** A class or actor property is never
borrowed (`Field` read/modify closures, `get`/`set`) across an `.await`: the operand of
`x.p += await f()` is evaluated into a temporary first, and a property read inside an awaited
expression is a value copy (`read(|p| …)`/`get`), not a guard held until the end of the
statement. Otherwise a second task re-entering the actor while the first is suspended would
trap on the cell, where Swift allows the re-entrant access.

**How `await` is lowered.** `await` covers its whole operand (`await f() + g()`): while
lowering it, each call whose callee the index marks `async` (`FuncInfo::is_async`) gets
`.await`, before the `try` (`f().await?`). An `await` around a synchronous call emits nothing.
An async call outside an `await` operand, or in a function that is not `async`, is reported
(§7) before rustc sees it.

**Recursive async functions** (`lower/async_rec.rs`). An `async fn`'s future holds the futures of
the calls it awaits, so a function that awaits itself, directly or through other functions, would
be an infinitely large future, and rustc rejects it ("recursion in an async fn requires boxing").
Swift allows it. While lowering, each awaited call of a function the lowering resolved (a free
function, a nested one, a method or static method, by owner type and mangled name; every async
candidate for a receiver of unknown type) is an edge of a call graph, from the `async` function
whose body (or closure inside it) makes the call. When every body is lowered, the calls on a
cycle of that graph (inside one strongly connected component, or a function calling itself) are
boxed, `Box::pin(fib(n - 1)).await`; one boxed call per cycle is enough, and boxing every call on
it keeps the rule simple. Only those calls change: code without async recursion lowers exactly
as before (the pass does not run when no call is on a cycle). Boxing at the call site rather than
returning `Pin<Box<dyn Future>>` keeps the function's signature, its callers and the futures of
its non-recursive calls as they are. A call the lowering cannot resolve (a protocol requirement
through a generic parameter) is not in the graph; a cycle through one is still rustc's error.

### 0. Decisions at a glance

| Question | Decision |
|---|---|
| `async func f() -> T` | `async fn f() -> T`. A protocol requirement is `fn f(&self) -> impl Future<Output = T>`. |
| `async throws` | `async fn f() -> Result<T, E>`. The `throws` lowering is unchanged inside the future. |
| `await e` / `try await e` | `e.await` / `e.await?`. Errors propagate through the existing `try` machinery. |
| Runtime coupling | Generated code calls only `::rustyswift_rt::task::*`. It never names an executor. |
| Executor | A single-threaded, FIFO, deterministic executor in `rustyswift-rt/src/task/`, using only `std`. |
| Entry point | Async top-level code, or `@main … static func main() async`, becomes `fn main() { ::rustyswift_rt::task::block_on(async move { … }) }`. |
| `Task { … }` | `::rustyswift_rt::task::Task::spawn(async move { … })`, which returns a `Task<T, E>` handle (`Rc`). |
| `async let x = e` | `let x = ::rustyswift_rt::task::spawn_child(async move { e });`. A use of `await x` is `x.join().await`. |
| Task groups | `with_task_group(async move \|group\| { … })`. `group.addTask` → `group.add_task(async move { … })`. `for await r in group` → `while let Some(r) = group.next().await`. |
| Cancellation | Cooperative. Each task has a flag. The flag is checked by `Task.isCancelled`, `Task.checkCancellation()`, `Task.sleep`, and by `next()` in a group. |
| Actors | The class lowering (`Rc<storage>` + `Field<T>` per `var`), plus isolation checks at compile time. On one thread, the executor already serializes every access between suspension points. |
| `@MainActor`, global actors | Checked at compile time with Swift's messages (§3, `lower/isolation.rs`). With the single-threaded executor everything runs on the main thread, so they change nothing at run time. `MainActor.run { }` runs its closure. |
| `Sendable` | Sendable classes are `Arc` and checked with Swift 6's rules (`classes.md` §17, `lower/sendable.rs`); `T: Sendable` is `T: SwiftSendable`, an auto trait that value types of Sendable values, Sendable classes, actors and task handles have (`rustyswift_rt::sendable`). A synchronous `@Sendable` closure is `Fn + SwiftSendable` (an `Arc` when stored), so it cannot capture a non-Sendable value or mutate a capture. The rest is not needed for soundness on one thread, so not checked. Once a multi-threaded runtime is plugged in, `Send` bounds on `spawn` give the checks. |
| tokio | Optional, later. It plugs in through `rustyswift.toml` / `--deps` as a different backend behind the same `task::*` calls (§2.4). |

### 1. Lowering

#### 1.1 Functions, methods, closures

- `async func f(x: Int) async -> T`
  - lowers to `async fn f(x: i64) -> T` (this exists today; `rb.fn_(…, is_async, …)`).
  - Methods and `init`s also lower to `async fn`, in inherent impls and in conformance impls.
- A protocol requirement `func load() async -> Data`
  - lowers to `fn load(&self) -> impl Future<Output = Data>` in the trait.
  - A conformer's `async fn` satisfies it.
  - `any P` with an async requirement is not dyn-compatible. That is a v1 error: "a protocol with `async` requirements cannot be used as `any P` yet". The fix later is `Pin<Box<dyn Future>>` forwarders.
- `async throws`
  - lowers to `async fn f() -> Result<T, E>`.
  - The body is lowered as today (`Ok(...)` wrapping, `?`, the `do`/`catch` labels). It simply runs inside the future.
- `await e` → `e.await`.
- `try await f()` → `f().await?`.
  - The existing `try` lowering already wraps the callee's `Result`; `await` applies to the call first.
  - `try? await f()`, `try! await f()` and `do { try await … } catch` reuse the existing `try?`/`try!`/`do` paths, with the operand awaited first.
- `await` on a synchronous call is a no-op, so no `.await` is emitted. This is what Swift requires for a cross-actor call to a synchronous method (§3). It needs `FuncInfo::is_async`, a new index field set from `effects.is_async`.
- Closures:
  - A closure literal passed where an async function type is expected, such as `Task`, `addTask`, or a parameter of type `() async -> T`, is lowered as an `async move { … }` block when the callee is a runtime entry point (`Task`, `addTask`, `async let`).
  - A user function parameter `() async -> T` is `impl AsyncFnMut() -> T` in parameter position. `AsyncFn*` is stable in the pinned toolchain.
  - An `@escaping` async parameter that a closure or task body calls (`group.addTask { await transform(x) }`) is shared instead.
    - Its type is `impl AsyncFn(..) -> T + 'static`. The function body rebinds it as `ts_shared_async_fn<N>(op)`: an `Rc` of the closure, called through a shared `Fn` that returns a boxed future holding its own `Rc`.
    - Each task body that names it starts with `let op = op.clone();`, the same hoisting as `copy x`.
    - Because the calls may overlap, the closure is `AsyncFn` and cannot mutate its captures. That matches a `@Sendable` closure. A non-`Sendable` one that mutates is rustc's error, in Swift's words: "mutation of captured var 'n' in concurrently-executing code" (Swift itself accepts this one).
  - `copy x` inside any escaping closure is hoisted to `let x = x.clone();` before the closure, as in a task body. This gives the closure its own copy, and the enclosing scope keeps `x`.
  - A task body that ends with `throw` has no `Ok(())` tail: its value type comes from the context, as with a body that returns a value.
  - A stored async closure is `Rc<dyn Fn() -> AsyncFnFuture<T>>` (see "Stored and returned async closures as built" above).

#### 1.2 Entry points

- **Top-level code.** If any top-level statement contains `await`, `async let`, `for await`, `Task {` or a task group, the synthesized `main` is `fn main() { ::rustyswift_rt::task::block_on(async move { <statements> }) }`. The check is a syntactic walk, as for `count_returns`. Today's top-level `try` handling stays inside the block.
- **`@main` with `static func main() [async] [throws]`.** This lowers to `fn main() { App::main() }`, or `fn main() { ::rustyswift_rt::task::block_on(App::main()) }` when it is `async`. A throwing `main` goes through the existing unhandled-error path (`ts_try_top`: `Fatal error: Error raised at top level: …`). `@main` in a module with top-level code, or on a type without a `static func main()`, is an error worded as Swift's.
- **When `main` returns.** As in Swift, the program exits and unfinished unstructured tasks are dropped. `block_on` returns as soon as the main future completes.

#### 1.3 Tasks

| Swift | Lowering |
|---|---|
| `let t = Task { body }` | `let t = ::rustyswift_rt::task::Task::spawn(async move { body })` (the body's `throws` makes it `Task<T, E>`) |
| `Task.detached { body }` | `::rustyswift_rt::task::Task::detached(async move { body })`: the same (in a program with task-local values, the body is wrapped in `local::detach`, §1.3.1) |
| `await t.value` / `try await t.value` | `t.value().await` (returns `T`, or `Result<T, E>` for a throwing task) |
| `t.cancel()` | `t.cancel()` |
| `Task.isCancelled` | `::rustyswift_rt::task::is_cancelled()` (the *current* task's flag) |
| `try Task.checkCancellation()` | `::rustyswift_rt::task::check_cancellation()?` (`Result<(), CancellationError>`) |
| `try await Task.sleep(nanoseconds: n)` / `Task.sleep(for: .milliseconds(n))` | `::rustyswift_rt::task::sleep_ns(n).await?` |
| `await Task.yield()` | `::rustyswift_rt::task::yield_now().await` |
| `Task<T, Never>` / `Task<T, Error>` (a type annotation) | `::rustyswift_rt::task::Task<T>` / `Task<Result<T, Box<dyn Error>>>` |
| `CancellationError()` | `::rustyswift_rt::task::CancellationError::new()` |

`type_of` knows a task's value type when the body is one expression (`Task { await work() }`)
or declares it (`Task { () -> Int in … }`). That is how `t.value` gets its type, including the
labels of a tuple result. `for x in await f()` is an ordinary loop over an awaited value. The
AST marks a real `for await` with `StmtKind::For::is_await`, because both forms carry an `Await`
expression as `seq`.

A `Task` body captures by `move`, as every escaping closure in RustySwift already does
("Closures do not share captured variables"). Swift 6 rejects mutating a captured `var` inside
a `Task` ("mutation of captured var 'x' in concurrently-executing code"). RustySwift reports the same
error rather than silently mutating a copy. An assignment whose place goes through a class
reference (`counter.count += 1`, `tally.counter.count`, `counters[0].count`) changes the shared
object, not the captured variable, so it is allowed, as in Swift (`task::place_through_reference`,
by the type of each base along the place).

#### 1.3.1 Task-local values (`lower/task_local.rs`, runtime `task::local`)

```swift
enum Trace { @TaskLocal static var id: Int = 0 }
await Trace.$id.withValue(7) { await work() }
```

- The `static var` stays an ordinary global cell, holding the default. Its cell field
  (`Trace__static__id`, unique in the module) is the key of the binding.
- A read (`Trace.id`, `Self.id`, `id` in the type) is
  `task_local_get(__TsTaskLocals, "Trace__static__id", || <the cell's value>)`: the innermost
  binding in effect, downcast from an `Rc<dyn Any>`, else the default.
- `Trace.$id.withValue(v) { body }` is `with_task_local(__TsTaskLocals, key, v, || body)`. A body
  that awaits is an `async` closure that borrows its captures, and the call is
  `with_task_local_async(__TsTaskLocals, key, v, async || body).await`. A throwing body's
  `Result` gets `?`.
- The bindings in effect are a persistent list (`Option<Rc<Binding>>`, newest first) in a
  thread-local. `withValue` pushes one and restores the old list when the body ends (a guard,
  so also on unwinding).
- That thread-local is a field of the module's static of global cells (`__tsG_<crate>`), present
  only when the module declares a task-local, and `__TsTaskLocals` is a unit struct emitted beside
  it that implements `task::local::Cell` to reach it. The runtime has no static of its own for
  this, and the executor is unchanged. Both matter: a new static in the runtime, or a new
  `TaskState` field, changes how the runtime is compiled and so the machine code of every program,
  even ones without tasks. As built, a program without task-local values is instruction for
  instruction what it was (all 12 benchmarks compared).
- Each task has its own list. In a module with task-local values, the body of every task it
  starts is wrapped: `local::inherit(__TsTaskLocals, fut)` for `Task { }`, `async let` and a
  group's `addTask` (the creating task's list, an `Rc` clone), `local::detach(__TsTaskLocals,
  fut)` for `Task.detached` (none). The wrapper (`Scoped`) installs the task's list in the
  thread-local while the task is polled, and takes it back, with whatever the task bound
  meanwhile, when it suspends. So a binding alive across a suspension is seen by neither the
  tasks that run meanwhile nor, for a task's binding, the main task. The main task and
  synchronous code use the thread-local's list directly.
- Limits: task-local values are per module. A `public` `@TaskLocal` of a library is an error
  (its clients would read only the default); the library binds and reads its internal ones
  through its own functions (`tests/modules/packages/Traced`). The wrapping is per module too,
  so a task that a library without task-local values starts runs with the bindings of the task
  that polls it, not its creator's.
- Errors: assigning a task-local ("cannot assign to property: 'id' is a get-only property"),
  `@TaskLocal` on an instance property (Swift's wording), `$id` used other than for
  `withValue`, a global `@TaskLocal var` and a library's `public` one (not supported yet).

#### 1.4 `async let`

```swift
async let a = fetch(1)
async let b = fetch(2)
let total = await a + b
```

lowers to

```rust
let a = ::rustyswift_rt::task::spawn_child(async move { fetch(1).await });
let b = ::rustyswift_rt::task::spawn_child(async move { fetch(2).await });
let total = a.join().await + b.join().await;
```

- `spawn_child` registers the child with the current task. When the scope ends, a child that is still running is cancelled and awaited, which is Swift's implicit await of unawaited `async let`. This is done by `Drop` on the handle: it cancels the child, and `block_on`/the parent's scope drains it.
- `async let` with `try` awaits as `a.join().await?`.
- A pattern `async let (x, y) = …` is deferred.

#### 1.5 Task groups

```swift
let sum = await withTaskGroup(of: Int.self) { group in
    for i in 1...3 { group.addTask { await square(i) } }
    var s = 0
    for await v in group { s += v }
    return s
}
```

lowers to

```rust
let sum = ::rustyswift_rt::task::with_task_group::<i64, _, _>(async move |group| {
    for i in 1..=3 { group.add_task(async move { square(i).await }); }
    let mut s = 0;
    while let Some(v) = group.next().await { s += v; }
    s
}).await;
```

- `TaskGroup<T>` is an `Rc` handle, so the body can hold it by value and closures can clone it.
- `with_task_group` awaits every child that is still running before it returns, so the group is structured.
- `withThrowingTaskGroup` uses `ThrowingTaskGroup<T, E>`:
  - `next()` returns `Result<Option<T>, E>`;
  - the first error cancels the other children, then propagates;
  - `for try await v in group` → `while let Some(v) = group.next().await? { … }`.
- Supported: `addTask`, `next`, `waitForAll`, `cancelAll`, `isEmpty`, and `for await` over the group.
- Deferred: `addTaskUnlessCancelled` and the discarding groups.

Results arrive in **completion order**. That order is deterministic here (§2.2) but not in Swift,
so conformance programs must only print order-independent results: sums, sorted arrays, counts.

#### 1.6 `for await`

`for await` over a task group reads it through `next()`:
`while let v = [try] await group.next() { … }`.

**v1.1: `AsyncSequence`, `AsyncStream`, continuations.** None of these needs a change to the
executor model. Each is a future that registers the waiting task's waker and returns `Pending`
until another task (or the same one, earlier) provides a value. The single-threaded FIFO
executor and its deadlock trap apply as they are.

- **`for await` over anything else.** `for [try] await x in seq { body }` becomes Swift AST
  before lowering:
  ```
  do { var __it = seq.makeAsyncIterator(); while let x = [try] await __it.next() { body } }
  ```
  The conformance is checked by shape, as Swift's `for await` does: whatever has
  `makeAsyncIterator()` and an async `next() -> Element?` can be iterated.
  - The iterator is usually a nested `AsyncIterator` type (§ Nested types); a top-level one is
    named by `typealias AsyncIterator = …`.
  - A throwing `next() async throws -> Element?` is read with `for try await`.
- **`S: AsyncSequence` as a generic constraint** (#289). These are runtime traits in
  `task::stream`, re-exported as `::rustyswift_rt::AsyncSequence` / `AsyncIteratorProtocol`:
  ```
  trait AsyncIteratorProtocol { type Element;
      fn next(&mut self) -> impl Future<Output = Result<Option<Self::Element>, Box<dyn Error>>>; }
  trait AsyncSequence { type Element; type AsyncIterator: AsyncIteratorProtocol<Element = Self::Element>;
      fn makeAsyncIterator(&self) -> Self::AsyncIterator; }
  ```
  - **Forwarding impls.** A struct, enum or class that declares the conformance gets an impl
    (`stream.rs`, `async_conformance_impls`) that forwards to its own method:
    - `Self::next(self)` (wrapped in `Ok`, or with `map_err(Into::into)` for a throwing one);
    - `Self::makeAsyncIterator(self)` (a copy for a `consuming` one).

    A `Type::f` path picks the inherent method, so the impl does not call itself. Concrete code
    keeps calling the type's own methods, so a non-throwing `next()` stays non-throwing there.
    - A class conforms through its storage struct. The runtime forwards `Rc<C>` to it.
    - A sequence whose `makeAsyncIterator()` returns an iterator of this file that does not
      declare `AsyncIteratorProtocol` gets no impl. `for await` still works over it, but a
      generic call is rustc's "does not conform".
    - Streams implement the traits in the runtime.
  - **Throwing.** A generic iterator's `next()` always throws, as in Swift 5, where `Failure`
    is not known. So `for await` over a generic `S` (or `some AsyncSequence`) is an error that
    asks for `for try await`.
  - **Calls.** `stream.rs` (`generic_async_part`) recognizes the following receivers by their
    Swift type:
    - `S` with `S: AsyncSequence`, and `some AsyncSequence`;
    - `S.AsyncIterator`;
    - `I` with `I: AsyncIteratorProtocol`.

    On these, it lowers `makeAsyncIterator()`, and `next()` with `.await` and `?`. The type
    environment gives these calls the types `S.AsyncIterator` and `S.Element?`.
  - **Scope.** A method of a bound on an associated type (`it.next()` on `S.AsyncIterator`)
    needs its trait in scope. A file that lowers such a constraint imports
    `AsyncIteratorProtocol as _`. It does not import `AsyncSequence`.
    - Method lookup takes a by-value receiver before an autoref one. So an in-scope
      `makeAsyncIterator(&self)` could shadow a type's own `consuming` method.
    - An imported `next(&mut self)` loses to a type's own `mutating func next()`, which has the
      same receiver.
  - **Same-type requirements.** `where S.Element == Int` becomes
    `S: AsyncSequence<Element = i64>`. The same lowering works for an associated type of
    `Sequence` or of a crate protocol (`where C.Item == Int`).
  - **Nested types.** A nested iterator that captures `Base` also takes the outer type's
    requirements on `Base` (`where Base.Element == Int`).
  - **`Element: Clone`.** Both traits require it: Swift elements are copyable, and generic code
    copies them (`copy x`). Stream conformances require `T: Clone`.
  - **Closure fields.** In a memberwise init of a generic adapter,
    `Filtered(base: words, isIncluded: { $0.count > 3 })`, the closure's type
    `(Base.Element) -> Bool` needs `Base`. It is taken from the argument of a field typed
    `Base`. `Element` is then read from that type's own `typealias Element` (indexed as
    `member_aliases`) or from its stream type. If it cannot be found, it is left to inference.
  - `any AsyncSequence` is an error, as for other protocols with async requirements.
- **`AsyncStream<T>` / `AsyncThrowingStream<T, Error>`** (runtime `task::stream`).
  - A stream and its continuations share `Rc<RefCell<StreamState<T>>>`, which holds:
    - an unbounded `VecDeque` buffer (Swift's default `.unbounded` policy);
    - the finished flag and an optional error;
    - the consumer's waker;
    - a count of live continuations.
  - Construction:
    - `AsyncStream<Int> { continuation in … }` runs the closure at once, as Swift does.
    - `AsyncStream.makeStream(of: Int.self)` returns `(stream:, continuation:)`.
  - `continuation.yield(v)` follows Swift's `_Storage.yield` and returns its
    `YieldResult` (runtime `task::YieldResult<T>`: `enqueued(i64)`, `dropped(T)`,
    `terminated`):
    - with the consumer waiting and nothing buffered, the value is handed over in a slot of its own
      (`handed`) and wakes it: `.enqueued(remaining: limit)`;
    - otherwise the buffering policy (`task::BufferingPolicy`, given to `with_policy` /
      `make_stream_with_policy`) decides: `.unbounded` appends (`.enqueued(Int.max)`),
      `.bufferingOldest(n)` drops the new value when full, `.bufferingNewest(n)` drops the oldest;
    - after the stream ended, `.terminated`.
  - The enums (`YieldResult`, `Termination`, `ThrowingTermination`, `BufferingPolicy`) are
    `#[non_exhaustive]`, as Swift's are not frozen. Their cases resolve through the scrutinee's
    Swift type (`AsyncStream<T>.Continuation.YieldResult`: `expect_enum` gives a `$YieldResult`
    marker, `stream::stream_case` the variant). A `switch` without `@unknown default` gets an arm
    `_ => abort()` that is never reached.
  - `continuation.onTermination = { how in … }` is `set_on_termination(…)` (a throwing stream's
    handler gets `.finished(Error?)`), and `= nil` clears it. The handler runs once, outside
    the state's borrow:
    - with `.finished`, from `finish()` or when the last continuation is dropped;
    - with `.cancelled`, when the consumer goes away. That is when the consuming task polls `next()`
      after being cancelled, or when the last `AsyncStream`/iterator copy is dropped (the state
      counts them, `consumers`).
    - A handler set after the end is not called, as in Swift.
  - Everything in `task/stream.rs` is generic or `#[inline]`. A non-generic function or static in the
    runtime changes how the runtime is compiled, and so every program's machine code.
  - `finish()` / `finish(throwing: e)` end the stream. Dropping the last continuation copy
    finishes it too, as releasing it does in Swift.
  - `next()` returns, in order:
    1. a buffered value;
    2. the stored error, once;
    3. `nil` once finished;
    4. `nil` if the consuming task is cancelled (Swift ends iteration on cancellation; the
       cancel wakes the task). Elements buffered before the cancellation are still delivered
       first, as in Swift;
    5. otherwise it suspends.
  - A second iterator over one stream traps, as Swift's single-consumer streams do.
- **`withCheckedContinuation` / `withCheckedThrowingContinuation`** (and the `Unsafe`
  spellings).
  - The body runs at once with a `CheckedContinuation<T, E>` handle. The call then suspends
    until `resume(returning:)` / `resume()` / `resume(throwing:)` fills a one-shot slot and
    wakes the waiter. The resume may come from another task, or from the body itself, in
    which case the call does not suspend.
  - Resuming twice traps with Swift's message:
    "SWIFT TASK CONTINUATION MISUSE: … tried to resume its continuation more than once".
  - Never resuming leaves the task suspended. That ends in the executor's deadlock trap, where
    Swift would log a leak and hang.
- **Compiler** (`lower/stream.rs`).
  - Calls on these runtime types are recognized by their Swift type, as task groups are:
    - `AsyncStream<T>`, `AsyncStream<T>.Continuation`, `AsyncStream<T>.Iterator`;
    - the `Throwing` forms;
    - `CheckedContinuation<T, E>`.
  - Those types also lower in annotations.
  - `next()` is awaited, plus `try` for a throwing stream.
  - The continuation methods are synchronous.

### 2. Executor (`rustyswift-rt/src/task/`, std only)

**Pruning finished children (#319).** A task keeps its children so that cancelling it reaches
them, and drops the finished ones (held by nothing but the list). Before, every `add_child` scanned
the whole list, so a task group with n children was O(n²). Now `push_child` prunes only when the
list is full and would grow, once per doubling, so adding a child is amortized O(1). A task
group's own list (`GroupInner::add`) is pruned the same way; before, it never was. Every live child
is still in the list, so cancellation is unchanged.

#### 2.1 Structure

- **Tasks** live in a thread-local table (`HashMap<usize, Slot>`, ids never reused). A slot holds
  the task's `Pin<Box<dyn Future<Output = ()>>>`, its waker and its `TaskState` (cancellation
  flag, waker, children). The future is taken out of its slot while it is polled, so a task can
  spawn others during its poll.
- **The ready queue** is an `Arc<Mutex<VecDeque<usize>>>` of task ids. Wakers are
  `Arc<TaskWaker { id, queue, queued: AtomicBool }>` through `std::task::Wake`: a wake pushes the
  id once until the task is polled again. Wakers are `Send + Sync`; the futures are not, and
  never leave their thread. There is no `unsafe` in `rustyswift-rt/src/task` (`#![forbid(unsafe_code)]`).
- **The current task** is set around each poll; `is_cancelled()`, `check_cancellation()` and
  `sleep_ns` read it.
- **Timers** are a `BinaryHeap<Reverse<Timer { at: Instant, seq, waker }>>`. `sleep_ns`
  registers its deadline on the first poll and returns `Pending`.
- **`block_on(main)`** loop: pop the next ready id and poll that task (`main` is the id
  `usize::MAX`); return when `main` completes. When nothing is ready, fire **one** timer, the
  earliest by `(deadline, seq)`, after sleeping in real time until its deadline if needed; then
  run what it woke. Timers never fire while a task is ready, so the interleaving never depends
  on the speed of the machine. The price: a task that keeps yielding (`Task.yield()` in a loop)
  starves sleepers until it stops.
- **When `main` returns**, unfinished tasks are abandoned without being dropped
  (`mem::forget`), as a Swift process exits without running them further or their captures'
  `deinit`s.
- **Deadlock.** If `main` is pending, nothing is ready and there are no timers, nothing can ever
  run again. Swift would hang. RustySwift traps: `Fatal error: all tasks are suspended; nothing can
  resume them`. This is a deviation, chosen because a hung test is worse than a trap.

#### 2.2 Determinism

- FIFO polling, timers ordered by `(deadline, sequence)`, and one thread make every run of a program print the same output.
- This is a guarantee of RustySwift, not of Swift. The book will say so, and the conformance rule in §1.5 applies.

#### 2.3 Runtime-agnostic code generation

Generated code uses only these, and never a type from an executor:
- `task::{block_on, Task, spawn_child, with_task_group, with_throwing_task_group, sleep_ns, yield_now, is_cancelled, check_cancellation, CancellationError}`;
- with `--threads N` also `task::{block_on_threads, hop_main}` and `Task::spawn_local` (§2.3.1);
- the actor helpers in §3.

Every future the compiler produces is plain Rust `async`. So the same generated crate can run
on another backend if that backend implements those entry points.

#### 2.3.1 The threaded executor (`--threads N`, `task/mt.rs`)

Opt-in (docs/design/proposals/multithreaded-concurrency.md, stage 3). The runtime is built twice
(`crates/rustyswiftc/build.rs`): the default one, and in `mt/` one with the `mt` Cargo feature,
where `task::mt` replaces the single-threaded executor (`task/st.rs`) under the same names. The
default build does not compile `mt`, so a program built without `--threads` gets the code it got
before (the 12 benchmarks keep their opcodes). `rustyswiftc --threads N` (`rustyswift
build|run|test --threads N`, a package's `[async] threads = N`) links the `mt` runtime and its own
core (`core-mt-<key>`), and makes these changes to the lowering:
- the entry point is `block_on_threads(N, main)` (`0`: one worker per CPU);
- `Task { }` that inherits the main actor's isolation (top-level code, `@MainActor` code) is
  `Task::spawn_local`: it stays on the main thread. One started in an actor's method or in code
  isolated to another global actor is `Task::spawn(isolated(<actor>, body))` (below);
- an awaited call or access isolated to `MainActor`, from outside it, is
  `{ let __ts_main = hop_main().await; … }`, and `MainActor.run`'s body is too: the task runs on
  the main thread while it holds the guard. A task-local's default is read through its
  initializer (`__gi_<field>()`) and a lazy `let` cell is `Global::lazy_let`, so both can be
  read on any worker;
- actors and global actors other than `MainActor` run on their own serial queues (stage 4,
  `task/mt/actor.rs`). An actor is lowered as a Sendable class (`Arc`, `SyncField` for each
  `var`) with an `__ts_queue: ActorQueue` field and `impl Actor`, so it is `Send + Sync`. An
  `async` method, or a function isolated to a global actor `G` (`global_actor("G")`, a static
  queue per name) or taking an `isolated` parameter, wraps its body in
  `isolated(<actor>, async move { … })`: the task takes the actor's turn for each poll and gives
  it back when the body suspends, which keeps Swift's reentrancy. An awaited synchronous access
  from outside (`await c.value`, `await c.bump()`, `await G.f()`) is
  `{ let a = &c; let _g = enter(a).await; … }`. The turn belongs to a task, so one that holds it
  takes it again without waiting. A `@globalActor actor G`'s instances use `global_actor("G")`
  as their queue, so `G.shared`'s methods and `@G` code run on one executor, as in Swift. An
  `async` closure isolated to `G` (`{ @G in … }`, `Task { @G in … }`, a closure for a
  `@G () async -> T`) runs its body in `isolated(global_actor("G"), async { … })`, or after
  `hop_main` for `@MainActor`. Without `--threads` none of this is emitted;
- globals live in one plain `static` per crate (`global/mt.rs`; "Globals" above), task-locals
  in their own `#[thread_local]` cell;
- `T: Sendable` and `@Sendable` closure types are `SwiftSendable + Send + Sync`.

The executor: the calling thread is worker 0 and the main thread, plus `N - 1` threads. A task
whose future is `Send` is kept in a shared table and queued on the shared queue; any worker polls
it, one at a time (a wake during a poll re-queues it afterwards). Any other future stays in its
spawner's thread-local table and queue (§4 of the proposal). The choice is made with
specialization on `Send`, at monomorphization, where an `async` block's type is fully known.
Queue entries carry a ticket, and a worker runs the oldest of its local and the shared queue's
fronts, so one worker reproduces §2.1's FIFO order, timers included: `--threads 1` prints what
the default executor prints (`tests/threads/run.sh` checks this for every async program of
`tests/run` and the conformance corpus). Timers are one heap; an idle worker waits on a condvar
until the earliest deadline. Deadlock (every worker idle, nothing queued, no timer) traps as in
§2.1; a trap on a worker ends the process with status 101. A task that holds actors is `Send`
and runs on any worker, and so is one that holds an `AsyncStream` of `Send` elements, its
continuation or a non-throwing checked continuation (`Arc<SyncCell>` state in this runtime,
`task/stream.rs`); one that holds a non-Sendable class or an `AsyncThrowingStream` (whose stored
`any Error` is `Rc`; its continuation is `ThrowingContinuation` here) stays on its spawner's
worker. Deviations of stage 4 (non-`Send` globals tied to the main
thread, `@Sendable` async closures not yet `Send`) are listed in the proposal's §8.

#### 2.4 Plugging in tokio (optional, last phase)

- `rustyswift.toml`: `[async] runtime = "tokio"`, with the `[rust] deps` Cargo package listing `tokio = { features = ["rt", "time"] }`. Or the CLI flag `--async-runtime tokio` together with `--deps`.
- The compiler then emits this `main`:
  - `::rustyswift_rt::task::install(::rustyswift_rt::task::Backend { spawn_local, sleep, … })` with closures over `tokio::task::spawn_local` and `tokio::time::sleep`;
  - then `tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(LocalSet::new().run_until(main_future))`.
- `rustyswift-rt` keeps no dependency on tokio: `Backend` is a struct of `fn` pointers / boxed closures, and the built-in executor is the default `Backend`.
- **Test:** an interop test with a vendored tokio would need network access to build, so this phase is gated on the deps cache. Its test is `tests/interop/async_tokio`. It is skipped, not failed, when the crate is unavailable, as `tests/interop` already does for missing crates.

### 3. Actors

```swift
actor Counter {
    var value = 0
    func increment() -> Int { value += 1; return value }
}
let c = Counter()
print(await c.increment())
```

- **Representation.**
  - An actor lowers exactly like a final class (`classes.md`): the Swift type `Counter` is `Rc<Counter>`, each `var` is a `Field<T>`, and methods take `&self`.
  - `deinit`, identity (`===`) and printing (`main.Counter`) work as they do for classes.
- **Why no lock or queue.** With the single-threaded executor, no two tasks run at the same time, and a task gives up the thread only at an `await`. That gives exactly Swift's actor guarantees:
  - accesses between suspension points are exclusive;
  - actors are re-entrant across `await`.
  - `Field<T>` still traps on overlapping accesses within one task.
- **Isolation, checked at compile time** (Swift's rules, Swift's wording):
  - From outside the actor, reading a stored `var` requires `await`; mutating it is an error: "actor-isolated property 'value' can not be mutated from a nonisolated context".
  - A call to an actor method from outside must be marked `await`: "expression is 'async' but is not marked with 'await'". The note says "calls to instance method 'increment()' from outside of its actor context are implicitly asynchronous". The `await` is then dropped in lowering (§1.1).
  - Inside the actor (`self`), access is synchronous.
  - `nonisolated func` is accepted; its own body is outside the actor, so `self`'s state is
    reached as from outside ("actor-isolated property 'count' can not be referenced from a
    nonisolated context"). So is the body of a `@Sendable` closure ("… can not be referenced
    from a Sendable closure", "… can not be mutated from a Sendable closure") and of a task that
    does not inherit the actor's isolation (`Task.detached`, `addTask`, `async let`, whose
    initializer is awaited implicitly). `FnCtx::actor_turn` records which contexts are isolated
    to `self`'s actor; a closure or local function inherits its context's, as `Task { }` does.
  - "From outside" means a receiver of actor type that is not `self`, or `self` in such a context. The lowering's `type_of` decides this. If the type is unknown, no check is made; the program then runs correctly, it just isn't rejected the way Swift would reject it.
- **Global actors** (`lower/isolation.rs`): `@MainActor` and the program's `@globalActor` types (which must declare `static let shared`, else "type 'X' does not conform to protocol 'GlobalActor'").
  - They change nothing at run time: every task runs on the main thread. `await MainActor.run { … }` runs the closure. A sync isolated call under `await` loses the `await` in lowering, as an actor's does (§1.1).
  - **Declarations.** `isolation::collect` records, before the lowering:
    - the global functions and `var`s marked with a global actor;
    - each type's actor;
    - each member's isolation: its own attribute, else its type's or its extension's, `None` if `nonisolated`;
    - every function, method and initializer of a name with its labels, parameter types and
      isolation (`Isolations::overloads`): a call is checked against the overload its labels,
      then the types of its arguments (where `type_of` knows them), select, else the first one.

    The libraries the program imports are collected too, from their interfaces' declarations,
    so a client is checked against a library's isolated functions, types and members.

    `let`s, and stored properties of value types, are reachable from anywhere, as in Swift.
  - **Contexts.** `FnCtx::isolation` holds a context's isolation:
    - `func` sets it from the declaration;
    - a closure takes `{ @G in … }` (parsed into `Closure::global_actor`), a hint (`Task.detached` is nonisolated, `MainActor.run` is on the main actor), or the global actor of the function type it is written for (`let f: @MainActor () -> Int = { … }`);
    - top-level code is on the main actor when it awaits (SE-0343), else nonisolated;
    - otherwise a context inherits from the enclosing one, and then from its type.
  - **Checks** (`check_global_isolation`, beside the actor checks), with swiftc 6's messages, which are errors in both language modes:
    - "call to main actor-isolated global function 'f()' in a synchronous nonisolated context";
    - "… cannot be called from outside of the actor" / "… cannot be accessed from outside of the actor" (async code without `await`);
    - "… can not be referenced from global actor 'DB'";
    - "… can not be mutated from the main actor".

    - an initializer: its own attribute, else its type's (also the implicit and memberwise
      ones): "call to main actor-isolated initializer 'init(title:)' in a synchronous nonisolated context";
    - a value of a global-actor function type (`@MainActor () -> Int`, kept by the parser as
      `Effects::global_actor`): "call to main actor-isolated parameter 'p' in a synchronous
      nonisolated context" (`let 'f'`, else `function`, as Swift says), and "expression is
      'async' but is not marked with 'await'" in async code.

    Names are spelled as Swift spells them: `f()`, `f` (unlabeled parameters only), `add(_:to:)`, `init(_:)`. In top-level code that awaits, a variable cannot have a global actor ("top-level code variables cannot have a global actor").
  - **Not checked.** Members of the global actor type itself.
  - A `static let` whose initializer makes an object of one of the module's classes or actors
    (`static let shared = Ledger()`) is a lazy global cell, like a `static var`, so every
    access reaches the one instance.
- **`isolated` parameters** (SE-0313): `func f(_ c: isolated Counter)` is isolated to `c`, so its body reaches `c`'s state without `await`; a call from outside the actor awaits ("call to actor-isolated global function 'f' in a synchronous nonisolated context" otherwise), and a non-actor type is "'isolated' parameter type 'Int' does not conform to 'Actor' or 'DistributedActor'".
- **Multi-threaded actors.** With `--threads N`, each actor and each global actor other than `MainActor` has a serial queue on the thread pool (§2.3.1; stage 4 of the proposal). The isolation checks above are what place the queue's turns: every place that needs `await` takes the turn.

### 4. `Sendable` and classes

- **Today.** Class objects are `Rc` (`!Send`), except a `final class C: Sendable` whose stored properties are all `let`s of `Sendable` types: that one is `Arc<C>`, built with `alloc_sendable` (`classes.md` §17; stage 1 of the proposal below). A class that conforms to `Sendable` and breaks that rule is an error, as in Swift 6. `weak`/`unowned` references to it are `Arc`-backed (`WeakRef<C, Arc<C>>`), and the existential of a class-constrained protocol that refines `Sendable` is `Arc<dyn P>`. As `AnyObject`, an `any P` of another class-constrained protocol, or a thrown error, the object is held in an `Rc<SharedObject<C>>` whose identity, casts and weak references are the `Arc` object's. `T: Sendable` is `T: SwiftSendable`, an auto trait: a value type has it when what it stores does, no class but a Sendable class does, and actors, task handles and continuations implement it (they are `Rc`s until the threaded runtime, so not yet `Send`). A synchronous `@Sendable` closure is `Fn + SwiftSendable`, stored as an `Arc` (stage 2); an `async` one is not yet distinguished.
- **With the single-threaded executor.** Nothing crosses a thread. `Task { }` can capture `Rc` classes, which Swift 6 also allows in many region-isolated cases. So `Task` closures are not checked for `Sendable` captures, and `@Sendable` on an `async` function type is accepted and ignored. An `@unchecked Sendable` class is an `Arc` whose `var`s are `SyncField`s, which trap on an access that overlaps a modification, in both modes, and `nonisolated(unsafe)` turns off the checks for one declaration (stage 6 of the proposal).
- **With a multi-threaded backend** (deferred; designed in [the multi-threaded concurrency proposal](design/proposals/multithreaded-concurrency.md), which refines the points below):
  - `spawn` requires `Send + 'static`, and rustc enforces it.
  - The rewriter turns rustc's "`Rc<C>` cannot be sent between threads safely" into Swift's "capture of 'c' with non-Sendable type 'C' in a '@Sendable' closure", and the lowering reports the same for an `async` `@Sendable` closure, whose future rustc does not check. Done (stage 5); "future cannot be sent between threads safely" has no case, since a future that is not `Send` stays on its worker. In threaded mode a `static var` that no global actor isolates is "static property 'x' is not concurrency-safe because it is nonisolated global shared mutable state", as in Swift 6.
  - Actors become `Arc` + lock (Sendable classes are `Arc` already). Done for the threaded executor (§2.3.1): actors are `Arc` with `SyncField`s and a queue, and `T: Sendable` is `T: SwiftSendable + Send + Sync` there.
- **Region isolation** (SE-0414; stage 7 of the proposal, `lower/region.rs`). A task's closure is a `sending` parameter: Swift 6 rejects one that captures a value the code starting it can still reach (a non-Sendable parameter or `self`: "passing closure as a 'sending' parameter risks causing data races …"), or a non-Sendable local that is used after the task starts ("sending value of non-Sendable type '() async -> ()' risks causing data races"). Rust's `Send` has no such rule, so these come from a pass after lowering, which follows each body that starts a task with the regions the syntax shows. They are errors with `-swift-version 6` and warnings with `--threads` or `-strict-concurrency=complete` (swiftc's Swift 5 mode), at swiftc's positions. The same pass checks values a call sends (to an actor, to a global actor's function, to a nonisolated `async` function, method or protocol requirement from isolated code, with a method's receiver, through a closure value by its type's isolation, for a `sending` parameter), the values an `async let` takes until it is read, the captures of a closure isolated to a global actor (`Task { @MainActor in }`), which are sent one by one, the values a nested function uses where it is called, and the closures in top-level code, which run on the main actor.

### 5. Effects

- **`async throws`.** `Result` inside the future (§1.1). A function can be `async`, `throws`, typed `throws(E)`, or any combination; the error type rules are the existing ones.
- **Ordering of `try` and `await`.**
  - Swift requires `try await`, in that order. `await try f()` is an error: "'try' must precede 'await'".
  - `try` covers the awaited call, so the lowering is `f().await?`, never `f()?.await`.
- **Cancellation.**
  - Cancellation is cooperative and does not stop a task by itself.
  - `cancel()` sets the flag on the task and, recursively, on its `async let` children and group children.
  - `Task.isCancelled` and `check_cancellation` read the flag. `Task.sleep` wakes early and throws `CancellationError`.
  - A cancelled group's `addTask` still adds the task, as in Swift, and that task sees the flag set.
  - `CancellationError` prints as `CancellationError()`.
- **`Task.sleep`.**
  - Real time (`Instant`), so tests use milliseconds.
  - Ordering among sleepers is by deadline, then by the order `sleep` was called, so equal deadlines finish in call order.
  - The non-throwing `Task.sleep(_:)` overloads are deferred; v1 has `sleep(nanoseconds:)` and `sleep(for: .milliseconds/.seconds)`.

### 6. Scope

**v1, in five PRs, each with tests:**
1. **Executor and entry points.**
   - Executor: `block_on`, slab, wakers, timers, deadlock trap.
   - Top-level `await`; `@main` with `async main`.
   - `try await` lowering; `FuncInfo::is_async`; the async diagnostics (§7).
2. **Tasks.**
   - `Task {}` / `Task.detached`, `value`, `cancel`.
   - `isCancelled`, `checkCancellation`, `sleep`, `yield`.
   - `async let`.
3. **Task groups.**
   - `withTaskGroup`, `withThrowingTaskGroup`.
   - `addTask`, `next`, `for await` / `for try await` over a group, `waitForAll`, `cancelAll`.
4. **Actors.**
   - `actor` lowering and isolation checks; `nonisolated`.
   - `@MainActor` accepted; `MainActor.run`.
5. **Async protocol requirements and closure parameters.**
   - Protocol requirements (`impl Future`).
   - `AsyncFnMut` parameters.
   - Book chapter "Concurrency" and differences entries.

**Deferred:**
- `resume(with:)`, a stream's buffering policy held in a variable (the rest of `AsyncSequence`,
  `AsyncStream` and continuations is v1.1, §1.6);
- global `@TaskLocal var`s (task-local `static var`s are §1.3.1), priorities (parsed and ignored), `addTaskUnlessCancelled`, discarding groups;
- `any P` with async requirements; async properties (`var x: T { get async }`); `async let` tuple patterns;
- distributed actors; the isolation of a global actor type's own members;
- multi-threaded execution beyond the opt-in executor of §2.3.1: `@Sendable` async closures, `Send` throwing streams, Swift 6's region-isolation errors in the cases the proposal lists as deviations. The design and a staged plan are in [the proposal](design/proposals/multithreaded-concurrency.md) (Sendable classes, `@Sendable` closures, the threaded executor, actors on their own queues and region isolation's errors for task closures, sends and `async let` are done);
- the tokio backend (§2.4).

### 7. Diagnostics

The lowering reports these itself, before rustc sees the code. They are worded after Swift's
diagnostics. The `tests/fail` programs check the key phrase in each.

| Situation | Message |
|---|---|
| async call (or `await`) inside a synchronous function | `'async' call in a function that does not support concurrency` |
| async call without `await` | `expression is 'async' but is not marked with 'await'` |
| `await try f()` | `'try' must precede 'await'` |
| mutating an actor's property from outside | `actor-isolated property 'value' can not be mutated from a nonisolated context` |
| calling an actor method from outside without `await` | `expression is 'async' but is not marked with 'await'`, plus a note naming the method |
| mutating a captured `var` in `Task { }` / `addTask` | `mutation of captured var 'x' in concurrently-executing code` |
| a value that is not Sendable captured by an `async` `@Sendable` closure | `capture of 'x' with non-Sendable type 'C' in a '@Sendable' closure` |
| `--threads`: a `static var` (or a global `var` outside the main file) no global actor isolates | `static property 'x' is not concurrency-safe because it is nonisolated global shared mutable state` |
| `any P` with an async requirement | `a protocol with 'async' requirements cannot be used as 'any P' yet` |

Rust errors that could leak are rewritten:
- "`await` is only allowed inside `async` functions and blocks": already prevented by the first check;
- "`impl Future` is not a `Copy`": a moved task handle; reported as a Swift-style move error, like other values.

`tests/fail` programs assert, through `// not-error:`, that the words `Future`, `Pin` and `poll`
never appear.

### 8. Test plan

**Runtime unit tests** (the `tests` module of `rustyswift-rt/src/task/mod.rs`):
- FIFO order of spawned tasks;
- wake deduplication;
- timer ordering, including equal deadlines;
- cancellation propagation to children;
- `async let` drop-cancel;
- group completion order and the error-cancels-siblings rule;
- the deadlock trap (`#[should_panic]`).

**`tests/run` programs** (exact output; deterministic per §2.2):

| Program | Covers |
|---|---|
| `async_basic` | async funcs and methods, `await` in expressions, top-level `await` |
| `async_main` | `@main struct App { static func main() async throws }`, including an unhandled error |
| `async_throws` | `try await`, `do/catch` around awaits, `try?`/`try!` with `await`, typed throws |
| `task_value_cancel` | `Task {}` value, `cancel()`, `isCancelled`, `checkCancellation`, `CancellationError` |
| `task_sleep_order` | sleepers with different and equal deadlines; `Task.yield` interleaving |
| `async_let` | concurrent children, implicit cancellation of unawaited children at scope end |
| `task_group` | sum and sorted results, `waitForAll`, `cancelAll`; a throwing group that cancels siblings |
| `actor_counter` | actor state across tasks, re-entrancy across `await`, `nonisolated` |
| `main_actor` | `@MainActor` types and `MainActor.run` |

**`tests/fail` programs:** one per diagnostic in §7.

**Conformance programs** (`tests/conformance/211_*` on, written like rounds 2 and 3):
- 40–150 lines each, with Swift output worked out by hand.
- Only programs whose Swift output does not depend on scheduling: sequential awaits, results sorted or summed, a single actor's final state, cancellation that is observed deterministically.
- Planned topics:
  - an async pipeline with retries (`async throws`);
  - a bank actor with transfers;
  - a parallel word count with a task group (sorted output);
  - a timeout race (`sleep` vs work; the result is fixed by deadlines far apart);
  - a cancellable search;
  - `async let` fan-out and fan-in.

**Docs:**
- `docs/book/reference/concurrency.md`, with doc-tested examples;
- the "async/await" row in `differences-from-swift.md` replaced by the deviations:
  - deterministic single-threaded scheduling;
  - the deadlock trap;
  - no `Sendable` checking;
  - `@MainActor` is a no-op.

## Classes

Classes are specified in `docs/design/classes.md` and lowered by `lower/class.rs`. Decisions taken
since then:

- Every class gets `impl Debug for C`, which writes what `print` shows. A struct or enum with a
  class-typed field then derives `Debug` and gets its `SwiftDescription` impl
  (`Holder(name: "h", counter: main.Counter)`).
- `x === nil` is `ObjectRef::ts_object_id(&x).is_none()` (`!==` → `is_some()`), for `C?`, weak
  and unowned references.
- Weak-capture shadowing and plain field assignment in an init: see Closures and Initializers.

**`>?` and `>!`.** The lexer splits an operator run made of `>`s followed only by `?`/`!` into
`>` tokens and postfix `?`/`!`, so `W<Int>?` and `Array<W<Int>>!` parse; no Swift operator is
spelled that way.

## Nested types (issue #280)

A type declared inside a type or an extension (`struct Parser { enum Token { … } }`,
`extension Tree { final class Node { … } }`) is hoisted to the top level before indexing.
`nested.rs` does this as a pass over the Swift AST, like `file_private.rs`, so the index, the
lowering, generics and modules see only top-level types. The pass does not change how generics
or modules lower.

- **Names.**
  - `Outer.Inner` becomes `Outer__nested__Inner`, and deeper nesting chains the same way.
  - The output undoes the mangling:
    - printed values use the type's own name (`Inner(x: 1)`, as Swift's `print` does);
    - a class's qualified name is `main.Outer.Inner`;
    - `diagnostics::text::demangle` turns the name back into `Outer.Inner`.
- **Lookup.** Every type path (`Outer.Inner`, `Outer<Int>.Inner`), every expression chain
  (`Outer.Inner(x: 1)`, `Outer.Inner.make()`, `Outer.Kind.a`) and every enum-case pattern type
  is resolved with Swift's rule:
  - a simple name means the innermost enclosing type's nested type of that name, inside that
    type's body, its extensions and its nested types;
  - otherwise it means a top-level name;
  - a qualified path extends the resolved prefix as long as the next segment names a nested
    type.
  - What remains (`Outer.Inner.Element`, a member) is left as it is.
- **Outer generic parameters.** A nested type that uses the generic parameters of its
  enclosing types (`struct List<T> { struct Node { var value: T } }`) takes those parameters
  as leading generic parameters of its own, with their bounds.
  - Inside the outer type, a reference passes the parameters through (`Node` becomes
    `List__nested__Node<T>`).
  - Outside it, they come from the outer segment's arguments (`List<Int>.Node`); with none,
    rustc infers them in expressions.
  - A nested type that does not mention them stays non-generic.
- **Access control.** The hoisted type keeps its access level. A nested type with no access
  level gets its enclosing type's level when that is `private` or `fileprivate`, as in Swift.
  A `private` nested type is usable only inside its enclosing type and that type's extensions
  and nested types. Naming it from anywhere else is an error worded as Swift's:
  "'Inner' is inaccessible due to 'private' protection level".
- **Associated types.** A nested type whose name is an associated type of a protocol the outer
  type conforms to (`struct Countdown: Sequence { struct Iterator: IteratorProtocol { … } }`)
  binds that associated type, as Swift infers it. The pass adds
  `typealias Iterator = Outer__nested__Iterator` to the outer type unless the type declares
  that name itself. `for await` over an `AsyncSequence` needs no binding: it is checked by shape
  (§ Concurrency 1.6).
- **Unused parameters.** A captured outer parameter is often used only in methods
  (`struct Frame { func describe(_ e: Element) }`), and a generic struct whose stored properties
  never mention a parameter is E0392 in Rust. Such a struct gets a field
  `__phantom: PhantomData<fn() -> (T, …)>`, which the memberwise initializer and `init` fill in.
  `fn() -> …` keeps the struct `Send`/`Sync` and covariant whatever the parameters are. This
  also fixes a plain `struct P<T> { let x: Int }`.
- **Across modules (#295).** A library's interface is sliced from its source, so a nested type
  is written once, inside its enclosing declaration; the hoisted copies are left out. The
  importing module hoists the interfaces together with its own files (`hoist(units, externals,
  libraries)`), so `Outer.Inner`, `Lib.Outer.Inner` and `Box<Int>.Slot` resolve to the same
  `Outer__nested__Inner` the library compiled. A client may name only the `public` ones; any
  other is "'Inner' is inaccessible due to 'internal' protection level". The interfaces are
  therefore loaded before hoisting; their `import`s are found in the files' items.
- **Local types (#294).** `local_types.rs` runs after the nested-types pass. It handles a
  struct, class or enum declared in any block: a function, method, initializer, accessor or
  closure body, or a nested block.
  - The type is hoisted to the top level. It keeps its name when no top-level declaration
    and no other local type has it, so a derive macro or a rustc message shows `Point`.
    Otherwise it becomes `Name__local__N`, with `N` counting across the program. A first,
    counting pass over a copy of the AST finds those names.
  - The block is renamed with `file_private`'s renamer (`rename_scoped`). This covers its
    statements, nested blocks and closures, and the other local types hoisted with it.
    Blocks are handled innermost first, so an inner redeclaration shadows an outer one.
  - Because the nested pass runs first, a local type inside a method has already resolved
    the method's enclosing nested types (`Token` in `Parser`). If a local type declares nested
    types of its own, the nested pass runs a second time.
  - Printing and diagnostics drop the suffix. A qualified print shows `main.Shape.Kind`, where
    Swift shows `main.(unknown context at $…).Shape.Kind`.
  - Some declarations are errors, worded as Swift's:
    - a local type in a generic context (a generic function, a member of a generic type):
      "type 'X' cannot be nested in generic function 'f'";
    - a local protocol: "protocol 'P' cannot be nested inside another declaration".
  - A local type that uses a local variable of its function is rustc's "cannot find value".
    Swift says that the declaration cannot close over the value.
- **Not covered.** Protocols nested in generic types are an error, which Swift also gives.

## Modules, access control, libraries and packages (issue #10)

`rustyswiftc/src/module.rs`; user documentation in `docs/book/reference/modules.md`.

- **Several files, one crate.** `rustyswiftc a.swift b.swift` (or a directory) loads every file into
  rustc's `SourceMap`. The RustySwift AST holds byte offsets, so each file is parsed at its offset
  from the first file's start (the parser gets the text with that many newlines in front, since it
  reads token text back by span); one `Rb` then maps every span of every file. The items of all
  files are concatenated into one `File`, so the index, the lowering and every cross-item analysis
  (extensions, conformances, hoisted top-level `let`s, printable types) see the whole module with
  no change. rustc itself is given the first file as its input and an empty stub as the crate root.
- **Top-level code** only in `main.swift`, or in the only file; never in a library
  (`expressions are not allowed at the top level`). Top-level `let`s of other files come first in
  the synthesized `main`.
- **One Rust module per file** (only when there are several files): after lowering (and after the
  `import` uses are added), each top-level item goes into the `mod __file<N>_<stem>` of the file
  its span points into (the synthesized `main` into `main.swift`'s). Visibility: `public` → `pub`,
  `private`/`fileprivate` → inherited (private to the file module), everything else → `pub(crate)`
  (Swift's `internal`): items, struct fields and inherent-impl items, found by comparing spans
  with the spans of the source declarations that are private. Trait-impl items never carry a
  visibility (`Rb::impl_` clears it, so `public func` in a conformance is fine). Each file module
  gets the runtime prelude glob and a named `use crate::__fileN_x::name` for every non-private
  name of the other files (named imports shadow the prelude's globs, so a user `max` wins as it
  does in one file); a name declared by two files is reported as "invalid redeclaration". The
  crate root has the modules, `use crate::__fileN_main::main` (an imported `main` is the entry
  point), and `pub use` re-exports of the public names. Diagnostics drop the `__fileN_x::`
  module paths.
- **Members of a public type are internal** unless marked `public` (struct fields included), as in
  Swift; the memberwise initializer is a struct literal, so clients of a library need a
  `public init`.
- **Libraries.** With `--crate-type lib`, `rustyswiftc` writes `lib<name>.rustyswiftmodule` next to the
  `.rlib` (after analysis succeeds): the `public` top-level declarations and the extensions of
  public types, sliced from the source. `import Name` of an `--extern` crate looks for that file
  next to the crate (or in the `-L` directories), loads it into the `SourceMap` and parses it at
  its own offset, and indexes its items together with the module's. They are not lowered:
  `Index::external` names their types, so an extension of one is a foreign extension, not an
  inherent `impl`. The index gives calls their mangled names, `throws` and field knowledge; the
  items themselves come from the crate through the `use ::Name::*` that `import` already emits.
  rustc's metadata keeps the library's spans, so notes can point into the library's source.
- **Packages** (`crates/rustyswift/src/package.rs`): `rustyswift.toml` with `[package] name/type`,
  `[dependencies] X = { path = "…" }` (RustySwift library packages) and `[rust] deps = "…"` (a Cargo
  package, as `--deps`). The module is `src/`; tests are `tests/`. Dependencies build first, into
  the root package's `.build/<profile>/` as `lib<X>.rlib` + interface; each step gets
  `--extern` for its direct dependencies and `-L dependency=.build/<profile>` (plus the `-L` of
  the dependencies' Cargo crates). A step is skipped when its output is newer than its sources,
  its manifest, its dependencies' outputs and `rustyswiftc`. The CLI has no dependencies, so it reads
  a small TOML subset by hand.

**File-private names shared by several files (#240).** When a top-level declaration is `private`
or `fileprivate` and another file of the module declares the same top-level name, the declaration
is renamed `name__fileN` (the file's index) before the files are combined
(`crates/rustyswiftc/src/file_private.rs`): constants, global variables, functions, structs, classes,
enums, protocols and type aliases, with every use in that file. Swift allows such pairs; RustySwift
used to report an "invalid redeclaration", or merge two types' members.
- *Why before indexing.* Each file is its own Rust module, but the index and the lowering see one
  combined file keyed by name (type tables, hoisted constants `__g_name`, the fields of
  `__TsGlobals`). A source rename keeps all of them unchanged. Keying every table by (file, name)
  would touch every lookup; renaming tokens fails because the parser reads identifier text back
  from the source by span.
- *What is renamed.* Every identifier with the name in a value or type position: the declaration,
  expressions, type paths (first segment), pattern bindings, parameter and closure-parameter names,
  captures, generic parameters, nested declarations, and local bindings (so shadowing keeps its
  meaning). Not member names (`x.name`, member declarations, `.name`), argument labels, enum cases,
  or the bodies of a type (and its extensions) that has a member with the name, where a bare `name`
  is `self.name`.
- *What the user sees.* The suffix is removed wherever a name reaches the user: the printed type
  name (`describe.rs`), trap labels (`prop_label`, `global_cell_decl`), the qualified class name,
  and rustc's diagnostics (`diagnostics::text::demangle`).
- *Deviation.* An internal declaration and a `private` one with the same name in different files
  resolve per file. Swift may report an ambiguous use in the private one's file; RustySwift picks the
  file's own declaration.

**Module-qualified names (#265).** `Swift.min(a, b)`, `Swift.Int` and `Lib.f()` are accepted. After
the files are combined, `file_private::strip_module_qualifiers` drops the qualifier: `M.name` becomes
the name and a type path `M.T` becomes `T`. `M` is `Swift` or an imported RustySwift library (a Rust
crate path such as `serde_json.Error` is kept), unless the program declares something of that name
or an imported library declares a type with it; a library type named like its module
(`Graph.Graph`) keeps its meaning. The rewritten names' span starts go into `Lcx::qualified`, and
`implicit_member_of` never treats such a name as a member of `self`, so inside a type with a `min`
method `Swift.min(x, y)` still calls the global function. A qualified name is otherwise the bare
name: two imported libraries with the same public name are not told apart by their qualifiers.
A nested type's qualifier (`Lib.Outer.Inner`) is dropped only when the rest resolves to a nested
type (#295).

**Overloading by parameter type (#266, #301).** `crates/rustyswiftc/src/overloads.rs` runs on the
combined file before indexing. Functions of one scope with one base name are an overload set when
their labels are equal, or when one call's labels can name both (a defaulted parameter left out,
a variadic one taking any number of arguments: `f(_:)` and `f(_:precise:)`). Each overload is
renamed `name_ts` + the FNV-1a hash (8 hex digits) of its signature: labels, parameter type texts
(with `...`) and generic constraints. Calls are resolved in `lower/overload.rs`: the candidates
whose label shape binds the arguments (`overloads::bind`) are scored per argument (exact type 2,
conversion 1, generic parameter 0, with its constraints checked against the index's conformances
and a table of builtin conformances), ranked by (score, fewer defaults used, fewer generic
parameters); a tie is "ambiguous use", no fit with the exact labels is "no exact matches", and
no fit otherwise leaves the call to the ordinary label lookup.
- *Why a hash.* The name must not depend on the order of declarations or on what else the module
  declares, so that a client of a library computes the same Rust names from the library's
  interface. `main.rs` renames each external interface with `rename_with` (which also sees the
  other modules' protocol requirements) and merges its overload sets into the client's.
- *Still rejected.* Overloads of a protocol requirement's name (a witness is matched by name), and
  two declarations with one signature and one result type ("invalid redeclaration").
- *Overloads by result type.* Declarations with one signature and different result types
  (`func value() -> Int`, `func value() -> String`) are an overload set too. Only these hash
  their result into the name (`fnv(signature + " -> " + result)`), so every other overload keeps
  its name; their `Candidate::ret` is set. When the argument fit leaves several, the lowering's
  expected type for the call (`expr_with`'s `expected`: an annotation, a parameter's type, an
  `as` coercion, a `return`) chooses the overload whose result is that type, else the one whose
  result it makes optional. `as` and `borrowing` parameters pass the type through
  (`Lcx::chosen_by_result`). With no context: Swift's "ambiguous use of 'value()'" (the base
  name alone when every argument is unlabeled), and with a context no overload returns, "no
  'value' candidates produce the expected contextual result type 'Double'", at the callee's
  name. `type_of` has no expected type, so such a call types as unknown.
- *What the user sees.* `diagnostics::text::demangle` drops the `_ts` + hash suffix.
- *Closure arguments (#317).* A closure fits a function-typed parameter when its written
  parameter types match, or, for `$n` closures, when the highest `$n` it uses gives the
  parameter count (Swift does not let a closure ignore parameters implicitly). A one-expression
  body is typed under the parameter's types: an arithmetic operator on a non-number rules the
  overload out, and a body whose type is the result type fits exactly. `type_of` also types a
  closure literal with a written signature and the call of a function-typed local, subscript or
  parenthesized expression, so `h(c(1))` and `h(fns[0](2))` resolve.
- *Shadowing.* A local or parameter of the overloaded name is called as itself.
- *Scopes and ranks (robustness sweep, #317).* A member call also finds the overloads of the
  protocols the receiver's type conforms to (protocol-extension overloads), and for a generic
  parameter `T: P` those of `P`. A generic type's parameters count as generic in its members'
  overloads (`static func of(_ x: T)` in `Stack<T>`), and a bare `T` ranks below `[T]`. A
  `static func` and an instance method with one name and labels are renamed too (they share the
  impl's namespace). Scores: exact 4, promoted to an optional 3 (`"s"` for `String?` beats
  `Character`, as Swift ranks a non-default literal type below value-to-optional), conversion 2,
  generic 0. A call none of the overloads takes is reported here ("no exact matches", listing
  them) when no other function has the name.
- *Not overloaded.* Local functions of one block with one base name and labels are reported
  with a Swift-worded error instead of Rust's duplicate-definition error.
- *Initializers (#326).* A type's `init`s with one label list (or label lists one call can name
  both of, through defaults) that differ in parameter types are overloaded too. The pass sets
  `InitDecl::rust_base` to `init_ts` + the signature's hash, `index::init_mangled` names the
  Rust function after it, and the set is keyed `(type, static, "init", labels)`.
  `overload_set` treats `T(…)`, `Self(…)`, `T.init(…)` and `self.init(…)` as calls of that set
  and rebuilds the winner as `T.init_ts…(…)` / `self.init_ts…(…)`. The lowering (`construct_with`)
  constructs with that initializer: `Lcx::init_pick` narrows `resolve_args`'s candidates, and
  `type_of` reads failability and type arguments from it. Struct, class (designated and
  `convenience`, with `self.init` delegation; RustySwift has no `super.init`) and enum inits are
  covered, as are public ones, whose names a library's client computes from its interface. Not
  overloaded: inits with the labels of a protocol `init` requirement the type conforms to (the
  witness is found by its labels).
- *All-unlabeled lists.* `f(_:)` beside `f(_:_:)` (and `init(_:)` beside `init(_:_:)`) have
  different Swift names but the same Rust name, since `index::mangle` drops unlabeled
  parameters. `overloads::same_rust_name` puts them in one set, so each gets its hashed name.
- *Type arguments of constructed values (#327).* `type_of` binds a generic type's parameters
  from the arguments of the `init` a construction calls (`Node(1)` is `Node<Int>`, `Bag(1, 2)`
  with `init(_ xs: T...)` is `Bag<Int>`) and a generic enum's from a case's payload
  (`Tree.leaf(1)` is `Tree<Int>`), as it already did from memberwise labels. A parameter the
  arguments do not bind leaves the type bare, as before. Overloads on `Node<Int>` and
  `Node<String>` then resolve.
- *Label and static-context wording (#327).* A call of a crate function or method whose labels
  or argument count match none of its declarations is reported in `lower/expr.rs`
  (`label_mismatch`) with Swift's messages: "missing argument label 'x:' in call",
  "extraneous …", "incorrect argument label in call (have '_:', expected 'x:')", "missing
  argument for parameter 'x' in call", "extra argument in call", or "no exact matches" with the
  candidates when several declarations share the base name. Standard-library free functions,
  imported names and receivers that conform to a standard protocol are left to the ordinary
  lookup. A bare instance member named in a `static func` is "instance member 'x' cannot be
  used on type 'T'".

**Command help (#236).** `rustyswift run|build|test|setup` accept `-h`/`--help` (that command's usage,
exit 0) and `-V`/`--version` (as `rustyswift --version`). The flag is looked for before `--` and, for
`run`, before the program, since later arguments belong to the program; in package mode
`rustyswift run -- --help` passes `--help` to the program. The texts are in `crates/rustyswift/src/help.rs`.

## Rust attributes, crate paths in expressions, borrows for Rust functions (issue #87)

- **Attributes.** The parser keeps an attribute's full argument list as `AttrArg`s (paths, literals,
  `label: value`, nested `name(…)`); dotted names (`@tokio.main`) are paths. `lower/attr.rs` drops
  Swift's own attributes that have no Rust meaning (`@discardableResult`, `@available`, `@objc`,
  …), maps `@inlinable`/`@inline(__always)` to `#[inline]`/`#[inline(always)]`, and passes every
  other attribute through as a Rust attribute: `label: value` becomes `label = value`, `a.b` becomes
  `a::b`. Passing unknown attributes through (instead of an allowlist) is what makes helper
  attributes and attribute macros of any crate work; a typo is rustc's "cannot find attribute"
  error, which points at the RustySwift source. Attributes attach to functions, methods, inits,
  structs, enums, enum cases and struct stored properties; a computed property (of a struct, an
  enum or an extension) takes the inline attributes only, which go on its getter and its setter
  (`is_inline_attr`). Classes, class properties, extensions,
  protocols, type aliases and top-level variables lower to several Rust items (or none), so a Rust
  attribute on them is a lowering error rather than a guess about which item gets it.
- **Attribute-macro tokens.** An attribute macro needs the token stream of the item it decorates.
  `tokens.rs` fills tokens for every item and associated item carrying a non-`allow` attribute, as
  it already did for derives on ADTs.
- **Imports in the lowering.** `ItemKind::Import` lowers to the `use` item in place (`lower/item.rs`),
  replacing the separate injection pass; the index records items imported by name.
- **Crate paths in expressions.** A dotted expression whose root is `std`, `core`, `alloc` or an
  extern crate, and is not shadowed by a local, type, function or global, lowers to the absolute
  path `::a::b`. A call through it takes no labels.
- **Borrows.** The lowering does not know a Rust function's parameter types, so it does not insert
  `&`. A string literal passed to a crate function (by path, or imported by name) is a `&str`
  literal, since that is what Rust APIs take and a `String` would never be wanted. Otherwise the
  E0308 "consider borrowing" suggestion becomes "this function takes a borrow: pass `borrow x`",
  and `expected &str, found String` renders as "expected `borrowing String`, found `String`" (it
  used to render as "expected `String`, found `String`"). serde's "add `#[derive(X)]`" hint is
  rewritten to `@derive(X)`.

## Limits on nesting and chain length (issues #81–#86)

The front end is recursive descent, and so is the lowering, and rustc's own passes recurse over
the tree they are given. rustyswiftc therefore bounds the depth of every tree it builds, and reports
a normal error past the bound instead of overflowing a stack (which aborts with no diagnostic):

| what | limit | error |
|---|---|---|
| nesting of expressions, blocks, types, patterns, type and accessor bodies, `try`/`await`, ternaries and right-associative operators (`??`, `=`) | 128 (`MAX_DEPTH`) | expression or block is nested too deeply |
| one left-deep chain: binary operators, postfix operations (`.m`, `()`, `[i]`, `!`, `?`), `else if` branches | 4096 (`MAX_CHAIN`) | expression is too long / `if` has too many `else if` branches |
| string interpolation inside string interpolation | 64 (lexer) | string interpolation is nested too deeply |
| function types inside function types | 16 | function type is nested too deeply |
| the lowering's recursion over one expression (`expr_with`, `place`, `type_of`) | 6000 (`MAX_EXPR_DEPTH`) | expression is too complex |

`else if` chains and operator chains are parsed with loops, so the limits apply to the tree, not to
the parser's stack. The lowering guard only matters when long chains are nested inside each other
(each one under `MAX_CHAIN`). rustc runs the compiler on a thread with an 8 MiB stack by default,
which the lowering of a ~2 400-link chain already exceeded in a debug build. rustyswiftc sets that
stack to 256 MiB (`rustc_interface::util::STACK_SIZE`; `RUST_MIN_STACK` still overrides it). That
covers the limits above with room to spare; only the pages that are used are committed.

Function types get their own small limit because of an upstream problem (#86). Outside parameter
position `(A) -> B` lowers to `Box<dyn Fn(A) -> B>`, and rustc's compile time grows exponentially
with nested `dyn Fn` types: 1.4 s at 20 levels, out of memory at 30. Plain Rust behaves the same,
so the fix belongs in rustc. rustyswiftc rejects more than 16 levels.

Two quadratic costs in rustc remain below these limits. Type-checking a 4096-link subscript chain
(`x[0][0]…`, nested generic `ts_get` calls) takes about 20 s. The unused-assignment lint takes
seconds on long `else if` chains of assignments whose value is never read. Diagnostics from the
parser and the lowering are capped at 200 per stage, so junk input cannot spend minutes printing
errors. A long run of operator characters that is not an operator (`-----…`) is one token and one
error.

## Testing

The gate (each suite is a script; CI runs them all in the `test` job):

- `cargo test` for the parser, the runtime and the diagnostics rewriting;
- `tests/run.sh`: every `tests/run/*.swift` compiles and prints its `.out`; every
  `tests/fail/*.swift` fails with its `// error:` texts; `tests/implicit_copies/run.sh` runs the
  conformance programs as plain Swift in the default mode;
- `tests/conformance/run.sh`: the conformance corpus (`tests/conformance/README.md`), programs that
  are valid Swift with the output Swift prints, known failures in `xfail.txt`;
- `tests/stdlib/run.sh`: one probe per standard-library member, with Swift's output;
- `tests/docs/run.sh`, `tests/interop`, `tests/modules`, `tests/lsp`, `tests/apps`.

**Expected outputs are checked against Swift.** `tests/conformance/swift-verify.sh` compiles every
conformance program (without the ownership spellings) and every stdlib probe with real `swiftc`,
runs it, and compares its stdout with the expected output RustySwift is tested against. A
difference is a RustySwift bug (fixed, with a `tests/run` test), a wrong `.out` (corrected), or an
intended deviation from `docs/book/differences-from-swift.md`, listed with a reason in
`tests/conformance/swift-allow.txt`. Without a Swift toolchain it skips, so it is not part of the
local gate; the optional CI job `swift-verify` installs Swift 6.4.4 and runs it. With Swift
6.4.4, all 233 conformance programs and 519 of 522 probes match; the other 3 probes are allowed
(`split` returns Arrays).

## Performance (#307)

`tests/bench/` holds ten benchmarks, each written in RustySwift and as idiomatic Rust:

- n-body, binary-trees, fannkuch and spectral-norm;
- a word-frequency count, a dictionary/set graph workload and sorting with closures;
- a recursive-descent parser, string interpolation and an actor/task-group workload.

`tests/bench/run.sh [filter] [runs]` builds both with optimizations, checks that their outputs
match, and prints the best-of-N times and the rustyswift/Rust ratio. It is not part of the gate,
because it is slow and noisy. For changes of a few percent, callgrind instruction counts are the
measure. Build with `rustyswift build --release -o out file.swift -- -g` for symbols.

Fixes keep semantics; a change that trades a check or a copy for speed needs a design decision
first. The fixes so far, each described in its topic's section:
- `indirect` payloads as shared `Rc`s (#311, Enums);
- view counts without copies (#315, Strings);
- amortized child pruning (#319, Concurrency §2);
- inlined global checks (#323, Statics);
- Latin-1 grapheme and equality fast paths (#328, #331, Unicode strings);
- in-place element appends (#334, Values);
- split without intermediates (#338, Strings).

The remaining gaps are structural. `split` returns owned `String`s where Rust slices, and the
closures of `map`/`filter`/`sorted(by:)` receive copies of the elements.
