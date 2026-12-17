enum Shape {
    case circle(radius: Double)
    case rect(width: Double, height: Double)
    case point

    var area: Double {
        switch self {
        case .circle(let r):
            return 3.0 * r * r
        case .rect(let w, let h):
            return w * h
        case .point:
            return 0.0
        }
    }
}

enum Direction: Int, CaseIterable {
    case north, east, south, west
}

func describe(_ n: Int) -> String {
    switch n {
    case 0:
        return "zero"
    case 1...9:
        return "small"
    case let x where x < 0:
        return "negative"
    default:
        return "large"
    }
}

let shapes = [Shape.circle(radius: 2.0), .rect(width: 3.0, height: 4.0), .point]
for s in shapes {
    print(s.area)
}
print(Direction.south.rawValue)
print(Direction.allCases.count)
if let d = Direction(rawValue: 1) {
    print(d)
}
print(describe(0), describe(5), describe(-3), describe(42))
