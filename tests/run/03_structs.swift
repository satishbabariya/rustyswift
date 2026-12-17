struct Point: Equatable, Copyable {
    var x: Int
    var y: Int

    func distanceSquared(to other: Point) -> Int {
        let dx = x - other.x
        let dy = y - other.y
        return dx * dx + dy * dy
    }

    mutating func moveBy(dx: Int, dy: Int) {
        x += dx
        y += dy
    }

    var isOrigin: Bool { x == 0 && y == 0 }

    static let origin = Point(x: 0, y: 0)
}

struct Counter {
    var count: Int = 0
    let label: String

    init(label: String) {
        self.label = label
    }

    mutating func increment() {
        count += 1
    }
}

var p = Point(x: 3, y: 4)
print(p.distanceSquared(to: Point.origin))
p.moveBy(dx: -3, dy: -4)
print(p.isOrigin)
print(p == Point.origin)

var c = Counter(label: "clicks")
c.increment()
c.increment()
print("\(c.label): \(c.count)")
