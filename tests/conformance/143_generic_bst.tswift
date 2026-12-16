// A persistent binary search tree as a generic indirect enum: insertion returns a new tree,
// the old version is untouched, and traversals, height, min/max and range queries are
// written as recursive functions over the cases.
indirect enum Tree<T: Comparable> {
    case empty
    case node(Tree<T>, T, Tree<T>)

    func inserting(_ v: T) -> Tree<T> {
        switch self {
        case .empty:
            return .node(.empty, v, .empty)
        case let .node(l, x, r):
            if v < x { return .node(l.inserting(v), x, r) }
            if v > x { return .node(l, x, r.inserting(v)) }
            return self
        }
    }

    func contains(_ v: T) -> Bool {
        switch self {
        case .empty: return false
        case let .node(l, x, r):
            return v == x ? true : (v < x ? l.contains(v) : r.contains(v))
        }
    }

    var inOrder: [T] {
        switch self {
        case .empty: return []
        case let .node(l, x, r): return l.inOrder + [x] + r.inOrder
        }
    }

    var preOrder: [T] {
        switch self {
        case .empty: return []
        case let .node(l, x, r): return [x] + l.preOrder + r.preOrder
        }
    }

    var height: Int {
        switch self {
        case .empty: return 0
        case let .node(l, _, r): return 1 + max(l.height, r.height)
        }
    }

    var minimum: T? {
        guard case let .node(l, x, _) = self else { return nil }
        return l.minimum ?? x
    }

    var maximum: T? {
        guard case let .node(_, x, r) = self else { return nil }
        return r.maximum ?? x
    }

    func values(in range: ClosedRange<T>) -> [T] {
        switch self {
        case .empty: return []
        case let .node(l, x, r):
            var out: [T] = []
            if range.lowerBound < x { out += l.values(in: range) }
            if range.contains(x) { out.append(x) }
            if x < range.upperBound { out += r.values(in: range) }
            return out
        }
    }
}

func build<T: Comparable>(_ xs: [T]) -> Tree<T> {
    xs.reduce(Tree<T>.empty) { $0.inserting($1) }
}

let t1 = build([50, 30, 70, 20, 40, 60, 80, 35, 45, 65])
let t2 = t1.inserting(42).inserting(10)
print(t1.inOrder)
print(t2.inOrder)
print(t1.preOrder)
print("heights", t1.height, t2.height, "count", t1.inOrder.count, t2.inOrder.count)
print(t1.contains(42), t2.contains(42), t2.contains(99))
print(t2.minimum!, t2.maximum!, Tree<Int>.empty.minimum == nil)
print(t2.values(in: 33...61))
let words = build(["pear", "apple", "fig", "kiwi", "banana", "apple"])
print(words.inOrder, words.height)
print(words.values(in: "b"..."g"))
