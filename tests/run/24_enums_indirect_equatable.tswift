indirect enum Expr {
    case num(Int)
    case add(Expr, Expr)
    case neg(Expr)
}
func eval(_ e: Expr) -> Int {
    switch e {
    case .num(let n): return n
    case .add(let a, let b): return eval(a) + eval(b)
    case .neg(let x): return -eval(x)
    }
}
enum Tree {
    case leaf
    indirect case node(Tree, Int, Tree)
    func sum() -> Int {
        switch self {
        case .leaf: return 0
        case let .node(l, v, r): return l.sum() + v + r.sum()
        }
    }
}
let e = Expr.add(.num(2), .neg(.num(3)))
print(eval(copy e))
let t = Tree.node(.node(.leaf, 1, .leaf), 2, .leaf)
print(t.sum())
if case .add(let l, _) = e { print(eval(l)) }
enum Dir { case north, south }
let d = Dir.north
print(d == .north, d != .south)
var seen: Set<Dir> = [.north]
print(seen.contains(.south))
