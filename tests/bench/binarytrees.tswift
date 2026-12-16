// binary-trees: allocate and walk many short-lived trees of class instances (Benchmarks Game).
final class Node {
    let left: Node?
    let right: Node?
    init(left: Node?, right: Node?) {
        self.left = left
        self.right = right
    }
    func check() -> Int {
        if let l = left, let r = right {
            return 1 + l.check() + r.check()
        }
        return 1
    }
}

func tree(_ depth: Int) -> Node {
    if depth == 0 {
        return Node(left: nil, right: nil)
    }
    return Node(left: tree(depth - 1), right: tree(depth - 1))
}

let maxDepth = 18
let stretch = maxDepth + 1
print("stretch tree of depth \(stretch)\t check: \(tree(stretch).check())")
let longLived = tree(maxDepth)
var depth = 4
while depth <= maxDepth {
    let iterations = 1 << (maxDepth - depth + 4)
    var check = 0
    for _ in 0..<iterations {
        check += tree(depth).check()
    }
    print("\(iterations)\t trees of depth \(depth)\t check: \(check)")
    depth += 2
}
print("long lived tree of depth \(maxDepth)\t check: \(longLived.check())")
