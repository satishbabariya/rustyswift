// Reference semantics: identity, sharing, deinit, weak and unowned references, captures.

final class Node {
    let id: Int
    weak var parent: Node?
    var children: [Node] = []
    var onVisit: ((Int) -> Void)? = nil
    let format: (Int) -> String

    init(id: Int) {
        self.id = id
        self.format = { n in "#\(n)" }
    }

    func adopt(_ child: Node) {
        child.parent = self
        children.append(child)
    }

    func visit() {
        if let f = onVisit {
            f(id)
        }
        for c in children {
            c.visit()
        }
    }

    func label() -> String {
        format(id)
    }

    func counter() -> () -> Int {
        var calls = 0
        return { [unowned self] in
            calls += self.id
            return calls
        }
    }

    deinit {
        print("deinit \(id)")
    }
}

final class Owner {
    unowned let node: Node
    unowned var other: Node

    init(node: Node) {
        self.node = node
        self.other = node
    }
}

func run() {
    let root = Node(id: 1)
    let a = Node(id: 2)
    let b = copy a
    print(a === b, a !== root, ObjectIdentifier(a) == ObjectIdentifier(b))
    root.adopt(copy a)
    root.adopt(Node(id: 3))
    print(a.parent === root, root.parent == nil, root.children.count)
    var seen: [Int] = []
    root.onVisit = { n in print("visit \(n)") }
    a.onVisit = { [weak root] n in
        if let r = root {
            print("child \(n) of \(r.id)")
        }
    }
    root.visit()
    print(root.label(), a.label())
    var next = root.counter()
    print(next(), next())
    let owner = Owner(node: copy root)
    owner.other = copy a
    print(owner.node.id, owner.other.id)
    var ids: Set<ObjectIdentifier> = []
    ids.insert(ObjectIdentifier(root))
    ids.insert(ObjectIdentifier(b))
    ids.insert(ObjectIdentifier(a))
    print(ids.count)
    seen.append(root.children[0].id)
    print(seen)
}

run()
print("end")
