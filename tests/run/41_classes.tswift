// Class declarations, initializers, methods and stored-property access.

struct Point {
    var x: Int
    var y: Int

    mutating func moveBy(_ dx: Int) {
        x += dx
    }
}

final class Inventory: CustomStringConvertible {
    let name: String
    var items: [String] = []
    var counts: [String: Int] = [:]
    var position = Point(x: 0, y: 0)
    var tag: String?
    static let limit = 3

    init(name: String) {
        self.name = name
    }

    convenience init() {
        self.init(name: "default")
        items.append("starter")
    }

    init?(code: Int) {
        guard code > 0 else { return nil }
        self.name = "code\(code)"
        record("created")
    }

    func record(_ item: String) {
        items.append(item)
        counts[item, default: 0] += 1
    }

    func renameLast(_ to: String) {
        if !items.isEmpty {
            items[items.count - 1] = to
        }
    }

    var total: Int { items.count }

    var description: String {
        "\(name): \(items.joined(separator: ","))"
    }

    func move() {
        position.x += 2
        position.moveBy(5)
        self.position.y = position.x * 2
    }

    class func make() -> Inventory {
        Inventory(name: "made")
    }
}

final class Box<T> {
    var value: T

    init(_ value: T) {
        self.value = value
    }

    func replace(_ v: T) -> T {
        let old = value
        value = v
        return old
    }
}

func bump(_ n: inout Int) {
    n += 10
}

final class Pair {
    var a = 1
    var b = 2
}

func run() {
    let inv = Inventory(name: "tools")
    inv.record("hammer")
    inv.record("saw")
    inv.record("hammer")
    print(inv, inv.total, inv.counts["hammer"] ?? 0)
    inv.renameLast("drill")
    print(inv.items)
    inv.move()
    print(inv.position.x, inv.position.y)
    inv.tag = "blue"
    print(inv.tag ?? "-", Inventory.limit)
    let d = Inventory()
    print(d, "\(d)")
    if let c = Inventory(code: 7) {
        print(c.description, c.counts)
    }
    print(Inventory(code: 0) == nil)
    print(Inventory.make().name)

    let box = Box(41)
    print(box.replace(42), box.value, box)
    let names = Box<[String]>(["x"])
    names.value.append("y")
    print(names.value)

    let p = Pair()
    bump(&p.a)
    bump(&p.b)
    print(p.a, p.b)
}

run()
