// `lazy var`: computed on the first read, then stored
var computed = 0
func expensive(_ n: Int) -> Int { computed += 1; return n * n }

struct Report {
    let rows: [Int]
    lazy var total: Int = rows.reduce(0, +)
    lazy var label = "report"
    lazy var squares: [Int] = { rows.map { expensive($0) } }()
}
var r = Report(rows: [1, 2, 3])
print(computed)
print(r.squares, r.squares, computed)
print(r.total, r.label)
r.total = 100
print(r.total)

class Node {
    let name: String
    weak var parent: Node?
    init(_ name: String, parent: Node? = nil) { self.name = name; self.parent = parent }
    lazy var depth: Int = { parent.map { $0.depth + 1 } ?? 0 }()
    lazy var path: String = parent.map { "\($0.path)/\(name)" } ?? name
}
let a = Node("a")
let b = Node("b", parent: a)
let c = Node("c", parent: b)
print(c.depth, c.path, a.depth)
c.depth = 7
print(c.depth)

// `??` with an optional right-hand side is optional
let first: [Int] = []
let second = [5]
let pick: Int? = first.first ?? second.first
print(pick ?? -1, first.first ?? nil ?? 9)

// the storage prints as Swift prints it
struct Square { let n: Int; lazy var area: Int = n * n }
var sq = Square(n: 3)
print(sq)
_ = sq.area
print(sq)

// a class's lazy property is computed once, in its object
final class Cache {
    var n = 2
    lazy var square: Int = { print("computing"); return n * n }()
}
let cache = Cache()
print(cache.square, cache.square)
cache.square = 10
print(cache.square)
