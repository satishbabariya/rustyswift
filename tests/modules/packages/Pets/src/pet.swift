public protocol Named {
    var name: String { get }
    func greet() -> String
}

public protocol Tagged {
    var tag: Int { get set }
}

open class Pet: Named, Tagged, CustomStringConvertible {
    public let name: String
    public var tag = 0
    public init(name: String) { self.name = name }
    open func greet() -> String { "hi from \(name)" }
    open var description: String { "Pet(\(name))" }
}

public func greetAll(_ xs: [any Named]) -> String { xs.map { $0.greet() }.joined(separator: "; ") }
