class Node { let name: String; weak var parent: Node?; private(set) var children: [Node] = []
    init(_ n: String) { name = n }
    deinit { print("deinit", name) }
    @discardableResult func add(_ c: Node) -> Node { c.parent = self; children.append(c); return self }
    var path: String { (parent.map { $0.path + "/" } ?? "") + name }
    func walk(_ depth: Int = 0, _ f: (Node, Int) -> Void) { f(self, depth); children.forEach { $0.walk(depth + 1, f) } }
    func find(_ n: String) -> Node? { name == n ? self : children.lazy.compactMap { $0.find(n) }.first }
}
class Dir: Node { override var path: String { super.path + "/" } }
do {
    let root = Dir("root")
    let src = Dir("src"); root.add(src).add(Node("README"))
    src.add(Node("main.swift")).add(Node("util.swift"))
    root.walk { n, d in print(String(repeating: "  ", count: d) + n.name) }
    print(root.find("util.swift")!.path, src.path, root.find("nope") == nil)
    print(root.children.map { type(of: $0) == Dir.self })
}
print("done")
