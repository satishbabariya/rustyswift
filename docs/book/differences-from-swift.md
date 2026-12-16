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

**Why:** it is the borrow checker. Arguments are evaluated before a mutable borrow starts, so
`a[i] = a[j]` and `a.swapAt(0, a.count - 1)` work; a borrow that is kept in a variable
(`let view = borrow a`) and used after `a` changes does not.

### Closures do not share captured variables

A Swift closure captures variables by reference, through a shared box: changes are visible on both
sides. A tswift closure borrows its captures (if it does not escape) or moves them into itself (if
it is stored or returned). A closure that changes its captures borrows them mutably while it is alive.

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
without `try` is reported as a type mismatch involving a `Result`. An error held as `any Error`
prints its own description: `failure(timeout)`, where Swift prints `failure(main.NetError.timeout)`.

### `Int` is always 64 bits

`Int` is `i64` and `UInt` is `u64` on every target. Swift's `Int` is pointer-sized, which is 64 bits
on every platform Swift ships on. **Why:** a fixed size is simpler to reason about and matches what
Swift programs assume in practice.

### No runtime type information

`is`, `as?` and `as!` are not supported, except in `catch` clauses (the error is a
`Box<dyn Error>` that can be downcast) and from a class reference to a class (a class object
knows its class; see [Classes](reference/classes.md#casts)). There is no `Any`, no `type(of:)`,
no `Mirror`.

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

Top-level statements form the `main` function, so top-level `let` and `var` are locals of `main`.
Functions can only use a top-level `let` whose value is a constant expression (literals,
operators, memberwise initializers); it is then evaluated at each use. `static var` is rejected;
use `static let` for shared constants.

**Why:** Rust has no safe mutable globals.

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
- `@derive(…)` for Rust derives, and Rust attributes such as `@serde(rename: "id")` or
  `@tokio.main`.
- Rust paths in expressions: `std.cmp.max(1, 2)`, `serde_json.to_string(borrow p)`.
- Rust methods and Rust types (`s.len()`, `std.collections.BTreeMap<K, V>`); see
  [Rust interop](reference/rust-interop.md).
- `borrow x` as an expression, giving a shared borrow that can be kept in a local.

### Classes cannot be subclassed, and references move

Every class is `final`: a superclass, `override` and `super` are errors. A class reference held in
a variable moves like any other non-`Copyable` value (`let b = a`, or passing `a` to a parameter
that is not `borrowing`); `copy a` is a second reference to the same object. Class objects are
not `Sendable`.

**Why:** a class is an `Rc` to its storage. Inheritance would need vtables and layouts that Rust
does not have; a move is what Rust does with an `Rc`, and `copy` is `Rc::clone`. See
[Classes](reference/classes.md) and [docs/design/classes.md](../design/classes.md), section 14.

### An `ArraySlice` is a copy

`xs[2...]`, `dropFirst`, `prefix` and the other slicing operations return an `ArraySlice` that
keeps the base Array's indices, as in Swift, but owns a copy of its elements instead of sharing the
Array's storage. **Why:** sharing storage needs a reference count (copy-on-write); a tswift value
has one owner. `split` and `prefix(while:)`/`drop(while:)` still return Arrays.

### A lazy sequence is read once

`xs.lazy`, `(1...).lazy` and `sequence(first:next:)` give lazy sequences whose `map`, `filter`,
`compactMap`, `prefix` and `dropFirst` run their closures only when the elements are read, as in
Swift. Reading one (`Array(seq)`, `first(where:)`, `for … in`) consumes it, and reading it a second
time traps. To read the elements more than once, copy them into an Array first. **Why:** the
closures may capture mutable state, so the sequence cannot be copied.

### Shadowing protocol extension members need a known receiver type

When an extension of `Pet: Animal` and an extension of `Animal` both declare a member such as
`intro()`, the call is resolved statically from the receiver's type, as in Swift. When tswift cannot
tell that type (a destructured `zip` element, the parameter of an `Optional.map` closure), it reports
`ambiguous use of 'intro'` instead of guessing; annotate the value's type. **Why:** the two members
are distinct Rust methods, and the choice must be made while lowering.

### Conditional conformances and defaults

A conditional `Equatable`/`Hashable` conformance (`extension Box: Equatable where T: Equatable`)
requires every type parameter to conform, not only the ones the `where` clause names. A protocol
extension with a `where` clause cannot give a default for a requirement of the protocol; it can add
new members. **Why:** Rust derives bound every type parameter, and Rust has no specialization.
`extension Sequence` and `extension Collection` members are available on Arrays and Strings, not on
Sets, Dictionaries or ranges.

### `any P` values can be copied only in some cases

An `any P` is a box with one owner. It can be copied (so `map`, `forEach`, `xs[i]` and dictionary
lookups work on `[any P]`) only when every type conforming to `P` is a non-generic struct or enum
of the same module whose stored values can be copied, and `P` inherits no protocol and has no
`Self` requirements. A struct holding an `any P` gets no automatic `Clone`, and a nested stored
closure cannot capture one. **Why:** Swift copies an existential through runtime type metadata;
tswift needs a `Clone` it can see for every type the box may hold. See [Generics and protocols](reference/generics-and-protocols.md).

### Closure edge cases

Calling a stored closure from inside its own body (recursion through a stored closure) traps with
an exclusivity message. A value that cannot be copied cannot be captured by a closure that is
created inside another closure and stored. **Why:** a stored closure is shared, and it is called
through a `RefCell`; its captures are copied each time the inner closure is created.

### `String.Index` is an `Int`

String indices are character offsets, so an `Int` is accepted wherever Swift requires a
`String.Index`, and each index operation walks the string from the start. **Why:** it keeps the
index printable and comparable without a separate type. Text inside a tuple (`(name, n) < (other,
m)`) and in generic code (`T: Comparable` with `T = String`) is compared byte for byte, not
canonically.

### Statics and inferred types

A `static let` whose value is not a constant expression is evaluated each time it is used, not
once (the same result for a pure initializer). A stored property written without a type needs an
initializer whose type tswift can work out; otherwise annotate it. A `do` whose `catch` clauses
are all catch-alls catches a typed error only when every `try` in its body calls a function
declared `throws(E)` with the same `E`; a `throw` in the body makes it catch `any Error`.

### Unused pattern bindings are not reported

`case let .pair(a, b) where b > 0` with `a` unused compiles without a warning; Swift warns.
Other unused values are reported with Swift's wording.

### Exhaustiveness and other errors come from rustc

Diagnostics are rustc's, rewritten into Swift terms; their wording differs from swiftc's. See the
[diagnostics guide](reference/diagnostics.md).

## Part 2: not implemented yet

| feature | status | issue |
|---|---|---|
| `Sendable` classes; operators, subscripts and observers declared in a class | designed in [docs/design/classes.md](../design/classes.md) | [#7](https://github.com/satishbabariya/rustyswift/issues/7), [#59](https://github.com/satishbabariya/rustyswift/issues/59) |
| nested type declarations | planned | |
| `lazy` properties | not decided | |
| same-type constraints `where T == U` | planned | |
| throwing closures passed to `map`, `filter` and other standard-library methods | not decided | |
| custom operators (`infix operator`) | not planned for v1 | |
| `async`/`await` | `async func` lowers to a Rust `async fn`; no executor or top-level `await` yet | |
| `private` limited to the declaration and its same-file extensions | `private` is `fileprivate` | |
| binary module interfaces, library evolution, package registries | planned; a library's interface is its public source | [#10](https://github.com/satishbabariya/rustyswift/issues/10) |
| macros, key paths, `#if`, property wrappers, result builders | not planned for v1 | |
| `defer` running on a trap | not planned: a trap stops the program | |
| `Int.random(in:)`, `String(format:)` | planned | |
| generic code comparing `String`s canonically (`T: Equatable`, `T = String`) | not decided | |
| printing a value of a generic type's own parameter in its methods (`struct Box<T>` printing `T`); generic functions can | needs `T: CustomStringConvertible` for now | [#216](https://github.com/satishbabariya/rustyswift/issues/216) |
