struct Fib: Sequence, IteratorProtocol {
    var a = 0, b = 1
    mutating func next() -> Int? { defer { (a, b) = (b, a + b) }; return a }
}
print(Fib().prefix(10).map { $0 }, Fib().first { $0 > 50 }!)
struct Grid<T>: CustomStringConvertible {
    private var cells: [T]
    let w: Int, h: Int
    init(w: Int, h: Int, fill: T) { self.w = w; self.h = h; cells = Array(repeating: fill, count: w * h) }
    subscript(x: Int, y: Int) -> T {
        get { cells[y * w + x] }
        set { cells[y * w + x] = newValue }
    }
    subscript(row y: Int) -> [T] { Array(cells[(y * w)..<(y * w + w)]) }
    func neighbors(_ x: Int, _ y: Int) -> [(Int, Int)] {
        [(-1, 0), (1, 0), (0, -1), (0, 1)].map { (x + $0.0, y + $0.1) }.filter { $0.0 >= 0 && $0.0 < w && $0.1 >= 0 && $0.1 < h }
    }
    var description: String { (0..<h).map { y in self[row: y].map { "\($0)" }.joined() }.joined(separator: "\n") }
}
var g = Grid(w: 4, h: 3, fill: ".")
g[1, 1] = "#"; g[2, 1] = "#"
print(g)
print(g.neighbors(0, 0).count, g.neighbors(1, 1).count)
func flood(_ g: inout Grid<String>, _ x: Int, _ y: Int) -> Int {
    guard g[x, y] == "." else { return 0 }
    g[x, y] = "~"
    return 1 + g.neighbors(x, y).reduce(0) { $0 + flood(&g, $1.0, $1.1) }
}
print(flood(&g, 0, 0))
print(g)
enum Planet: Int, CaseIterable { case mercury = 1, venus, earth, mars
    var gravity: Double { [0.38, 0.91, 1.0, 0.38][rawValue - 1] }
}
print(Planet.allCases.filter { $0.gravity < 0.5 }, Planet(rawValue: 3) ?? .mars, Planet(rawValue: 9) == nil)
var counter = 0
let incr = { (by: Int) -> Int in counter += by; return counter }
_ = incr(2); _ = incr(3)
print(counter)
func makeAccumulators() -> [() -> Int] {
    var fs: [() -> Int] = []
    for i in 1...3 { var total = 0; fs.append { total += i; return total } }
    return fs
}
let accs = makeAccumulators()
print(accs.map { $0() }, accs.map { $0() })
