// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Chained subscripts on classes whose subscripts return a class or an array (#403).
final class Q { subscript(i: Int) -> Q { self }; var n = 2 }
print(Q()[0][1].n)
let q = Q()
print(q[0][1][2].n)

final class Grid {
    var cells: [[Int]] = [[1, 2], [3, 4]]
    subscript(r: Int) -> [Int] { cells[r] }
    subscript(r: Int, c: Int) -> Int {
        get { cells[r][c] }
        set { cells[r][c] = newValue }
    }
}

class Node {
    var n: Int
    var kids: [Node] = []
    init(_ n: Int) { self.n = n }
    subscript(i: Int) -> Node {
        get { kids[i] }
        set { kids[i] = newValue }
    }
}

final class Leaf: Node {}

let g = Grid()
print(g[1][0], g[0][1])
g[1, 1] = 9
print(g[1][1], g[1, 1])

let root = Node(0)
root.kids = [Node(1), Leaf(2)]
root[0].kids = [Node(10), Node(11)]
print(root[0][1].n)
root[0][1].n = 42
print(root[0][1].n)
root[0][0] = Leaf(7)
print(root[0][0].n, root[0][0] is Leaf, root[1] is Leaf)
let k = root[0][0]
print(k.n)
struct Box { var v: Int; subscript(i: Int) -> Int { v + i } }
var bs = [Box(v: 1)]
print(bs[0][2])
