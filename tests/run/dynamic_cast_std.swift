// `is` tests for the standard protocols `CustomStringConvertible`, `Equatable`, `Hashable` and
// `Comparable`, of values in an `Any`, an `any P` and of known types.
struct Point: Hashable, CustomStringConvertible {
    var x: Int
    var description: String { "(\(x))" }
}

struct Plain {
    var y: Int
}

struct Pair<T: Equatable>: Equatable {
    var a: T
    var b: T
}

enum Suit {
    case hearts, spades
}

enum Rank: Comparable {
    case low, high
}

class Animal: CustomStringConvertible {
    var description: String { "animal" }
}

class Dog: Animal {}

protocol Shape {
    func area() -> Double
}

struct Square: Shape, Equatable {
    var s: Double
    func area() -> Double { s * s }
}

func flags(_ v: Any) -> String {
    [v is any CustomStringConvertible, v is any Equatable, v is any Hashable, v is any Comparable].map { $0 ? "y" : "n" }.joined()
}

let values: [Any] = [1, "s", 2.5, true, Character("c"), Point(x: 1), Plain(y: 2), Pair(a: 1, b: 2), Suit.hearts, Rank.low, [1, 2], [Plain(y: 1)], ["k": 1], Dog()]
for v in values {
    print(flags(v))
}

let shapes: [any Shape] = [Square(s: 1)]
print(shapes[0] is any Equatable, shapes[0] is any Hashable)

let xs = [1, 2]
print(xs is any Equatable, xs is any Comparable)

// (a generic `T` is tested against the non-generic types only: `Pair` is not seen)
// warning: a cast of a value of generic type 'T' to 'Equatable' does not see the conformance of generic types ('Pair')
func isEquatable<T>(_ t: T) -> Bool { t is any Equatable }
print(isEquatable(5), isEquatable(Plain(y: 1)), isEquatable(Point(x: 2)))
