// Two-dimensional arrays: spiral traversal with shrinking bounds and stride loops, rotating a
// square matrix 90 degrees clockwise, diagonal sums, and row and column totals.
// Ownership: the grid functions borrow their argument (valid Swift 5.9+).
func spiral(_ m: borrowing [[Int]]) -> [Int] {
    var out: [Int] = []
    var top = 0
    var bottom = m.count - 1
    var left = 0
    var right = m[0].count - 1
    while top <= bottom && left <= right {
        for c in stride(from: left, through: right, by: 1) {
            out.append(m[top][c])
        }
        top += 1
        for r in stride(from: top, through: bottom, by: 1) {
            out.append(m[r][right])
        }
        right -= 1
        if top <= bottom {
            for c in stride(from: right, through: left, by: -1) {
                out.append(m[bottom][c])
            }
            bottom -= 1
        }
        if left <= right {
            for r in stride(from: bottom, through: top, by: -1) {
                out.append(m[r][left])
            }
            left += 1
        }
    }
    return out
}

func rotated(_ m: borrowing [[Int]]) -> [[Int]] {
    let n = m.count
    var out = Array(repeating: Array(repeating: 0, count: n), count: n)
    for r in 0..<n {
        for c in 0..<n {
            out[c][n - 1 - r] = m[r][c]
        }
    }
    return out
}

let square = [[1, 2, 3], [4, 5, 6], [7, 8, 9]]
let wide = [[1, 2, 3, 4], [5, 6, 7, 8], [9, 10, 11, 12]]
print(spiral(square))
print(spiral(wide))
print(spiral([[1], [2], [3]]))
print(rotated(square))
let n = square.count
let main = (0..<n).map { square[$0][$0] }.reduce(0, +)
let anti = (0..<n).map { square[$0][n - 1 - $0] }.reduce(0, +)
print(main, anti)
print(square.map { $0.reduce(0, +) }, (0..<n).map { c in square.map { $0[c] }.reduce(0, +) })
