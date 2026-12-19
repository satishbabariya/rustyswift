public protocol Shape {
    var area: Double { get }
    func scaled(by k: Double) -> Self
}
public struct Circle: Shape, Equatable {
    public var r: Double
    public init(r: Double) { self.r = r }
    public var area: Double { 3.0 * r * r }
    public func scaled(by k: Double) -> Circle { Circle(r: r * k) }
}
public struct Grid<T> {
    public private(set) var cells: [T]
    public let w: Int
    public init(w: Int, h: Int, fill: T) { self.w = w; cells = Array(repeating: fill, count: w * h) }
    public subscript(x: Int, y: Int) -> T {
        get { cells[y * w + x] }
        set { cells[y * w + x] = newValue }
    }
}
extension Grid where T: Numeric {
    public var sum: T { cells.reduce(0, +) }
}
public func totalArea<S: Shape>(_ xs: [S]) -> Double { xs.map(\.area).reduce(0, +) }
public enum Unit: String, CaseIterable { case m, cm }
open class Base {
    public init() {}
    open func name() -> String { "base" }
    public func hello() -> String { "hello " + name() }
}
