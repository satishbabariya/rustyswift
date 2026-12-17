import Numerics

/// Runs one line of the script. Matrices are written row by row with `;` between rows.
func execute(_ line: String, in s: borrowing Session) throws {
    let words = line.split(separator: " ").map { String($0) }
    if words.isEmpty || words[0].hasPrefix("#") { return }
    let cmd = words[0]
    let args = words.dropFirst()
    switch cmd {
    case "vec":
        guard args.count >= 2 else { throw CommandError.usage("vec NAME X...") }
        s.define(words[1], .vector(try numbers(args.dropFirst())))
        s.emit("\(words[1]) = vector[\(args.count - 1)]")
    case "mat":
        guard args.count >= 2 else { throw CommandError.usage("mat NAME ROW ; ROW ...") }
        var rows: [[Double]] = [[]]
        for w in args.dropFirst() {
            if w == ";" {
                rows.append([])
            } else {
                guard let d = Double(w) else { throw CommandError.number(w) }
                rows[rows.count - 1].append(d)
            }
        }
        let m = Matrix(rows)
        s.emit("\(words[1]) = matrix \(m.rows)x\(m.cols)")
        s.define(words[1], .matrix(m))
    case "summary":
        guard args.count == 1 else { throw CommandError.usage("summary VEC") }
        let sum = try summarize(try s.vector(words[1]))
        s.emit("\(words[1]): n=\(sum.count) mean=\(fixed(sum.mean, 3)) median=\(fixed(sum.median, 3)) min=\(fixed(sum.min, 2)) max=\(fixed(sum.max, 2)) sd=\(fixed(sum.stddev, 3))")
    case "pct":
        guard args.count == 2, let p = Double(words[2]) else { throw CommandError.usage("pct VEC P") }
        s.emit("p\(words[2]) of \(words[1]) = " + fixed(try percentile(try s.vector(words[1]), p / 100), 3))
    case "hist":
        guard args.count == 2, let k = Int(words[2]) else { throw CommandError.usage("hist VEC BUCKETS") }
        for (start, count) in try histogram(try s.vector(words[1]), buckets: k) {
            s.emit(field(fixed(start, 1), 7) + " | " + String(repeating: "#", count: count) + " \(count)")
        }
    case "fit":
        guard args.count == 2 else { throw CommandError.usage("fit XS YS") }
        let f = try linearFit(try s.vector(words[1]), try s.vector(words[2]))
        s.emit("y = \(fixed(f.slope, 4))x + \(fixed(f.intercept, 4))  (r2 = \(fixed(f.r2, 4)))")
        s.emit("  at x=10: \(fixed(f.predict(10), 3))")
    case "show":
        guard args.count == 1 else { throw CommandError.usage("show MAT") }
        for l in try s.matrix(words[1]).render().split(separator: "\n") { s.emit(String(l)) }
    case "det":
        guard args.count == 1 else { throw CommandError.usage("det MAT") }
        s.emit("det \(words[1]) = " + fixed(try s.matrix(words[1]).determinant(), 4))
    case "rank":
        s.emit("rank \(words[1]) = \(try s.matrix(words[1]).rank)")
    case "inv":
        guard args.count == 2 else { throw CommandError.usage("inv MAT NAME") }
        let m = try s.matrix(words[1]).inverse()
        s.emit("\(words[2]) = inverse of \(words[1])")
        s.define(words[2], .matrix(m))
    case "mul":
        guard args.count == 3 else { throw CommandError.usage("mul A B NAME") }
        let m = try s.matrix(words[1]).times(try s.matrix(words[2]))
        s.emit("\(words[3]) = \(words[1]) * \(words[2]) (\(m.rows)x\(m.cols))")
        s.define(words[3], .matrix(m))
    case "solve":
        guard args.count >= 2 else { throw CommandError.usage("solve MAT B...") }
        let x = try s.matrix(words[1]).solve(try numbers(args.dropFirst()))
        s.emit("x = [" + x.map { fixed($0, 4) }.joined(separator: ", ") + "]")
    case "vars":
        for n in s.names { s.emit("  \(n): " + s.describe(n)) }
    default:
        throw CommandError.unknown(cmd)
    }
}
