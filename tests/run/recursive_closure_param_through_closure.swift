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
struct Dir { let name: String; var subs: [Dir] = [] }
func visitEvery(_ f: Dir, depth: Int = 0, _ body: (Dir, Int) -> Void) {
    body(f, depth)
    for s in f.subs { visitEvery(s, depth: depth + 1) { g, d in body(g, d) } }
}
var seen2: [String] = []
visitEvery(Dir(name: "r", subs: [Dir(name: "a"), Dir(name: "b", subs: [Dir(name: "c")])])) { seen2.append("\($1)\($0.name)") }
print(seen2)
final class TNode { var kids: [TNode] = []; let v: Int; init(_ v: Int, _ k: [TNode] = []) { self.v = v; kids = k }
    func each(_ f: (Int) -> Void) { f(v); kids.forEach { k in k.each { f($0 * 10) } } } }
var out2: [Int] = []
TNode(1, [TNode(2, [TNode(3)])]).each { out2.append($0) }
print(out2)
