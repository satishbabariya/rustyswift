// Validating Sudoku grids: digits parsed with wholeNumberValue, rows, columns and 3x3 boxes
// checked with Set.insert's result, the first conflict reported, and empty cells counted.
// Ownership: the variants start as `copy base` (valid Swift 5.9+).
func parseGrid(_ lines: [String]) -> [[Int]] {
    lines.map { line in line.map { $0 == "." ? 0 : $0.wholeNumberValue! } }
}

func firstConflict(_ g: [[Int]]) -> String? {
    for r in 0..<9 {
        var seen = Set<Int>()
        for c in 0..<9 where g[r][c] != 0 {
            if !seen.insert(g[r][c]).inserted {
                return "row \(r) has \(g[r][c]) twice"
            }
        }
    }
    for c in 0..<9 {
        var seen = Set<Int>()
        for r in 0..<9 where g[r][c] != 0 {
            if !seen.insert(g[r][c]).inserted {
                return "column \(c) has \(g[r][c]) twice"
            }
        }
    }
    for b in 0..<9 {
        let r0 = (b / 3) * 3
        let c0 = (b % 3) * 3
        var seen = Set<Int>()
        for r in r0..<r0 + 3 {
            for c in c0..<c0 + 3 where g[r][c] != 0 {
                if !seen.insert(g[r][c]).inserted {
                    return "box \(b) has \(g[r][c]) twice"
                }
            }
        }
    }
    return nil
}

let base = ["53..7....", "6..195...", ".98....6.", "8...6...3", "4..8.3..1", "7...2...6", ".6....28.", "...419..5", "....8..79"]
var rowBad = copy base
rowBad[0] = "53..7..5."
var colBad = copy base
colBad[2] = "598....6."
var boxBad = copy base
boxBad[1] = "68.195..."
for (name, lines) in [("base", base), ("rowBad", rowBad), ("colBad", colBad), ("boxBad", boxBad)] {
    let empty = lines.map { $0.filter { $0 == "." }.count }.reduce(0, +)
    print(name, firstConflict(parseGrid(lines)) ?? "valid", empty)
}
