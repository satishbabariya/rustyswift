public protocol Runner {
    func run(_ f: (Int) -> Int) -> Int
}
public func runAll(_ rs: [any Runner]) -> Int { rs.reduce(0) { $0 + $1.run { $0 + 1 } } }

public protocol Unused {
    func each(_ f: (String) -> Void)
    var label: String { get }
}
public struct Box: Unused {
    public init() {}
    public func each(_ f: (String) -> Void) { f("box") }
    public var label: String { "B" }
}
