# Differences from Swift

tswift reads like Swift but is not Swift. It does not try to compile existing Swift programs. This
chapter lists every difference we know of, in two parts:

1. **Differences by design.** tswift's semantics are Rust's. These will not change, and each comes
   with its reason.
2. **Not implemented yet.** Swift features that tswift intends to support, or has not decided
   about. Each links to its issue where there is one.

The examples here are compiled by the doc tests, like every other chapter.

## Part 1: differences by design

### Values move; copies are explicit

`let b = a` moves `a` unless its type is `Copyable`; `copy a` makes a copy. Swift copies implicitly
and uses copy-on-write to make that cheap.

**Why:** tswift has no reference counting and no garbage collector, and every value has one owner.
That is what lets rustc's borrow checker verify the program and compile it to the same code as
Rust. Copy-on-write needs a reference count on every array, string and dictionary. See
[Values and ownership](reference/ownership.md).

```swift
let a = [1, 2]
let b = copy a
let c = a          // moves `a`; `a` cannot be used after this line
print(b, c)
```

```output
[1, 2] [1, 2]
```

### Parameters are owned by default

A parameter `x: T` takes ownership. Swift borrows by default and copies when it must. To borrow,
write `borrowing T`.

**Why:** this is Rust's default (`fn f(x: T)`), and it makes every transfer of ownership visible in
the signature. A borrowing default would need implicit copies whenever the callee keeps the value.

### `for x in xs` consumes `xs`

**Why:** it is Rust's `IntoIterator`. Loop over `borrow xs` (or `xs.iter()`) to keep the collection.

### `borrowing`, `consuming`, `consume` and `copy` apply to every type

In Swift they matter mostly for `~Copyable` types. In tswift every non-`Copyable` type behaves like
a Swift `~Copyable` type, except that it can always be copied explicitly with `copy`.

### Exclusivity is checked at compile time, everywhere

Overlapping access to a variable (changing it while it is borrowed, two `inout` borrows of one
variable) is a compile-time error. Swift checks some of these statically and the rest at run time.

