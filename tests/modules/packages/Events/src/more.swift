public struct Point: Hashable {
    public var x: Int
    public var y: Int
    public init(x: Int, y: Int) { self.x = x; self.y = y }
    public static let origin = Point(x: 0, y: 0)
    public static func + (a: Point, b: Point) -> Point { Point(x: a.x + b.x, y: a.y + b.y) }
}

public enum Shape {
    case circle(center: Point, radius: Int)
    case rect(Point, Point)
    public var area: Int {
        switch self {
        case .circle(_, let r): return 3 * r * r
        case let .rect(a, b): return abs(b.x - a.x) * abs(b.y - a.y)
        }
    }
}

public protocol Store {
    associatedtype Key: Hashable
    associatedtype Value
    subscript(key: Key) -> Value? { get set }
    var keys: [Key] { get }
}

public struct MemStore<K: Hashable, V>: Store {
    private var data: [K: V] = [:]
    private var order: [K] = []
    public init() {}
    public subscript(key: K) -> V? {
        get { data[key] }
        set {
            if data[key] == nil { order.append(key) }
            data[key] = newValue
            if newValue == nil { order.removeAll { $0 == key } }
        }
    }
    public var keys: [K] { order }
}

extension Store {
    public func dump() -> String {
        keys.map { "\($0)=\(self[$0].map { "\($0)" } ?? "nil")" }.joined(separator: ",")
    }
}

extension Array where Element == Point {
    public func centroid() -> Point {
        guard !isEmpty else { return .origin }
        let s = reduce(Point.origin, +)
        return Point(x: s.x / count, y: s.y / count)
    }
}

open class Animal {
    public let name: String
    public init(name: String) { self.name = name }
    open func speak() -> String { "..." }
    public func intro() -> String { "\(name) says \(speak())" }
}

open class Dog: Animal {
    open override func speak() -> String { "woof" }
}
