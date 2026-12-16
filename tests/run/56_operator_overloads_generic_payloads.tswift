// #144: one operator overloaded by operand types
struct V: Equatable {
    var x: Int
    var y: Int
    static func * (v: V, k: Int) -> V { V(x: v.x * k, y: v.y * k) }
    static func * (k: Int, v: V) -> V { V(x: v.x * k, y: v.y * k) }
    static func * (a: V, b: V) -> Int { a.x * b.x + a.y * b.y }
    static func + (a: V, b: V) -> V { V(x: a.x + b.x, y: a.y + b.y) }
    static func + (a: V, k: Int) -> V { V(x: a.x + k, y: a.y + k) }
}
let v = V(x: 1, y: 2)
let w = V(x: 3, y: 4)
print((v * 3).x, (2 * v).y, v * w, (v + w).x, (v + 10).y)
let vs = [v, w]
print(vs.map { $0 * $0 }, vs.map { $0 * 2 }.map { $0.x }, vs.reduce(V(x: 0, y: 0), +) == V(x: 4, y: 6))

// #182: a generic value stored by a standard-library call stays usable
indirect enum Tree<T: Comparable> {
    case empty
    case node(Tree<T>, T, Tree<T>)

    func inserting(_ v: T) -> Tree<T> {
        switch self {
        case .empty: return .node(.empty, v, .empty)
        case let .node(l, x, r):
            if v < x { return .node(l.inserting(v), x, r) }
            return .node(l, x, r.inserting(v))
        }
    }
    func inOrder() -> [T] {
        switch self {
        case .empty: return []
        case let .node(l, x, r):
            var out = l.inOrder()
            out.append(x)
            if x < x { out.append(x) }
            return out + r.inOrder()
        }
    }
}
func keep<T: Comparable>(_ xs: [T], _ x: T) -> [T] {
    var out: [T] = []
    out.append(x)
    for e in xs where e > x { out.append(e) }
    return out
}
var t = Tree<String>.empty
for s in ["m", "c", "x", "a"] { t = t.inserting(s) }
print(t.inOrder(), keep([3, 9, 1, 7], 4))
