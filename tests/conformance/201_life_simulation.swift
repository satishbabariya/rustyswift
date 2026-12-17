// Simulation: Conway's Game of Life on a small bounded grid stored as [[Bool]], running a
// blinker and a glider for several generations and reporting live-cell counts.
// Ownership: the next generation starts from `copy cells` (valid Swift 5.9+).
struct Life {
    var cells: [[Bool]]
    let rows: Int
    let cols: Int

    init(rows: Int, cols: Int, alive: [(Int, Int)]) {
        self.rows = rows
        self.cols = cols
        cells = Array(repeating: Array(repeating: false, count: cols), count: rows)
        for (r, c) in alive {
            cells[r][c] = true
        }
    }

    func neighbours(_ r: Int, _ c: Int) -> Int {
        var n = 0
        for dr in -1...1 {
            for dc in -1...1 {
                if dr == 0 && dc == 0 {
                    continue
                }
                let rr = r + dr
                let cc = c + dc
                if rr >= 0 && rr < rows && cc >= 0 && cc < cols && cells[rr][cc] {
                    n += 1
                }
            }
        }
        return n
    }

    mutating func step() {
        var next = copy cells
        for r in 0..<rows {
            for c in 0..<cols {
                let n = neighbours(r, c)
                next[r][c] = cells[r][c] ? (n == 2 || n == 3) : n == 3
            }
        }
        cells = next
    }

    var population: Int {
        cells.reduce(0) { acc, row in acc + row.filter { $0 }.count }
    }

    func render() -> String {
        cells.map { row in String(row.map { $0 ? Character("#") : Character(".") }) }
            .joined(separator: "\n")
    }
}

var blinker = Life(rows: 5, cols: 5, alive: [(2, 1), (2, 2), (2, 3)])
print(blinker.render())
blinker.step()
print("--")
print(blinker.render())
blinker.step()
print(blinker.cells[2][1], blinker.cells[1][2], blinker.population)

var glider = Life(rows: 6, cols: 6, alive: [(0, 1), (1, 2), (2, 0), (2, 1), (2, 2)])
var counts: [Int] = []
for _ in 0..<4 {
    glider.step()
    counts.append(glider.population)
}
print(counts)
print(glider.render())
