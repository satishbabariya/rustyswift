open class Box<T> {
    public var value: T
    public init(value: T) { self.value = value }
    open func get() -> T { value }
    open func describe() -> String { "box" }
    open func tag<U: CustomStringConvertible>(_ u: U) -> String { describe() + "#" + u.description }
    open func fetch() async -> T { get() }
}

public class IntBox: Box<Int> {
    public init() { super.init(value: 5) }
    public override func get() -> Int { value * 2 }
    public override func tag<U: CustomStringConvertible>(_ u: U) -> String { "int " + super.tag(u) }
}

open class Pair<A, B>: Box<A> where B: Equatable {
    public let second: B
    public init(_ a: A, _ b: B) {
        second = b
        super.init(value: a)
    }
    open override func describe() -> String { "pair" }
    public func same(_ b: B) -> Bool { second == b }
}

public func makeBox() -> Box<Int> { IntBox() }

public func unwrap<T>(_ b: Box<T>) -> T { b.get() }

public func describeAll<T>(_ bs: [Box<T>]) -> String { bs.map { $0.describe() }.joined(separator: " ") }

public func tags<T>(_ bs: [Box<T>]) async -> String {
    var out = ""
    for b in borrow bs {
        out += b.tag(1) + " "
        _ = await b.fetch()
    }
    return out
}
