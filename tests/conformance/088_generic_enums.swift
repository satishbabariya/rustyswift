// Ownership: `switch self` binds payloads as borrows in rustyswift, so they are passed on as `copy l` (valid Swift 5.9+).
// Generic enums: an Either with map/fold, and a persistent binary search tree as an indirect
// generic enum with insert, contains, in-order traversal and height.
enum Either<L, R> {
    case left(L)
    case right(R)

    func mapRight<T>(_ f: (R) -> T) -> Either<L, T> {
        switch self {
        case .left(let l): return .left(copy l)
        case .right(let r): return .right(f(copy r))
        }
    }

    func fold<T>(_ onLeft: (L) -> T, _ onRight: (R) -> T) -> T {
        switch self {
        case .left(let l): return onLeft(copy l)
        case .right(let r): return onRight(copy r)
        }
    }
}

func parse(_ s: String) -> Either<String, Int> {
    if let n = Int(s) {
        return .right(n)
    }
    return .left("bad: " + s)
}

indirect enum Tree<T: Comparable> {
    case leaf
    case node(Tree<T>, T, Tree<T>)

    func inserting(_ x: T) -> Tree<T> {
        switch self {
        case .leaf:
            return .node(.leaf, x, .leaf)
        case let .node(l, v, r):
            if x < v {
                return .node(l.inserting(x), v, r)
            } else if x > v {
                return .node(l, v, r.inserting(x))
            }
            return self
        }
    }

    func contains(_ x: T) -> Bool {
        switch self {
        case .leaf:
            return false
        case let .node(l, v, r):
            if x == v { return true }
            return x < v ? l.contains(x) : r.contains(x)
        }
    }

    func inOrder() -> [T] {
        switch self {
        case .leaf:
            return []
        case let .node(l, v, r):
            return l.inOrder() + [v] + r.inOrder()
        }
    }

    var height: Int {
        switch self {
        case .leaf:
            return 0
        case let .node(l, _, r):
            return 1 + max(l.height, r.height)
        }
    }
}

for s in ["12", "x", "-7"] {
    let e = parse(s).mapRight { $0 * 2 }
    print(e.fold({ "L(\($0))" }, { "R(\($0))" }))
}
let doubled: Either<String, Int> = .right(21)
switch doubled.mapRight({ $0 * 2 }) {
case .left(let msg): print("left", msg)
case .right(let n) where n > 40: print("big right", n)
case .right(let n): print("right", n)
}

var tree = Tree<Int>.leaf
for x in [50, 30, 70, 20, 40, 60, 80, 30, 65] {
    tree = tree.inserting(x)
}
print(tree.inOrder())
print(tree.height, tree.contains(65), tree.contains(66))
var words = Tree<String>.leaf
for w in ["m", "c", "x", "a", "e"] {
    words = words.inserting(w)
}
print(words.inOrder(), words.height)
