func biggest<T: Comparable>(_ xs: [T]) -> T {
    func best(_ a: T, _ b: T) -> T { a < b ? b : a }
    return xs.dropFirst().reduce(xs[0]) { best($0, $1) }
}
struct Box<T: CustomStringConvertible> {
    var items: [T]
    func render() -> String {
        func one(_ x: T) -> String { "[\(x)]" }
        return items.map { one($0) }.joined()
    }
}
print(biggest([3, 9, 2]), biggest(["b", "a"]), Box(items: [1, 2]).render())
struct Tree<T: Comparable> {
    indirect enum Node { case leaf, node(Node, T, Node) }
    var root: Node = .leaf
    mutating func insert(_ v: T) { root = Tree.ins(root, v) }
    static func ins(_ n: Node, _ v: T) -> Node {
        switch n {
        case .leaf: return .node(.leaf, v, .leaf)
        case let .node(l, x, r): return v < x ? .node(ins(l, v), x, r) : .node(l, x, ins(r, v))
        }
    }
    func inorder() -> [T] {
        func go(_ n: Node) -> [T] { if case let .node(l, x, r) = n { return go(l) + [x] + go(r) }; return [] }
        return go(root)
    }
}
var tr = Tree<Int>(); for v in [5, 2, 8, 1, 9, 3] { tr.insert(v) }
print(tr.inorder())

func opaqueInner<T>(_ value: T) -> Int {
    func inner(_ n: some Equatable) -> Int { 1 }
    return inner(1)
}
print(opaqueInner(0))
func pickBest<C: Sequence>(_ xs: C) -> C.Element? where C.Element: Comparable {
    func best(_ a: C.Element, _ b: C.Element) -> C.Element { a < b ? b : a }
    var r: C.Element? = nil
    for x in xs { r = r.map { best($0, x) } ?? x }
    return r
}
print(pickBest([3, 9, 2])!)
print(pickBest(["b", "z", "a"])!)

func bodyOnly<T>(_ v: T) -> Int {
    func go() -> Int { let x: [T] = [v, v]; return x.count }
    return go() + go()
}
print(bodyOnly("a"))
struct Bag<T> {
    var items: [T]
    func count() -> Int {
        func empty() -> [T] { [] }
        func size() -> Int { let e: [T] = empty(); return items.count + e.count }
        return size()
    }
}
print(Bag(items: [1, 2, 3]).count())
