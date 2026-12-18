precedencegroup DotPrecedence { higherThan: AdditionPrecedence lowerThan: MultiplicationPrecedence associativity: left }
infix operator •: DotPrecedence
infix operator <+>: AdditionPrecedence
public struct Vec2: CustomStringConvertible {
    public var x: Int
    public var y: Int
    public init(_ x: Int, _ y: Int) { self.x = x; self.y = y }
    public static func <+> (a: Vec2, b: Vec2) -> Vec2 { Vec2(a.x + b.x, a.y + b.y) }
    public var description: String { "(\(x), \(y))" }
}
public func ** (v: Vec2, k: Int) -> Vec2 { Vec2(v.x * k, v.y * k) }
infix operator **: MultiplicationPrecedence
public func • (a: Vec2, b: Vec2) -> Int { a.x * b.x + a.y * b.y }
