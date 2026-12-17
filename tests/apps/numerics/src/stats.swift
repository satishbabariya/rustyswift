public enum StatsError: Error {
    case empty
    case mismatched(Int, Int)
    case constant
}

public struct Summary {
    public let count: Int
    public let mean: Double
    public let median: Double
    public let min: Double
    public let max: Double
    public let stddev: Double
}

public func mean(_ xs: [Double]) throws(StatsError) -> Double {
    if xs.isEmpty { throw StatsError.empty }
    return xs.reduce(0, +) / Double(xs.count)
}

/// Linear interpolation between closest ranks (the "R-7" definition).
public func percentile(_ xs: [Double], _ p: Double) throws(StatsError) -> Double {
    if xs.isEmpty { throw StatsError.empty }
    let s = xs.sorted()
    let h = Double(s.count - 1) * p
    let lo = Int(h)
    let hi = min(lo + 1, s.count - 1)
    return s[lo] + (h - Double(lo)) * (s[hi] - s[lo])
}

/// Sample variance (n - 1 in the denominator).
public func variance(_ xs: [Double]) throws(StatsError) -> Double {
    if xs.count < 2 { throw StatsError.empty }
    let m = try mean(copy xs)
    var ss = 0.0
    for x in borrow xs { ss += (x - m) * (x - m) }
    return ss / Double(xs.count - 1)
}

public func summarize(_ xs: [Double]) throws(StatsError) -> Summary {
    if xs.isEmpty { throw StatsError.empty }
    let sd = xs.count < 2 ? 0 : (try variance(copy xs)).squareRoot()
    return Summary(
        count: xs.count,
        mean: try mean(copy xs),
        median: try percentile(copy xs, 0.5),
        min: xs.min()!,
        max: xs.max()!,
        stddev: sd
    )
}

public struct Fit {
    public let slope: Double
    public let intercept: Double
    public let r2: Double

    public func predict(_ x: Double) -> Double { slope * x + intercept }
}

/// Ordinary least squares, solved through the normal equations with `Matrix`.
public func linearFit(_ xs: [Double], _ ys: [Double]) throws -> Fit {
    if xs.count != ys.count { throw StatsError.mismatched(xs.count, ys.count) }
    if xs.count < 2 { throw StatsError.empty }
    var design: [[Double]] = []
    for x in borrow xs { design.append([x, 1]) }
    let a = Matrix(design)
    let at = a.transposed()
    let ata = try at.times(a)
    var yCol: [[Double]] = []
    for y in borrow ys { yCol.append([y]) }
    let aty = try at.times(Matrix(yCol))
    let coef: [Double]
    do {
        coef = try ata.solve([aty[0, 0], aty[1, 0]])
    } catch MatrixError.singular {
        throw StatsError.constant
    }
    let fit = Fit(slope: coef[0], intercept: coef[1], r2: 0)
    let my = try mean(copy ys)
    var ssRes = 0.0
    var ssTot = 0.0
    for i in 0..<xs.count {
        let e = ys[i] - fit.predict(xs[i])
        ssRes += e * e
        ssTot += (ys[i] - my) * (ys[i] - my)
    }
    return Fit(slope: fit.slope, intercept: fit.intercept, r2: ssTot == 0 ? 1 : 1 - ssRes / ssTot)
}

/// Counts of values in `buckets` equal-width bins over [min, max].
public func histogram(_ xs: [Double], buckets: Int) throws(StatsError) -> [(Double, Int)] {
    if xs.isEmpty { throw StatsError.empty }
    let lo = xs.min()!
    let hi = xs.max()!
    let width = hi == lo ? 1 : (hi - lo) / Double(buckets)
    var counts = Array(repeating: 0, count: buckets)
    for x in borrow xs {
        let i = min(Int((x - lo) / width), buckets - 1)
        counts[i] += 1
    }
    var out: [(Double, Int)] = []
    for i in 0..<buckets { out.append((lo + Double(i) * width, counts[i])) }
    return out
}
