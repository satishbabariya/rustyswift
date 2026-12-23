// `open` type members: overridden in other modules; `public` ones: called, not overridden
open class Shape {
    public required init() {}
    // failable and `async` `required` initializers, through a metatype too (#553)
    public required init?(named: String) { if named.isEmpty { return nil } }
    public required init(after ms: Int) async {}
    open class var sides: Int { 0 }
    open class func name() -> String { "shape" }
    public class func describe() -> String { "\(name()) with \(sides) sides" }
    public static func make(_ t: Shape.Type) -> Shape { t.init() }
    open func area() -> Int { 0 }
    open class func load() async -> String { "loaded " + name() }
}

// a type member of an extension: not overridable, but `Self` in it is the metatype called on
extension Shape {
    public class func banner() -> String { "<\(name())>" }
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
