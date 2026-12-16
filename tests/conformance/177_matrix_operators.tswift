// A small matrix type: a two-index subscript with get and set, static + and * operators taking
// borrowed operands, an identity constructor, transpose, Equatable, and a description.
// Ownership: the operators take `borrowing` operands and the transpose starts from `copy data`
// (valid Swift 5.9+).
struct Matrix: CustomStringConvertible, Equatable {
    let rows: Int
    let cols: Int
    var data: [Int]

    static func identity(_ n: Int) -> Matrix {
        var m = Matrix(rows: n, cols: n, data: Array(repeating: 0, count: n * n))
        for i in 0..<n {
            m[i, i] = 1
        }
        return m
    }

    subscript(r: Int, c: Int) -> Int {
        get { data[r * cols + c] }
        set { data[r * cols + c] = newValue }
    }

    var transposed: Matrix {
        var out = Matrix(rows: cols, cols: rows, data: copy data)
        for r in 0..<rows {
            for c in 0..<cols {
                out[c, r] = self[r, c]
            }
        }
        return out
    }

    static func + (a: borrowing Matrix, b: borrowing Matrix) -> Matrix {
        Matrix(rows: a.rows, cols: a.cols, data: zip(a.data, b.data).map { $0 + $1 })
    }

    static func * (a: borrowing Matrix, b: borrowing Matrix) -> Matrix {
        var out = Matrix(rows: a.rows, cols: b.cols, data: Array(repeating: 0, count: a.rows * b.cols))
        for i in 0..<a.rows {
            for j in 0..<b.cols {
                var sum = 0
                for k in 0..<a.cols {
                    sum += a[i, k] * b[k, j]
                }
                out[i, j] = sum
            }
        }
        return out
    }

    var description: String {
        (0..<rows).map { r in (0..<cols).map { String(self[r, $0]) }.joined(separator: " ") }.joined(separator: " / ")
    }
}

let a = Matrix(rows: 2, cols: 3, data: [1, 2, 3, 4, 5, 6])
let b = a.transposed
print(a)
print(b)
print(a * b)
var c = Matrix.identity(2)
c[0, 1] = 5
print(c, (a * b) * Matrix.identity(2) == a * b)
print(c + c)
