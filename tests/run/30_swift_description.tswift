// Swift-format printing of user types: a generated SwiftDescription impl per struct/enum (#17).
struct Point { var x: Int; var y: Int }
enum Shape { case circle(radius: Double); case name(String); case pair(Int, label: String); case dot }
struct Money: CustomStringConvertible {
    let cents: Int
    var description: String { "$\(cents)" }
}
struct Wrapper<T> { var value: T }
indirect enum Tree { case leaf(Int); case node(Tree, Tree) }
struct Empty {}
print(Point(x: 1, y: 2))
print(Shape.circle(radius: 2.0))
print(Shape.name("x"), Shape.pair(1, label: "a"), Shape.dot)
let missing: Point? = nil
print(missing)
print([Money(cents: 5)], Money(cents: 7))
print(Wrapper(value: 1), [Point(x: 0, y: 0)])
print(Tree.node(.leaf(1), .leaf(2)), Empty())
print("\(Point(x: 3, y: 4))")
struct Tag: CustomDebugStringConvertible {
    var name: String
    var debugDescription: String { "#" + name }
}
struct Holder { var f: (Int) -> Int }
enum Res: Error { case bad(code: Int) }
print(Tag(name: "t"), [Tag(name: "u")])
print(Res.bad(code: 3), Optional(Point(x: 5, y: 6)) as Point?)
print(["k": Shape.dot])
