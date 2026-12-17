// Conway's Game of Life on a small torus: a glider moves one cell diagonally every 4 steps.
struct Life {
    var cells: [[Bool]]
    let rows: Int
    let cols: Int

    init(_ pattern: [String]) {
        rows = pattern.count
        cols = pattern[0].count
        cells = pattern.map { line in line.map { $0 == "#" } }
    }

    func neighbors(_ r: Int, _ c: Int) -> Int {
        var n = 0
        for dr in -1...1 {
            for dc in -1...1 {
                if dr == 0 && dc == 0 { continue }
                let rr = (r + dr + rows) % rows
                let cc = (c + dc + cols) % cols
                if cells[rr][cc] { n += 1 }
            }
        }
        return n
    }

    mutating func step() {
        var next = Array(repeating: Array(repeating: false, count: cols), count: rows)
        for r in 0..<rows {
            for c in 0..<cols {
                let n = neighbors(r, c)
                next[r][c] = cells[r][c] ? (n == 2 || n == 3) : n == 3
            }
        }
        cells = next
    }

    func render() -> String {
        cells.map { row in row.map { $0 ? "#" : "." }.joined() }.joined(separator: "\n")
    }

    var population: Int {
        cells.reduce(0) { total, row in total + row.filter { $0 }.count }
    }
}

var life = Life(["......", "..#...", "...#..", ".###..", "......", "......"])
print(life.render())
print("population: \(life.population)")
life.step()
print("--")
print(life.render())
for _ in 0..<3 {
    life.step()
}
print("--")
print(life.render())
print("population: \(life.population)")
