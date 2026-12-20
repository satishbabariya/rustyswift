public protocol Duplicating {
    var label: String { get }
    func copied() -> Self
    func halved() -> Self?
}
public protocol Seeded {
    init(seed: Int)
}
public final class Sheet: Duplicating, Seeded {
    public let seed: Int
    public init(seed: Int) { self.seed = seed }
    public var label: String { "Sheet(\(seed))" }
    public func copied() -> Sheet { Sheet(seed: seed + 1) }
    public func halved() -> Sheet? { seed > 1 ? Sheet(seed: seed / 2) : nil }
}
public func copyTwice<T: Duplicating>(_ x: T) -> T { x.copied().copied() }
public func fresh<T: Seeded>(_ t: T.Type, _ n: Int) -> T { T(seed: n) }
