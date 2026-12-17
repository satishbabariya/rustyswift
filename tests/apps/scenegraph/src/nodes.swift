/// The base of the scene graph. Every node has a name, an offset relative to its parent,
/// and can be visible or hidden.
class Node: CustomStringConvertible {
    let name: String
    var offset: Point
    var isVisible = true

    init(name: String, offset: Point = .zero) {
        self.name = name
        self.offset = offset
    }

    /// The node's bounds in its own coordinate space.
    var localBounds: Rect { Rect(origin: .zero, size: Size(width: 0, height: 0)) }

    /// The node's bounds in its parent's coordinate space.
    var bounds: Rect { localBounds.offsetBy(offset) }

    var kind: String { "node" }

    func contains(_ p: Point) -> Bool { false }

    func accept(_ visitor: borrowing NodeVisitor, origin: Point) {
        visitor.visitLeaf(self, origin: origin + offset)
    }

    var description: String { "\(kind) \(name) at \(offset)" }
}

class Shape: Node {
    var fill: Color

    init(name: String, offset: Point = .zero, fill: Color) {
        self.fill = fill
        super.init(name: name, offset: offset)
    }

    var area: Double { 0 }

    override var description: String { "\(super.description) \(fill.name)" }
}

final class Box: Shape {
    let size: Size

    init(name: String, at offset: Point, size: Size, fill: Color) {
        self.size = size
        super.init(name: name, offset: offset, fill: fill)
    }

    override var kind: String { "box" }
    override var localBounds: Rect { Rect(origin: .zero, size: size) }
    override var area: Double { size.width * size.height }

    override func contains(_ p: Point) -> Bool {
        localBounds.contains(p)
    }
}

final class Circle: Shape {
    let radius: Double

    init(name: String, center: Point, radius: Double, fill: Color) {
        self.radius = radius
        super.init(name: name, offset: center, fill: fill)
    }

    override var kind: String { "circle" }

    override var localBounds: Rect {
        Rect(x: -radius, y: -radius, width: radius * 2, height: radius * 2)
    }

    override var area: Double { 3.14159 * radius * radius }

    override func contains(_ p: Point) -> Bool {
        p.distance(to: .zero) <= radius
    }
}

/// A right triangle with its right angle at the origin: the legs run along +x and +y.
final class Wedge: Shape {
    let legX: Double
    let legY: Double

    init(name: String, at offset: Point, legX: Double, legY: Double, fill: Color) {
        self.legX = legX
        self.legY = legY
        super.init(name: name, offset: offset, fill: fill)
    }

    override var kind: String { "wedge" }
    override var localBounds: Rect { Rect(x: 0, y: 0, width: legX, height: legY) }
    override var area: Double { legX * legY / 2 }

    override func contains(_ p: Point) -> Bool {
        p.x >= 0 && p.y >= 0 && p.x / legX + p.y / legY <= 1
    }
}

final class Group: Node {
    private(set) var children: [Node] = []

    override var kind: String { "group" }

    func add(_ child: Node) {
        children.append(child)
    }

    @discardableResult
    func remove(named name: borrowing String) -> Node? {
        guard let index = children.firstIndex(where: { $0.name == name }) else { return nil }
        return children.remove(at: index)
    }

    func find(_ name: borrowing String) -> Node? {
        for child in children {
            if child.name == name { return child }
            if let group = child as? Group, let found = group.find(name) {
                return found
            }
        }
        return nil
    }

    override var localBounds: Rect {
        var result: Rect? = nil
        for child in children where child.isVisible {
            let b = child.bounds
            result = result.map { $0.union(b) } ?? b
        }
        return result ?? Rect(x: 0, y: 0, width: 0, height: 0)
    }

    override func accept(_ visitor: borrowing NodeVisitor, origin: Point) {
        let here = origin + offset
        visitor.enterGroup(self, origin: here)
        for child in children where child.isVisible {
            child.accept(visitor, origin: here)
        }
        visitor.leaveGroup(self)
    }
}
