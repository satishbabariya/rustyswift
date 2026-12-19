// `open` type members: overridden in other modules; `public` ones: called, not overridden
open class Shape {
    public required init() {}
    open class var sides: Int { 0 }
    open class func name() -> String { "shape" }
    public class func describe() -> String { "\(name()) with \(sides) sides" }
    public static func make(_ t: Shape.Type) -> Shape { t.init() }
    open func area() -> Int { 0 }
}

open class Triangle: Shape {
    open override class var sides: Int { 3 }
    open override class func name() -> String { "triangle" }
}

// a subclass the clients do not see
final class Hexagon: Shape {
    override class var sides: Int { 6 }
}

public func report(_ t: Shape.Type) -> String { t.describe() }
public func hexagon() -> Shape { Hexagon() }
