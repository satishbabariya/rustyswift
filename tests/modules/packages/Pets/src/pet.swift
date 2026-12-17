public protocol Named {
    var name: String { get }
    func greet() -> String
}

open class Pet: Named, CustomStringConvertible {
    public let name: String
    public init(name: String) { self.name = name }
    open func greet() -> String { "hi from \(name)" }
    open var description: String { "Pet(\(name))" }
}

public func greetAll(_ xs: [any Named]) -> String { xs.map { $0.greet() }.joined(separator: "; ") }
