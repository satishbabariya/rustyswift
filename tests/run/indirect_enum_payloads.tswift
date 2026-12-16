// indirect enum payloads are shared Rc pointers (only payloads that can hold the enum); pattern
// bindings are still copies, by value and by reference, nested and in `for case` (#311).
indirect enum Tree: Equatable {
    case leaf(name: String, weight: Int)
    case node(Tree, Tree)
    case tagged(String, Tree?)
}

func total(_ t: borrowing Tree) -> Int {
    switch t {
    case .leaf(_, let w): return w
    case .node(let l, let r): return total(l) + total(r)
    case .tagged(_, let inner?): return total(inner)
    case .tagged(_, nil): return 0
    }
}

func names(_ t: Tree) -> [String] {
    switch t {
    case .leaf(let name, _): return [name]
    case .node(.leaf(let a, _), .leaf(let b, _)): return [a + "&" + b]
    case .node(let l, let r): return names(l) + names(r)
    case .tagged(let tag, let inner?): return [tag] + names(inner)
    case .tagged(let tag, nil): return [tag]
    }
}

extension Tree {
    var label: String {
        switch self {
        case .leaf(let name, _): return name
        case .node(.tagged(let tag, _), _): return "node:" + tag
        case .node: return "node"
        case .tagged(let tag, _): return tag
        }
    }
}

let small = Tree.node(.leaf(name: "a", weight: 1), .leaf(name: "b", weight: 2))
let big = Tree.node(.tagged("t", copy small), .node(copy small, .leaf(name: "c", weight: 4)))
print(total(big), names(copy big), big.label, small.label)

// a by-value nested match binds copies of strings and subtrees
if case .node(.tagged(var tag, let sub?), _) = big {
    tag += "!"
    print(tag, total(sub))
}
// the original is unchanged, and copies compare equal
let again = copy big
print(again == big, names(again).count)

let forest: [Tree] = [copy small, .tagged("x", nil), .node(.leaf(name: "d", weight: 7), .tagged("y", .leaf(name: "e", weight: 1)))]
for case .node(.leaf(let name, let w), _) in borrow forest {
    print("left leaf", name, w)
}
for case .tagged(let tag, let inner) in forest {
    print("tagged", tag, inner == nil)
}
print(small)
