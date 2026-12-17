// A binary search tree as an indirect enum: insertion returning a new tree, in-order traversal,
// height, contains, and a generic-free fold over the tree with closures.
indirect enum Tree {
    case leaf
    case node(Tree, Int, Tree)

    func inserting(_ v: Int) -> Tree {
        switch self {
        case .leaf:
            return .node(.leaf, v, .leaf)
        case let .node(l, x, r):
            if v < x {
                return .node(l.inserting(v), x, r)
            }
            if v > x {
                return .node(l, x, r.inserting(v))
            }
            return .node(l, x, r)
        }
    }

    var inOrder: [Int] {
        switch self {
        case .leaf: return []
        case let .node(l, x, r): return l.inOrder + [x] + r.inOrder
        }
    }

    var height: Int {
        switch self {
        case .leaf: return 0
        case let .node(l, _, r): return 1 + max(l.height, r.height)
        }
    }

    func contains(_ v: Int) -> Bool {
        switch self {
        case .leaf: return false
        case let .node(l, x, r): return v == x ? true : (v < x ? l.contains(v) : r.contains(v))
        }
    }

    func fold(_ leafValue: Int, _ f: (Int, Int, Int) -> Int) -> Int {
        switch self {
        case .leaf: return leafValue
        case let .node(l, x, r): return f(l.fold(leafValue, f), x, r.fold(leafValue, f))
        }
    }
}

var t = Tree.leaf
for v in [50, 30, 70, 20, 40, 60, 80, 30, 65] {
    t = t.inserting(v)
}
print(t.inOrder)
print(t.height, t.contains(65), t.contains(66))
print(t.fold(0) { $0 + $1 + $2 }, t.fold(0) { l, _, r in l + 1 + r })
print(t.fold(Int.min) { max($0, $1, $2) })
