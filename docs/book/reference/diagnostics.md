# Diagnostics guide

RustySwift's errors come from two places:

- **The RustySwift frontend** reports syntax errors and constructs it does not support (for example
  `` `dynamic` is not supported in rustyswift ``). These have no error code.
- **rustc** reports type errors, borrow-checker errors and everything else, with an error code
  such as `E0382`. RustySwift rewrites them into Swift terms before they are printed: `Vec<i64>` is
  shown as `[Int]`, `Option<T>` as `T?`, `&T` as `borrowing T`, `.clone()` as `copy`, `let mut`
  as `var`, `Copy` as `Copyable`, `PartialEq` as `Equatable`, and so on. Notes that point into
  Rust's standard library or the RustySwift runtime are removed.

Every error points at your `.swift` file. This chapter shows the common errors, what they mean,
and how to fix them. Each example is compiled by the doc tests, so the messages are current.

## Ownership errors

### `use of moved value` / `borrow of moved value` (E0382)

The value was moved (assigned, passed to a `consuming` parameter, `consume`d, captured by an
escaping closure, consumed by a `for` loop) and then used again. By default the compiler copies a
value that is used again, so this error appears for a value that cannot be copied (a `consuming`
parameter or `consume x`, a value captured by a closure that changes it) and in
`--no-implicit-copies` mode, where it is the error for every use after a move:

```swift,fail,explicit
func total(_ v: [Int]) -> Int { v.count }

let xs = [1, 2]
let n = total(xs)
print(n, xs.count)
```

```error
error[E0382]: borrow of moved value: `xs`
has type `[Int]`, which is not `Copyable`
declaring this parameter `borrowing`
let n = total(copy xs)
```

**Fixes**, best first:

1. If the function only reads the value, declare the parameter `borrowing`.
2. If the code after the move needs its own value, pass `copy xs`.
3. For a loop, iterate `borrow xs` instead of `xs`.
4. For your own small types, conform to `Copyable`.

The `implicit-copy` lint (`-W implicit-copy`) is the other side of this error: in the default
mode it reports each place where the compiler inserted a copy instead, with the same `copy xs`
fix written out.

### `cannot move out of … which is behind a shared reference` (E0507)

You tried to take ownership of something you only borrowed: returning a `borrowing` parameter,
or moving a field out of a borrowed value. Copy it.

```swift,fail
struct Person {
    var name: String
}

func nameOf(_ p: borrowing Person) -> String {
    p.name
}
```

```error
cannot move out of
copy
```

### `cannot borrow … as mutable because it is also borrowed as immutable` (E0502, E0499)

A value was changed while a borrow of it was still in use, or two `inout` borrows of the same
variable overlap. This is Swift's law of exclusivity, checked at compile time. Finish using the
borrow first, or copy what you need out of it.

```swift,fail
var xs = [1, 2, 3]
let view = borrow xs
xs.append(4)
print(view)
```

```error
cannot borrow `xs` as mutable because it is also borrowed as immutable
```

## Mutability errors

### `cannot assign to value: … is a let constant` / `cannot mutate` (E0384, E0596)

```swift,fail
let count = 5
count = 6
```

```error
cannot assign to value: `count` is a `let` constant
change `let` to `var` to make it mutable
var count = 5
```

The same error appears when a closure that changes its captures is stored in a `let`: such a
closure must be a `var` (see [Closures](closures.md)).

### `self is immutable` (E0594)

A method that changes a property must be `mutating`:

```swift,fail
struct Counter {
    var n: Int
    func bump() { n += 1 }
}
```

```error
cannot assign to `self.n`: `self` is immutable
mark the method `mutating`
```

## Type errors

### `mismatched types` (E0308)

Types are printed with their Swift names. Common cases come with a Swift-shaped fix:

```swift,fail
let a: Int? = 5
let b: Int = a
let u: UInt8 = 3
let v: Int32 = u
```

```error
expected `Int`, found `Int?`
force-unwrap it with `!`
let b: Int = a!
expected `Int32`, found `UInt8`
convert it with `Int32(…)`
let v: Int32 = Int32(u)
```

A call to a throwing function without `try` is also a type mismatch, because a throwing function
returns a `Result`:

```swift,fail
enum E: Error { case bad }
func load() throws(E) -> Int { 1 }
func use() -> Int {
    let x: Int = load()
    return x
}
```

