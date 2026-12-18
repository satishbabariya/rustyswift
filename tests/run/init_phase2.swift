// A struct initializer that uses `self` once its stored properties are set
struct Counter: CustomStringConvertible {
    var count: Int
    var history: [Int] = []
    var doubled: Int {
        get { count * 2 }
        set { count = newValue / 2 }
    }
    init(start: Int) {
        count = start
        record()
        bump(by: 3)
        print("made", self)
    }
    init(half: Int) {
        count = 0
        self.doubled = half * 4
        record()
    }
    init?(text: String) {
        guard let v = Int(text) else { return nil }
        count = v
        if !isValid { return nil }
        record()
    }
    var isValid: Bool { count >= 0 }
    mutating func record() { history.append(count) }
    mutating func bump(by n: Int) { count += n; record() }
    var description: String { "Counter(\(count), \(history))" }
}
let c = Counter(start: 2)
print(c.count, c.history)
print(Counter(half: 5))
print(Counter(text: "7") as Any, Counter(text: "-1") as Any, Counter(text: "x") as Any)
// closures after the first use of `self` (a `precondition`'s autoclosure, `map`)
struct Grid {
    var cols: Int
    var cells: [Int] = []
    init(cols: Int, rows: [[Int]]) {
        self.cols = cols
        describe()
        for row in rows {
            precondition(row.count == cols, "ragged")
            cells.append(contentsOf: row.map { $0 * cols })
        }
    }
    func describe() { print("grid of", cols) }
    func row(_ i: Int) -> [Int] { Array(cells[i * cols ..< (i + 1) * cols]) }
}
let g = Grid(cols: 2, rows: [[1, 2], [3, 4]])
print(g.row(1))
