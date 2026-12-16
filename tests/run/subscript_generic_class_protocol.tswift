// generic subscripts (#235)
struct Store {
    var data: [String: Int] = ["a": 1]
    subscript<K: Hashable>(_ k: K) -> Int { 7 }
    subscript<T>(wrap x: T) -> [T] { [copy x, x] }
    subscript(key k: String) -> Int {
        get { data[k] ?? 0 }
        set { data[k] = newValue }
    }
}
var st = Store()
st[key: "b"] = 4
st[key: "b"] += 1
print(st[1], st["z"], st[wrap: 2.5], st[key: "a"], st[key: "b"])

struct Bag {
    var items: [String: String] = [:]
    subscript<V: CustomStringConvertible>(name: String, value: V) -> String {
        get { items[name] ?? "-" }
        set { items[name] = "\(value)=\(newValue)" }
    }
}
var bag = Bag()
bag["x", 3] = "three"
print(bag["x", 0], bag["y", 0])

// subscripts declared in a class (#235)
final class Grid {
    var cells: [Int]
    let width: Int
    init(width: Int) {
        self.width = width
        cells = Array(repeating: 0, count: width * width)
    }
    subscript(r: Int, c: Int) -> Int {
        get { cells[r * width + c] }
        set { cells[r * width + c] = newValue }
    }
    subscript(i: Int) -> Int { cells[i] }
    func fillDiagonal(_ v: Int) {
        for i in 0..<width { self[i, i] = v }
    }
    var corner: Int {
        get { self[0, 0] }
        set { self[0, 0] = newValue }
    }
}
let g = Grid(width: 3)
g[1, 2] = 5
g[1, 2] += 1
g.fillDiagonal(9)
g.corner = 1
print(g[1, 2], g[2, 2], g[5], g.corner, g.cells)
let alias = copy g
alias[0, 1] = 7
print(g[0, 1])

// a multi-index subscript through a protocol requirement (#235)
protocol Matrix {
    subscript(r: Int, c: Int) -> Double { get set }
}
struct M: Matrix {
    var v = [0.0, 0.0, 0.0, 0.0]
    subscript(r: Int, c: Int) -> Double {
        get { v[r * 2 + c] }
        set { v[r * 2 + c] = newValue }
    }
}
func bump<X: Matrix>(_ m: inout X) { m[1, 0] += 1.5 }
func read(_ x: some Matrix) -> Double { x[1, 0] }
func trace(_ x: any Matrix) -> Double { x[0, 0] + x[1, 1] }
var m = M()
bump(&m)
m[1, 1] = 2
print(m[1, 0], read(copy m), trace(m))
