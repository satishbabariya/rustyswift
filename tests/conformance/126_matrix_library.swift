// A small matrix library: a generic-free Int matrix with operators (+, -, *, scalar *, ==),
// subscripts with two indices, transpose, identity, power by squaring, determinant by
// cofactor expansion, and a printable description.
struct Matrix: Equatable, CustomStringConvertible {
    let rows: Int
    let cols: Int
    var data: [Int]

    init(rows: Int, cols: Int, fill: Int = 0) {
        self.rows = rows
        self.cols = cols
        data = Array(repeating: fill, count: rows * cols)
    }

    init(_ values: [[Int]]) {
        rows = values.count
        cols = values.first?.count ?? 0
        data = values.flatMap { $0 }
    }

    static func identity(_ n: Int) -> Matrix {
        var m = Matrix(rows: n, cols: n)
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
        var t = Matrix(rows: cols, cols: rows)
        for r in 0..<rows {
            for c in 0..<cols {
                t[c, r] = self[r, c]
            }
        }
        return t
    }

    func minor(_ row: Int, _ col: Int) -> Matrix {
        var vals: [[Int]] = []
        for r in 0..<rows where r != row {
            var line: [Int] = []
            for c in 0..<cols where c != col {
                line.append(self[r, c])
            }
            vals.append(line)
        }
        return Matrix(vals)
    }

    var determinant: Int {
        if rows == 1 {
            return data[0]
        }
        if rows == 2 {
            return self[0, 0] * self[1, 1] - self[0, 1] * self[1, 0]
        }
        var total = 0
        for c in 0..<cols {
            let sign = c % 2 == 0 ? 1 : -1
            total += sign * self[0, c] * minor(0, c).determinant
        }
        return total
    }

    var description: String {
        var lines: [String] = []
        let width = data.map { String($0).count }.max() ?? 1
        for r in 0..<rows {
            var cells: [String] = []
            for c in 0..<cols {
                let s = String(self[r, c])
                cells.append(String(repeating: " ", count: width - s.count) + s)
            }
            lines.append("| " + cells.joined(separator: " ") + " |")
        }
        return lines.joined(separator: "\n")
    }

    static func + (a: Matrix, b: Matrix) -> Matrix {
        var m = Matrix(rows: a.rows, cols: a.cols)
        for i in 0..<a.data.count {
            m.data[i] = a.data[i] + b.data[i]
        }
        return m
    }

    static func - (a: Matrix, b: Matrix) -> Matrix {
        var m = Matrix(rows: a.rows, cols: a.cols)
        for i in 0..<a.data.count {
            m.data[i] = a.data[i] - b.data[i]
        }
        return m
    }

    static func * (a: Matrix, b: Matrix) -> Matrix {
        var m = Matrix(rows: a.rows, cols: b.cols)
        for i in 0..<a.rows {
            for j in 0..<b.cols {
                var sum = 0
                for k in 0..<a.cols {
                    sum += a[i, k] * b[k, j]
                }
                m[i, j] = sum
            }
        }
        return m
    }

    static func * (k: Int, a: Matrix) -> Matrix {
        var m = a
        for i in 0..<m.data.count {
            m.data[i] *= k
        }
        return m
    }
}

func power(_ m: Matrix, _ n: Int) -> Matrix {
    var result = Matrix.identity(m.rows)
    var base = m
    var e = n
    while e > 0 {
        if e % 2 == 1 {
            result = result * base
        }
        base = base * base
        e /= 2
    }
    return result
}

let a = Matrix([[1, 2], [3, 4]])
let b = Matrix([[0, 1], [1, 0]])
print(a + b)
print(a * b)
print(b * a)
print(2 * a - a == a, a * Matrix.identity(2) == a, a == b)
let fib = power(Matrix([[1, 1], [1, 0]]), 30)
print(fib[0, 1], fib[1, 1])
let rect = Matrix([[1, 2, 3], [4, 5, 6]])
print(rect.transposed)
print((rect * rect.transposed).determinant, (rect.transposed * rect).determinant)
let m3 = Matrix([[2, -3, 1], [2, 0, -1], [1, 4, 5]])
print(m3.determinant, m3.minor(1, 1).data, m3.transposed.determinant)
var grid = Matrix(rows: 3, cols: 3, fill: 7)
grid[1, 2] = -100
grid[0, 0] += 5
print(grid)
