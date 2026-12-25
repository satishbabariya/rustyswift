struct Matrix<T: Numeric> {
    var rows: [[T]]
    init(_ rows: [[T]]) { self.rows = rows }
    static func identity(_ n: Int) -> Matrix<T> { Matrix((0..<n).map { i in (0..<n).map { $0 == i ? 1 : 0 } }) }
    var transposed: Matrix { Matrix(rows.isEmpty ? [] : (0..<rows[0].count).map { c in rows.map { $0[c] } }) }
    static func * (a: Matrix, b: Matrix) -> Matrix {
        let bt = b.transposed.rows
        return Matrix(a.rows.map { r in bt.map { col in zip(r, col).map(*).reduce(0, +) } })
    }
}
let m = Matrix([[1, 2], [3, 4]])
print((m * Matrix<Int>.identity(2)).rows, m.transposed.rows, (m * m).rows)
let fm = Matrix([[0.5, 0], [0, 2.0]])
print((fm * fm).rows)
func ones<T: Numeric>(_ n: Int) -> [T] { (0..<n).map { _ in 1 } }
func eye<T: Numeric>(_ n: Int) -> [[T]] { (0..<n).map { i in (0..<n).map { $0 == i ? 1 : 0 } } }
let a: [Double] = ones(2)
let b: [[Int]] = eye(2)
print(a, b)
