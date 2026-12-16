// Sudoku: parse a grid from a string, validate rows/columns/boxes with sets, compute
// candidates, and solve by backtracking with the most-constrained-cell heuristic.
// Ownership: the puzzle text is parsed twice, so the first parse gets a `copy` (valid Swift 5.9+).
struct Sudoku: CustomStringConvertible {
    var cells: [[Int]]

    init?(_ text: String) {
        let digits = text.compactMap { ch -> Int? in
            if ch == "." { return 0 }
            return ch.wholeNumberValue
        }
        guard digits.count == 81 else { return nil }
        cells = stride(from: 0, to: 81, by: 9).map { Array(digits[$0..<$0 + 9]) }
    }

    func row(_ r: Int) -> [Int] { cells[r] }
    func column(_ c: Int) -> [Int] { cells.map { $0[c] } }
    func box(_ b: Int) -> [Int] {
        let r0 = (b / 3) * 3
        let c0 = (b % 3) * 3
        var out: [Int] = []
        for r in r0..<r0 + 3 {
            out += cells[r][c0..<c0 + 3]
        }
        return out
    }

    func conflicts() -> [String] {
        func dupes(_ xs: [Int]) -> [Int] {
            var seen = Set<Int>()
            var d = Set<Int>()
            for x in xs where x != 0 {
                if !seen.insert(x).inserted { d.insert(x) }
            }
            return d.sorted()
        }
        var out: [String] = []
        for i in 0..<9 {
            for v in dupes(row(i)) { out.append("row \(i) has two \(v)s") }
            for v in dupes(column(i)) { out.append("column \(i) has two \(v)s") }
            for v in dupes(box(i)) { out.append("box \(i) has two \(v)s") }
        }
        return out
    }

    func candidates(_ r: Int, _ c: Int) -> [Int] {
        if cells[r][c] != 0 { return [] }
        let used = Set(row(r) + column(c) + box((r / 3) * 3 + c / 3))
        return (1...9).filter { !used.contains($0) }
    }

    var emptyCount: Int { cells.reduce(0) { $0 + $1.filter { $0 == 0 }.count } }

    mutating func solve(_ stats: inout (guesses: Int, backtracks: Int)) -> Bool {
        var best: (r: Int, c: Int, cands: [Int])? = nil
        for r in 0..<9 {
            for c in 0..<9 where cells[r][c] == 0 {
                let cands = candidates(r, c)
                if cands.isEmpty { return false }
                if best == nil || cands.count < best!.cands.count {
                    best = (r, c, cands)
                }
            }
        }
        guard let (r, c, cands) = best else { return true }
        for v in cands {
            cells[r][c] = v
            stats.guesses += 1
            if solve(&stats) { return true }
            stats.backtracks += 1
        }
        cells[r][c] = 0
        return false
    }

    var description: String {
        var lines: [String] = []
        for (i, row) in cells.enumerated() {
            if i > 0 && i % 3 == 0 { lines.append("------+-------+------") }
            var parts: [String] = []
            for g in 0..<3 {
                parts.append(row[g * 3..<g * 3 + 3].map { $0 == 0 ? "." : String($0) }.joined(separator: " "))
            }
            lines.append(parts.joined(separator: " | "))
        }
        return lines.joined(separator: "\n")
    }
}

let puzzle = """
53..7....
6..195...
.98....6.
8...6...3
4..8.3..1
7...2...6
.6....28.
...419..5
....8..79
"""

guard var s = Sudoku(copy puzzle) else { fatalError("bad puzzle") }
print("empty:", s.emptyCount, "conflicts:", s.conflicts())
print("candidates at (0,2):", s.candidates(0, 2))
print("candidates at (4,4):", s.candidates(4, 4))
var stats = (guesses: 0, backtracks: 0)
let solved = s.solve(&stats)
print("solved:", solved, "empty:", s.emptyCount, "conflicts:", s.conflicts().count)
print(s)
print("row sums:", (0..<9).map { s.row($0).reduce(0, +) })
print("diagonal:", (0..<9).map { String(s.cells[$0][$0]) }.joined())

var broken = Sudoku(puzzle)!
broken.cells[0][2] = 5
broken.cells[8][0] = 7
print(broken.conflicts())
print(Sudoku("123") == nil ? "short input rejected" : "accepted")
