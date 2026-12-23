public enum Shape {
    case circle(radius: Int)
    case rectangle(width: Int, height: Int)

    public var area: Int {
        switch self {
        case .circle(let r): return 3 * r * r
        case .rectangle(let w, let h): return w * h
        }
    }
}

public enum GeometryError: Error {
    case negative(Int)
}

// A global variable of the library (#220): initialized on first use.
var scaleCalls = 0

public func scaleCallCount() -> Int { scaleCalls }

public func scaled(_ n: Int) throws(GeometryError) -> Int {
    scaleCalls += 1
    if n < 0 { throw .negative(n) }
    return n * scale()
}

public protocol Measurable {
    func measure() -> Int
}

// An extension of a public type, in another file than the type.
extension Point: Measurable {
    public func measure() -> Int { distance(to: origin()) }
}

// Public overloads by parameter type (#301): their Rust names come from their signatures, so
// a client of the library resolves its calls to the same names.
public func describe(_ s: Shape) -> String { "shape of area \(s.area)" }
public func describe(_ p: Point, precise: Bool = false) -> String { precise ? "point \(p.text)" : "point" }
public func describe<T: Measurable>(_ m: T) -> String { "measurable \(m.measure())" }
public func sum(_ xs: Int...) -> Int { xs.reduce(0, +) }
public func sum(_ xs: Shape...) -> Int { xs.reduce(0) { $0 + $1.area } }
// Public overloads by result type: named by their signatures and results.
public func defaultUnit() -> String { "unit" }
public func defaultUnit() -> Int { 1 }
extension Point {
    public func norm() -> Int { abs(x) + abs(y) }
    public func norm() -> Double { Double(x * x + y * y).squareRoot() }
}

extension Shape {
    public func scaled(by k: Int) -> Shape {
        switch self {
        case .circle(let r): return .circle(radius: r * k)
        case .rectangle(let w, let h): return .rectangle(width: w * k, height: h * k)
        }
    }
    public func scaled(by k: Double) -> Shape { scaled(by: Int(k.rounded())) }
}

// Public initializers overloaded by parameter type (#326): named by their signatures too.
extension Shape {
    public init(_ side: Int) { self = .rectangle(width: side, height: side) }
    public init(_ r: Double) { self = .circle(radius: Int(r)) }
}
