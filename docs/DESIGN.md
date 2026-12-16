# tswift design (v0)

**Swift syntax, Rust semantics.** `tswiftc` is a second frontend for rustc. It runs inside
rustc through `rustc_driver`: our own lexer and parser read `.tswift` source, then we build
`rustc_ast::Crate` **in memory**, with spans pointing into the `.tswift` file. From that
point rustc does all the remaining work: macro expansion, name resolution, type checking,
the borrow checker and LLVM codegen. No Rust source text is ever generated.

Background research: `docs/research/*.md`.

## Pipeline

```
file.tswift
  └─ tswift-syntax::lexer   → Vec<Token>  (each token records at_line_start, left_bound, right_bound)
  └─ tswift-syntax::parser  → tswift_syntax::ast::File  (Swift-shaped tree, spans = byte offsets)
  └─ tswiftc::index         → crate-wide declaration index (labels, fields, enum cases, throws, modes)
  └─ tswiftc::lower         → rustc_ast::Crate  (spans = SourceMap base + offset)
  └─ rustc                  → expansion, resolve, typeck, borrowck, MIR, LLVM → binary
```

Parse errors and lowering errors are reported through rustc's own diagnostic context
(`sess.dcx()`), so they render exactly like rustc errors, showing the `.tswift` source.

## Crates

| crate | role | depends on rustc_private |
|---|---|---|
| `tswift-syntax` | lexer, parser, AST, syntax diagnostics. Pure and unit-testable. | no |
| `tswiftc` | driver, declaration index, lowering to `rustc_ast` | yes (nightly pinned) |
| `tswift-rt` | Swift-named methods (`append`, `count`, `isEmpty`, `map`…) as extension traits over Rust std. The compiler links it with `--extern tswift_rt` and injects `use tswift_rt::prelude::*`. | no |

## Settled decisions (v0)

