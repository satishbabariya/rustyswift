// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

class Node {
    let id: Int
    weak var parent: Node?
    var children: [Node] = []
    init(id: Int) {
        self.id = id
        print("Node phase 2 sees \(kind())")
    }
    func kind() -> String { "node" }
    func add(_ child: Node) {
        child.parent = self
        children.append(child)
    }
    func isRoot() -> Bool { parent == nil }
    func same(_ other: borrowing Node) -> Bool { self === other }
    func path() -> String {
        if let p = parent { return p.path() + "/" + kind() + "\(id)" }
        return kind() + "\(id)"
    }
    func ids() -> [Int] {
        var out = [id]
        for c in children { out += c.ids() }
        return out
    }
    func twice() -> Int {
        var n = 0
        let next = { [weak self] () -> Int in
            n += 1
            return n * (self?.id ?? -1)
        }
        return next() + next()
    }
    deinit { print("deinit node \(id)") }
}

class Leaf: Node {
    let label: String
    init(id: Int, label: String) {
        self.label = label
        super.init(id: id)
    }
    override func kind() -> String { "leaf(\(label))" }
    deinit { print("deinit leaf \(label)") }
}

final class Root: Node {
    init() {
        super.init(id: 0)
    }
    override func kind() -> String { "root" }
}

do {
    let root = Root()
    let a = Node(id: 1)
    let b = Leaf(id: 2, label: "b")
    a.add(copy b)
    root.add(copy a)
    print(b.path())
    print(a.isRoot(), root.isRoot())
    print(a.same(a), a.same(b))
    print(b.twice())
    print(b.parent!.id)
    print(root.ids())
}
print("done")
