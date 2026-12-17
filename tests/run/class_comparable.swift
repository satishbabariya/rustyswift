// Comparable on classes: a `static func <` (or a global one) gives `PartialOrd` on the class,
// so `<`, `>`, `<=`, `>=`, `sort()`, `min()` and `max()` work; in a hierarchy, mixed operands
// compare as their nearest common superclass.
class Animal: Comparable, Identifiable, Sendable {
    let id: Int
    let w: Int
    init(id: Int, w: Int) { self.id = id; self.w = w }
    static func == (a: Animal, b: Animal) -> Bool { a.w == b.w }
    static func < (a: borrowing Animal, b: borrowing Animal) -> Bool { a.w < b.w }
}
class Dog: Animal {}
final class Puppy: Dog {}
// a subclass's own `<` orders two of its values
class Rev: Animal {
    static func < (a: Rev, b: Rev) -> Bool { a.w > b.w }
}
var zoo: [Animal] = [Dog(id: 1, w: 5), Animal(id: 2, w: 2), Puppy(id: 3, w: 9)]
zoo.sort()
print(zoo.map { $0.id }, zoo.min()!.id, zoo.max()!.id)
print(zoo.sorted(by: >).map { $0.w })
let d = Dog(id: 4, w: 3), p = Puppy(id: 5, w: 3)
print(d < p, d <= p, p > Animal(id: 6, w: 1), d == p)
let dogs: [Dog] = [Puppy(id: 7, w: 8), Dog(id: 8, w: 1)]
print(dogs.sorted().map { $0.id })

final class Ver<T>: Comparable {
    let n: Int
    let tag: T
    init(_ n: Int, _ tag: T) { self.n = n; self.tag = tag }
    static func == (a: Ver<T>, b: Ver<T>) -> Bool { a.n == b.n }
    static func < (a: Ver<T>, b: Ver<T>) -> Bool { a.n < b.n }
}
print([Ver(2, "b"), Ver(1, "a")].sorted().map { $0.tag })
final class Score: Comparable { let v: Int; init(_ v: Int) { self.v = v } }
func == (a: Score, b: Score) -> Bool { a.v == b.v }
func < (a: Score, b: Score) -> Bool { a.v < b.v }
print(Score(1) < Score(2), Score(3) >= Score(4), max(Score(1), Score(5)).v)
print(Rev(id: 9, w: 1) < Rev(id: 10, w: 2), Animal(id: 11, w: 1) < Rev(id: 12, w: 2))

// a generic hierarchy
class Node<T>: Comparable {
    let rank: Int
    let tag: T
    init(rank: Int, tag: T) { self.rank = rank; self.tag = tag }
    static func == (a: Node<T>, b: Node<T>) -> Bool { a.rank == b.rank }
    static func < (a: Node<T>, b: Node<T>) -> Bool { a.rank < b.rank }
}
class Leaf<T>: Node<T> {}
final class Named: Node<String> {}
let ns: [Node<String>] = [Leaf(rank: 3, tag: "c"), Named(rank: 1, tag: "a"), Node(rank: 2, tag: "b")]
print(ns.sorted().map { $0.tag }, Leaf(rank: 1, tag: 0) < Node(rank: 2, tag: 0), ns.max()!.tag)
