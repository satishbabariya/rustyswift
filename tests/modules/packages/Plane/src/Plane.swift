public protocol Shape: CustomStringConvertible {
    var area: Double { get }
    func scaled(by f: Double) -> Self
}
extension Shape {
    public var description: String { "\(Self.self)(area: \(area))" }
    public func bigger() -> Self { scaled(by: 2) }
}
public struct Circle: Shape {
    public let r: Double
    public init(r: Double) { self.r = r }
    public var area: Double { 3 * r * r }
    public func scaled(by f: Double) -> Circle { Circle(r: r * f) }
}
public struct Polygon<P: Numeric & Comparable> {
    public var points: [(P, P)]
    public init(_ pts: [(P, P)]) { points = pts }
    public var maxX: P? { points.map { $0.0 }.max() }
}
public func totalArea<S: Sequence>(_ xs: S) -> Double where S.Element: Shape { xs.reduce(0) { $0 + $1.area } }
public enum Units: String, CaseIterable { case m, cm, mm
    public var factor: Double { switch self { case .m: 1; case .cm: 0.01; case .mm: 0.001 } } }
