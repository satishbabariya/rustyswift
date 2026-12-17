// `==`, `<` and `hash(into:)` declared in the library, used on the client's subclasses
open class Sheep: Hashable, Comparable {
    public let name: String
    public init(name: String) { self.name = name }
    public static func == (lhs: Sheep, rhs: Sheep) -> Bool { lhs.name == rhs.name }
    public static func < (lhs: Sheep, rhs: Sheep) -> Bool { lhs.name < rhs.name }
    open func hash(into hasher: inout Hasher) { hasher.combine(name) }
    open func bleat() -> String { "baa" }
}

open class Pen: Comparable {
    public let size: Int
    public init(size: Int) { self.size = size }
}
public func == (lhs: Pen, rhs: Pen) -> Bool { lhs.size == rhs.size }
public func < (lhs: Pen, rhs: Pen) -> Bool { lhs.size < rhs.size }
public func + (lhs: Pen, rhs: Pen) -> Pen { Pen(size: lhs.size + rhs.size) }

// operators on classes (`__TsOp_*` traits), used by HerdApp
public final class Feed {
    public let kg: Int
    public init(kg: Int) { self.kg = kg }
    public static func + (a: Feed, b: Feed) -> Feed { Feed(kg: a.kg + b.kg) }
    public static func * (a: Feed, k: Int) -> Feed { Feed(kg: a.kg * k) }
    public static func += (a: inout Feed, b: Feed) { a = a + b }
    public static prefix func - (a: Feed) -> Feed { Feed(kg: -a.kg) }
    public static func < (a: Feed, b: Feed) -> Bool { a.kg < b.kg }
}

public func same(_ a: Sheep, _ b: Sheep) -> Bool { a == b }
