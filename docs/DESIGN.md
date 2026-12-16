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

## Diagnostics in Swift terms

rustc's own errors describe the lowered Rust program. `tswiftc/src/diagnostics/` installs a
wrapping emitter that rewrites each diagnostic just before rendering, so users see tswift:

| rustc says | tswift shows |
|---|---|
| `std::vec::Vec<i64>`, `Option<i64>`, `HashMap<String, i64>`, `HashSet<i64>` | `[Int]`, `Int?`, `[String: Int]`, `Set<Int>` |
| `Rc<dyn Fn(i64) -> i64>`, `impl FnMut(i64)`, `Box<dyn P>`, `impl P` | `(Int) -> Int`, `(Int) -> Void`, `any P`, `some P` |
| `i64` `f64` `i32` `u8` `char` `bool` `()` `!` `{integer}` | `Int` `Double` `Int32` `UInt8` `Character` `Bool` `Void` `Never` `Int` |
| `&T`, `&mut T`, `&str` | `borrowing T`, `inout T`, `String` |
| `Copy`, `PartialEq`, `Hash`, `Display`, `Ord` | `Copyable`, `Equatable`, `Hashable`, `CustomStringConvertible`, `Comparable` |
| `ts_count`, `ts_removeFirst_1`, `insert___at`, `init__x_y`, `__dollar0`, `__self_n`, `::tswift_rt::Promote` | `count`, `removeFirst`, `insert(_:at:)`, `init(x:y:)`, `$0`, `self.n`, `Promote` |
| "cannot assign twice to immutable variable `x`" | "cannot assign to value: `x` is a `let` constant" |
| "the trait bound `T: P` is not satisfied" | "type `T` does not conform to protocol `P`" |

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
- **Hidden.** Notes, labels and suggestions whose spans are outside the `.tswift` file
  (std, core, alloc, the runtime) are removed. Macro spans map to their call site first.
  Rust-only notes are removed too: lint-attribute notes, doc.rust-lang.org links,
  deref coercions, lists of std impls and operator traits (`Add<…>`).
- **Explain.** Error codes stay in the header (`error[E0308]`), but `should_show_explain` is
  false, so the `rustc --explain` footer is gone.
- **Special cases.** `"\(x)"` on an unconstrained generic fails inside the runtime's
  `Describe<T>` autoref trick. It is reported as "cannot print or interpolate a value of type `T`"
  with a `T: CustomStringConvertible` hint. A mismatch that found `Result<…>` gets
  "calls to a `throws` function must be marked with `try`".
- `TSWIFT_RUST_DIAGNOSTICS=1` disables the rewriter, for debugging the lowering.
- `tests/fail/*.tswift` assert Swift spellings with `// error: <text>`, and assert that no Rust
  spelling leaks with `// not-error: <text>`.

## Crates

| crate | role | depends on rustc_private |
|---|---|---|
| `tswift-syntax` | lexer, parser, AST, syntax diagnostics. Pure and unit-testable. | no |
| `tswiftc` | driver, declaration index, lowering to `rustc_ast` | yes (nightly pinned) |
| `tswift-rt` | Swift-named methods (`append`, `count`, `isEmpty`, `map`…) as extension traits over Rust std. The compiler links it with `--extern tswift_rt` and injects `use tswift_rt::prelude::*`. | no |

## Settled decisions (v0)

