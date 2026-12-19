// members of `extension Grid where T: Numeric` see the requirement: `0` is a `T`
struct Grid<T> {
    var cells: [T]
}
extension Grid where T: Numeric {
    var sum: T { cells.reduce(0, +) }
    func total() -> T { cells.reduce(0) { $0 + $1 } }
    func firstPlusZero() -> T { let x: T = 0; return x + cells[0] }
}
func sumAll<T: Numeric>(_ xs: [T]) -> T { xs.reduce(0, +) }
print(Grid(cells: [1, 2, 3]).sum, Grid(cells: [1.5, 2]).total(), sumAll([4, 5]))
print(Grid(cells: [7, 1]).firstPlusZero())
