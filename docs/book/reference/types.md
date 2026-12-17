# Types

Every RustySwift type is a Rust type. This chapter lists the built-in types, what each one is
underneath, and the forms of type you can write.

## Built-in types

| RustySwift | Rust | notes |
|---|---|---|
| `Int`, `Int8`, `Int16`, `Int32`, `Int64` | `i64`, `i8`, `i16`, `i32`, `i64` | `Int` is always 64 bits |
| `UInt`, `UInt8`, `UInt16`, `UInt32`, `UInt64` | `usize`, `u8`, `u16`, `u32`, `u64` | `UInt` is word-sized, as in Swift, and is Rust std's length and index type |
| `Double`, `Float` | `f64`, `f32` | |
| `Bool` | `bool` | |
| `String` | `String` | grapheme-aware API from the runtime; see [Strings](strings.md) |
| `Character` | `rustyswift_rt::Character` | one extended grapheme cluster; see [Strings](strings.md) |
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

The RustySwift spellings are also what the compiler's error messages use: an error about a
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

Structs, enums, tuples, arrays, dictionaries and strings are value types. A value has exactly one
owner; see [Values and ownership](ownership.md). Classes are the only reference types; see
[Classes](classes.md).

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

## Nested types

A struct, class, enum or protocol can be declared inside another type or inside an extension
of it. Inside the outer type (its body, its extensions and its other nested types) the nested
type is named by its simple name; elsewhere it is `Outer.Inner`. A nested type can use the
generic parameters of the type around it.

```swift
struct Parser {
    enum Token: Equatable {
        case number(Int)
        case plus
    }

    static func tokens(_ source: String) -> [Token] {
        var out: [Token] = []
        for ch in source {
            if ch == "+" {
                out.append(.plus)
            } else if let d = Int(String(ch)) {
                out.append(.number(d))
            }
        }
        return out
    }
}

struct Stack<Element> {
    struct Frame {
        let value: Element
        let depth: Int
    }
    var frames: [Frame] = []

    mutating func push(_ value: Element) {
        frames.append(Frame(value: value, depth: frames.count))
    }
}

let tokens: [Parser.Token] = Parser.tokens("1+2")
print(tokens)
print(tokens[1] == .plus)

var s = Stack<String>()
s.push("a")
s.push("b")
let top: Stack<String>.Frame = s.frames[1]
print(top.value, top.depth)
```

```output
[main.Parser.Token.number(1), main.Parser.Token.plus, main.Parser.Token.number(2)]
true
b 1
```

A nested type whose name is an associated type of a protocol the outer type adopts binds it,
as in Swift: `struct Countdown: Sequence { struct Iterator: IteratorProtocol { … } }` needs no
`typealias Iterator`. A nested type with no access modifier is as visible as the type around
it, and a `private` nested type can be used only inside that type and its extensions:

```swift,fail
struct Vault {
    private struct Secret { var code: Int }
}

let s = Vault.Secret(code: 1)
```

```error
'Secret' is inaccessible due to 'private' protection level
```

A type can also be declared inside a function, or inside any other block. It is then visible
only in that block, as in Swift. A local type cannot be declared in a generic function or in a
member of a generic type, and a local protocol is an error.

```swift
func median(_ values: [Double]) -> Double? {
    struct Sorted {
        let items: [Double]
        init(_ xs: [Double]) { items = xs.sorted() }
        var middle: Double? {
            if items.isEmpty { return nil }
            let m = items.count / 2
            return items.count % 2 == 1 ? items[m] : (items[m - 1] + items[m]) / 2
        }
    }
    return Sorted(values).middle
}

print(median([5, 1, 4, 2]) ?? 0)
```

```output
3.0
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

A generic type can be made optional with `?` too (`W<Int>?`, `Array<Int>?`).

```swift
struct W<T> { var v: T }
let w: W<Int>? = nil
let xs: Array<Int>? = [1]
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
A concrete value converts to `any P` wherever that type is expected (an annotated `let`, an array
literal, an argument, a `return`). See [Generics and protocols](generics-and-protocols.md).

## `Self`

Inside a type or protocol, `Self` is the type itself.

## Types from Rust

A path in a type position can name any Rust type, for example `std.collections.BTreeMap<String, Int>`.
See [Rust interop](rust-interop.md).
