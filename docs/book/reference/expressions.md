# Expressions

Expressions have Swift's syntax and precedence. This chapter lists them, with notes where the
meaning comes from Rust.

## Literals

Integer, floating-point, string, character and Boolean literals, `nil`, and array and dictionary
literals. See [Lexical structure](lexical-structure.md) for their spelling.

An integer literal takes its type from its context: an annotation, a parameter, a field, the other
operand of an operator, or an array's element type. With no context it is an `Int`. In a
floating-point context, `2` means `2.0`.

```swift
let small: UInt8 = 200
let ratio: Double = 3
func half(_ x: Double) -> Double { x / 2 }
print(small + 50, ratio, half(3), [1, 2, 3])
```

```output
250 3.0 1.5 [1, 2, 3]
```

An empty array or dictionary literal needs a type from its context: `let xs: [Int] = []`,
`var d: [String: Int] = [:]`. An array literal whose expected type is a `Set` builds a set.

## Operators

Binary operators, from tightest to loosest binding, as in Swift:

| precedence | operators | associativity |
|---|---|---|
| shift | `<<` `>>` | none |
| multiplication | `*` `/` `%` `&` | left |
| addition | `+` `-` `|` `^` | left |
| range | `..<` `...` | none |
| casting | `as` | left |
| nil-coalescing | `??` | right |
| comparison | `==` `!=` `<` `<=` `>` `>=` | none |
| logical and | `&&` | left |
| logical or | `||` | left |
| ternary | `? :` | right |
| assignment | `=` `+=` `-=` `*=` `/=` `%=` `&=` `|=` `^=` `<<=` `>>=` | right |

```swift
print(2 + 3 * 4, (2 + 3) * 4, 10 - 2 - 3, 2 * 3 % 4)
print(1 << 4 + 1, 1 < 2 && 2 < 3 || false, !(1 == 1))
```

```output
14 20 5 2
17 true false
```

Notes:

