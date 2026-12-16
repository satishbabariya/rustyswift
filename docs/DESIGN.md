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
- `Double` → `f64`, `Float` → `f32`, `Bool` → `bool`, `String` → `String`, `Character` → `char` (moving to `::tswift_rt::Character`, see [Unicode strings](#unicode-strings))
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

## Decisions made while building the lowering

- **The runtime is built by `tswiftc`'s build script.** It uses the same rustc and the same flags, and the path is baked in. The fallbacks are `TSWIFT_RT_DIR`, then next to the exe, then `../lib/tswift`. Cargo no longer puts rlibs in `target/debug`.
- **Implicit `self`:** a bare name that is a member of the enclosing type and not a local becomes `self.name`.
- **Optional promotion** (`T` → `T?`): a value whose type is not known statically goes through `::tswift_rt::Promote` (autoref specialisation). If it is already an `Option`, it passes through; anything else gets wrapped in `Some`. Literals get `Some(..)` directly.
- **`Unref` rebinding:** pattern bindings in `if`/`guard`/`switch`/`for` that come out of match ergonomics as `&T` are re-bound by value when `T: Copy`, so Swift code that treats them as values works.
- **Value subscripts:** reads go through `SubscriptGet::ts_get` (by value, cloned), writes through `ts_set`, and in-place mutation through `ts_at_mut`.
- **Runtime method renames:** `count`, `first`, `map`, … become `ts_*`, so Swift names never collide with inherent Rust methods. `f(_:x:)` mangles to `f___x`.
- **Copying is `Clone`:**
  - Every nominal type without function-typed fields derives `Clone`, so `copy x` works.
  - Every generic parameter gets an implicit `Clone` bound. This mirrors Swift's implicit `Copyable`, and it is what lets runtime algorithms hand elements out by value.
  - A plain assignment still **moves** (Rust core).
- **Conditional extensions** (`extension T where …`) become separate `impl` blocks that carry the predicates.
- **Escaping closures:** a returned function type becomes `impl FnMut(..)`, and the returned closure becomes `move`. A closure that mutates its captures must be stored in a `var`. Swift's shared capture boxes do not exist, which is deliberate.
- **Numeric conversions trap** (`ts_convert`, `#[track_caller]`) and never use `as`. `as` is reserved for the explicit `x as T`.
- **Labeled tuples:** `t.label` resolves to `t.N` for locals initialised from a labeled tuple literal.

## Response to docs/REVIEW.md

The review's verdict is that this is a Rust dialect with Swift-flavoured syntax, not Swift. That **matches the premise**: the goal was always a "Rust core with Swift syntax". So we keep the positioning and drop any implied promise of Swift source compatibility.

**Fixed:**
- Fresh checkouts could not find the runtime (build.rs now builds it). A fresh clone passes all tests.
- Numeric conversions silently wrapped or saturated. They now trap.
- An escaping closure needed `Box` and could not capture locals.
- Generic code could not use element-by-value algorithms.

**Accepted as open problems, in priority order:**
1. **Untyped integer literals fall back to `i32`** (rustc). Plan: suffix every literal whose type the lowering cannot see as `i64`, *unless* a numeric annotation, parameter or field type is in reach. This needs a local type environment.
2. **Name-based member resolution** (a field `count` shadowing `Array.count`, throws-by-name). Plan: route ambiguous cases through runtime traits that rustc resolves by type, and report a hard error instead of guessing.
3. **Diagnostics speak Rust.** Plan: a wrapping emitter installed via `psess_created` / `set_emitter` that rewrites type names (`std::vec::Vec<i64>` → `[Int]`) and drops suggestions that are not tswift.
4. **String semantics** (grapheme `count`, canonical `==`). The runtime side is done (see [Unicode strings](#unicode-strings)); the lowering follow-ups listed there remain.
5. **Distribution** (pinned nightly + rustc-dev). Plan: a Kani-style `setup` installer. A proc-macro front end is the documented fallback if we ever need stable Rust.
6. **Proc-macro derives** (serde) need token streams on items. Plan: attach `tokens` built by pretty-printing the lowered item.

## Unicode strings

Swift's `String` is a collection of `Character`s, and a `Character` is an **extended grapheme
cluster** (UAX #29). Equality, ordering and hashing use **canonical equivalence** (UAX #15).
tswift keeps Rust's `String` as the storage type (UTF-8, values move) and gets the Swift
semantics from the runtime.

**Decision: `Character` is a runtime type, `::tswift_rt::Character`, not `char`.**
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

**What the runtime does now** (`crates/tswift-rt/src/{unicode,string,character,compare}.rs`):
- `count`, iteration (`ts_elems`, `forEach`, `map`, `enumerated`, …), `first`, `last`, `reversed()`,
  `prefix`, `suffix`, `dropFirst`, `dropLast`, `removeFirst/Last`, `popLast`, `filter`,
  `firstIndex(of:)` and `lastIndex(of:)` work in grapheme clusters. Elements are `Character`. Integer offsets count `Character`s.
- `contains`, `hasPrefix`, `hasSuffix`, `split`, `components(separatedBy:)` and `replacingOccurrences`
  match whole clusters under canonical equivalence. So `"cafe\u{301}".hasPrefix("cafe")` is false and
  `.hasPrefix("caf\u{E9}")` is true, as in Swift.
- `unicodeScalars`, `utf8` and `utf16` (as Arrays) are the escape hatches.
  `precomposedStringWithCanonicalMapping` and `decomposedStringWithCanonicalMapping` give NFC and NFD.
- Text with only scalars below U+0300 and no `\r` (all ASCII and Latin-1) takes byte-level fast
  paths. Unit tests verify against the tables that these paths give the same answers.

**Comparison lowering (to do in `lower/expr.rs`).** Rust's `==` on `String` is inherent and
byte-wise, so the compiler must stop emitting Rust operators for Swift's comparison operators:

```
a == b  →  ::tswift_rt::Cmp(&a, &b).ts_eq()        a != b  →  ::tswift_rt::Cmp(&a, &b).ts_ne()
a <  b  →  ::tswift_rt::Cmp(&a, &b).ts_lt()        a <= b  →  …ts_le()   a > b → …ts_gt()   a >= b → …ts_ge()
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

Where it matters, a program can use `::tswift_rt::StringKey`. It wraps a `String` (deref to
`String`), has canonical `Eq`/`Ord`/`Hash`, and keeps the original spelling. Or it can normalize
explicitly with `precomposedStringWithCanonicalMapping`. `Character` keys are canonical. A future
`[String: V]` → `HashMap<StringKey, V>` lowering is possible, but it would change the key types
users see.

**Other lowering follow-ups** (the runtime already supports all of them):
1. Type `Character` → `::tswift_rt::Character`.
2. A value flowing into a `Character`-typed slot (annotation, parameter, field, return, enum payload)
   is wrapped as `::tswift_rt::Character::from(e)`. This accepts `char`, `&str`, `String` and
   `Character`, and traps unless it is exactly one cluster. For a literal that is one scalar,
   prefer the const form `::tswift_rt::Character::from_char('x')`. The compiler can also check at
   compile time that a literal is one cluster with `tswift_rt::unicode::is_single_grapheme`, because
   `tswift-rt` has no dependencies and can be a normal dependency of `tswiftc`.
3. `for x in e` → `for x in ::tswift_rt::ForIn::new(e).ts_iter()`. A `String`, `&String` or `&str`
   yields `Character`s, and everything else keeps `IntoIterator`. Today `for c in s` does not
   compile, and code writes `s.chars()`, which yields scalars.
4. Patterns with a string or char literal, or a range of them (`case "a":`, `case "a"..."z":`), become
   guards: `x if ::tswift_rt::ts_matches(&PATTERN, &x)`, which is Swift's `~=`. This works on `char`,
   `Character` and `String` subjects (string `switch` included), with canonical equivalence and
   cluster order. A Rust range pattern on a `char` cannot match a `Character`.
5. Once (1) lands, `tests/run/13_ex_errors.tswift` must iterate `text.enumerated()` (`Character`s)
   instead of `text.chars().enumerated()` (`char`s). Otherwise wrap the argument as in (2).
6. `String(cs)` for `cs: [Character]` → `String::from_iter(cs)` (`FromIterator<Character>`).

**Unicode data.** The runtime is built as one dependency-free rlib, so the tables are vendored:
- grapheme break properties from `unicode-segmentation` 1.14.0;
- canonical combining classes, canonical decompositions, compositions and NFC quick-check from
  `unicode-normalization` 0.1.26.

Both crates are Unicode 18.0.0 and MIT/Apache-2.0. The tables are regenerated by
`crates/tswift-rt/tools/vendor_unicode.py`, and attribution is in `NOTICE`. The segmentation and
normalization algorithms are tswift's own. They pass every case of `GraphemeBreakTest.txt`,
vendored as test data. NFC and NFD also matched Python's `unicodedata` for every assigned scalar and
for 20,000 random combining sequences. That was a one-off check: the stability policy guarantees
these results for scalars assigned before Unicode 15.1.

Cost: about 75 KB of read-only tables and about 25 KB of code, linked only into programs that use
the string operations. An optimized (`-C opt-level=2`), stripped binary using `count`, `reversed()`
and `hasPrefix` grows from 348 KB to 449 KB. `print("hi")` grows by under 1 KB. The tables are
`static`s, so they are stored once and are not copied into the rlib's metadata.

