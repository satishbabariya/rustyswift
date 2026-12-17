// `case let x as T` / `case is T` in a switch over a class value (and `as?` on an optional object)
class Node {
    let id: Int
    init(id: Int) { self.id = id }
}
class Shape: Node {
    var area: Double { 0 }
}
final class Box: Shape {
    let w: Double, h: Double
    init(id: Int, w: Double, h: Double) { self.w = w; self.h = h; super.init(id: id) }
    override var area: Double { w * h }
}
final class Circle: Shape {
    let r: Double
    init(id: Int, r: Double) { self.r = r; super.init(id: id) }
    override var area: Double { 3 * r * r }
}
final class Group: Node {
    let children: [Node]
    init(id: Int, _ children: [Node]) { self.children = children; super.init(id: id) }
}
final class Label: Node {}

func describe(_ node: Node) -> String {
    switch node {
    case let box as Box where box.w == box.h:
        return "square \(box.w)"
    case let box as Box:
        return "box \(box.w)x\(box.h)"
    case let c as Circle:
        return "circle r=\(c.r)"
    case let g as Group:
        return "group of \(g.children.count)"
    default:
        return "node \(node.id)"
    }
}

func kind(_ node: Node) -> String {
    switch node {
    case is Box, is Circle:
        return "shape"
    case is Group:
        return "group"
    case _:
        return "other"
    }
}

let nodes: [Node] = [
    Box(id: 1, w: 2, h: 2), Box(id: 2, w: 2, h: 3), Circle(id: 3, r: 1),
    Group(id: 4, [Label(id: 5)]), Label(id: 6),
]
for n in borrow nodes {
    print(n.id, describe(copy n), kind(copy n))
}
var shapes = 0
for n in borrow nodes {
    switch n {
    case is Label:
        break
    case let s as Shape:
        shapes += 1
        print("area", s.area)
    default:
        print("skip", n.id)
    }
}
print("shapes", shapes)

// `as?` / `is` / `as!` on an optional object
let maybe: Node? = Circle(id: 7, r: 2)
let none: Node? = nil
if let c = maybe as? Circle { print("circle", c.r) }
print(maybe is Circle, maybe is Box, none is Circle, (none as? Box) == nil)
let sure = maybe as! Shape
print(sure.area)
