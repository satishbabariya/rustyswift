# Types

Every tswift type is a Rust type. This chapter lists the built-in types, what each one is
underneath, and the forms of type you can write.

## Built-in types

| tswift | Rust | notes |
|---|---|---|
| `Int`, `Int8`, `Int16`, `Int32`, `Int64` | `i64`, `i8`, `i16`, `i32`, `i64` | `Int` is always 64 bits |
| `UInt`, `UInt8`, `UInt16`, `UInt32`, `UInt64` | `u64`, `u8`, `u16`, `u32`, `u64` | |
| `Double`, `Float` | `f64`, `f32` | |
| `Bool` | `bool` | |
| `String` | `String` | grapheme-aware API from the runtime; see [Strings](strings.md) |
| `Character` | `char` today; `tswift_rt::Character` (a grapheme cluster) planned | see [Strings](strings.md) |
| `[T]`, `Array<T>` | `Vec<T>` | |
| `[K: V]`, `Dictionary<K, V>` | `HashMap<K, V>` | |
| `Set<T>` | `HashSet<T>` | |
| `T?`, `Optional<T>` | `Option<T>` | |
| `Result<T, E>` | `Result<T, E>` | |
| `(A, B)` | `(A, B)` | labeled tuples too: `(x: Int, y: Int)` |
| `Void`, `()` | `()` | |
| `Never` | `!` | the return type of `fatalError` |
| `(A) -> B` | `impl Fn(A) -> B` as a parameter, `Rc<dyn Fn(A) -> B>` elsewhere | see [Closures](closures.md) |
| `some P` | `impl P` | |
| `any P` | `Box<dyn P>` | see the note below |

The tswift spellings are also what the compiler's error messages use: an error about a
`Vec<i64>` says `[Int]`.

```swift
let a: Array<Int> = [1, 2]
let b: [String: Int] = ["x": 1]
let c: Int? = 5
let d: Int?? = 5
let e: (Int, String) = (1, "one")
let f: (x: Int, y: Int) = (x: 1, y: 2)
let g: Set<String> = ["a"]
let h: [[Int]] = [[1], [2, 3]]
print(a, b, c, d, e, f.x, g, h)

let u: UInt = 5
let i: Int32 = -5
let x: Float = 1.5
print(u, i, x)
```

```output
[1, 2] ["x": 1] Optional(5) Optional(Optional(5)) (1, "one") 1 ["a"] [[1], [2, 3]]
5 -5 1.5
```

## Value types only

Every type is a value type: structs, enums, tuples, arrays, dictionaries and strings. There are no
classes and no reference types yet (classes are designed in
[docs/design/classes.md](../../design/classes.md) but not implemented). A value has exactly one
owner; see [Values and ownership](ownership.md).

## Copyable types

A type is `Copyable` when a plain assignment copies it instead of moving it. That is Rust's
`Copy`. The `Copyable` types are:

- the numeric types, `Bool` and `Character`;
- tuples of `Copyable` types;
- enums without associated values (automatically);
- structs and enums that declare `: Copyable` and contain only `Copyable` values.

`String`, arrays, dictionaries, sets, optionals of non-`Copyable` types and closures are not
`Copyable`. Every type without a function-typed field can still be copied explicitly with
`copy x`.

## Nominal types

`struct`, `enum` and `protocol` declare new types; `typealias` names an existing one. See
[Declarations](declarations.md) and [Generics and protocols](generics-and-protocols.md).

```swift
typealias Score = Int
struct Pair<A, B> {
    var first: A
    var second: B
}

let p = Pair(first: 1 as Score, second: "one")
print(p.first, p.second)
```

```output
1 one
```

Type declarations must be at the top level of the file: a type nested inside another type or
inside a function is not supported yet.

```swift,fail
struct Outer {
    struct Inner { var v: Int }
    var inner: Inner
}
```

```error
nested type declarations are not supported yet
```

## Optional types

`T?` is `Option<T>`. `nil` is `None`. A value of type `T` is wrapped automatically where a `T?`
is expected (in an annotated `let`, an argument, a return value, a field or an assignment):

```swift
func find(_ x: Int, in xs: borrowing [Int]) -> Int? {
    for i in 0..<xs.count where xs[i] == x {
        return i
    }
    return nil
}

var best: Int? = nil
best = 5
print(best, find(3, in: [1, 3]), find(9, in: [1, 3]))
```

```output
Optional(5) Optional(1) nil
```

A generic type followed by `?` (`W<Int>?`, `[Int]` written as `Array<Int>?`) does not parse yet
([issue #67](https://github.com/satishbabariya/rustyswift/issues/67)); write `Optional<W<Int>>`
instead. `[Int]?` and `Int?` are fine.

```swift
struct W<T> { var v: T }
let w: Optional<W<Int>> = nil
let xs: [Int]? = [1]
print(w == nil, xs!)
```

```output
true [1]
```

## Function types

`(A, B) -> R` is the type of a function or closure. `() -> Void` takes nothing and returns
nothing. In a parameter position it is a generic `impl Fn`; anywhere else (a variable, a field, an
array element) it is a shared, reference-counted closure. See [Closures](closures.md).

```swift
let square: (Int) -> Int = { $0 * $0 }
let ops: [(Int) -> Int] = [{ $0 + 1 }, { $0 * 10 }]
print(square(4), ops[1](4))
```

```output
16 40
```

## `some P` and `any P`

`some P` is an opaque type: one concrete type that conforms to `P`, chosen by the function
(`impl P` in Rust). It works in parameters and return types.

`any P` is an existential, a box that can hold a value of any conforming type (`Box<dyn P>`).
The type can be written, but converting a concrete value to `any P` is not implemented yet, so in
practice you cannot create one ([issue #63](https://github.com/satishbabariya/rustyswift/issues/63)).
Use generics or `some P` instead. See [Generics and protocols](generics-and-protocols.md).

## `Self`

Inside a type or protocol, `Self` is the type itself.

## Types from Rust

A path in a type position can name any Rust type, for example `std.collections.BTreeMap<String, Int>`.
See [Rust interop](rust-interop.md).
