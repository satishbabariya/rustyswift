public protocol Linked: AnyObject {
    var label: String { get }
    var next: Self? { get }
    func joined(_ other: Self) -> Self
    func me() -> Self
    func size<T>(_ xs: [T]) -> Int
}

extension Linked {
    public func me() -> Self { self }
    public func size<T>(_ xs: [T]) -> Int { xs.count }
}

open class Chain: Linked {
    public let label: String
    public let after: Chain?
    public required init(_ label: String, _ after: Chain? = nil) { self.label = label; self.after = after }
    public var next: Self? { after == nil ? nil : self }
    open func joined(_ other: Chain) -> Self { Self(label + other.label, other) }
}

public func walk<T: Linked>(_ t: T, _ other: T) -> String {
    let j = t.joined(other)
    return j.label + (j.next == nil ? "" : "...")
}

public func sizes<T: Linked>(_ t: T) -> String {
    "\(t.size([1, 2])) \(t.size(["x"])) \(t.me().label)"
}
