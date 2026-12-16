// #216: printing or interpolating a value of an unconstrained generic parameter or of an
// associated type adds an implied SwiftDescription bound, also through generic callers.
struct Point {
    var x: Int
    var y: Int
}
struct Named: CustomStringConvertible {
    var n: String
    var description: String { "<" + n + ">" }
}
func show<T>(_ x: T) {
    print(x)
    print("value: \(x)")
}
func both<A, B>(_ a: A, _ b: B) -> String {
    "\(a) & \(b)"
}
func maybe<T>(_ x: T?) -> String {
    "got \(x)"
}
func all<T>(_ xs: [T]) -> String {
    "\(xs) \(xs.count)"
}
struct Wrapper<T> {
    var v: T
    func label<U>(_ u: U) -> String {
        "\(u)"
    }
}
show(3)
show("hi")
show(Point(x: 1, y: 2))
show(Named(n: "z"))
show([1, 2])
print(both(1.5, Optional(2)))
let none: Int? = nil
print(maybe(Optional(4)), maybe(none))
print(all(["a", "b"]))
print(Wrapper(v: 1).label(Point(x: 3, y: 4)))
protocol Container {
    associatedtype Item
    var count: Int { get }
    func item(at i: Int) -> Item
}
struct Row: Container {
    var cells: [String]
    var count: Int { cells.count }
    func item(at i: Int) -> String { cells[i] }
}
func listed<C: Container>(_ c: borrowing C) -> String {
    var parts: [String] = []
    for i in 0..<c.count {
        parts.append("\(c.item(at: i))")
    }
    return parts.joined(separator: " ")
}
func firstOf<C>(_ c: borrowing C) -> String where C: Container {
    "first=\(c.item(at: 0))"
}
func twice<T>(_ x: T) {
    show(copy x)
    show(x)
}
print(listed(Row(cells: ["a", "b"])), firstOf(Row(cells: ["q"])))
twice(7)
