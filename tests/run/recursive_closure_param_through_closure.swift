final class TreeNode<T> {
    var value: T; var children: [TreeNode<T>] = []
    weak var parent: TreeNode<T>?
    init(_ v: T) { value = v }
    func add(_ c: TreeNode<T>) { c.parent = self; children.append(c) }
    var depth: Int { parent.map { $0.depth + 1 } ?? 0 }
    func walk(_ visit: (TreeNode<T>) -> Void) { visit(self); children.forEach { $0.walk(visit) } }
    var leafCount: Int { children.isEmpty ? 1 : children.reduce(0) { $0 + $1.leafCount } }
}
let root = TreeNode("root")
let a = TreeNode("a"), b = TreeNode("b"), c = TreeNode("c")
root.add(a); root.add(b); a.add(c)
var lines: [String] = []
root.walk { lines.append(String(repeating: "  ", count: $0.depth) + $0.value) }
print(lines.joined(separator: "\n"))
print(root.leafCount, c.parent?.value ?? "-", c.parent?.parent?.value ?? "-")
func path(to n: TreeNode<String>) -> [String] { var out: [String] = []; var cur: TreeNode<String>? = n; while let x = cur { out.insert(x.value, at: 0); cur = x.parent }; return out }
print(path(to: c).joined(separator: "/"))
func walk1(_ v: (Int) -> Void, _ n: Int) { v(n); if n > 0 { walk1(v, n - 1) } }
walk1({ print($0) }, 2)
func walk2(_ v: (Int) -> Void, _ ns: [Int]) { ns.forEach { x in v(x); if x > 0 { walk2(v, [x - 1]) } } }
walk2({ print("w", $0) }, [1])
struct Folder { let name: String; var subs: [Folder] = [] }
func visitAll(_ f: Folder, depth: Int = 0, _ body: (Folder, Int) -> Void) {
    body(f, depth)
    for s in f.subs { visitAll(s, depth: depth + 1, body) }
    f.subs.filter { $0.name.hasPrefix("x") }.forEach { visitAll($0, depth: 99, body) }
}
var seen: [String] = []
visitAll(Folder(name: "r", subs: [Folder(name: "x1"), Folder(name: "b", subs: [Folder(name: "c")])])) { seen.append("\($1)\($0.name)") }
print(seen)
