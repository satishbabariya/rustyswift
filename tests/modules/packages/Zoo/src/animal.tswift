// `open`: subclassed and overridden in other modules; `public`: used, not subclassed or overridden
open class Animal {
    public let name: String
    open var legs: Int = 4
    public var visits = 0
    public var loud = false
    public init(name: String) { self.name = name }
    open func speak() -> String { "..." }
    open var kind: String { "animal" }
    public func intro() -> String { "\(name) (\(kind), \(legs) legs) says \(speak())" }
    open subscript(i: Int) -> String { "\(name)#\(i)" }
    open func perform(_ act: (String) -> String) -> String { act(name) }
    deinit {
        if loud { print("bye \(name)") }
    }
}

open class Bird: Animal {
    public let wings: Int
    public init(name: String, wings: Int) {
        self.wings = wings
        super.init(name: name)
        legs = 2
    }
    open override func speak() -> String { "tweet" }
    open override var kind: String { "bird" }
}

public func chorus(_ animals: [Animal]) -> String {
    animals.map { $0.speak() }.joined(separator: " ")
}