- Arithmetic **traps on overflow** and on division by zero. See [Numerics](numerics.md).
- `+` on two strings concatenates without consuming either operand, as in Swift.
- `==` and `<` on your own types come from `Equatable`/`Comparable` (derived) or from your operator
  functions. See [Declarations](declarations.md#operator-functions).
- Comparing two `String`s or `Character`s uses canonical equivalence, as in Swift: `"caf\u{E9}" ==
  "cafe\u{301}"` is `true`. See [Strings](strings.md).
- An assignment is a statement, not an expression: it has no value.

## Unary operators

`-x`, `!b` and `~bits` are prefix operators. `x!` force-unwraps an optional and traps on `nil`.
`&x` passes `x` to an `inout` parameter.

## Ownership operators

Three contextual keywords at the start of an expression control ownership. See
[Values and ownership](ownership.md).

| expression | meaning | Rust |
|---|---|---|
| `copy x` | an independent copy of `x` | `x.clone()` |
| `consume x` | move `x`, ending its lifetime | `x` |
| `borrow x` | a shared borrow of `x` | `&x` |

## Optionals

```swift
let a: Int? = nil
let b: Int? = 4
print(a ?? 7, b!, a == nil, b.map { $0 * 2 })
```

```output
7 4 true Optional(8)
```

- `x ?? y` is `x` unwrapped, or `y` if `x` is `nil`. `y` is only evaluated when needed.
- `x!` traps on `nil`.
- `x == nil` and `x != nil` test for a value.
- A value is promoted to an optional automatically where one is expected.
- Optional chaining: `x?.member`, `x?.method()` and `x?[i]` give `nil` when `x` is `nil`, and the
  rest of the chain is skipped. The result is optional, and is not made doubly optional when the
  last member is already optional. A chain can also be assigned through (`x?.field = v`) or call a
  mutating method (`xs?.append(1)`); nothing happens when it reaches `nil`.

```swift
struct Address { var city: String; var zip: String? }
struct Person { var address: Address? }

var p = Person(address: Address(city: "Bern", zip: nil))
let q = Person(address: nil)
print(p.address?.city, q.address?.city ?? "unknown", p.address?.zip?.count)
p.address?.city = "Zurich"
print(p.address?.city.uppercased())
var xs: [Int]? = [1]
xs?.append(2)
print(xs?.count, xs?[1])
```

```output
Optional("Bern") unknown nil
Optional("ZURICH")
Optional(2) Optional(2)
```

A value read through a chain is a copy of the stored value, as in Swift.

## The conditional operator and `if`/`switch` expressions

`c ? x : y` chooses a value. `if` and `switch` can also be used as expressions when every branch is
a single expression:

```swift
let grade = 85
let pass = grade >= 50 ? "pass" : "fail"
let kind = if grade > 80 { "high" } else { "normal" }
let letter = switch grade {
case 90...: "A"
case 80..<90: "B"
default: "C"
}
print(pass, kind, letter)
```

```output
pass high B
```

## Ranges

`a..<b` is a half-open range and `a...b` a closed one (Rust's `a..b` and `a..=b`). One-sided ranges
(`a...`, `..<b`, `...b`) work in subscripts, in `switch` patterns, and as sequences:

```swift
let xs = [1, 2, 3, 4]
print(xs[1...], xs[..<2], xs[...1])
```

```output
[2, 3, 4] [1, 2] [1, 2]
```

```swift
let r = 1..<4
print(r.count, r.contains(3), r.map { $0 * 2 })
for i in 1...3 {
    print(i, terminator: ",")
}
print()
```

```output
3 true [2, 4, 6]
1,2,3,
```

`Range<T>` and `ClosedRange<T>` are types you can write (Rust's `Range<T>` and `RangeInclusive<T>`).
A range is a plain value: passing a named range to a function copies it. `contains` compares
with the bounds, so it works on a range of any `Comparable` type, also one that cannot be iterated:

```swift
struct Version: Comparable {
    let major: Int
    let minor: Int
    static func < (a: Version, b: Version) -> Bool { (a.major, a.minor) < (b.major, b.minor) }
}
func within(_ r: ClosedRange<Int>, _ x: Int) -> Bool { r.contains(x) }
let supported = Version(major: 1, minor: 2)...Version(major: 2, minor: 0)
let r = 1...3
print(supported.contains(Version(major: 1, minor: 5)), within(r, 2), within(r, 4))
```

```output
true true false
```

## Tuples

`(a, b)` builds a tuple. Elements are read by position (`t.0`) or, when the tuple's type has labels,
by label (`t.name`).

```swift
let t = (1, "one")
let named = (name: "Ada", age: 36)
print(t.0, t.1, named.name, named.age)
let (n, word) = t
print(n + 1, word)
```

```output
1 one Ada 36
2 one
```

Labels in a function's result type work too, and a labeled tuple prints its labels:

```swift
func minMax(_ xs: borrowing [Int]) -> (min: Int, max: Int) {
    (xs.min()!, xs.max()!)
}
let m = minMax([3, 1, 2])
print(m.min, m.max, m)
```

```output
1 3 (min: 1, max: 3)
```

## Member access, calls and subscripts

- `x.name` reads a stored property, or calls a computed property. `x.f(a: 1)` calls a method with
  its argument labels.
- `.case` and `.case(x)` are implicit member expressions: an enum case of the expected type.
- `Type(args)` calls an initializer: the memberwise one, a declared `init`, or a conversion
  (`Int(x)`, `String(x)`, `Double(x)`).
- `a[i]` subscripts an array, a dictionary, a string or a user type. An array index is an `Int`, and
  an index out of range traps.
- Inside a method, a bare property or method name means `self.name`, as in Swift.

## Closures

`{ (params) -> R in body }`, `{ x in … }`, and `{ $0 + $1 }`. A trailing closure follows the call's
parentheses. See [Closures](closures.md).

## `try`

`try f()` propagates an error, `try? f()` turns it into `nil`, `try! f()` traps on it. See
[Errors](errors.md).

## Casts

`x as T` is only for numeric conversions between literal-compatible types (`3 as Double`). Use
`Int(x)`, `Double(x)` and friends to convert values; they check the range. `is`, `as?` and `as!`
test a value's type at run time:

- From a class existential (`any P` for a class-constrained `P`, or `AnyObject`) to a class; see
  [Classes](classes.md#casts).
- From an `Any`, an `any P`, an `any A & B`, a generic `T`, a function or a value of a concrete
  type (or an optional one) to a type: a struct, enum or class, a standard type such as `Int`, an
  Array, a function type or a generic parameter. A value type comes out as a copy.
- From the same values to a protocol of the program, or a composition of protocols: `as? any P`,
  `is P`, `as! any A & B`; and with `is`, to `Equatable`, `Hashable`, `Comparable` and
  `CustomStringConvertible`. A struct or enum lists its own conformances, and the compiler lists
  the other conforming types for each protocol cast to. See
  [Differences from Swift](../differences-from-swift.md#dynamic-casts-ask-the-value-or-a-table-the-compiler-builds)
  for what neither sees.

```swift
protocol Event { var t: Int { get } }
struct Click: Event { let t: Int; let x: Int }
struct Key: Event { let t: Int; let code: String }
let events: [any Event] = [Click(t: 1, x: 5), Key(t: 2, code: "q")]
for e in events {
    switch e {
    case let c as Click: print("click at", c.x)
    case is Key: print("a key")
    default: break
    }
}
for case let k as Key in events { print(k.code) }
print(events.compactMap { $0 as? Click }.count)
```

```output
click at 5
a key
q
1
```

An `Any` holds a copy of any value:

```swift
protocol Shape { func area() -> Double }
struct Square: Shape { var side: Double; func area() -> Double { side * side } }
let items: [Any] = [1, "two", Square(side: 3)]
for item in items {
    switch item {
    case let i as Int: print("Int", i)
    case let s as any Shape: print("area", s.area())
    default: print("other", item)
    }
}
print(items.filter { $0 is String }.count)
```

```output
Int 1
other two
area 9.0
1
```

A protocol with associated types casts like any other (`as? any Container`), and a cast to a
constrained existential (`as? any Container<Int>`) also checks the associated types; see
[`any P` of a protocol with associated types](generics-and-protocols.md#any-p-of-a-protocol-with-associated-types).
When rustyswift has no `any P` for the protocol (it has a `where` clause that fixes its own
associated type, say), the cast is an error; test with `is` instead:

```swift,fail
protocol Container where Item == Int { associatedtype Item; var items: [Item] { get } }
struct Bag: Container { var items: [Int] }
let x: Any = Bag(items: [1])
if let c = x as? any Container { print(c) }
```

```error
dynamic cast from 'Any' to 'any Container' is not supported in rustyswift
```

## Key paths

A key path names a path from a value of a *root* type to one of its parts: `\Person.name`,
`\Person.address.city`. Its components are properties (stored or computed), tuple elements
(`\.0`, `\.x`), subscripts (`\.[0]`, `\.scores["math"]`), optional chaining (`\.address?.city`),
force unwraps (`\.address!.city`) and `.self`. The root can be left out when the context gives it
(`\.name`).

### Key paths as functions

A key path where a function is expected is that function (Swift's SE-0249): `\.name` is
`{ $0.name }`, and `\Person.age` is `{ (p: Person) in p.age }`.

```swift
struct Person {
    var name: String
    var age: Int
}

let people = [Person(name: "Ana", age: 31), Person(name: "Bo", age: 25)]
print(people.map(\.name), people.map(\Person.age).reduce(0, +))
print(people.contains(where: \.name.isEmpty))
```

```output
["Ana", "Bo"] 56
false
```

### Key paths as values

Anywhere else a key path is a value: a `KeyPath<Root, Value>`, which reads, or a
`WritableKeyPath<Root, Value>`, which also writes, or a `ReferenceWritableKeyPath<Root, Value>`,
which writes through a class reference and so needs no mutable root. `x[keyPath: kp]` reads
through it, and assigns, `+=`s or mutates through a writable one. Which kind a literal is follows
Swift: a `let` property, a get-only computed property or an optional chain makes it read-only, and
a `var` property of a class makes it reference-writable.

```swift
struct Address {
    var city: String
}

struct Person {
    var name: String
    var age: Int
    var address: Address?
}

var ana = Person(name: "Ana", age: 31, address: Address(city: "Oslo"))
let name = \Person.name
let city = \Person.address?.city
ana[keyPath: name] = "Anna"
ana[keyPath: \Person.age] += 1
print(ana[keyPath: name], ana.age, ana[keyPath: city] ?? "none")

class Counter {
    var count = 0
}

let counter = Counter()
let count: ReferenceWritableKeyPath<Counter, Int> = \.count
counter[keyPath: count] += 5
print(counter.count)
```

```output
Anna 32 Oslo
5
```

A key path is a value like any other: stored, kept in a collection (they are `Equatable` and
`Hashable`), passed to a function, and extended with `appending(path:)`. A function can take one
with a generic root:

```swift
struct Person {
    var name: String
    var age: Int
}

func sorted<T, V: Comparable>(_ xs: [T], by kp: KeyPath<T, V>) -> [T] {
    return xs.sorted { $0[keyPath: kp] < $1[keyPath: kp] }
}

struct Team {
    var lead: Person
}

let people = [Person(name: "Cy", age: 40), Person(name: "Ana", age: 31)]
print(sorted(people, by: \.age).map(\.name), sorted(people, by: \.name).map(\.age))

let columns: [KeyPath<Person, String>] = [\.name]
var team = Team(lead: people[0])
let leadName = (\Team.lead).appending(path: \.name)
team[keyPath: leadName] = "Dee"
print(columns.map { people[1][keyPath: $0] }, team.lead.name, leadName == \Team.lead.name, leadName)
```

```output
["Ana", "Cy"] [31, 40]
["Ana"] Dee true \Team.lead.name
```

Writing through a read-only key path is Swift's error:

```swift,fail
struct Person {
    var name: String
    let id: Int
}

var p = Person(name: "Ana", id: 1)
let id = \Person.id
p[keyPath: id] = 2
```

```error
cannot assign through subscript: 'id' is a read-only key path
```

Writing through a key path replaces the value (a change below it, such as
`p[keyPath: kp].append(x)`, reads the value, changes it and writes it back). `PartialKeyPath` and
`AnyKeyPath` are not supported, and a key path's `description` differs from Swift's for class
properties, computed properties and subscripts: see
[Differences from Swift](../differences-from-swift.md#key-paths).

## Not supported

`PartialKeyPath` and `AnyKeyPath`, `#selector`, and `await` outside an `async` context. (Custom operators are
supported: see [Lexical structure](lexical-structure.md#custom-operators).)
