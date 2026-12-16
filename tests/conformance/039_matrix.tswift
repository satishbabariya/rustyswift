// Matrix multiplication, transpose, identity and powers over [[Int]].
typealias Matrix = [[Int]]

func multiply(_ a: borrowing Matrix, _ b: borrowing Matrix) -> Matrix {
    let n = a.count, m = b[0].count, k = b.count
    var c = Array(repeating: Array(repeating: 0, count: m), count: n)
    for i in 0..<n {
        for j in 0..<m {
            var s = 0
            for x in 0..<k {
                s += a[i][x] * b[x][j]
            }
            c[i][j] = s
        }
    }
    return c
}

func transpose(_ a: borrowing Matrix) -> Matrix {
    var t: Matrix = []
    for j in 0..<a[0].count {
        var row: [Int] = []
        for i in 0..<a.count {
            row.append(a[i][j])
        }
        t.append(row)
    }
    return t
}

func identity(_ n: Int) -> Matrix {
    (0..<n).map { i in (0..<n).map { j in i == j ? 1 : 0 } }
}

func power(_ m: borrowing Matrix, _ e: Int) -> Matrix {
    var result = identity(m.count)
    for _ in 0..<e {
        result = multiply(result, m)
    }
    return result
}

func render(_ m: borrowing Matrix) -> String {
    m.map { row in row.map { String($0) }.joined(separator: "\t") }.joined(separator: "\n")
}

let a: Matrix = [[1, 2, 3], [4, 5, 6]]
let b: Matrix = [[7, 8], [9, 10], [11, 12]]
let c = multiply(a, b)
for i in 0..<c.count {
    print(c[i])
}
print(transpose(a))
print(multiply(c, identity(2)) == c)
let fibM: Matrix = [[1, 1], [1, 0]]
print(power(fibM, 10))
print(render(transpose(b)))
