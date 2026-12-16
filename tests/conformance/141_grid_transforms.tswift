// Grid transforms on [[Int]]: transpose, rotate clockwise, flip, spiral order, and
// neighbour sums, checking value semantics of the nested arrays along the way.
// Ownership: the helpers take `borrowing` grids and mutable copies are made with `copy`
// (valid Swift 5.9+).
func transpose(_ g: borrowing [[Int]]) -> [[Int]] {
    guard let first = g.first else { return [] }
    return (0..<first.count).map { c in g.map { $0[c] } }
}

func rotateClockwise(_ g: borrowing [[Int]]) -> [[Int]] {
    transpose(g.reversed())
}

func flipHorizontal(_ g: borrowing [[Int]]) -> [[Int]] {
    g.map { $0.reversed() }
}

func spiral(_ g: borrowing [[Int]]) -> [Int] {
    var out: [Int] = []
    var top = 0, bottom = g.count - 1
    var left = 0, right = (g.first?.count ?? 0) - 1
    while top <= bottom && left <= right {
        for c in left...right { out.append(g[top][c]) }
        top += 1
        if top <= bottom {
            for r in top...bottom { out.append(g[r][right]) }
        }
        right -= 1
        if top <= bottom && left <= right {
            for c in stride(from: right, through: left, by: -1) { out.append(g[bottom][c]) }
            bottom -= 1
        }
        if left <= right && top <= bottom {
            for r in stride(from: bottom, through: top, by: -1) { out.append(g[r][left]) }
            left += 1
        }
    }
    return out
}

func neighbourSums(_ g: borrowing [[Int]]) -> [[Int]] {
    let rows = g.count
    let cols = g[0].count
    var out = Array(repeating: Array(repeating: 0, count: cols), count: rows)
    for r in 0..<rows {
        for c in 0..<cols {
            for dr in -1...1 {
                for dc in -1...1 where !(dr == 0 && dc == 0) {
                    let nr = r + dr, nc = c + dc
                    if nr >= 0 && nr < rows && nc >= 0 && nc < cols {
                        out[r][c] += g[nr][nc]
                    }
                }
            }
        }
    }
    return out
}

let grid = [
    [1, 2, 3, 4],
    [5, 6, 7, 8],
    [9, 10, 11, 12],
]
print(transpose(grid))
print(rotateClockwise(grid))
print(flipHorizontal(grid))
print(spiral(grid))
print(spiral([[1, 2], [3, 4], [5, 6]]), spiral([[7]]), spiral([]))
print(neighbourSums(grid))
var four = copy grid
for _ in 0..<4 {
    four = rotateClockwise(four)
}
print(four == grid, rotateClockwise(rotateClockwise(grid)) == flipHorizontal(grid.reversed()))
var copyGrid = copy grid
copyGrid[1][1] = 0
print(grid[1], copyGrid[1])
