// `@inlinable` and `@inline(__always)` on computed properties: their getters and setters
// are `#[inline]` / `#[inline(always)]`.
public struct P {
    public var x: Int
    public init(x: Int) { self.x = x }
    @inlinable public var twice: Int { x * 2 }
    @inlinable public static var origin: P { P(x: 0) }
    @inline(__always) public var thrice: Int { get { x * 3 } }
    @inlinable public var half: Int {
        get { x / 2 }
        set { x = newValue * 2 }
    }
}
extension Int {
    @inlinable public var squared: Int { self * self }
}
public enum Shape {
    case square(Int)
    @inlinable public var area: Int {
        switch self {
        case .square(let s): return s * s
        }
    }
}
var p = P(x: 5)
p.half = 4
print(p.twice, P.origin.x, p.thrice, p.half, 7.squared, Shape.square(3).area)
