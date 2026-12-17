// Custom, failable and defaulted initializers.
struct Celsius {
    var degrees: Double

    init(_ degrees: Double) {
        self.degrees = degrees
    }

    init(fahrenheit f: Double) {
        degrees = (f - 32) * 5 / 9
    }

    init?(text: String) {
        guard let v = Double(text) else { return nil }
        self.degrees = v
    }
}

print(Celsius(25).degrees)
print(Celsius(fahrenheit: 212).degrees)
if let c = Celsius(text: "12.5") {
    print(c.degrees)
}
print(Celsius(text: "abc") == nil)

struct Grid {
    let rows: Int, cols: Int
    var cells: [Int]

    init(rows: Int, cols: Int, fill: Int = 0) {
        self.rows = rows
        self.cols = cols
        cells = Array(repeating: fill, count: rows * cols)
    }

    func at(_ r: Int, _ c: Int) -> Int { cells[r * cols + c] }

    mutating func set(_ r: Int, _ c: Int, _ v: Int) {
        cells[r * cols + c] = v
    }
}

var g = Grid(rows: 2, cols: 3)
g.set(1, 2, 9)
print(g.cells, g.at(1, 2), g.at(0, 0))
let g2 = Grid(rows: 1, cols: 2, fill: 5)
print(g2.cells)

struct Counter {
    private(set) var value = 0
    let step: Int

    init(step: Int = 1) {
        self.step = step
    }

    mutating func tick() {
        value += step
    }
}

var c = Counter(step: 5)
c.tick()
c.tick()
print(c.value)
var d = Counter()
d.tick()
print(d.value)
