// Equatable and Hashable on classes: `static func ==` in the class or an extension, a global
// `func ==`, `hash(into:)`, Set and Dictionary keys, generic constraints.
final class Point: Hashable {
    let x: Int
    let y: Int
    init(x: Int, y: Int) { self.x = x; self.y = y }
    static func == (lhs: Point, rhs: Point) -> Bool { lhs.x == rhs.x && lhs.y == rhs.y }
    func hash(into hasher: inout Hasher) { hasher.combine(x); hasher.combine(y) }
}
let a = Point(x: 1, y: 2)
let b = Point(x: 1, y: 2)
print(a == b, a === b, a != Point(x: 0, y: 0))
let set: Set<Point> = [copy a, copy b, Point(x: 3, y: 4)]
print(set.count, set.contains(Point(x: 3, y: 4)))
var d: [Point: String] = [:]
d[copy a] = "a"
d[copy b] = "b"
print(d.count, d[Point(x: 1, y: 2)] ?? "none")

// a global `==`
class Tag: Equatable {
    let s: String
    init(_ s: String) { self.s = s }
}
func == (a: Tag, b: Tag) -> Bool { a.s == b.s }
print(Tag("q") == Tag("q"), Tag("q") != Tag("r"))
let tags = [Tag("a"), Tag("b")]
print(tags.contains(Tag("b")), tags.firstIndex(of: Tag("b")) ?? -1)

// a generic class, `==` in an extension
final class Box<T: Equatable>: Equatable {
    let value: T
    init(_ value: T) { self.value = value }
}
extension Box {
    static func == (lhs: Box<T>, rhs: Box<T>) -> Bool { lhs.value == rhs.value }
}
print(Box(1) == Box(1), Box("a") == Box("b"))

func same<T: Equatable>(_ a: T, _ b: T) -> Bool { a == b }
print(same(Box(2), Box(2)), same(Tag("x"), Tag("y")), [Box(1), Box(2)].contains(Box(2)))

// identity-based equality and hashing
final class Id: Hashable {
    let n: Int
    init(_ n: Int) { self.n = n }
    static func == (a: Id, b: Id) -> Bool { a === b }
    func hash(into hasher: inout Hasher) { hasher.combine(ObjectIdentifier(self)) }
}
let x = Id(1)
let ids: Set<Id> = [copy x, copy x, Id(1)]
print(ids.count, ids.contains(x), ids.contains(Id(1)))
let opt: Id? = copy x
print(opt == x, opt == nil)
