# Generics and protocols

A `protocol` is a Rust trait. A generic function or type is a Rust generic, compiled once for each
concrete type it is used with (monomorphization). There is no runtime type information and no
dynamic dispatch unless you ask for it with `any P`.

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

A property requirement must currently be implemented by a computed property; a stored property
with the same name is rejected ([issue #51](https://github.com/satishbabariya/rustyswift/issues/51)):

```swift,fail
protocol Identified { var id: Int { get } }
struct User: Identified { let id: Int }
```

```error
stored properties are only allowed in structs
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

### Protocol inheritance

A protocol can refine another (`protocol Greeter: Named`). Today a conforming type must list the
parent protocol too, and a protocol extension must write `self.` to use a requirement inherited
from the parent ([issue #70](https://github.com/satishbabariya/rustyswift/issues/70)):

```swift
protocol Named {
    var name: String { get }
}
protocol Greeter: Named {
    func greet() -> String
}
extension Greeter {
    func greet() -> String { "Hello, \(self.name)" }
}

struct Robot: Named, Greeter {
    var name: String { "R2" }
}
print(Robot().greet())
```

```output
Hello, R2
```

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

`Codable`, `Sendable` and `Identifiable` are accepted and have no effect yet.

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
`Copyable`. This lets generic code copy values out of a collection. Same-type constraints
(`where T == Int`) are not supported yet.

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
with the bound).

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
constrains it. Inside the protocol, refer to the associated type as `Self.Item`, and declare it in
the conforming type with a `typealias`; inference of associated types from the witnesses is not
implemented yet ([issue #54](https://github.com/satishbabariya/rustyswift/issues/54)).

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

## `any P`: existentials (planned)

`any P` is a value of any type conforming to `P`, with dynamic dispatch (`Box<dyn P>`). The type
exists, but converting a value to it is not implemented, so the classic heterogeneous array does
not compile yet ([issue #63](https://github.com/satishbabariya/rustyswift/issues/63),
[issue #52](https://github.com/satishbabariya/rustyswift/issues/52)). This is the planned form:

```swift,ignore
protocol Shape { func area() -> Double }
struct Square: Shape { var side: Double; func area() -> Double { side * side } }
struct Circle: Shape { var radius: Double; func area() -> Double { 3.0 * radius * radius } }

let shapes: [any Shape] = [Square(side: 2.0), Circle(radius: 1.0)]
for s in borrow shapes {
    print(s.area())
}
```

Until then, use an enum with one case per type, or generics when all values have the same type.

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

Inside such an extension, members of the extended type need an explicit `self.` (`self.count`, not
`count`; [issue #43](https://github.com/satishbabariya/rustyswift/issues/43)). `self` itself can be
used as a value:

```swift
extension Int {
    func times(_ s: String) -> String {
        var out = ""
        for _ in 0..<self { out += s }
        return out
    }
}
extension Array {
    func second() -> Element? { self.count > 1 ? self[1] : nil }
}
print(3.times("ab"), [7, 8, 9].second()!)
```

```output
ababab 8
```