```error
calls to a `throws` function must be marked with `try`
```

### `type … does not conform to protocol …` (E0277)

```swift,fail
protocol Shape { func area() -> Double }
struct Square { var side: Double }
func total(_ s: some Shape) -> Double { s.area() }
print(total(Square(side: 1.0)))
```

```error
type `Square` does not conform to protocol `Shape`
```

Declare the conformance (`struct Square: Shape`) and implement the requirements.

### `cannot print or interpolate a value of type T`

A method of a generic type that implements a protocol requirement (or `description`) can print a
value of the type's parameter only with a `CustomStringConvertible` constraint on it. Other methods
and generic functions need no constraint:

```swift,fail
protocol Shows { func show() }
struct Box<T>: Shows {
    var value: T
    func show() { print("\(value)") }
}
Box(value: 1).show()
```

```error
cannot print or interpolate a value of type `T`
```

## Pattern and `switch` errors

### `non-exhaustive patterns` (E0004)

A `switch` must handle every value. Add the missing cases, or `default`.

```swift,fail
enum Color { case red, green, blue }
func name(_ c: Color) -> String {
    switch c {
    case .red: return "red"
    case .green: return "green"
    }
}
```

```error
non-exhaustive patterns: `Color.blue` not covered
```

### `bare identifier in a pattern`

A plain name in a pattern is compared with the value of that name (`case target:`). When no
value of that name is in scope, write `let x` to bind, or `.x` for an enum case. See
[Patterns](patterns.md).

```swift,fail
switch 5 {
case target: print("hit")
default: print("miss")
}
```

```error
bare identifier `target` in a pattern
```

### `has no member`

```swift,fail
enum Color { case red, green }
let c: Color = .purple
```

```error
type `Color` has no member `purple`
```

## Syntax errors

Whitespace around operators matters, as in Swift:

```swift,fail
let a = 1
let b = a+ 2
```

```error
`+` is used as a binary operator but has whitespace on one side only
```

A construct RustySwift does not support is reported by name, with the alternative when there is one:

```swift,fail
class Animal {
    let name: String
    init(name: String) { self.name = name }
}

final class Dog: Animal {
    let tricks: Int
    init(tricks: Int) {
        self.tricks = tricks
    }
}
```

```error
'super.init' isn't called on all paths before returning from initializer
it is implicit only when the superclass has a designated `init()`
```

## Warnings

A program compiles without warnings where Swift compiles it without warnings. The code the
compiler generates (copies of pattern bindings, struct-like enum payload patterns) produces none.
Where Swift warns about an unused value, so does RustySwift, in Swift's words:

```text
warning: immutable value 'unused' was never used; consider replacing with '_' or removing it
warning: variable 'count' was never used; consider replacing with '_' or removing it
warning: variable 'written' was written to, but never read
```

A binding declared with `let` (or bound by a pattern) is an "immutable value". One declared with
`var` is a "variable".

This includes pattern bindings that nothing reads (`if let x`, `case let .pow(a, n)`, `for case`,
`guard let`), reported at the binding. A binding that only a `where` guard or a later condition
reads counts as used:

```swift
enum Op { case pow(Int, Int) }
func eval(_ op: Op) -> Int {
    switch op {
    case let .pow(a, n) where n == 0: return 1   // warning: immutable value 'a' was never used
    case let .pow(a, n): return a * n
    }
}
print(eval(.pow(2, 0)))
```

```output
1
```

## Seeing rustc's original message

Set `RUSTYSWIFT_RUST_DIAGNOSTICS=1` to turn the rewriting off and see exactly what rustc reported about
the lowered program. This is meant for debugging the compiler: the output mentions Rust types and
the names RustySwift generates (`ts_count`, `init__x_y`, `__dollar0`).

```console
$ RUSTYSWIFT_RUST_DIAGNOSTICS=1 rustyswift build file.swift
```

## When a message is still in Rust terms

The rewriting is done on rustc's text and covers the common errors; rarer messages can still show
Rust spellings. Some known ones:

| you may see | it means |
|---|---|
| `{closure@file.swift:1:9: 1:37}` | the closure literal written at that position |
| `help: if this is intentional, prefix it with an underscore` | an unused local; `_ = x` or a `_name` silences it |

If you find another message in Rust terms, please report it with the program that produced it.