**Why:** it is the borrow checker. It also means a few patterns Swift accepts need a temporary,
for example `a[i] = a[j]` ([issue #34](https://github.com/satishbabariya/rustyswift/issues/34)).

### Closures do not share captured variables

A Swift closure captures variables by reference, through a shared box: changes are visible on both
sides. A tswift closure borrows its captures (if it does not escape) or moves them into itself (if
it is stored or returned). A closure that changes its captures must be stored in a `var`.

**Why:** shared mutable boxes are reference-counted, mutable shared state, which Rust only allows
through `Rc<RefCell<…>>`. Rust closures give the same expressiveness for the common cases without
any allocation. See [Closures](reference/closures.md).

### A stored closure is reference-counted

A closure stored in a variable, field or collection is an `Rc<dyn Fn>`; copying it shares it.
**Why:** Swift closures are reference types, and this keeps arrays of closures copyable.

### Errors are `Result` values

A throwing function returns `Result<T, E>`; `try` is `?`. Untyped `throws` is
`Result<T, Box<dyn Error>>`. **Why:** it is Rust's error model, so tswift functions and Rust
functions can call each other with no translation. The behaviour is the same as Swift's (Swift's
errors are not exceptions either), but the representation is visible in error messages: a call
without `try` is reported as a type mismatch involving a `Result`.

### `Int` is always 64 bits

`Int` is `i64` and `UInt` is `u64` on every target. Swift's `Int` is pointer-sized, which is 64 bits
on every platform Swift ships on. **Why:** a fixed size is simpler to reason about and matches what
Swift programs assume in practice.

### No runtime type information

`is`, `as?` and `as!` are not supported (except in `catch` clauses, where the error is a
`Box<dyn Error>` that can be downcast). There is no `Any`, no `type(of:)`, no `Mirror`.

**Why:** Rust values carry no type metadata. Generics are compiled per type, and `any P` is a trait
object with a vtable for `P` only.

```swift,fail
let x = 3
if x is Int { print("int") }
```

```error
dynamic casts (`as?`, `as!`, `is`) are not supported
```

### No mutable globals; top-level code is `main`

Top-level statements form the `main` function, so top-level `let` and `var` are locals of `main`
and functions cannot see them. `static var` is rejected; `static let` must be a constant.

**Why:** Rust has no safe mutable globals. Top-level constants that functions can read are
planned ([issue #68](https://github.com/satishbabariya/rustyswift/issues/68)).

### Overloading only by argument labels

Two functions can share a base name only when their labels differ. **Why:** a function's Rust name
is built from its labels (`move(by:)` is `move__by`), so a call can be resolved without type
inference. Rust has no overloading by type.

### Generic parameters are implicitly `Clone`

Every generic type parameter can be `copy`'d. **Why:** it mirrors Swift's implicit `Copyable`
requirement and lets generic algorithms copy elements out of a collection. A generic type cannot
be used with a type that has a function-typed field (which cannot be cloned).

### A bare name in a pattern is an error

`case x:` is rejected; write `case let x:` to bind, or `.x` for an enum case. **Why:** in Rust a
bare name in a pattern binds a new variable and matches everything, so `case expected:` would
silently become a catch-all.

### Dictionary and Set keys of type `String` are compared byte for byte

**Why:** `HashMap` uses the key type's own `Eq` and `Hash`, and normalizing every key on every
operation would be slow and would miss keys built by Rust code. `Character` keys are canonical.
See [Strings](reference/strings.md).

### The trap message of an overflow is Rust's

Overflow traps as in Swift, with Rust's message (`attempt to add with overflow`). Index-out-of-range
and conversion traps use Swift's messages.

### Additions that Swift does not have

- Single-quoted character literals: `'x'`.
- `@derive(…)` for Rust derives.
- Rust methods and Rust types (`s.len()`, `std.collections.BTreeMap<K, V>`); see
  [Rust interop](reference/rust-interop.md).
- `borrow x` as an expression, giving a shared borrow that can be kept in a local.

### Exhaustiveness and other errors come from rustc

Diagnostics are rustc's, rewritten into Swift terms; their wording differs from swiftc's. See the
[diagnostics guide](reference/diagnostics.md).

## Part 2: not implemented yet

| feature | status | issue |
|---|---|---|
| classes (`class`, `deinit`, `weak`, `unowned`, `===`) | designed in [docs/design/classes.md](../design/classes.md); no inheritance in the first version | [#7](https://github.com/satishbabariya/rustyswift/issues/7), [#59](https://github.com/satishbabariya/rustyswift/issues/59) |
| optional chaining `a?.b` | planned | [#45](https://github.com/satishbabariya/rustyswift/issues/45) |
| creating `any P` values | planned | [#63](https://github.com/satishbabariya/rustyswift/issues/63), [#52](https://github.com/satishbabariya/rustyswift/issues/52) |
| `for c in string`, `Array(string)` | in progress | [#25](https://github.com/satishbabariya/rustyswift/issues/25) |
| `Character` as a grapheme cluster | runtime done, lowering in progress | [#15](https://github.com/satishbabariya/rustyswift/issues/15) |
| canonical `==` on `String` | runtime done, lowering in progress | [#15](https://github.com/satishbabariya/rustyswift/issues/15) |
| `String.Index` API, `Character(string)` | planned | [#30](https://github.com/satishbabariya/rustyswift/issues/30) |
| Swift-style printing of structs and enums | in progress | [#17](https://github.com/satishbabariya/rustyswift/issues/17) |
| printing ranges and `Result` | planned | [#74](https://github.com/satishbabariya/rustyswift/issues/74) |
| nested type declarations | planned | |
| `static let` with a non-constant value | planned | [#44](https://github.com/satishbabariya/rustyswift/issues/44) |
| `lazy` properties | not decided | |
| assigning to `self` in a `mutating` method, `0..<self` | planned | [#35](https://github.com/satishbabariya/rustyswift/issues/35) |
| implicit `self` in extensions of built-in types | planned | [#43](https://github.com/satishbabariya/rustyswift/issues/43) |
| protocol inheritance without listing the parent | planned | [#70](https://github.com/satishbabariya/rustyswift/issues/70) |
| stored properties satisfying protocol requirements | planned | [#51](https://github.com/satishbabariya/rustyswift/issues/51) |
| inferring associated types from witnesses | planned | [#54](https://github.com/satishbabariya/rustyswift/issues/54) |
| same-type constraints `where T == U` | planned | |
| `rethrows`, throwing closure literals | planned | [#47](https://github.com/satishbabariya/rustyswift/issues/47) |
| `try` at the top level | planned | [#48](https://github.com/satishbabariya/rustyswift/issues/48) |
| `catch` patterns for untyped errors | planned | [#37](https://github.com/satishbabariya/rustyswift/issues/37) |
| `do`/`catch` as a function's last statement | bug | [#64](https://github.com/satishbabariya/rustyswift/issues/64) |
| `switch` over a `borrowing` parameter | bug (workaround: `switch borrow x`) | [#65](https://github.com/satishbabariya/rustyswift/issues/65) |
| passing a stored closure to a function parameter | bug | [#66](https://github.com/satishbabariya/rustyswift/issues/66) |
| `W<Int>?` (a generic type followed by `?`) | bug (write `Optional<W<Int>>`) | [#67](https://github.com/satishbabariya/rustyswift/issues/67) |
| top-level constants visible in functions; nested functions capturing locals | planned | [#68](https://github.com/satishbabariya/rustyswift/issues/68) |
| trailing closures keeping the argument label (`sorted { }`) | bug | [#26](https://github.com/satishbabariya/rustyswift/issues/26) |
| `[Int]()`, `[String: Int]()` | planned | [#27](https://github.com/satishbabariya/rustyswift/issues/27) |
| array `+` and `+=` | planned | [#29](https://github.com/satishbabariya/rustyswift/issues/29) |
| implicit optional promotion in ternaries and comparisons | planned | [#28](https://github.com/satishbabariya/rustyswift/issues/28) |
| tuple labels on function results | planned | [#33](https://github.com/satishbabariya/rustyswift/issues/33) |
| one-sided ranges outside patterns (`xs[1...]`) | planned | [#38](https://github.com/satishbabariya/rustyswift/issues/38) |
| closures that destructure tuples (`{ k, v in }`) | planned | [#41](https://github.com/satishbabariya/rustyswift/issues/41) |
| returned closures that do not mutate, in a `let` | planned | [#40](https://github.com/satishbabariya/rustyswift/issues/40) |
| overflow operators `&+`, `&-`, `&*` | planned | [#50](https://github.com/satishbabariya/rustyswift/issues/50) |
| custom operators (`infix operator`) | not planned for v1 | |
| `async`/`await` | `async func` lowers to a Rust `async fn`; no executor or top-level `await` yet | |
| access control (`public`, `private`) | accepted, no effect: one file is one module | [#10](https://github.com/satishbabariya/rustyswift/issues/10) |
| multi-file modules, importing Rust crates | planned | [#10](https://github.com/satishbabariya/rustyswift/issues/10) |
| procedural-macro derives (serde) | planned | [#9](https://github.com/satishbabariya/rustyswift/issues/9) |
| macros, key paths, `#if`, property wrappers, result builders | not planned for v1 | |
| `defer` running on a trap | not planned: a trap stops the program | |
| `Int.random(in:)`, `debugPrint`, `String(format:)` | planned | |