Types
- `Int` → `i64` (Swift's Int is 64-bit on every platform it ships on). `Int8..64`, `UInt` → `u64`, `UInt8..64`
- `Double` → `f64`, `Float` → `f32`, `Bool` → `bool`, `String` → `String`, `Character` → `char`
- `Void` → `()`, `Never` → `!`
- `[T]` → `Vec<T>`, `[K: V]` → `std::collections::HashMap<K, V>`, `T?` → `Option<T>`, tuples → tuples
- `(A) -> B` in a parameter → `impl Fn(A) -> B`; elsewhere → `Box<dyn Fn(A) -> B>`
- `some P` → `impl P`; `any P` → `Box<dyn P>`
- Generic `T.Assoc` → `T::Assoc`

Ownership (Rust core)
- Values **move**, as in Rust. Copy behavior comes from `@derive(Clone, Copy)` or conforming to `Copyable`.
- Parameters are owned by default. `borrowing T` → `&T`, `inout T` → `&mut T` (call site `&x` → `&mut x`), `consuming T` → `T`.
- Method receivers: plain → `&self`, `mutating` → `&mut self`, `consuming` → `self`, `static` → none.
- `consume x` → `x`, `copy x` → `x.clone()`, `borrow x` → `&x`.
- `for x in xs` follows Rust `IntoIterator` (consumes `xs`). Write `for x in borrow xs` or `xs.iter()` to borrow.

Names
- Argument labels are mangled into the Rust item name. `func move(from a: P, to b: P)` → `fn move__from_to`.
  Unlabeled (`_`) parameters contribute `_`. If every label is `_`, or there are no params, the base name is kept.
  A call site always shows its labels, so resolving a call needs no type information.
- Swift names are kept as written (camelCase methods, lowerCamel enum cases). The crate gets
  `#![allow(non_snake_case, non_camel_case_types, non_upper_case_globals, dead_code, unused_parens, unused_mut)]`.
- `x.name` with no call is a stored-field access if *any* crate struct has a stored field named `name`, or if `name` is a tuple index.
  Otherwise it is a computed-property / zero-argument method call `x.name()`. This covers `xs.count`, `s.isEmpty` and user computed properties.

Values and expressions
- An `Int` literal initializing an unannotated `let`/`var` gets an `i64` suffix (Rust would fall back to i32). A float literal falls back to f64 anyway.
- `"text"` → `String::from("text")`. `"a \(x) b"` → `format!` (arguments bound to temporaries first).
- `print(a, b)` → `println!("{} {}", …)`. `print(x, terminator: "")` → `print!`.
- `nil` → `None`. `x!` → `x.unwrap()`. `a ?? b` → `a.unwrap_or_else(|| b)`. `a ? b : c` → `if`.
- Implicit promotion to Optional happens only syntactically: when the expected type is known to be optional (annotation, parameter, return or field type from the index) and the value is a literal or a constructor call, it is wrapped in `Some`. Anywhere else, write `.some(x)`.
- `T(args)` where `T` is a crate struct with no explicit `init` → struct literal `T { f: a, … }` (memberwise).
  With explicit `init(labels…)` → `T::init__labels(…)`. Primitive `Int(x)`, `Double(x)` and the like → `as` cast. `String(x)` → `ToString::to_string(&x)`.
  An unknown capitalized `T()` → `T::new()`; an unknown `T(x)` → `T::from(x)`; an unknown `T(a: x)` → `T::init__a(x)`.
- Subscript `a[i]` → `*tswift_rt::Subscript::ts_at(&a, i)`. As an assignment or inout target, it goes through `ts_at_mut(&mut a, i)`. This lets an `Int` (i64) index a `Vec`.
- Ranges: `a..<b` → `a..b`, `a...b` → `a..=b`.

Control flow
- `if`/`guard`/`while` condition lists → let-chains (edition 2024). `if let x = e` → `if let Some(x) = e`. `if let x` → `if let Some(x) = x`.
- `guard let x = e else { … }` → `let Some(x) = e else { … };`. `guard cond else { … }` → `if !(cond) { … }`.
- `switch` → `'__sw: { match … }`. An unlabeled `break` inside a case → `break '__sw`. `default` → `_`. `case a, b` → or-pattern. `where` → guard.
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
  - `Equatable` → `derive(PartialEq)`; `Hashable` → `derive(PartialEq, Eq, Hash)`
  - `Copyable`/`Clone` → `derive(Clone, Copy)` / `derive(Clone)`
  - `CustomStringConvertible` → `impl Display` using `description`
  - `Error` → `derive(Debug)` + `Display` + `std::error::Error`

Errors
- `throws(E)` → `Result<R, E>`. Untyped `throws` → `Result<R, Box<dyn std::error::Error>>`.
- `throw e` → `return Err(From::from(e))`. Inside a throwing function, `return v` → `return Ok(v)`, and falling off the end yields `Ok(())`.
- `try e` → `?` applied to each call inside `e` whose callee the index marks as throwing. An unknown callee applies `?` to the outermost call. `try?` → `.ok()`, `try!` → `.unwrap()`.
- `do { } catch { }` → labeled-block `Result` plus `if let Err(error) = …`.

Not in v0
- classes/ARC, optional chaining `a?.b`, `defer`, `fallthrough`, custom operators, macros, key paths, `async` runtime, string `switch`.

## Rejected alternatives

- **Generating Rust source (transpiling)** was rejected by design. Errors would point at generated code, and reparsing loses information.
- **Hooking in at HIR** is not possible: HIR `DefId`s come from rustc's resolver, so the AST is the stable entry point.
- **An independent backend** (Cranelift or LLVM plus our own borrow checker) would lose all Rust crates, because Rust has no stable ABI and generics only exist as rustc metadata.

## Risks

- Nightly `rustc_private` APIs drift. Mitigation: a pinned toolchain (`rust-toolchain.toml`) and all rustc AST construction kept in `tswiftc/src/lower/build.rs`, so a toolchain bump touches one file.
- Some diagnostics will speak Rust (for example a suggestion to write `x.to_string()`). Later: a diagnostic rewriter.
- Proc-macro derives need token streams, and we emit `tokens: None`. Only built-in derives are supported in v0.
