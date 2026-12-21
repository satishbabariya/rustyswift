# Generics and protocols

A `protocol` is a Rust trait. A generic function or type is a Rust generic, compiled once for each
concrete type it is used with (monomorphization). There is no dynamic dispatch unless you ask for
it with `any P` (or `Any`, which a dynamic cast looks into; see
[Expressions](expressions.md#casts)).

## Protocols

A protocol lists requirements: methods, computed properties (`{ get }`), static methods,
initializers and associated types. A type conforms by declaring the protocol after a colon and
implementing the requirements, in the type itself or in an extension.

```swift
protocol Shape {
    var name: String { get }
    func area() -> Double
}

struct Square: Shape {
    var side: Double
    var name: String { "square" }
    func area() -> Double { side * side }
}

struct Circle {
    var radius: Double
}

extension Circle: Shape {
    var name: String { "circle" }
    func area() -> Double { 3.0 * radius * radius }
}

print(Square(side: 2.0).area(), Circle(radius: 1.0).name)
```

```output
4.0 circle
```

A property requirement can be satisfied by a stored property or by a computed one:

```swift
protocol Identified { var id: Int { get } }
struct User: Identified { let id: Int }

func show<T: Identified>(_ x: T) -> String { "#\(x.id)" }
print(show(User(id: 7)))
```

```output
#7
```

### Protocol extensions and default implementations

An extension of a protocol adds methods to every conforming type. A method that is also a
requirement becomes its default implementation, which a conforming type can replace.

```swift
protocol Describable {
    func describe() -> String
}

extension Describable {
    func describe() -> String { "something" }
    func shout() -> String { describe().uppercased() + "!" }
}

struct Dog: Describable {
    func describe() -> String { "a dog" }
}
struct Rock: Describable {}

print(Dog().shout(), Rock().shout())
```

```output
A DOG! SOMETHING!
```

A method that is *not* a requirement (`shout` above) is dispatched statically, as in Swift: if a
conforming type declares its own `shout`, calling it on that type runs the type's version, but
calling it through `any Describable` or a generic `T: Describable` runs the extension's.

### Protocol inheritance

A protocol can refine another (`protocol Greeter: Named`). Conforming to `Greeter` conforms to
`Named` too, and a protocol extension can use the parent's requirements directly:

```swift
protocol Named {
    var name: String { get }
}
protocol Greeter: Named {
    func greet() -> String
}
extension Greeter {
    func greet() -> String { "Hello, \(name)" }
}

struct Robot: Greeter {
    var name: String { "R2" }
}
print(Robot().greet())
```

```output
Hello, R2
```

When an extension of the refined protocol declares a member the parent protocol (or its
extension) also has, a type conforming to the refined protocol gets the refined protocol's
version, as in Swift:

```swift
protocol Animal {
    var name: String { get }
}
extension Animal {
    func intro() -> String { "animal \(name)" }
}
protocol Pet: Animal {}
extension Pet {
    func intro() -> String { "pet \(name)" }
}
struct Dog: Pet { let name: String }
struct Cow: Animal { let name: String }
print(Dog(name: "rex").intro(), Cow(name: "bess").intro())
```

```output
pet rex animal bess
```

As in Swift, the choice is static: it follows the type the code sees, not the value. A `Dog`
used as a `T: Animal` or an `any Animal` gets `Animal`'s `intro`. A member that is a
*requirement* of the parent (declared in `protocol Animal { … }`) is different: the most
specific default becomes the type's implementation, and every call uses it. When RustySwift
cannot tell the static type of a receiver, it reports `ambiguous use of 'intro'`; adding a
type annotation fixes that.

### Static requirements and `Self`

```swift
protocol Zero {
    static func zero() -> Self
}

extension Int: Zero {
    static func zero() -> Int { 0 }
}

func total<T: Zero>(_ xs: [T], _ add: (T, T) -> T) -> T {
    var acc = T.zero()
    for x in xs { acc = add(acc, x) }
    return acc
}
print(total([1, 2, 3], { $0 + $1 }))
```

```output
6
```

### Initializer requirements and metatypes

An initializer requirement may be failable (`init?`), `throws` or `async`, as in Swift. Static
and initializer requirements are called on the type (`T.make()`, `T(text: s)`) or on a metatype
value (`t.make()`, `t.init(text: s)` with `t: T.Type`). A protocol with such requirements has
`any P` values like any other protocol, and `any P.Type` holds the metatype of any conforming
type: its static and initializer requirements are called on it, and a `Self` result is an
`any P`. `type(of: x)` of an `any P` is its dynamic type's metatype.

```swift
struct BadInput: Error {}
protocol Unit {
    init?(text: String) throws
    static var symbol: String { get }
    var amount: Int { get }
}
struct Meters: Unit {
    let amount: Int
    init?(text: String) throws {
        guard text.hasSuffix("m") else { throw BadInput() }
        guard let n = Int(text.dropLast()) else { return nil }
        amount = n
    }
    static var symbol: String { "m" }
}
struct Grams: Unit {
    let amount: Int
    init?(text: String) throws {
        guard text.hasSuffix("g") else { throw BadInput() }
        guard let n = Int(text.dropLast()) else { return nil }
        amount = n
    }
    static var symbol: String { "g" }
}
func parse<T: Unit>(_ t: T.Type, _ s: String) -> String {
    do {
        guard let v = try t.init(text: s) else { return "nil" }
        return "\(v.amount)"
    } catch {
        return "bad"
    }
}
print(parse(Meters.self, "12m"), parse(Meters.self, "xm"), parse(Grams.self, "12m"))

let units: [any Unit.Type] = [Meters.self, Grams.self]
for u in units {
    if let v = try? u.init(text: "5\(u.symbol)") {
        print(u, v.amount, type(of: v).symbol)
    }
}
```

```output
12 nil bad
Meters 5 m
Grams 5 g
```

A static or initializer requirement is a member of the type: calling one on a value
(`x.symbol`, `x.init(text: s)`) is an error, as in Swift.

A struct's memberwise initializer meets an initializer requirement with the same labels (every
stored property except a `let` with a value, in order), even a throwing, failable or `async`
one. An `async` static or initializer requirement is awaited on `any P.Type` too. A class of a
hierarchy (`required init`) is an `any P.Type` as well: its initializers make an object of the
dynamic class.

```swift
protocol Shape {
    init(width: Int, height: Int)
    var area: Int { get }
}
struct Rect: Shape {
    var width: Int
    var height: Int
    var area: Int { width * height }
}
class Frame: Shape {
    let w: Int
    let h: Int
    required init(width: Int, height: Int) { w = width; h = height }
    var area: Int { w * h }
}
class Border: Frame {
    override var area: Int { 2 * (w + h) }
}
let kinds: [any Shape.Type] = [Rect.self, Frame.self, Border.self]
for k in kinds {
    let s = k.init(width: 2, height: 3)
    print(k, s.area, type(of: s))
}
```

```output
Rect 6 Rect
Frame 6 Frame
Border 10 Border
```

A class of a hierarchy meets a static requirement with a `static` or `class` member, or a
`static let`, its own or a superclass's. The requirement is called on the class it is called on
(`T.label(2)` with `T` = `Bird`), and an overridden `class var` dispatches on the metatype,
through `any P.Type` too. An `async` initializer requirement works as well, throwing or not. A
static requirement whose type mentions `Self` (`static func make() -> Self`) and one met by a
generic class of a hierarchy are errors for now.

```swift
protocol Kind {
    static var kind: String { get }
    static func label(_ n: Int) -> String
}
class Animal: Kind {
    class var kind: String { "animal" }
    static let legs = 4
    static func label(_ n: Int) -> String { "\(n) \(kind)s on \(legs) legs" }
}
class Bird: Animal {
    override class var kind: String { "bird" }
}
func describe<T: Kind>(_ t: T.Type) -> String { T.label(2) }
let kinds: [any Kind.Type] = [Animal.self, Bird.self]
for k in kinds {
    print(k, k.kind, k.label(1))
}
print(describe(Bird.self))
```

```output
Animal animal 1 animals on 4 legs
Bird bird 1 birds on 4 legs
2 birds on 4 legs
```

### Standard protocols

These Swift protocols map to Rust traits, and declaring them derives the implementation:

| protocol | Rust | what you get |
|---|---|---|
| `Equatable` | `PartialEq` (derived) | `==`, `!=` |
| `Hashable` | `PartialEq + Eq + Hash` (derived) | use as a `Set` element or a dictionary key |
| `Comparable` | `PartialOrd` | `<`, `>`, `<=`, `>=`, `max`, `sorted()`; you write `static func <` |
| `Copyable` | `Clone + Copy` (derived) | implicit copies |
| `CustomStringConvertible` | `Display`, from your `description` | `print` and `"\(x)"` use it |
| `Error` | `Debug + Display + std::error::Error` | can be thrown |
| `CaseIterable` (enums) | — | `allCases` |
| `AdditiveArithmetic`, `Numeric`, `SignedNumeric` | the runtime's traits of the same names | `+`, `-`, `*`, negation, integer literals and `zero` in generic code |
| `BinaryInteger`, `FixedWidthInteger`, `SignedInteger`, `UnsignedInteger` | the standard library's traits (declared in RustySwift, `stdlib/Numeric.swift`) | also `/`, `%`, comparison, `T.max`, `T.min`, `T.bitWidth`, `T.isSigned`, `magnitude`, `isMultiple(of:)`, the bit counts, `T(x)` and `Int(x)` from any integer, `numericCast` |
| `FloatingPoint`, `BinaryFloatingPoint` | the standard library's traits (`stdlib/Numeric.swift`) | also `/`, float literals, `squareRoot()`, `round(_:)`, `T(x)`, the constants (`T.pi`, `T.infinity`, `T.ulpOfOne`, …), `magnitude`, `sign` |
| `Strideable` | the standard library's trait (`stdlib/Numeric.swift`) | `advanced(by:)`, `distance(to:)` and `T.Stride`; the integers (`Stride` is `Int`) and the floating-point types (`Stride` is `Self`) conform, and so can your own types; `stride(from:to:by:)` works over any of them |

Generic numeric code uses the numeric protocols as in Swift; the integer types, `Double` and
`Float` conform:

```swift
func mean<T: FloatingPoint>(_ xs: [T]) -> T {
    var s: T = 0
    for x in xs { s += x }
    return s / T(xs.count)
}
extension Array where Element: Numeric {
    func sum() -> Element { reduce(0, +) }
}
print(mean([1.0, 2.0, 4.5]), [1, 2, 3].sum(), [0.5, 0.25].sum())
```

```output
2.5 6 0.75
```

The numeric protocols can also be extended. The members reach every type that conforms, and
inside them `Self` is that type: a literal is a `Self`, and `Self.zero`, `Self.max` or `Self.pi`
are the type's. A generic parameter's `T.zero`, `T.max` and `x.isMultiple(of: 2)` work the same
way:

```swift
extension BinaryInteger {
    var isOdd: Bool { !isMultiple(of: 2) }
    var digitSum: Self {
        var n = self < 0 ? 0 - self : self
        var s: Self = 0
        while n > 0 { s += n % 10; n /= 10 }
        return s
    }
}
extension FixedWidthInteger {
    var isMax: Bool { self == Self.max }
}
extension FloatingPoint {
    func halfway(to other: Self) -> Self { (self + other) / 2 }
}
func countZeros<T: AdditiveArithmetic>(_ xs: [T]) -> Int { xs.filter { $0 == T.zero }.count }
print(7.isOdd, UInt8(4).isOdd, 1234.digitSum, Int8.max.isMax, 1.0.halfway(to: 2.0), countZeros([0, 1, 0]))
```

```output
true false 10 true 1.5 2
```

`Strideable` works the same way, and an extension of it can name `Stride`:

```swift
extension Strideable {
    func hop(_ n: Stride) -> Self { advanced(by: n).advanced(by: n) }
}
func walk<T: Strideable>(_ a: T, by n: T.Stride, _ times: Int) -> [T] {
    var out: [T] = []
    var x = a
    for _ in 0..<times { out.append(x); x = x.advanced(by: n) }
    return out
}
print(walk(1, by: 3, 4), walk(0.5, by: 0.25, 3), 5.hop(3), UInt8(9).distance(to: 2))
```

```output
[1, 4, 7, 10] [0.5, 0.75, 1.0] 11 -7
```

Your own type conforms with `distance(to:)` and `advanced(by:)`. `Stride` is what they take and
return (here `Int`), or a `typealias Stride`. As in Swift, a `Strideable` type compares by
`distance(to:)`: `==` and `<` come from it, unless the type declares its own. `stride` and
generic code over `T: Strideable` take it like a number:

```swift
struct Day: Strideable {
    var n: Int
    func distance(to other: Day) -> Int { other.n - n }
    func advanced(by k: Int) -> Day { Day(n: n + k) }
}
func span<T: Strideable>(_ a: T, _ b: T) -> T.Stride { a.distance(to: b) }
let monday = Day(n: 1)
print(monday.advanced(by: 6).n, span(monday, Day(n: 5)), monday < Day(n: 2), monday == Day(n: 1))
print(stride(from: monday, to: Day(n: 15), by: 7).map { $0.n })
```

```output
7 4 true true
[1, 8]
```

A protocol of your own can refine one of them, and the standard types can conform to it:

```swift
protocol Real: FloatingPoint {}
extension Double: Real {}
extension Float: Real {}
func midpoint<T: Real>(_ a: T, _ b: T) -> T { (a + b) / 2 }
print(midpoint(1.0, 4.0), midpoint(Float(1), 2))
```

```output
2.5 1.5
```

A synthesized `Hashable` also covers stored properties that Rust's derive cannot hash:
`Double`/`Float` ones hash by their bits, and `Set`/`Dictionary` ones independently of their
order, as Swift's do.

`Identifiable` is the standard library's protocol (`associatedtype ID: Hashable`, `var id: ID`):
a struct, enum or class conforms through its `id`, and generic code can use it
(`func index<T: Identifiable>(_ xs: [T]) -> [T.ID: T]`), across libraries too. In a class
hierarchy it is accepted but has no effect yet. `Codable` is synthesized with
serde's derives when the package depends on serde, and has no effect otherwise (see
[Rust interop](rust-interop.md#codable)), and `Sendable` is described in [Concurrency](concurrency.md#sendable) (a program
may also declare its own protocol with one of those names).

`Sequence` can be used as a constraint (`func f<S: Sequence>(_ s: S) where S.Element: Shape`). It
maps to the runtime's `Sequence` trait, which every Rust `IntoIterator` (Arrays, Sets, ranges)
satisfies, with its `Item` as `Element`; so do [your own sequences](#your-own-sequences). See also
[extensions of `Sequence` and `Collection`](#extensions-of-built-in-types).

`some Sequence<Int>` is the same as a type parameter `S: Sequence` with `where S.Element == Int`.
Such a parameter also accepts `borrow xs`: the function reads `xs` in place and copies one
element at a time, so `xs` is neither moved nor copied whole, and `S.Element` is still `Int`:

```swift
func total(_ xs: some Sequence<Int>) -> Int { xs.reduce(0, +) }
func joined<S: Sequence>(_ words: S) -> String where S.Element == String {
    var out = ""
    for w in words { out += w + "." }
    return out
}
let words = ["pear", "fig"]
let primes: Set = [2, 3, 5]
print(total(borrow primes), total(1...4), joined(borrow words), words.count)
```

```output
10 10 pear.fig. 2
```

`for w in words` over such a parameter gives each element as a value, so it copies the elements
of a `borrow xs` argument as it reads them. `for w in borrow words` reads each one in place
instead: `w` is a borrow of the element, as in any `for … in borrow` loop, and it is copied only
where the body keeps it (appends it, stores it, returns it). A function that only looks at most
elements, such as a search or a set operation, then copies none of the ones it skips. The same
holds for `for e in borrow self` in an `extension Set` or `extension Array`, whose elements are of
the generic type `Element`:

```swift
func keepLong<S: Sequence>(_ words: S, _ seen: Set<String>) -> [String] where S.Element == String {
    var out: [String] = []
    for w in borrow words where w.count > 2 {
        if seen.contains(w) { continue }  // read in place
        out.append(w)                     // copied: the array keeps it
    }
    return out
}
let pool = ["ox", "pear", "fig", "banana"]
print(keepLong(borrow pool, ["fig"]), pool.count)
```

```output
["pear", "banana"] 4
```

### Your own sequences

A type that declares `IteratorProtocol` with a `mutating func next() -> Element?` is an iterator,
and one that declares `Sequence` with a `func makeIterator()` returning an iterator is a sequence.
A type can be its own iterator by declaring both. A sequence works with `for … in` (`for x in
borrow s` keeps it), has the Sequence algorithms (`map`, `filter`, `reduce`, `contains`,
`first(where:)`, `enumerated()`, `sorted()`, `min()`, `prefix(_:)`, `lazy`, `joined(separator:)`,
…), works with `Array(_:)`, `Set(_:)` and `zip`, passes where an `S: Sequence` is required, and
has the members of your `extension Sequence`:

```swift
struct Countdown: Sequence {
    let start: Int
    struct Iterator: IteratorProtocol {
        var n: Int
        mutating func next() -> Int? {
            guard n > 0 else { return nil }
            defer { n -= 1 }
            return n
        }
    }
    func makeIterator() -> Iterator { Iterator(n: start) }
}

struct Fibonacci: Sequence, IteratorProtocol {
    var a = 0, b = 1
    mutating func next() -> Int? {
        defer { (a, b) = (b, a + b) }
        return a
    }
}

extension Sequence where Element == Int {
    func total() -> Int { reduce(0, +) }
}

let c = Countdown(start: 3)
print(c.map { $0 * 10 }, c.contains(2), c.total(), Array(zip(c, ["a", "b", "c"])).count)
print(Array(Fibonacci().prefix(8)))
for x in c { print(x) }
```

```output
[30, 20, 10] true 6 3
[0, 1, 1, 2, 3, 5, 8, 13]
3
2
1
```

`AnyIterator` hides an iterator's type: `AnyIterator(base)` wraps one, and `AnyIterator { … }`
calls its closure for each element until it returns `nil`. Copies share the iteration, as in
Swift. `AnySequence(base)` and `AnySequence { makeIterator }` do the same for sequences.
`IndexingIterator<[T]>` is the type of an Array's `makeIterator()`, so a sequence can return one.

```swift
struct Evens: Sequence {
    let limit: Int
    func makeIterator() -> AnyIterator<Int> {
        var i = 0
        let limit = self.limit
        return AnyIterator {
            i += 2
            return i <= limit ? i : nil
        }
    }
}
print(Array(Evens(limit: 8)), AnySequence([3, 1, 2]).sorted())
```

```output
[2, 4, 6, 8] [1, 2, 3]
```

A class can be a sequence or an iterator too, and can be its own iterator. Its objects can be
passed and stored wherever a sequence (an iterator) is expected, including a field of a generic
type such as `struct Wrapper<S: Sequence> { let base: S }`. Iterating an object that is its own
iterator advances the object itself, as in Swift:

```swift
final class Ticker: Sequence, IteratorProtocol {
    var n = 0
    func next() -> Int? {
        n += 1
        return n <= 4 ? n : nil
    }
}

func count<S: Sequence>(_ s: S) -> Int {
    var c = 0
    for _ in s { c += 1 }
    return c
}

let t = Ticker()
print(t.next()!, count(copy t), t.next() == nil)
print(Array(Ticker().lazy.map { $0 * 10 }))
```

```output
1 3 true
[10, 20, 30, 40]
```

### The collection protocols

`Collection`, `BidirectionalCollection`, `RandomAccessCollection`, `MutableCollection` and
`RangeReplaceableCollection` map to runtime traits of the same names, with `Element` and `Index`
associated types. Arrays, array slices, Strings (of `Character`s), Sets, Dictionaries and integer
ranges conform. Generic code walks a collection by index, as in Swift:

```swift
func middle<C: Collection>(_ c: C) -> C.Element? {
    guard !c.isEmpty else { return nil }
    return c[c.index(c.startIndex, offsetBy: c.count / 2)]
}

func lastTwo<C: BidirectionalCollection>(_ c: C) -> [C.Element] {
    var out: [C.Element] = []
    var i = c.endIndex
    while i != c.startIndex && out.count < 2 {
        i = c.index(before: i)
        out.append(c[i])
    }
    return out
}
print(middle([1, 2, 3])!, middle("hello")!, middle(0..<10)!, lastTwo("swift"))
```

```output
2 l 5 ["t", "f"]
```

Your own type conforms by providing `startIndex`, `endIndex`, `index(after:)` and a subscript
taking an index; it then has the protocol's members (`count`, `first`, `map`, `contains`,
`sorted()`, `firstIndex(of:)`, …), works with `for … in` and `Array(_:)`, and passes where a
`Collection` is required. `index(before:)` makes it a `BidirectionalCollection` (with `last`), and
a settable subscript a `MutableCollection` (with `swapAt`). `init()` and
`mutating func replaceSubrange(_:with:)` make it a `RangeReplaceableCollection`, with `append`,
`append(contentsOf:)`, `insert(_:at:)`, `remove(at:)`, `removeFirst()`, `removeAll(where:)` and,
when it is also bidirectional, `removeLast()` and `popLast()`. In generic code, `C()` with
`C: RangeReplaceableCollection` is an empty collection.

```swift
struct Countdown: Collection {
    let n: Int
    var startIndex: Int { 0 }
    var endIndex: Int { n }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { n - i }
}

func total<C: Collection>(_ c: borrowing C) -> Int where C.Element == Int {
    var t = 0
    for x in c { t += x }
    return t
}

let c = Countdown(n: 3)
print(c.count, c.first!, c.map { $0 * 10 }, total(c))
for x in c { print(x) }
```

```output
3 3 [30, 20, 10] 6
3
2
1
```

## Generic functions

Type parameters go in angle brackets, with constraints after a colon or in a `where` clause.

```swift
func largest<T: Comparable>(_ a: T, _ b: T) -> T {
    a > b ? a : b
}

func indexOfMax<T>(_ xs: borrowing [T]) -> Int? where T: Comparable {
    if xs.isEmpty { return nil }
    var best = 0
    for i in 1..<xs.count where xs[i] > xs[best] {
        best = i
    }
    return best
}

print(largest(3, 9), largest("apple", "pear"), indexOfMax([3, 9, 2])!)
```

```output
9 pear 1
```

Every type parameter is implicitly `Clone` (it can be `copy`'d), mirroring Swift's implicit
`Copyable`. This lets generic code copy values out of a collection.

A same-type constraint on an associated type works (`where S.Element == Int`,
`where C.Item == String`), also between two associated types or written the other way round
(`where A.Element == B.Element`, `where T == S.Element`), and on a numeric protocol's
associated type (`where T.Stride == Int` with `T: Strideable`). On a function's own type parameter,
`where T == U` and `where T == Int` make the two the same type, so one is enough: the function
is compiled as if it had only `T`, and `U` means `T`. Extensions can be constrained the same
way (see [Generic types](#generic-types)), and so can a single member (see
[A member's own `where` clause](#a-members-own-where-clause)).

```swift
func sum<S: Sequence>(_ s: S) -> Int where S.Element == Int {
    var total = 0
    for x in s {
        total += x
    }
    return total
}

print(sum([1, 2, 3]))
```

```output
6
```

```swift
protocol Container {
    associatedtype Item
    var count: Int { get }
    func item(at i: Int) -> Item
}

struct Stack<Element>: Container {
    var items: [Element]
    var count: Int { return items.count }
    func item(at i: Int) -> Element { return items[i] }
}

func allItemsMatch<C1: Container, C2: Container>(_ a: C1, _ b: C2) -> Bool
    where C1.Item == C2.Item, C1.Item: Equatable {
    if a.count != b.count { return false }
    for i in 0..<a.count where a.item(at: i) != b.item(at: i) {
        return false
    }
    return true
}

func larger<T: Comparable, U>(_ a: T, _ b: U) -> T where T == U {
    return a < b ? b : a
}

print(allItemsMatch(Stack(items: [1, 2]), Stack(items: [1, 2])))
print(larger(3, 7))
```

```output
true
7
```

## Generic types

```swift
struct Stack<Element> {
    var items: [Element] = []

    mutating func push(_ item: Element) {
        items.append(item)
    }

    mutating func pop() -> Element? {
        items.popLast()
    }

    var isEmpty: Bool { items.isEmpty }
}

extension Stack where Element: Equatable {
    func contains(_ x: borrowing Element) -> Bool {
        items.contains(where: { $0 == x })
    }
}

var s = Stack<Int>()
s.push(1)
s.push(2)
print(s.contains(2), s.pop()!, s.pop()!, s.isEmpty)
```

```output
true 2 1 true
```

An `extension … where` adds members only when the constraint holds (a separate Rust `impl` block
with the bound). This works for generic structs, enums and classes. On a protocol extension the
`where` predicates become bounds on each default method, so the method exists only for conforming
types that satisfy them. A conditional conformance to `Equatable` or `Hashable` with an empty body,
`extension Pair: Equatable where A: Equatable, B: Equatable {}`, becomes a derive, which Rust
already makes conditional on the type parameters. A conditional conformance to
`CustomStringConvertible` (`extension Stack: CustomStringConvertible where Element:
CustomStringConvertible { var description: String { … } }`) prints through `description` when
the condition holds. Outside it, Swift prints the value's fields with a mirror; RustySwift prints
Rust's debug form of them (`Stack { items: [Token { id: 1 }] }`). Other conditional conformances
are not supported yet.

A generic type's `description` can print its own type parameters without constraining them
(`struct Box<T>: CustomStringConvertible { var description: String { "Box(\(value))" } }`). The
type is then printable for the type arguments that are printable, which in practice means all of
them.

A same-type constraint fixes a type parameter: `extension Box where T == String` (or
`extension Box<String>`) adds members to `Box<String>` only, and inside the extension `T` is
`String`. Two parameters can be made equal (`extension Pair where First == Second`). A
protocol extension can fix an associated type (`extension Container where Item == Int`). A
conformance declared on such an extension (`extension Box: Summable where T == [Int]`) is
implemented for that type only.

```swift
struct Box<T> {
    var value: T
}

extension Box where T == String {
    func shout() -> String { value.uppercased() + "!" }
}

extension Box<Int> {
    func twice() -> Int { value * 2 }
}

struct Pair<First, Second> {
    var first: First
    var second: Second
}

extension Pair where First == Second {
    func both() -> [First] { [copy first, copy second] }
}

print(Box(value: "hi").shout(), Box(value: 21).twice(), Pair(first: 1, second: 2).both())
```

```output
HI! 42 [1, 2]
```

### A member's own `where` clause

A method, initializer, subscript or static method of a generic type (or of an extension,
including a protocol extension) can have its own `where` clause on the type's parameters, as in
Swift: `func same() -> Bool where First == Second, First: Equatable` inside `Pair`. The member
exists only for the instantiations that meet it, exactly as if it were written in
`extension Pair where First == Second, First: Equatable`, and inside it the requirements hold
(`first == second` compares two `First`s). Requirements on the member's own type parameters stay
with it (`func f<S: Sequence>(_ s: S) where S.Element == First, First: Equatable`). A computed
property cannot have a `where` clause in Swift; put it in a constrained extension.

```swift
struct Pair<First, Second> {
    var first: First
    var second: Second

    init(first: First, second: Second) {
        self.first = first
        self.second = second
    }

    init(both: First) where First == Second {
        first = both
        second = both
    }

    func same() -> Bool where First == Second, First: Equatable { first == second }

    subscript(i: Int) -> First where First == Second {
        i == 0 ? first : second
    }

    func label() -> String where First: CustomStringConvertible { "first: \(first.description)" }
}

extension Array {
    func total() -> Int where Element == Int {
        var s = 0
        for x in self { s += x }
        return s
    }
}

func check<T: Equatable>(_ p: Pair<T, T>) -> Bool { p.same() }

let p = Pair(both: 7)
print(p.same(), p[1], Pair(first: 1, second: "one").label(), [1, 2, 3].total(), check(Pair(first: "a", second: "b")))
```

```output
true 7 first: 1 6 false
```

A call that does not meet the requirements is an error in Swift's words:

```swift,fail
struct Pair<First, Second> {
    var first: First
    var second: Second
    func same() -> Bool where First == Second, First: Equatable { first == second }
}

print(Pair(first: 1, second: "one").same())
```

```error
instance method `same()` requires the types `Int` and `String` be equivalent
```

(Initializers, subscripts and static methods, and conformance requirements, "instance method
`hashed()` requires that `Opaque` conform to `Hashable`", read the same way.) The same holds inside the type: an unconstrained method of `Pair` cannot call
`same()`, but another member with the requirement can. A protocol requirement cannot be met by
such a member, as in Swift: `struct Box<T>: Measured { func size() -> Int where T: Equatable }`
is "type `Box<T>` does not conform to protocol `Measured`" (unless the protocol's extension
gives `size()` a default). An initializer with a same-type `where` clause is not supported on a
class yet, nor is a same-type `where` clause on a member of a class with a superclass or
subclasses (see [Classes](classes.md)).

## Associated types

```swift
protocol Container<Item> {
    associatedtype Item
    func items() -> [Self.Item]
}

struct Bag: Container {
    typealias Item = Int
    var xs: [Int]
    func items() -> [Int] { copy xs }
}

func total(_ c: some Container<Int>) -> Int {
    var sum = 0
    for x in c.items() { sum += x }
    return sum
}

print(total(Bag(xs: [1, 2, 3])))
```

```output
6
```

`protocol Container<Item>` declares `Item` as a primary associated type, so `some Container<Int>`
constrains it. Inside the protocol (and its extensions), write the associated type as `Item` or
`Self.Item`. The conforming type can name it with a `typealias`, or leave it out: RustySwift then
infers it from the witnesses, matching the requirement's parameter, return and property types
against the conforming type's members.

```swift
protocol Queue {
    associatedtype Element
    mutating func push(_ x: Element)
    mutating func pop() -> Element?
}

struct IntQueue: Queue {
    var items: [Int] = []
    mutating func push(_ x: Int) { items.append(x) }
    mutating func pop() -> Int? { items.isEmpty ? nil : items.removeFirst() }
}

var q = IntQueue()
q.push(1)
q.push(2)
print(q.pop() ?? -1)
```

```output
1
```

An associated type is implicitly `Copyable` (a `Clone` bound in Rust), like a generic parameter.

A property requirement can be settable (`{ get set }`). A stored `var` or a computed property
with a setter meets it, in a struct or a class, and code that only knows the protocol (a
generic, `Self` in an extension, `any P`) can assign or change it in place:

```swift
protocol Named {
    var name: String { get set }
}
extension Named {
    mutating func shout() { name = name.uppercased() }
}
struct Dog: Named { var name: String }
final class Cat: Named { var name = "tom" }

func rename<T: Named>(_ x: inout T, _ n: String) {
    x.name = n
    x.name += "!"
}
var d = Dog(name: "rex")
d.shout()
print(d.name)
var c = Cat()
rename(&c, "kit")
print(c.name)
```

```output
REX
kit!
```

A protocol can require a subscript, read-only (`{ get }`) or settable (`{ get set }`). A
conforming type's own subscript is the witness, and it can also fix an associated type:

```swift
protocol Indexed {
    associatedtype Element
    var count: Int { get }
    subscript(i: Int) -> Element { get set }
}

struct Bag: Indexed {
    var items: [String]
    var count: Int { items.count }
    subscript(i: Int) -> String {
        get { items[i] }
        set { items[i] = newValue }
    }
}

func swapEnds<C: Indexed>(_ c: inout C) {
    let first = c[0]
    c[0] = c[c.count - 1]
    c[c.count - 1] = first
}

var b = Bag(items: ["a", "b", "c"])
swapEnds(&b)
print(b.items)
```

```output
["c", "b", "a"]
```

## `some P`: opaque types

`some P` in a parameter means "any one type that conforms to `P`" (it is a generic parameter in
disguise). In a return type, it means the function returns one specific conforming type without
naming it (Rust's `impl P`).

```swift
protocol Shape {
    func area() -> Double
}
struct Square: Shape {
    var side: Double
    func area() -> Double { side * side }
}

func unitSquare() -> some Shape { Square(side: 1.0) }
func doubled(_ s: some Shape) -> Double { s.area() * 2.0 }

print(doubled(unitSquare()))
```

```output
2.0
```

Like a generic parameter, an opaque type is implicitly `Copyable` (`Clone`), so a `some P` value
can be stored in a generic type or passed to a generic function.

## `any P`: existentials

`any P` is a value of any type conforming to `P`, with dynamic dispatch (`Box<dyn P>`). A concrete
value converts to `any P` wherever that type is expected: an annotated `let`, an array literal,
a parameter, a `return`, a stored property or an `append`. When the conforming types are classes and the protocol is
`AnyObject`-constrained, `any P` is a shared reference instead; see
[Classes](classes.md#protocols-and-class-existentials).

```swift
protocol Shape { func area() -> Double }
struct Square: Shape { var side: Double; func area() -> Double { side * side } }
struct Circle: Shape { var radius: Double; func area() -> Double { 3.0 * radius * radius } }

let shapes: [any Shape] = [Square(side: 2.0), Circle(radius: 1.0)]
for s in borrow shapes {
    print(s.area())
}
```

```output
4.0
3.0
```

Requirements may take closures (`@escaping` or not) and return them, as in a visitor or a
callback API. A closure read from a function-typed property requirement (`let a = listener.accepts`)
can be stored, captured by an escaping closure, or returned, as in Swift. A protocol with a generic requirement (`func f<T>(_ x: T)`) has
an `any P` too; on it the requirement is called with `Any` for its type parameters, so each must
be unconstrained (or only `CustomStringConvertible`) and the type of a parameter (`T`, `[T]` or
`T?`), not of the result. A generic member of a protocol
extension (`func encode<T: Codec>(value: T)`) is fine: `any P` values have it too. A protocol with `async`
requirements can (see [Concurrency](concurrency.md#async-protocol-requirements-and-function-parameters)).

```swift
protocol Visitor {
    func visit(_ f: (Int) -> Void)
    func counter() -> () -> Int
}
struct Digits: Visitor {
    func visit(_ f: (Int) -> Void) { f(1); f(2) }
    func counter() -> () -> Int {
        var n = 0
        return { n += 1; return n }
    }
}

let v: any Visitor = Digits()
var total = 0
v.visit { total += $0 }
let next = v.counter()
print(total, next(), next())
```

```output
3 1 2
```

A composition works too: `any Named & Aged` (in an array, a parameter or a variable) holds
any value that conforms to both, and converts to `any Named`. It is a box of a hidden trait that
refines both protocols. A composition can be named (`typealias Record = Named & Aged`) and used
in a conformance list, as a generic bound (`struct Item: Record`, `<T: Record>`) and as a value's
type (`any Record`).

A `borrowing any P` parameter is a `&dyn P` and takes no box. An `any P` value cannot be printed
or compared, so a struct holding one gets no automatic `Debug` or `Equatable`.

An `any P` value can be copied, like any other value. Every type that conforms to `P` must be
copyable, as Swift requires: a struct, an enum (generic or not), or a class (copying an `any P`
that holds a class object copies the reference). So `[any P]` supports the operations that copy
elements (`map`, `forEach`, `filter`, `reduce`, `removeAll(where:)`, reading `xs[i]`, and
dictionary lookups on `[K: any P]`), and a struct holding an `any P` can be copied with `copy`.
This holds for every protocol that `any P` can be formed from, those with associated types
included (below).

```swift
protocol Shape { func area() -> Int }
struct Square: Shape { var side: Int; func area() -> Int { side * side } }
struct Rect: Shape { var w: Int; var h: Int; func area() -> Int { w * h } }

var shapes: [any Shape] = [Square(side: 2), Rect(w: 2, h: 5), Square(side: 1)]
print(shapes.map { $0.area() })
shapes.removeAll { $0.area() < 2 }
print(shapes[1].area())
```

```output
[4, 10, 1]
10
```

An `any P` passed for a generic parameter (`func f<T: P>(_ x: T)`, `func f(_ x: some P)`) is
opened, as in Swift (SE-0352): the function runs with the value inside. Requirements that take or
return `Self` work on the opened value, and so do static requirements and initializers
(`T.make()`, `T(v: 1)`): they are called on the type of the value the call opened. As in Swift,
an `any P` is not opened for a type parameter that another parameter mentions too
(`func same<T: P>(_ a: T, _ b: T)`): that is an error.

### `any P` of a protocol with associated types

A protocol with associated types or `Self` requirements forms an `any P` too (Swift 5.7). Its
members that do not take an associated type or `Self` are called on it; one that returns an
associated type gives it erased to its bound (`Any`, or `any Q` for `associatedtype Item: Q`),
also inside an Optional or an Array, and one returning `Self` gives an `any P`. A member that
takes an associated type or `Self` cannot be used on `any P`, as in Swift: pass the value to a
generic function, which opens it. With primary associated types, `any Container<Int>` fixes
them: its members take and return `Int`, and it converts to `any Container`. Casts work both ways:
`x as? any Container`, `x as? any Container<Int>` (which also checks the associated types), and
`is`.

```swift
protocol Container<Item> {
    associatedtype Item
    var count: Int { get }
    func first() -> Item?
    mutating func push(_ x: Item)
}
struct Stack<T>: Container {
    var xs: [T]
    var count: Int { xs.count }
    func first() -> T? { xs.first }
    mutating func push(_ x: T) { xs.append(x) }
}
struct Word: Container {
    var s: String
    var count: Int { s.count }
    func first() -> Character? { s.first }
    mutating func push(_ x: Character) { s.append(x) }
}
func grow<C: Container>(_ c: C) -> C {
    var d = c
    if let f = c.first() { d.push(f) }
    return d
}
let all: [any Container] = [Stack(xs: [1, 2]), Word(s: "hi")]
for c in all {
    print(c.count, grow(c).count)
}
var ints: any Container<Int> = Stack(xs: [5])
ints.push(6)
print(ints.count, (ints.first() ?? 0) + 1)
let anything: Any = Word(s: "abc")
print(anything is any Container<Int>, (anything as? any Container)?.count ?? 0)
```

```output
2 3
2 3
2 6
false 3
```

The associated types' bounds carry over: one bounded by `Hashable`, `Equatable` or `Comparable`
erases to `any Hashable` (or `any Equatable`, `any Comparable`), one
bounded by a protocol whose `any` exists to `any Q`, and any other to `Any`. A result built from
associated types (`-> [(Item, Int)]`, `-> [Key: Item]`) is erased piece by piece, and an argument
of such a type is converted back. A protocol that refines another (`protocol Shelf: Container`)
has an `any` too, with the parent's members and requirements such as `Hashable`, and converts to
`any Container`; a `where` clause that bounds its associated types (`where Key: Hashable`) or fixes
an inherited one (`where Item == Int`) is supported. `async` requirements are awaited on `any P`,
and subscript requirements work on it (a setter only with `var`). A class-constrained protocol
(`protocol Node: AnyObject`) has an `any` that is a shared reference to the object, as for a
protocol without associated types, `any Node<Int>` included. The standard library's `any Identifiable` exists too, and
`any Sequence`, `any Collection` and `any IteratorProtocol` without their element type have
elements of type `Any`. An `any P` prints the value inside.

```swift
protocol Store {
    associatedtype Key: Hashable
    associatedtype Entry
    func pairs() -> [(Key, Entry)]
}
struct Ages: Store {
    var d: [String: Int]
    func pairs() -> [(String, Int)] { d.sorted { $0.key < $1.key }.map { ($0.key, $0.value) } }
}
let s: any Store = Ages(d: ["ann": 30, "bob": 25])
for (k, v) in s.pairs() { print(k, v) }
let ks = s.pairs().map { $0.0 }
print(ks)
```

```output
ann 30
bob 25
["ann", "bob"]
```

Some protocols still have no `any P` in rustyswift, and using one is an error that says why: a
`where` clause other than the ones above, or a class-constrained protocol that refines
`Sendable`. Calling a generic requirement whose type
parameter has another constraint (`func put<T: Hashable>`) on `any P` is an error, and so is
opening such an `any P` for a generic parameter.

When the set of types is closed, an enum with one case per type is the alternative without boxing:

```swift
struct Square { var side: Double }
struct Circle { var radius: Double }

enum AnyShape {
    case square(Square)
    case circle(Circle)

    func area() -> Double {
        switch self {
        case .square(let s): return s.side * s.side
        case .circle(let c): return 3.0 * c.radius * c.radius
        }
    }
}

let shapes: [AnyShape] = [.square(Square(side: 2.0)), .circle(Circle(radius: 1.0))]
for s in borrow shapes {
    print(s.area())
}
```

```output
4.0
3.0
```

## Extensions of built-in types

Any type can be extended, including `Int`, `String` and `Array`. An extension of a type from
outside the file becomes a Rust extension trait, generated by the compiler.

```swift
extension Int {
    var isEven: Bool { self % 2 == 0 }
    func squared() -> Int { self * self }
}

extension String {
    func shout() -> String { self.uppercased() + "!" }
}

print(4.isEven, 3.squared(), "hey".shout())
```

```output
true 9 HEY!
```

Inside such an extension, members of the extended type can be used without `self.` (`count`,
`uppercased()`), and `self` itself can be used as a value:

```swift
extension Int {
    func times(_ s: String) -> String {
        var out = ""
        for _ in 0..<self { out += s }
        return out
    }
}
extension Array {
    func second() -> Element? { count > 1 ? self[1] : nil }
}
print(3.times("ab"), [7, 8, 9].second()!)
```

```output
ababab 8
```

`extension Sequence` adds its members to every sequence: Arrays, Strings, ranges, Sets,
Dictionaries, `AnySequence`, `AnyIterator`, lazy sequences, your own sequences, and values of a
generic `S: Sequence` or `C: Collection`. `Element` is the element type (`Character` for a
String). A member reads its receiver in place; `for x in self` does not consume it, as in Swift.
In the body, `self` is any sequence: a collection member such as `self.count` or `self[0]` is an
error there, as in Swift (extend `Collection` for those).

```swift
extension Sequence where Element: Comparable {
    func isAscending() -> Bool {
        var prev: Element? = nil
        for x in self {
            if let p = prev, p > x { return false }
            prev = x
        }
        return true
    }
}
extension Sequence where Element == Int {
    func total() -> Int { reduce(0, +) }
}
func doubledTotal<S: Sequence>(_ s: S) -> Int where S.Element == Int { s.total() * 2 }
let odd: Set<Int> = [1, 3]
print([1, 2, 5].isAscending(), [3, 1].isAscending(), "abc".isAscending())
print((1...4).total(), odd.total(), [1, 2].lazy.map { $0 * 10 }.total(), doubledTotal(0..<4))
```

```output
true false true
10 4 30 12
```

When an `extension Sequence` and an `extension Collection` declare a member with the same name, a
collection gets the `Collection` one and any other sequence the `Sequence` one, as Swift picks the
more specific extension.

`extension Collection` (or `BidirectionalCollection`, …) adds its members to every collection:
Arrays, Strings, Sets, Dictionaries, ranges and your own [collections](#the-collection-protocols).
A `where` clause constrains `Element`:

```swift
extension Collection where Element: Equatable {
    func occurrences(of x: Element) -> Int {
        var n = 0
        for e in self where e == x { n += 1 }
        return n
    }
}
print([1, 2, 2].occurrences(of: 2), "hello".occurrences(of: "l"), (1...5).occurrences(of: 9))
```

```output
2 2 0
```

The built-in types can be extended for one element type, as in Swift. The members exist for that
type only, `[Int]` here and not `[String]`, and two such extensions may declare members with
the same name. `extension [Double]` is the same as
`extension Array where Element == Double`. An `extension Sequence where Element == Int` adds its
members to every sequence of `Int`s, and one `where Element == Character` to Strings:

```swift
extension Array where Element == Int {
    func total() -> Int { reduce(0, +) }
    func describe() -> String { "\(count) numbers" }
}

extension Array where Element == String {
    func describe() -> String { "\(count) words" }
}

extension [Double] {
    func mean() -> Double { isEmpty ? 0 : reduce(0, +) / Double(count) }
}

extension Dictionary where Value == Int {
    func sumValues() -> Int { values.reduce(0, +) }
}

print([1, 2, 3].total(), [1, 2].describe(), ["a"].describe(), [1.0, 3.0].mean(), ["a": 1, "b": 2].sumValues())
```

```output
6 2 numbers 1 words 2.0 3
```

`Range` and `ClosedRange` are extended the same way. Their generic parameter is `Bound`, which a
`where` clause constrains or fixes. `isEmpty`, `contains(_:)`, `lowerBound` and `upperBound`
compare the bounds, so `Bound: Comparable` is enough for them:

```swift
extension ClosedRange where Bound: Comparable {
    func clamp(_ x: Bound) -> Bound {
        x < lowerBound ? lowerBound : (x > upperBound ? upperBound : x)
    }
}

extension Range where Bound: Comparable {
    func overlapsAll(_ other: Range<Bound>) -> Bool {
        !isEmpty && !other.isEmpty && lowerBound < other.upperBound && other.lowerBound < upperBound
    }
}

extension Range where Bound == Int {
    var width: Int { upperBound - lowerBound }
}

print((0...100).clamp(142), ("b"..."d").clamp("a"), (0..<5).overlapsAll(4..<9), (3..<10).width)
```

```output
100 b true 7
```
