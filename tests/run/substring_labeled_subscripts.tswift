// `Substring` as a type name (#356), and subscripts that differ only in their labels (#357).
func words(_ s: String) -> [Substring] { s.split(separator: " ") }
let w: Substring = "abc".dropFirst()
let parts = words("a bc d")
print(parts, parts.count, w, String(w))
var s: Substring? = nil
s = parts.first
print(s!)

struct Grid {
    var cells: [Int]
    let width: Int
    subscript(i: Int) -> Int {
        get { cells[i] }
        set { cells[i] = newValue }
    }
    subscript(row r: Int, col c: Int) -> Int { cells[r * width + c] }
    subscript(row r: Int) -> [Int] { Array(cells[(r * width)..<((r + 1) * width)]) }
    subscript(col c: Int) -> [Int] { stride(from: c, to: cells.count, by: width).map { cells[$0] } }
}
var g = Grid(cells: [1, 2, 3, 4, 5, 6], width: 3)
g[0] = 10
print(g[0], g[row: 1], g[col: 2], g[row: 1, col: 1])
