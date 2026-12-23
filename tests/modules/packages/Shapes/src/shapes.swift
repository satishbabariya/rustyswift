public protocol Shape {
    func area() -> Double
}

public protocol Named {
    var name: String { get }
}

public struct Square: Shape, Named {
    public var side: Double
    public init(side: Double) { self.side = side }
    public func area() -> Double { side * side }
    public var name: String { "square" }
}

public struct Stack<T>: Shape {
    public var items: [T]
    public init(_ items: [T]) { self.items = items }
    public func area() -> Double { Double(items.count) }
}

public enum Token<T>: Named {
    case one(T)
    public var name: String { "token" }
}

public func someShapes() -> [Any] {
    [Square(side: 2), Stack([1, 2, 3]), Token.one("t"), 7]
}
