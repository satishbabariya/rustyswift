// `any P` with subscript and `async` requirements
protocol Grid<Cell> {
    associatedtype Cell
    subscript(i: Int) -> Cell { get set }
    func fetch() async -> Cell
    var size: Int { get }
}
struct G: Grid {
    var cells: [String]
    subscript(i: Int) -> String { get { cells[i] } set { cells[i] = newValue } }
    func fetch() async -> String { cells[0] }
    var size: Int { cells.count }
}
func size<T: Grid>(_ g: T) -> Int { g.size }
let g: any Grid = G(cells: ["a", "b"])
print(g[1], g.size, size(g), await g.fetch())
var t: any Grid<String> = G(cells: ["x"])
t[0] = "y"
print(t[0].uppercased(), await t.fetch())
