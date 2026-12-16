// A persistent binary search tree built from an indirect enum.
indirect enum Tree {
    case leaf
    case node(Tree, Int, Tree)

    func inserting(_ v: Int) -> Tree {
        switch self {
        case .leaf:
            return .node(.leaf, v, .leaf)
        case let .node(l, x, r):
            if v < x { return .node(l.inserting(v), x, r) }
            if v > x { return .node(l, x, r.inserting(v)) }
            return .node(l, x, r)
        }
    }

    func inorder() -> [Int] {
        switch self {
        case .leaf: return []
        case let .node(l, x, r): return l.inorder() + [x] + r.inorder()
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
        case .leaf:
            return false
        case let .node(l, x, r):
            if v == x { return true }
            return v < x ? l.contains(v) : r.contains(v)
        }
    }
}

var t = Tree.leaf
for v in [50, 30, 70, 20, 40, 60, 80, 30] {
    t = t.inserting(v)
}
print(t.inorder())
print(t.height)
print(t.contains(60), t.contains(65))
