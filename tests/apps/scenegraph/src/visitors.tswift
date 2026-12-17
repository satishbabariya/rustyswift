protocol NodeVisitor: AnyObject {
    func enterGroup(_ group: Group, origin: Point)
    func leaveGroup(_ group: Group)
    func visitLeaf(_ node: Node, origin: Point)
}

extension NodeVisitor {
    func enterGroup(_ group: Group, origin: Point) {}
    func leaveGroup(_ group: Group) {}
}

/// Prints the tree with indentation.
final class OutlinePrinter: NodeVisitor {
    private var depth = 0
    private(set) var lines: [String] = []

    func enterGroup(_ group: Group, origin: Point) {
        lines.append(String(repeating: "  ", count: depth) + "\(group.name)/ at \(origin)")
        depth += 1
    }

    func leaveGroup(_ group: Group) {
        depth -= 1
    }

    func visitLeaf(_ node: Node, origin: Point) {
        var line = String(repeating: "  ", count: depth) + "\(node.kind) \(node.name) at \(origin)"
        if let shape = node as? Shape {
            line += " area \(format(shape.area))"
        }
        lines.append(line)
    }
}

/// Totals the area of each color.
final class AreaCounter: NodeVisitor {
    private(set) var byColor: [Color: Double] = [:]
    private(set) var shapes = 0

    func visitLeaf(_ node: Node, origin: Point) {
        guard let shape = node as? Shape else { return }
        byColor[shape.fill, default: 0] += shape.area
        shapes += 1
    }

    var report: [String] {
        Color.allCases.compactMap { color in
            guard let total = byColor[color] else { return nil }
            return "\(color.name): \(format(total))"
        }
    }
}

/// Draws the scene into a character grid. Each cell is sampled at its center;
/// later shapes paint over earlier ones.
final class Rasterizer: NodeVisitor {
    let width: Int
    let height: Int
    private var cells: [[Character]]

    init(width: Int, height: Int) {
        self.width = width
        self.height = height
        cells = Array(repeating: Array(repeating: ".", count: width), count: height)
    }

    func visitLeaf(_ node: Node, origin: Point) {
        guard let shape = node as? Shape else { return }
        let box = shape.localBounds.offsetBy(origin)
        let x0 = max(0, Int(box.minX.rounded(.down)))
        let y0 = max(0, Int(box.minY.rounded(.down)))
        let x1 = min(width - 1, Int(box.maxX.rounded(.up)))
        let y1 = min(height - 1, Int(box.maxY.rounded(.up)))
        if x0 > x1 || y0 > y1 { return }
        for row in y0...y1 {
            for col in x0...x1 {
                let sample = Point(x: Double(col) + 0.5, y: Double(row) + 0.5) - origin
                if shape.contains(sample) {
                    cells[row][col] = shape.fill.rawValue
                }
            }
        }
    }

    func render() -> String {
        cells.map { String($0) }.joined(separator: "\n")
    }

    func count(of color: Color) -> Int {
        cells.reduce(0) { total, row in total + row.filter { $0 == color.rawValue }.count }
    }
}

/// Finds the topmost shape under a point.
final class HitTester: NodeVisitor {
    let target: Point
    private(set) var hit: String? = nil
    private var path: [String] = []

    init(target: Point) {
        self.target = target
    }

    func enterGroup(_ group: Group, origin: Point) {
        path.append(group.name)
    }

    func leaveGroup(_ group: Group) {
        path.removeLast()
    }

    func visitLeaf(_ node: Node, origin: Point) {
        if node.contains(target - origin) {
            hit = (path + [node.name]).joined(separator: "/")
        }
    }
}
