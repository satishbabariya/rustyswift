indirect enum Tree { case leaf(Int), node(Tree, Tree) }
func sum(x t: Tree?) -> Int {
    switch t {
    case .leaf(let v): return v
    case .node(let l, let r): return sum(l) + sum(r)
    case nil: return 0
    }
}
print(sum(.node(.leaf(1), .node(.leaf(2), .leaf(3)))), sum(nil))
