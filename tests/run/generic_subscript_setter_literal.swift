// `g[0, 0] = 1` on a `Grid<Double>`: the subscript's `T` is the receiver's argument
struct Grid<T> {
    var cells: [T]
    let w: Int
    init(w: Int, h: Int, fill: T) { self.w = w; cells = Array(repeating: fill, count: w * h) }
    subscript(x: Int, y: Int) -> T {
        get { cells[y * w + x] }
        set { cells[y * w + x] = newValue }
    }
}
var g = Grid(w: 2, h: 1, fill: 2.5)
g[0, 0] = 1
print(g.cells)
var b = Grid(w: 1, h: 1, fill: [1.5])
b[0, 0] = [2]
print(b.cells)
