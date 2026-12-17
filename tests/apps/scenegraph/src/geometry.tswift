struct Point: Equatable, Hashable, Copyable, CustomStringConvertible {
    var x: Double
    var y: Double

    static let zero = Point(x: 0, y: 0)

    static func + (lhs: Point, rhs: Point) -> Point {
        Point(x: lhs.x + rhs.x, y: lhs.y + rhs.y)
    }

    static func - (lhs: Point, rhs: Point) -> Point {
        Point(x: lhs.x - rhs.x, y: lhs.y - rhs.y)
    }

    func scaled(by factor: Double) -> Point {
        Point(x: x * factor, y: y * factor)
    }

    func distance(to other: Point) -> Double {
        let dx = other.x - x
        let dy = other.y - y
        return (dx * dx + dy * dy).squareRoot()
    }

    var description: String { "(\(format(x)), \(format(y)))" }
}

struct Size: Equatable, Copyable {
    var width: Double
    var height: Double
}

struct Rect: Equatable, Copyable, CustomStringConvertible {
    var origin: Point
    var size: Size

    init(origin: Point, size: Size) {
        self.origin = origin
        self.size = size
    }

    init(x: Double, y: Double, width: Double, height: Double) {
        self.init(origin: Point(x: x, y: y), size: Size(width: width, height: height))
    }

    var minX: Double { origin.x }
    var minY: Double { origin.y }
    var maxX: Double { origin.x + size.width }
    var maxY: Double { origin.y + size.height }
    var area: Double { size.width * size.height }

    func union(_ other: Rect) -> Rect {
        let x0 = min(minX, other.minX)
        let y0 = min(minY, other.minY)
        let x1 = max(maxX, other.maxX)
        let y1 = max(maxY, other.maxY)
        return Rect(x: x0, y: y0, width: x1 - x0, height: y1 - y0)
    }

    func contains(_ p: Point) -> Bool {
        p.x >= minX && p.x < maxX && p.y >= minY && p.y < maxY
    }

    func offsetBy(_ delta: Point) -> Rect {
        Rect(origin: origin + delta, size: size)
    }

    var description: String {
        "[\(format(minX)), \(format(minY)) \(format(size.width))x\(format(size.height))]"
    }
}

enum Color: Character, CaseIterable {
    case red = "R"
    case green = "G"
    case blue = "B"
    case yellow = "Y"
    case black = "#"

    var name: String {
        switch self {
        case .red: return "red"
        case .green: return "green"
        case .blue: return "blue"
        case .yellow: return "yellow"
        case .black: return "black"
        }
    }
}

/// Formats a Double with at most two decimals and no trailing zeros.
func format(_ value: Double) -> String {
    let scaled = (value * 100).rounded()
    let whole = Int(scaled) / 100
    let frac = abs(Int(scaled) % 100)
    let sign = scaled < 0 && whole == 0 ? "-" : ""
    if frac == 0 { return "\(sign)\(whole)" }
    if frac % 10 == 0 { return "\(sign)\(whole).\(frac / 10)" }
    return frac < 10 ? "\(sign)\(whole).0\(frac)" : "\(sign)\(whole).\(frac)"
}
