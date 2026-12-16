// Simple enums: methods, computed properties, implicit Equatable, mutating self.
enum Direction {
    case north, east, south, west

    func turnedRight() -> Direction {
        switch self {
        case .north: return .east
        case .east: return .south
        case .south: return .west
        case .west: return .north
        }
    }

    var isVertical: Bool {
        self == .north || self == .south
    }
}

enum Light {
    case red, yellow, green

    mutating func next() {
        switch self {
        case .red: self = .green
        case .green: self = .yellow
        case .yellow: self = .red
        }
    }
}

var d = Direction.north
print(d)
d = d.turnedRight()
print(d, d.isVertical)
for _ in 0..<3 {
    d = d.turnedRight()
}
print(d)
print(Direction.south == .south)
print("heading \(Direction.west)")
var l = Light.red
for _ in 0..<4 {
    print(l, terminator: " ")
    l.next()
}
print()