Types
- `Int` → `i64` (Swift's Int is 64-bit on every platform it ships on). `Int8..64`, `UInt` → `u64`, `UInt8..64`
- `Double` → `f64`, `Float` → `f32`, `Bool` → `bool`, `String` → `String`, `Character` → `::tswift_rt::Character` (an extended grapheme cluster, see [Unicode strings](#unicode-strings))
- `Void` → `()`, `Never` → `!`
- `[T]` → `Vec<T>`, `[K: V]` → `std::collections::HashMap<K, V>`, `T?` → `Option<T>`, tuples → tuples
- `(A) -> B` in a parameter → `impl FnMut(A) -> B` (bound `mut`); elsewhere → `Rc<dyn Fn(A) -> B>` (Swift closures are reference types: copying one shares it, so arrays of closures can be copied and mapped). A closure in such a stored position (annotated `let`, struct field, array element, enum payload) is lowered to `(Rc::new(move |a: A| …) as Rc<dyn Fn(A) -> B>)`, with its parameter and return types spelled out. Calling a function-typed field is `(s.f)(x)`; calling an element is `(*ts_at(&fs, i))(x)`.
- `Set<T>` → `std::collections::HashSet<T>`. An array literal (or `[]`) whose expected type is a `Set` builds a `HashSet`; `[]` against a Dictionary builds a `HashMap`.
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
  With explicit `init(labels…)` → `T::init__labels(…)`. Primitive `Int(x)`, `Double(x)` and the like → `as` cast. `String(x)` → `(&&&::tswift_rt::StringInit(&x)).ts_string()` (joins a sequence of characters, else describes like `print`); `String(describing: x)` → the `Describe` hook. `Array(seq)`/`Set(seq)` → `::tswift_rt::ts_array(&seq)`/`ts_set(&seq)`. `E(rawValue: v)` for a raw-value enum is a synthesized failable init in the index, so `v` is typed by the raw type.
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
- `do { } catch { }` → labeled-block `Result` plus a `match` on it (see "Errors: catch patterns, top-level `try`" below).

Classes (`Rc` to the storage, a `Field` per `var` property) are specified in `docs/design/classes.md` and lowered by `lower/class.rs`.

Not in v0
- custom operators (new operator declarations), macros, key paths, `async` runtime.

Program shape
- Lowered parameters (functions and closures) carry `#[allow(unused_variables)]`, since Swift does not warn about them; the injected prelude `use` carries `#[allow(unused_imports)]`.
- A file with only declarations gets an empty `fn main() {}`, unless rustc was asked only for library crate types (`--crate-type lib`), in which case none is synthesized.

## Language gaps (issue #6)

**`defer` is duplicated at every exit, not a `Drop` guard.** A guard holding a closure would
borrow the locals the deferred block uses for the rest of the scope, so the common
`defer { count += 1 }` next to code that also uses `count` would not borrow-check. Instead each
statement list is a *defer scope* (`FnCtx::defers`). A `defer { B }` registers `B` with the
innermost scope; from then on, `B` is lowered again (a fresh copy) at:
- the end of the list (unless its last statement already left it);
- `return v`: `{ let __ret = v; B…; return __ret }`, so the value is computed first, as in Swift;
- `break`/`continue`: the scopes inside the targeted loop or `switch`;
- `throw` and `try` (`?`): the scopes inside the targeted `do`, or all of them when the error
  leaves the function. A `?` with pending defers becomes `match e { Ok(v) => v, Err(e) => { B…; return Err(From::from(e)) } }`.
Blocks run innermost first and, within a scope, in reverse order of registration. Limits: the
deferred code is re-lowered at each exit, so a name shadowed between the `defer` and the exit
refers to the new binding; a panic (trap) does not run deferred blocks; code size grows with the
number of exits.

**`fallthrough`** must be the last statement of a case. The case's arm gets its own body followed
by a copy of the next case's body (and so on while that one falls through too). The next case may
not bind names, as in Swift.

**`for case P in seq [where c]`** → `for __el in seq { let P = __el else { continue }; … }`, so
non-matching elements are skipped (`for case let x? in xs`, `for case .circle(let r) in shapes`).

**`catch`**
- `catch .a, .b` lowers to one `Err(…)` arm per pattern, each with a copy of the body.
- `catch let e as T` and `catch is T` make the `do` untyped (`Box<dyn Error>`) and become
  `Err(__e) if __e.is::<T>() => { let e = *__e.downcast::<T>().unwrap(); … }`. In such a `do`,
  the other clauses can only be catch-alls (match the cases inside the `as` clause instead).

**Trailing closures to standard-library methods** keep the label of the closure parameter
(`trailing_closure_label` in `lower/expr.rs`): `sorted`/`sort`/`min`/`max`/`partition` → `by:`,
`first`/`last`/`firstIndex`/`lastIndex`/`contains`/`removeAll`/`count` → `where:`, `prefix`/`drop`
→ `while:`, `split` → `whereSeparator:`, `merge(_:)`/`merging(_:)`/`Dictionary(_:)` →
`uniquingKeysWith:`, `Dictionary(grouping:)` → `by:`. Crate methods resolve by their own labels
first, so a user `sorted(_:)` still wins.

**Optional promotion in ternaries and comparisons.** `c ? x : nil` is `T?` (the type environment
says so, and the non-`nil` branch is lowered against `T?`); comparing a `T?` with a `T` lowers the
`T` side against `T?`. A `$0` of unknown type in an optional slot goes through `Promote`.
`reduce`'s initial value takes the call's expected numeric type when there is one
(`var total: Double { items.reduce(0) { … } }`). A numeric conversion `Int(x)` of a named value
borrows it (`ts_convert::<i64, _>(&x)`), so `Int(text)` does not move `text`.

**Failable numeric parsing:** `Int(s)` with a `String` argument is `s.parse::<i64>().ok()` (an `Int?`).

**Operator functions** (`static func + (lhs: V, rhs: V) -> V`, in a type, an extension or at top
level) keep their body in a static function `ts_op_add` (parameters unlabeled), and implement the
std operator trait by calling it:
- `+ - * / % & | ^ << >>` → `Add<R> for L` … `Shr<R>` (`type Output` = the return type);
- `+=` … `>>=` (left operand `inout`) → `AddAssign<R>` … with `&mut self`;
- `prefix -` / `prefix !` → `Neg` / `Not`;
- `==` → `PartialEq` (`eq` clones both sides into the static function), replacing the derived one;
- `<` → `PartialOrd::partial_cmp` (Less if `a < b`, Greater if `b < a`, else Equal), replacing the
  derived one; `>`, `<=`, `>=` follow from it. Defining `!=`, `>`, `<=`, `>=` directly is an error.
The impl is for the left operand's type (`static func * (lhs: Double, rhs: V)` → `impl Mul<V> for f64`,
allowed by the orphan rule because `V` is local). Like Swift's, an operator does not consume its
operands: where an operand has a crate type that declares operators, a named operand (variable,
field, element) is cloned first. A value whose type the environment does not know still moves.
New operator declarations (`infix operator <>`) and postfix operators are not supported.

**Operator references** (`reduce(0, +)`, `sorted(by: <)`) → `|__lhs, __rhs| __lhs + __rhs`; the
callee's signature types the closure (comparators receive `&T`, which compare as `T`).

**Variadic parameters** `xs: Int...` are `[Int]` (`Vec<i64>`) inside the function. A call collects
the labeled first value and every following unlabeled argument into `Vec::from([…])` (`Vec::new()`
for none); the label stays part of the mangled name.

**Enums.** An enum without associated values derives `PartialEq, Eq, Hash, Clone, Copy`
(Swift synthesizes `Equatable` and `Hashable` for it; it is a trivial value, so it is `Copy`).
An `indirect` payload is stored as `Box<T>`, and is constructed with `Box::new`; a pattern
binding of it is rebound like every binding (`Unref::new(x).ts_unref()`), and the runtime's
impls in `unbox.rs` turn `Box<T>` into `*x` and `&Box<T>` into a copy of the payload (as more `UnrefCopy` impls, so an
uninferred binding still sees one by-value candidate), so `case
.add(let a, let b)` binds two `Expr`s, as in Swift.

**Primary associated types.** `protocol P<Element>` names the trait's associated type
`Element`; `P<Int>` in a constraint (`some P<Int>`, `any P<Int>`, `T: P<Int>`) is
`P<Element = i64>`. The declaration itself needs nothing extra: Swift requires the primary name to
be an `associatedtype` of the protocol, which already becomes `type Element;`.

**Accepted and ignored:** `@escaping` / `@Sendable` on a parameter type (every stored closure is
already an owning `move` closure), and `private(set)` / `fileprivate(set)` (Rust has no
per-accessor visibility; a v0 program is one module).

**Operator operand types.** When a binary operator resolves to exactly one user operator
function, its parameter types type the operands, so `v * 3` with `static func * (V, Double)`
makes `3` a `Double`.

**Subscript declarations** `subscript(i: Int) -> T { get set }` become inherent methods
`ts_subscript_get{n}(&self, i)` / `ts_subscript_set{n}(&mut self, i, newValue)` (`n` numbers the
type's subscripts), and the type implements `::tswift_rt::SubscriptGet<I>` (`type Value = T`) and,
with a setter, `SubscriptSet<I, T>` by calling them. Several indices are one tuple index
(`m[r, c]` → `m.ts_get((r, c))`); argument labels follow function rules (`subscript(row r: Int)`
requires `x[row: 1]`). Reads are `ts_get` (the value is returned, not borrowed), writes `ts_set`,
and `x[i] op= v` is `{ let mut __v = x.ts_get(i); __v op= v; x.ts_set(i, __v) }`. Calling a
mutating method through a user subscript is not supported (the getter returns a copy).

**Mutating calls through a subscript** (`a[i].append(x)`, `d[k, default: []].append(x)`,
`d[k]!.sort()`, `a[i].field.mutate()`): the receiver is lowered as a mutable place
(`(*::tswift_rt::Subscript::ts_at_mut(&mut a, i))`, `ts_at_default`, and for `d[k]!` the
dictionary's trapping `ts_at_mut`) instead of a `ts_get` copy, when the method is mutating: a
crate `mutating func`, or one of the standard library's mutating methods (`append`, `insert`,
`remove…`, `sort`, `reverse`, `formUnion`, `merge`, `toggle`, …).

**Computed setters and observers** become a `&mut self` method `ts_set_<prop>(newValue)`. For
`set(name) { … }` the body is the setter's; for `willSet`/`didSet` on a stored property it is
`{ willSet…; let oldValue = self.p.clone() (only if didSet uses it); self.p = newValue; didSet… }`.
Every assignment to the property (`x.p = v`, `p = v` in a method, `x.p += v`) calls the method,
except inside the property's own accessors (so `didSet { p = 0 }` does not recurse, as in Swift)
and in initializers (Swift does not run observers there either). Compound assignment reads the
property first: `{ let mut __v = x.p; __v += v; x.ts_set_p(__v) }`.

## Rejected alternatives

- **Generating Rust source (transpiling)** was rejected by design. Errors would point at generated code, and reparsing loses information.
- **Hooking in at HIR** is not possible: HIR `DefId`s come from rustc's resolver, so the AST is the stable entry point.
- **An independent backend** (Cranelift or LLVM plus our own borrow checker) would lose all Rust crates, because Rust has no stable ABI and generics only exist as rustc metadata.

## Risks

- Nightly `rustc_private` APIs drift. Mitigation: a pinned toolchain (`rust-toolchain.toml`) and all rustc AST construction kept in `tswiftc/src/lower/build.rs`, so a toolchain bump touches one file.
- Diagnostics are rewritten by string surgery on rustc's rendered text (see "Diagnostics in Swift terms"). New rustc wording can slip through untranslated. The `// not-error:` tests catch regressions in the common cases.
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
- **Escaping closures:** a returned function type becomes `impl FnMut(..)`, and the returned closure becomes `move`. Swift's shared capture boxes do not exist, which is deliberate. See "Closure traits" below for `let` bindings.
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
1. **Untyped integer literals fall back to `i32`** (rustc). Plan: suffix every literal whose type the lowering cannot see as `i64`, *unless* a numeric annotation, parameter or field type is in reach. This needs a local type environment. *Done:* see "Local type environment" below.
2. **Name-based member resolution** (a field `count` shadowing `Array.count`, throws-by-name). Plan: route ambiguous cases through runtime traits that rustc resolves by type, and report a hard error instead of guessing. *Partly done:* members of receivers with a known type resolve by type (see below); unknown receivers still use the name tables.
3. **Diagnostics speak Rust.** Done for the common cases: a wrapping emitter (`tswiftc/src/diagnostics/`) rewrites type and mangled names, maps or drops suggestions, hides std/runtime notes and drops the `rustc --explain` footer. See "Diagnostics in Swift terms". It is a permanent maintenance cost: new rustc messages need new rules.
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

**Comparison lowering (done, `Lcx::compare` in `lower/expr.rs`).** Rust's `==` on `String` is inherent and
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

**Lowering** (all done; tested by `tests/run/29_characters_text_compare.tswift`):
1. Type `Character` → `::tswift_rt::Character`.
2. A double-quoted literal whose expected type is `Character` (annotation, parameter, field,
   return, ternary branch, array element, dictionary key, enum payload) → the const
   `::tswift_rt::Character::from_char('x')` for one scalar, `::tswift_rt::Character::from("e\u{301}")`
   otherwise (it traps unless the text is one cluster); `""` is a compile error. The non-Swift
   `'x'` literal is a `Character` too. Other values are not converted: the runtime's String API
   already returns `Character`s, and comparisons accept `char`, `str` and `String` on either side.
   `enum E: Character` stores `Character` raw values; `init(rawValue:)` matches them with
   `ts_matches` guards (a `Character` has no literal patterns).
3. `for x in e` → `for x in ::tswift_rt::ForIn::new(e).ts_iter()`. A `String`, `&String` or `&str`
   yields `Character`s, and everything else keeps `IntoIterator`. The type environment types the
   element of a `String` as `Character` and of a `Set<T>` as `T`.
4. Patterns with a string or char literal, or a range of them (`case "a":`, `case "a"..."z":`), become
   guards: `x if ::tswift_rt::ts_matches(&PATTERN, &x)`, which is Swift's `~=`. This works on `char`,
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
`crates/tswift-rt/tools/vendor_unicode.py`, and attribution is in `NOTICE`. The segmentation and
normalization algorithms are tswift's own. They pass every case of `GraphemeBreakTest.txt`,
vendored as test data. NFC and NFD also matched Python's `unicodedata` for every assigned scalar and
for 20,000 random combining sequences. That was a one-off check: the stability policy guarantees
these results for scalars assigned before Unicode 15.1.

Cost: about 75 KB of read-only tables and about 25 KB of code, linked only into programs that use
the string operations. An optimized (`-C opt-level=2`), stripped binary using `count`, `reversed()`
and `hasPrefix` grows from 348 KB to 449 KB. `print("hi")` grows by under 1 KB. The tables are
`static`s, so they are stored once and are not copied into the rlib's metadata.


## Printing user types

Swift prints a value with no `CustomStringConvertible` conformance by reflection. tswift gets the
same text from a `::tswift_rt::SwiftDescription` impl that the lowering generates for each struct
and enum. The runtime side is in `crates/tswift-rt/src/describe.rs`, and
`crates/tswift-rt/tests/describe.rs` contains the impls below verbatim, so they compile.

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
`::tswift_rt::MODULE_NAME` (`"main"`), which is what `swiftc file.swift` uses when the file name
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
(`::tswift_rt::…`). Labels are the Swift names, as written.

**Struct** `struct Point { var x: Int; var y: Int }`: list the stored properties in declaration
order, including `let` properties and properties with defaults. Leave out computed and `static`
ones.

```rust
impl ::tswift_rt::SwiftDescription for Point {
    fn ts_type_name(n: &mut ::tswift_rt::TypeName) { n.name("Point"); }
    fn ts_reflect(&self, m: &mut ::tswift_rt::Mirror) {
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
- `indirect` payloads (`Box<…>`) are passed as they are, because `Box` forwards;
- raw-value enums are the same, because Swift prints the case name, not the raw value.

```rust
impl ::tswift_rt::SwiftDescription for Shape {
    fn ts_type_name(n: &mut ::tswift_rt::TypeName) { n.name("Shape"); }
    fn ts_reflect(&self, m: &mut ::tswift_rt::Mirror) {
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
- add `::tswift_rt::SwiftDescription` to **every** type parameter;
- `ts_type_name` adds one `n.arg::<P>()` per parameter, in order.

If a parameter is not printable, the impl simply does not apply, and printing falls back to
`Debug` as before.

```rust
impl<T: Clone + ::tswift_rt::SwiftDescription> ::tswift_rt::SwiftDescription for Wrapper<T> {
    fn ts_type_name(n: &mut ::tswift_rt::TypeName) { n.name("Wrapper"); n.arg::<T>(); }
    fn ts_reflect(&self, m: &mut ::tswift_rt::Mirror) {
        m.ts_struct::<Self>();
        m.field("value", &self.value);
    }
}
```

**`CustomStringConvertible`.** The type keeps its `impl Display`. The `SwiftDescription` impl
forwards to it, uses the type's own generics with no extra bounds, and gives the type name
without arguments:

```rust
impl ::tswift_rt::SwiftDescription for Money {
    fn ts_type_name(n: &mut ::tswift_rt::TypeName) { n.name("Money"); }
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

**Caveat.** A user protocol with a `description`, `debugDescription`, `ts_reflect` or
`ts_type_name` requirement makes `x.description` ambiguous on a type that implements both traits,
unless the method is inherent. This is the same rule as for every runtime trait method name.

## Runtime API reached through the lowering (issues #17, #19, #22, #23, #24, #29, #46, #50)

The runtime implements the APIs below. Where the current lowering does not reach one yet, the
required emission is listed here and in a comment on the issue.

| Swift | emission | status |
|---|---|---|
| `Int(s)`, `Double(s)` (text) | `::tswift_rt::ts_convert::<i64, _>(s)`, unchanged; the result is `Option<i64>` for a `String`/`&str`/`Character` source (`ConvertFrom::Output`). Pass a place argument as `&x` so a `String` is not moved; `&number` converts too | works |
| `Int(s, radix: 16)`, `Int8(exactly: x)`, `Int(truncatingIfNeeded:)`, `Int(clamping:)`, `Double(exactly:)` | `i64::init___radix(s, 16)`, `i8::init__exactly(x)`, … (the lowering already emits these) | works |
| `String(255, radix: 2)`, `String(v, radix: 16, uppercase: true)` | `String::init___radix(…)`, `String::init___radix_uppercase(…)` | works |
| `x.rounded(.down)`, `x.round()`, `x.round(.up)` | arity renames `rounded`/1 → `ts_rounded_1`, `round`/0 → `ts_round`, `round`/1 → `ts_round_1`; `.down` → `::tswift_rt::FloatingPointRoundingRule::down` | works (a `.rule` argument of `rounded`/`round` resolves to `FloatingPointRoundingRule` unless a crate enum has that case) |
| `min(a, b, c)`, `max(a, b, c, d)` | `ts_min_3`, `ts_max_4` (free-function arity renames, 3 and 4 arguments) | works |
| `a &+ b`, `&-`, `&*`, `&<<`, `&>>`; `a &+= b` | `::tswift_rt::ts_wrapping_add(a, b)`, …; `::tswift_rt::ts_wrapping_add_assign(&mut a, b)` | works (`&<<`/`&>>` → `ts_masking_shl`/`ts_masking_shr`) |
| `x.addingReportingOverflow(y).overflow`, `.partialValue`, `quotientAndRemainder(…).quotient` | methods; tuple labels → `overflow()`/`partialValue()`/`quotient()`/`remainder()` (`SwiftPair`) | works |
| `Array(seq)`, `[T](seq)` | `::tswift_rt::ts_array(&seq)` (borrows; for a slice, `ts_array(&*ts_at(&xs, r))`); today `collect::<Vec>()` fails with "missing generics" | works (`[T](…)`/`[K: V](…)` construct like `Array<T>(…)`/`Dictionary<K, V>(…)`) |
| `Set(seq)`, `let s: Set = [..]` | `::tswift_rt::ts_set(&seq)`; a bare `Set` annotation → `HashSet<_>` (literals in a `Set<T>` slot already lower to `HashSet::from`) | works (a bare `Set` local takes its element type from the literal) |
| `s.insert(x)`, `s.union(t)`, `s.intersection(t)` | renames `insert`/1 → `ts_insert`, `union` → `ts_union`, `intersection` → `ts_intersection` (inherent `HashSet` methods win otherwise; `remove` → `ts_remove` is already renamed) | works |
| `subtracting`, `symmetricDifference`, `isSubset(of:)`, `isSuperset(of:)`, `isDisjoint(with:)`, `formUnion`, … | method calls (`SwiftSet`), arguments: any sequence of `T`/`&T` | works |
| `Dictionary(uniqueKeysWithValues:)`, `Dictionary(grouping:by:)`, `Dictionary(_:uniquingKeysWith:)` | `HashMap::init__uniqueKeysWithValues(…)` etc. (already emitted) | works |
| `d.merge(o, uniquingKeysWith: f)`, `merging` | `merge___uniquingKeysWith`; with a trailing closure it needs #26 | works |
| `xs.prefix(while:)`, `drop(while:)`, `split(separator:)`, `split(whereSeparator:)`, `chunks(ofCount:)`, `joined()` on `[[T]]`, `last(where:)` | method calls | works |
| `xs.reduce(into: 0) { $0 += $1 }` | the accumulator is `&mut U`: `$0 += $1` must lower to `*__0 += __1` | works (the closure's first parameter is in `deref_names`) |
| `xs + ys`, `xs += ys` (Arrays) | `::tswift_rt::ts_concat(xs, ys)`, `::tswift_rt::ts_concat_assign(&mut xs, ys)`; when an operand type is unknown: `(&&::tswift_rt::Plus::new(a, b)).ts_plus()` / `(&&::tswift_rt::PlusAssign::new(&mut a, b)).ts_plus_assign()`, which pick concatenation or `Add`/`AddAssign` | works for a known Array operand or an array literal (also nested in `+`); a named operand is passed as `&xs`. The `Plus` hook for two unknown operands is not emitted |
| `s + t`, `s += t` (String, `t` not a literal) | as above, or `a + &t` / `a += &t` | works |
| `String(chars)` | `(&&&::tswift_rt::StringInit(&chars)).ts_string()` for an unlabeled single argument: a sequence of `Character`/`char` is concatenated, anything else is described as before (`String(describing:)` stays on `Describe`); `String::from_iter(cs)` also works | lowering |
| `print(p)` for user types | the generated impl above (`lower/describe.rs`) | works |

## `self` as a value; tuple closure parameters (issues #35, #41)

**`self` is a reference.** Inside a non-static, non-`consuming` method `self` is `&self` or
`&mut self`, so a `self` expression lowers to `(*self)`. Member access, comparisons and calls then
work as on a value: `self == .red`, `0..<self`, `self.x`. Where Swift copies `self` as a whole
(a `let`/`var` initialiser, a return value, an argument, an assignment's right side), the
lowering emits `(*self).clone()`. A value type is `Clone`, so this is the Swift copy.
`self = …` in a `mutating` method assigns through the reference.

The subject of `switch self`, `if case … = self` and `guard case … = self` is kept as `self`, the
reference. Rust's match ergonomics then bind the payloads by reference, as they would for any
other borrowed subject. Matching `(*self)` would move out of the payload.

Closures inherit this rule from the enclosing method, since they capture the same reference.

**Tuple parameters.** Swift lets a closure over a sequence of tuples name the components
separately: `zip(a, b).map { $1 - $0 }`, `pairs.filter { x, y in … }`, `dict.forEach { (k, v) in … }`.
The Rust closure receives a single tuple. A closure argument of a standard-library method that
passes one element at a time (`ELEMENT_CLOSURE_METHODS`: `map`, `filter`, `forEach`, `contains`,
`first`, `allSatisfy`, …) with two or more parameters therefore lowers to one tuple pattern:
`|(x, y)| …`, and for `$0`/`$1` it lowers to `|(__dollar0, __dollar1)| …`. Methods whose closure
really takes two arguments (`sorted(by:)`, `reduce`, `merge(uniquingKeysWith:)`) are not on the
list, and closures passed to user functions are left alone.

## Tuple labels; arguments that read the mutated value (issues #33, #34)

**Labels live in the type.** `TypeKind::Tuple` carries the element labels of `(min: Int, max: Int)`
(an empty list when no element is labeled), and the type environment types a labeled tuple
literal the same way. `t.min` lowers to `t.0` whenever `type_of(t)` is a labeled tuple: a
function's return value, an element of `[(key: K, value: V)]`, a loop variable. Rust tuples have
no labels, so the labels exist only in the lowering.

**Printing.** `print(t)` and `"\(t)"` for a labeled tuple of 2 to 6 elements emit
`{ use ::tswift_rt::labeled::*; (&Labeled(&["min", "max"], &t)).ts_labeled() }` and print
`(min: 1, max: 3)`. `Labeled` is a small runtime hook in `tswift-rt/src/labeled.rs`. It uses the
elements' `SwiftDescription`, and falls back to the unlabeled `Debug` form by autoref
specialization. Labels inside a collection (`[(key: 1, value: "a")]`) are not printed yet.

**Evaluation order.** Swift evaluates a call's arguments, and an assignment's index and value,
before the `inout` access to the receiver begins. Rust's two-phase borrows cover only some
autoref method calls, and not calls through `DerefMut` (`Vec` → `[T]`) or the explicit
`&mut a` of `SubscriptSet::ts_set`. So when a mutating method's argument, or a subscript
assignment's index or value, reads the receiver's root (`a.swapAt(0, a.count - 1)`,
`a[1] = a[0]`, `items.swapAt(0, items.count - 1)` inside a method), the lowering binds those
operands to `let __hN = …;` temporaries first. The check (`expr_mentions`) is syntactic and
conservative: any mention of the root name, a member name on the path, or `self` counts.
Closure arguments are never hoisted, because their parameter types come from the call.

## One-sided ranges; statics that allocate (issues #38, #44)

**Ranges.** Swift's `2...` (`PartialRangeFrom`) has no Rust `2..=` form, so a closed range with no
upper bound lowers to `2..`. `xs[2...]` and `case 1...:` then work. In a pattern a range bound may
also be a static member path (`case Int.min..<0:` → `i64::MIN..0`). The parser turns that bound
into a member expression, and the pattern lowering emits it as a constant path. The
`non_contiguous_range_endpoints` lint is allowed, because `..<0` followed by `1...` is ordinary
Swift.

**Statics.** A `static let` stays an associated `const` when its initializer is a constant
expression: a numeric or Boolean literal, or a crate type's initializer with such arguments.
Any other initializer (a `String`, an Array, a function call) cannot be a Rust `const`, so the
static lowers to an associated function `fn names() -> T { init }`. The index records these
statics in `lazy_statics`, and `Type.names` / `Self.names` lower to the call. The type is the
annotation if there is one, otherwise the initializer's `type_of`. Swift evaluates a static once,
lazily. Here it is evaluated on each access, which is the same for a pure initializer.
`static var` is still rejected.

## Overflow operators; arguments to the standard library (issues #50, #46, #69)

**Overflow operators.** The lexer knows `&+`, `&-`, `&*`, `&<<`, `&>>` and `&+=`, `&-=`, `&*=`
(`BinOp::WrapAdd` … `MaskShr`, `AssignOp::WrapAdd` … `WrapMul`). They have the precedence of
`+`, `*` and `<<`. The lowering emits the runtime functions:
`::tswift_rt::ts_wrapping_add(a, b)`, `ts_masking_shl(a, b)`,
`ts_wrapping_add_assign(&mut a, b)`. A compound overflow assignment goes through the plain
place, also when the target is a subscript (`a[0] &+= 1`).

**Sets.** `insert` with one argument, `union` and `intersection` are renamed to the runtime's
`ts_insert`, `ts_union` and `ts_intersection`, because the inherent `HashSet` methods would
otherwise win. The `insert` rename fires only when the receiver is known to be a `Set`, so a
Rust type such as `std.collections.BTreeSet` keeps its own `insert`. A bare `Set` annotation is `HashSet<_>`, and the type environment takes its
element type from the literal.

**The standard library does not consume.** Swift's standard library never consumes its
arguments, but a Rust call by value moves them. So a named argument (`w`, `self.items`) to a call
that is not a crate function (a runtime or std method, free function or initializer) is copied
with `.clone()` when its known type is one Rust moves: `String`, an Array, a Dictionary, a
`Set`, a crate type, or an Optional or tuple containing one. `seen.insert(w); unique.append(w)`
and `primes.union(odds)` then work as in Swift. Calls of crate functions keep tswift's move
semantics, so the user writes `copy x` there. A `for x in xs` loop also still consumes `xs`.

## Errors: catch patterns, top-level `try` (issues #37, #48, #49, #64)

**Case patterns on any error.** A `do` whose clauses match error cases (`catch E.bad(let n)`,
`catch .bad`) passes the errors of its `try`s through unchanged, so its `Result`'s error type is
the callee's: `E` for `throws(E)`, `Box<dyn Error>` for untyped `throws`. Each run of clauses of
one enum type `E` (the pattern's type, or the enum that owns a `.case`) lowers to
`match (&::tswift_rt::Catch::<_, E>::new(err)).ts_catch() { Ok(P) if where => …, __o => rest }`.
The runtime picks the method by autoref specialization: for an `E` it is `Ok(e)` (`CatchSame`),
for a `Box<dyn Error>` it is a `downcast` (`CatchDyn`). `rest` turns the error back into the
`do`'s error type (`ts_uncatch`) and continues with the next clauses: another type, a catch-all
(`match err { error if c => …, __o => rest }`), and finally a rethrow to the enclosing `do` or
function. With nowhere to rethrow, the end of the chain is `ts_unhandled(err)`, a trap; a typed
`do` with exhaustive clauses never reaches it (Swift rejects a non-exhaustive one at compile time).
`catch let e as T` / `catch is T` keep the downcast lowering of "Language gaps".

**Top-level `try`.** Top-level code is the synthesized `main` (`FnCtx::top_level`). A `try` there
outside a `do` is `::tswift_rt::ts_try_top(call)`, which traps with Swift's
`Fatal error: Error raised at top level: …`.

**`try` covers the whole expression.** `try! f() == x` and `try? a() + b()` apply the effect to each
known throwing call inside, not to the whole expression: under `try!` each call is `.unwrap()`ed;
under `try?` the operand is a labeled block `'try: { Some(…) }` and each call is
`match call { Ok(v) => v, Err(_) => break 'try None }`. A `try!`/`try?` whose operand is a single
call keeps `.unwrap()` / `.ok()`.

**A `do` that always returns.** When the `do` body ends in `return` or `throw`, its block's `Ok`
type is `std::convert::Infallible` and its arm is `Ok(n) => match n {}`. The `match` then diverges
when every catch clause returns, so a `do`/`catch` can be a function's last statement.

## Closure traits; stored closures as arguments (issues #40, #66)

**Parameters are `FnMut`.** A function-typed parameter is `impl FnMut(A) -> B`, and its binding is
`mut` (stripped again on declarations without a body: protocol requirements and the signatures of
an extension trait). A non-escaping closure argument may then change what it captured
(`runTwice { hits += 1 }`), as in Swift. A call of the parameter whose arguments mention it again
(`f(f(x))`) binds the arguments to temporaries first, since an `FnMut` call borrows `f` mutably.
Every runtime method already takes `FnMut`, so a parameter can be passed on to them.

**`let` closures.** An unannotated `let` whose value is a closure literal, or whose type the
environment knows is a function type (`let add2 = makeAdder(2)`, an `impl FnMut`), is bound
`let mut`. Swift's `let` constant closures that mutate their captures then work; `unused_mut` is
allowed. An annotated `let f: (Int) -> Int` is an `Rc<dyn Fn>` and is unaffected. The closure still
borrows what it mutates for as long as it is alive (no shared box).

**Stored closures as arguments.** An `Rc<dyn Fn>` does not implement `FnMut`, so a named function
value (a local other than a function-typed parameter, a field, an element) passed to an `impl FnMut`
parameter, or as a closure argument of a standard-library method (`xs.map(square)`), is wrapped:
the lowering builds the Swift closure `{ square($0, …) }` (arity from the expected type, else from
the value's type) and lowers that. A function-typed parameter is passed on by value instead
(wrapping it would make a recursive generic function instantiate itself forever).

## `rethrows`; throwing closures (issue #47)

`rethrows` is accepted: the function lowers like `throws` (`Result<R, Box<dyn Error>>`), and the
index records `FuncInfo::rethrows`. A call of a `rethrows` function outside any `try` operand
(`FnCtx::any_try`) is `.unwrap()`ed: Swift only allows that when the closure arguments cannot
throw, so it never traps. Inside `try`, `try?` and `try!` the call is an ordinary throwing call.

A closure literal lowered against a throwing function type is a throwing closure even without
`throws` in its signature: its value is `Ok(…)` and `throw` inside it returns `Err`. A call of a
local of a throwing function type (`try f(x)` on a parameter) is a known throwing call, so `try`
applies `?` to it and not to the enclosing call. A crate function that does not throw, passed for a
throwing function type (`applyAll(xs, double)`), is wrapped as `{ double($0) }`, which the closure
lowering turns into `Ok(double(…))`.

Standard-library methods do not rethrow: `xs.map { try f($0) }` is not supported.

## Optional chaining (issue #45)

The parser produces `Member(OptionalChain(a), b)` for `a?.b`. The outermost postfix expression
whose spine (members, calls, subscripts, `!`) contains an `OptionalChain` is the *chain*. It lowers
to a labeled block, and each `a?` on its spine to a `match` that leaves it:

```
p.address?.zip?.count  →  'oc: { Some(match &(match &p.address { Some(v) => v, None => break 'oc None }.zip)
                                        { Some(v) => v, None => break 'oc None }.ts_count()) }
```

- The optional is matched by reference, so nothing is moved out of `p`; when the chain ends in a
  stored field, the value is `.clone()`d out (Swift copies).
- The result is wrapped in `Some` unless the last step is already optional (Swift flattens
  `a?.b` with `b: T?` to `T?`); with an unknown type it goes through `Promote`.
- The type environment types `a?` as the unwrapped type inside the chain, and the chain as
  optional (`type_of` vs `type_of_plain`).
- Every spine node of a chain is recorded (`Lcx::chain_tops`) so lowering a sub-expression of
  the spine (the receiver of `a?.b.f()`) does not start a new chain.
- `a?.b = v` and `a?.b += v` lower the assignment inside `'oc: { …; Some(()) }`, with the
  optionals matched as `&mut` places; so does a chain ending in a mutating method call
  (`xs?.append(1)`: a standard-library mutating method or a crate `mutating func`).

## Extensions and protocol conformance (issues #43, #51, #53, #70)

**Implicit `self` in extensions of standard types.** Inside `extension String { … }` (any
extended type that is not a crate type or protocol), a bare name that is not a local, a crate
function or type, a generic parameter, a capitalized name, or a Swift free function
(`SWIFT_FREE_FUNCTIONS`: `print`, `min`, `zip`, …) is a member of `self`: `uppercased()` →
`self.uppercased()`, `count` → `self.count`, `indices` → `self.indices`. The member lowering then
resolves it against the builtin type as usual.

**Inherited members.** Implicit `self` looks up the type's own members, then those of every
protocol it conforms to, transitively (`Index::owners_for`). So a protocol extension can use a
requirement of a parent protocol (`extension Greeter { … name … }` with `Greeter: Named`), and a
type can call a protocol extension's method without `self.`.

**Conforming to a refined protocol** (`struct E: Greeter`, `protocol Greeter: Named`) also
implements every crate protocol `Greeter` inherits, transitively: the parents are added to the
type's conformances, and the members are routed to the impl of the protocol that declares them.

**Stored properties as witnesses.** A stored property that satisfies a property requirement stays
a field, and the protocol impl gets a generated getter, lowered from the Swift computed property
`var name: T { copy self.name }`. On a generic parameter, a protocol (`Self` in a protocol
extension) or an existential, `x.name` is never a field access (those types have no fields), so it
calls the getter.

**Extension `init`s keep the memberwise initializer.** `StructInfo::body_init` records whether an
`init` is declared in the struct's body. If not, a call whose labels do not match a declared `init`
uses the memberwise initializer, as in Swift.

## Existentials; inferred associated types (issues #52, #54, #63)

**Creating `any P` values.** Wherever the expected type is `any P` (an annotated `let`, an array
literal element, an argument, a `return`, an assignment, a tuple element) and the value's type is
known and is not itself an existential, the value is boxed: `(Box::new(v) as Box<dyn P>)`. A
`borrowing any P` parameter lowers to `&dyn P`, so passing a value needs no box. A struct whose
fields contain an `any P` or a function type (`underivable_ty`) derives none of `Clone`, `Debug`,
`PartialEq`.

**Associated types.** Inside a protocol and its extensions, a bare associated type name `Item`
means `Self::Item`. A conformance without a `typealias` for an associated type infers it from the
witnesses (`infer_assoc_type`): each requirement's parameter, return and property types are
matched structurally against the conforming type's member of the same name, and the type found at
the associated type's position is emitted as `type Item = T;`. An associated type gets an implicit
`Clone` bound, like a generic parameter (Swift types are `Copyable`), so `items.first` and other
copying runtime methods apply to `[Item]`.

## String indices, Unicode scalars, `debugPrint`, printing ranges and `Result` (issues #30, #74)

**`String.Index` is an `Int` character offset**, the value `firstIndex(of:)` already returned. The
annotation `String.Index` (and `Substring.Index`) lowers to `i64`. The runtime
(`SwiftStringIndex` on `str`) gives `startIndex` (0), `endIndex` (the character count),
`index(after:)`, `index(before:)`, `index(_:offsetBy:)`, `index(_:offsetBy:limitedBy:)` and
`distance(from:to:)`, trapping like Swift on an index outside the string. `SubscriptGet` on `str`
reads `s[i]` (a `Character`) and `s[range]` for every range kind (a `String`: there is no
`Substring`). `insert(_:at:)`, `insert(contentsOf:at:)`, `remove(at:)`, `removeFirst(_:)` and
`removeLast(_:)` mutate a `String`. Each operation walks the grapheme clusters from the start,
O(n); an opaque byte-offset index would be O(1) but would not print or compare like Swift's either,
and the offset keeps `Int`-returning helpers working. The cost: an `Int` is accepted where Swift
requires a `String.Index`.

**`UnicodeScalar`** (`Unicode.Scalar`) is Rust's `char`, the type `unicodeScalars` already
produced. `UnicodeScalar(v)` lowers to `::tswift_rt::ts_unicode_scalar(v)`, whose trait picks the
result type from the argument: `UInt8` gives `char`, a wider integer `Option<char>` (Swift's
failable initializer). `value` is the `SwiftUnicodeScalar` extension method.

**More String API (issue #134).** `firstRange(of:)` and `ranges(of:)` return `Range<Int>`s of
character offsets (an empty needle matches at `startIndex`, as in Swift); `lowerBound` and
`upperBound` are runtime methods on every range kind (`SwiftRangeLower`/`SwiftRangeUpper`).
`replacing(_:with:)` (and `maxReplacements:`) and the mutating `replace(_:with:)` match like
`replacingOccurrences`. `replaceSubrange(_:with:)` takes any range kind (`SliceRange` is public
for that). `String(decoding: units, as: UTF8.self)` is `String::init__decoding_as(units, UTF8)`:
`T.self` on a type lowers to the type's path as a value, and the runtime's codecs `UTF8`, `UTF16`
and `UTF32` are unit structs in the prelude, so the codec picks the code unit type; ill-formed input
becomes U+FFFD. `Unicode.Scalar`, `Unicode.UTF8`, … are type references in expressions too
(`Unicode.Scalar(v)` constructs like `UnicodeScalar(v)`), and a one-scalar string literal against
`Unicode.Scalar` is a `char` literal. `[1, 2] as [UInt8]` types the collection literal instead of
emitting a Rust `as`. The index of a standard-library subscript is copied like any other argument
to the standard library (`d[key]` and `s[range]` no longer move `key` and `range`); a
`firstRange` result is typed `Range<Int>` for that, and the type environment counts `Range` and
`ClosedRange` among the types Rust moves.

**`debugPrint`** is `print` with a second autoref-specialized hook, `DebugDescribe`:
`SwiftDescription::debugDescription`, then `Display`, then `Debug`.

**Ranges and `Result`** implement `SwiftDescription`: `Range`/`ClosedRange` print `0..<3`/`1...3`
(`Range(0..<3)` as `debugDescription`), the partial ranges print through `Mirror` as Swift's
structs (`PartialRangeFrom<Int>(lowerBound: 2)`), and `Result` through `Mirror` as an enum
(`success(3)`, `Swift.Result<Swift.Int, main.E>.success(3)` qualified). A `Result` whose error is
`Box<dyn Error>` (untyped `throws`) has no `SwiftDescription` and falls back to `Debug`.

## Top-level constants in functions; capturing nested functions; `switch` over `borrowing`; `W<Int>?` (issues #65, #67, #68)

**Top-level `let`s that functions use** (`lower/globals.rs`). A top-level `let name = init` that a
declaration (function, type, extension) names without binding the name itself, and that is no
type's member, is lowered to `fn __g_name() -> T { init }`, and every use, in `main` too, is the
call `__g_name()`. The `let` statement in `main` is dropped. Only an initializer built from
literals, operators, string interpolation, arrays, dictionaries, tuples, ranges, enum cases,
memberwise initializers, numeric conversions and other such `let`s is hoisted, so evaluating it at
each use (like a `static let`, #44) is not observable. The type is the annotation or the
initializer's `type_of`; without one the `let` stays local. Uses are found in a `Debug` dump of
each declaration's AST (an expression `Ident(…, [])` that the declaration does not also bind as a
pattern or parameter). A `var` is never hoisted: Rust has no safe mutable globals.

**Nested functions that capture.** A nested `func` whose body names a local or parameter of the
enclosing function is lowered as `let name = { (params) -> R in body }`, a closure, and calls go
through the local-function path. Generic, recursive (the body names the function), variadic,
`inout` and default-argument functions stay `fn` items.

**`switch` over a `borrowing` parameter** matches the reference itself (`match t`), not `(*t)`,
so payload bindings are borrows by match ergonomics, as with `switch self` in a method. Bindings
are rebound through `Unref` as usual, so a `Copyable` payload is a value.

**`>?` and `>!`.** The lexer splits an operator run made of `>`s followed only by `?`/`!` into
`>` tokens and postfix `?`/`!`, so `W<Int>?` and `Array<W<Int>>!` parse; no Swift operator is
spelled that way.

## Diagnostics: more Rust spellings rewritten (issue #73)

- A `.clone()` suggestion on the sequence of a `for … in xs` loop becomes `for … in borrow xs`
  ("loop over a borrow to keep the collection"); on the operand of `consume` it becomes the help
  "use `copy` instead of `consume`" (rustc's `consume copy x` is no fix).
- rustc's `let ref w` pattern suggestion becomes a help to switch over `borrow x`.
- Integer range patterns in code spans (`i64::MIN..=0_i64`, `2_i64..`) print as Swift ranges
  (`Int.min...0`, `2...`), and a suffixed literal loses its suffix.
- `*xs` in a code span is `xs`: the lowering reads `borrowing`/`inout` parameters through `(*xs)`.
- E0434 ("can't capture dynamic environment in a fn item") is reworded for nested functions that
  stay `fn` items, and rustc's "use the `|| { ... }` closure form" help is dropped.

## Modules, access control, libraries and packages (issue #10)

`tswiftc/src/module.rs`; user documentation in `docs/book/reference/modules.md`.

- **Several files, one crate.** `tswiftc a.tswift b.tswift` (or a directory) loads every file into
  rustc's `SourceMap`. The tswift AST holds byte offsets, so each file is parsed at its offset
  from the first file's start (the parser gets the text with that many newlines in front, since it
  reads token text back by span); one `Rb` then maps every span of every file. The items of all
  files are concatenated into one `File`, so the index, the lowering and every cross-item analysis
  (extensions, conformances, hoisted top-level `let`s, printable types) see the whole module with
  no change. rustc itself is given the first file as its input and an empty stub as the crate root.
- **Top-level code** only in `main.tswift`, or in the only file; never in a library
  (`expressions are not allowed at the top level`). Top-level `let`s of other files come first in
  the synthesized `main`.
- **One Rust module per file** (only when there are several files): after lowering (and after the
  `import` uses are added), each top-level item goes into the `mod __file<N>_<stem>` of the file
  its span points into (the synthesized `main` into `main.tswift`'s). Visibility: `public` → `pub`,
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
- **Libraries.** With `--crate-type lib`, `tswiftc` writes `lib<name>.tswiftmodule` next to the
  `.rlib` (after analysis succeeds): the `public` top-level declarations and the extensions of
  public types, sliced from the source. `import Name` of an `--extern` crate looks for that file
  next to the crate (or in the `-L` directories), loads it into the `SourceMap` and parses it at
  its own offset, and indexes its items together with the module's. They are not lowered:
  `Index::external` names their types, so an extension of one is a foreign extension, not an
  inherent `impl`. The index gives calls their mangled names, `throws` and field knowledge; the
  items themselves come from the crate through the `use ::Name::*` that `import` already emits.
  rustc's metadata keeps the library's spans, so notes can point into the library's source.
- **Packages** (`crates/tswift/src/package.rs`): `tswift.toml` with `[package] name/type`,
  `[dependencies] X = { path = "…" }` (tswift library packages) and `[rust] deps = "…"` (a Cargo
  package, as `--deps`). The module is `src/`; tests are `tests/`. Dependencies build first, into
  the root package's `.build/<profile>/` as `lib<X>.rlib` + interface; each step gets
  `--extern` for its direct dependencies and `-L dependency=.build/<profile>` (plus the `-L` of
  the dependencies' Cargo crates). A step is skipped when its output is newer than its sources,
  its manifest, its dependencies' outputs and `tswiftc`. The CLI has no dependencies, so it reads
  a small TOML subset by hand.

## Rust attributes, crate paths in expressions, borrows for Rust functions (issue #87)

- **Attributes.** The parser keeps an attribute's full argument list as `AttrArg`s (paths, literals,
  `label: value`, nested `name(…)`); dotted names (`@tokio.main`) are paths. `lower/attr.rs` drops
  Swift's own attributes that have no Rust meaning (`@discardableResult`, `@available`, `@objc`,
  …), maps `@inlinable`/`@inline(__always)` to `#[inline]`/`#[inline(always)]`, and passes every
  other attribute through as a Rust attribute: `label: value` becomes `label = value`, `a.b` becomes
  `a::b`. Passing unknown attributes through (instead of an allowlist) is what makes helper
  attributes and attribute macros of any crate work; a typo is rustc's "cannot find attribute"
  error, which points at the tswift source. Attributes attach to functions, methods, inits,
  structs, enums, enum cases and struct stored properties. Classes, class properties, extensions,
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
the tree they are given. tswiftc therefore bounds the depth of every tree it builds, and reports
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
which the lowering of a ~2 400-link chain already exceeded in a debug build. tswiftc sets that
stack to 256 MiB (`rustc_interface::util::STACK_SIZE`; `RUST_MIN_STACK` still overrides it). That
covers the limits above with room to spare; only the pages that are used are committed.

Function types get their own small limit because of an upstream problem (#86). Outside parameter
position `(A) -> B` lowers to `Box<dyn Fn(A) -> B>`, and rustc's compile time grows exponentially
with nested `dyn Fn` types: 1.4 s at 20 levels, out of memory at 30. Plain Rust behaves the same,
so the fix belongs in rustc. tswiftc rejects more than 16 levels.

Two quadratic costs in rustc remain below these limits. Type-checking a 4096-link subscript chain
(`x[0][0]…`, nested generic `ts_get` calls) takes about 20 s. The unused-assignment lint takes
seconds on long `else if` chains of assignments whose value is never read. Diagnostics from the
parser and the lowering are capped at 200 per stage, so junk input cannot spend minutes printing
errors. A long run of operator characters that is not an operator (`-----…`) is one token and one
error.

## Lifetimes: `consume`, capture lists, `f!()` (issues #108, #109, #110)

- **`consume x` always moves.** `consume` of a place (a variable, property or element) lowers to
  the block `{ x }`, not to `x`. Rust's `_ = x` and `let _ = x` only read a place, so
  `_ = consume r` used to leave `r` alive until the end of the scope; the block forces the move,
  and the value is dropped at the end of the statement, as in Swift.
- **Capture-list entries are always captured.** `{ [r] in 42 }` binds `let r = r.clone();` before
  the closure, and the closure body starts with `let _ = &r;` for every entry of its capture list
  (including `__self`, `__weak_self`, `__unowned_self`). A `move` closure then owns the entry even
  when the body never names it, so the object lives as long as the closure. This is the statement
  rustc's own edition-2021 migration inserts for the same purpose.
- **A forced optional in place position borrows.** `opt!` where `opt` is a place lowers, as a
  place, to `(*opt.as_ref().unwrap())` (`as_mut` for a mutation), so it no longer moves the value
  out of the optional. The callee of a call is such a place: `f!(x)` is
  `(*f.as_ref().unwrap())(x)`, and the stored closure stays in `f`. `opt!` as a value (`let g = f!`)
  still moves, as every value does.
