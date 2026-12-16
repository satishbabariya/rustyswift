public enum MatrixError: Error, Equatable {
    case shape(String)
    case singular
}

public struct Matrix: Equatable {
    public let rows: Int
    public let cols: Int
    private var data: [Double]

    public init(rows: Int, cols: Int, fill: Double = 0) {
        precondition(rows > 0 && cols > 0, "empty matrix")
        self.rows = rows
        self.cols = cols
        data = Array(repeating: fill, count: rows * cols)
    }

    public init(_ values: [[Double]]) {
        precondition(!values.isEmpty && !values[0].isEmpty, "empty matrix")
        rows = values.count
        cols = values[0].count
        data = []
        for row in borrow values {
            precondition(row.count == cols, "ragged matrix")
            data.append(contentsOf: row)
        }
    }

    public static func identity(_ n: Int) -> Matrix {
        var m = Matrix(rows: n, cols: n)
        for i in 0..<n { m[i, i] = 1 }
        return m
    }

    public subscript(r: Int, c: Int) -> Double {
        get { data[r * cols + c] }
        set { data[r * cols + c] = newValue }
    }

    public var isSquare: Bool { rows == cols }

    public func row(_ r: Int) -> [Double] {
        Array(data[(r * cols)..<((r + 1) * cols)])
    }

    public func transposed() -> Matrix {
        var t = Matrix(rows: cols, cols: rows)
        for r in 0..<rows {
            for c in 0..<cols { t[c, r] = self[r, c] }
        }
        return t
    }

    public static func + (a: Matrix, b: Matrix) -> Matrix {
        precondition(a.rows == b.rows && a.cols == b.cols, "shape mismatch")
        var m = Matrix(rows: a.rows, cols: a.cols)
        for i in 0..<(a.rows * a.cols) { m.data[i] = a.data[i] + b.data[i] }
        return m
    }

    public static func * (k: Double, a: Matrix) -> Matrix {
        var m = copy a
        for i in 0..<(a.rows * a.cols) { m.data[i] *= k }
        return m
    }

    public func times(_ b: borrowing Matrix) throws(MatrixError) -> Matrix {
        if cols != b.rows { throw MatrixError.shape("\(rows)x\(cols) * \(b.rows)x\(b.cols)") }
        var m = Matrix(rows: rows, cols: b.cols)
        for i in 0..<rows {
            for j in 0..<b.cols {
                var s = 0.0
                for k in 0..<cols { s += self[i, k] * b[k, j] }
                m[i, j] = s
            }
        }
        return m
    }

    /// Gaussian elimination with partial pivoting; returns the row-echelon form, the number of
    /// row swaps and the rank.
    private func eliminate() -> (Matrix, Int, Int) {
        var m = copy self
        var swaps = 0
        var rank = 0
        var pivotRow = 0
        for c in 0..<cols {
            if pivotRow >= rows { break }
            var best = pivotRow
            for r in pivotRow..<rows where abs(m[r, c]) > abs(m[best, c]) { best = r }
            if abs(m[best, c]) < 1e-12 { continue }
            if best != pivotRow {
                m.swapRows(best, pivotRow)
                swaps += 1
            }
            for r in (pivotRow + 1)..<rows {
                let f = m[r, c] / m[pivotRow, c]
                if f == 0 { continue }
                for k in c..<cols { m[r, k] -= f * m[pivotRow, k] }
            }
            pivotRow += 1
            rank += 1
        }
        return (m, swaps, rank)
    }

    private mutating func swapRows(_ a: Int, _ b: Int) {
        for c in 0..<cols {
            let t = self[a, c]
            self[a, c] = self[b, c]
            self[b, c] = t
        }
    }

    public var rank: Int { eliminate().2 }

    public func determinant() throws(MatrixError) -> Double {
        if !isSquare { throw MatrixError.shape("determinant of \(rows)x\(cols)") }
        let (m, swaps, _) = eliminate()
        var d = swaps % 2 == 0 ? 1.0 : -1.0
        for i in 0..<rows { d *= m[i, i] }
        return d
    }

    /// Gauss-Jordan on `[A | I]`.
    public func inverse() throws(MatrixError) -> Matrix {
        if !isSquare { throw MatrixError.shape("inverse of \(rows)x\(cols)") }
        let n = rows
        var aug = Matrix(rows: n, cols: 2 * n)
        for r in 0..<n {
            for c in 0..<n { aug[r, c] = self[r, c] }
            aug[r, n + r] = 1
        }
        for c in 0..<n {
            var best = c
            for r in c..<n where abs(aug[r, c]) > abs(aug[best, c]) { best = r }
            if abs(aug[best, c]) < 1e-12 { throw MatrixError.singular }
            aug.swapRows(best, c)
            let p = aug[c, c]
            for k in 0..<(2 * n) { aug[c, k] /= p }
            for r in 0..<n where r != c {
                let f = aug[r, c]
                if f == 0 { continue }
                for k in 0..<(2 * n) { aug[r, k] -= f * aug[c, k] }
            }
        }
        var out = Matrix(rows: n, cols: n)
        for r in 0..<n {
            for c in 0..<n { out[r, c] = aug[r, n + c] }
        }
        return out
    }

    /// Solves `A x = b`.
    public func solve(_ b: [Double]) throws(MatrixError) -> [Double] {
        if b.count != rows { throw MatrixError.shape("right-hand side of length \(b.count)") }
        let inv = try inverse()
        var x: [Double] = []
        for r in 0..<rows {
            var s = 0.0
            for c in 0..<cols { s += inv[r, c] * b[c] }
            x.append(s)
        }
        return x
    }

    public func render(places: Int = 2) -> String {
        var widths = Array(repeating: 0, count: cols)
        for r in 0..<rows {
            for c in 0..<cols { widths[c] = max(widths[c], fixed(self[r, c], places).count) }
        }
        var lines: [String] = []
        for r in 0..<rows {
            var cells: [String] = []
            for c in 0..<cols { cells.append(field(fixed(self[r, c], places), widths[c])) }
            lines.append("[ " + cells.joined(separator: "  ") + " ]")
        }
        return lines.joined(separator: "\n")
    }
}
