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

public func same(_ a: Sheep, _ b: Sheep) -> Bool { a == b }
