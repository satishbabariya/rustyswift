/// A public type: its `public` members are visible to clients, the others are internal.
public struct Point: Equatable {
    public var x: Int
    // a public `static var` (#241): clients share it
    public static var made = 0
    public var y: Int
    var label: String

    // The memberwise initializer is internal (as in Swift), so clients need a public one.
    public init(x: Int, y: Int) {
        Point.made += 1
        self.x = x
        self.y = y
        self.label = "(\(x), \(y))"
    }

    public func distance(to other: Point) -> Int {
        abs(x - other.x) + abs(y - other.y)
    }

    public var text: String { copy label }
}

// public global variables (#241): clients read and write the library's own variables
public var unitName = "cm"
public let gridSize = scale() * 2

public func unitLabel() -> String { "units: \(unitName)" }

public func origin() -> Point {
    Point(x: 0, y: 0)
}

// Internal: visible in every file of Geometry, not to its clients.
func scale() -> Int { 10 }
