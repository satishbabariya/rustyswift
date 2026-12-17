// Structs: memberwise init, default description, value semantics, mutating methods.
struct Point {
    var x: Int
    var y: Int
}

struct Rect {
    var origin: Point
    var width: Int
    var height: Int

    var area: Int { width * height }
    var center: Point {
        Point(x: origin.x + width / 2, y: origin.y + height / 2)
    }

    mutating func scale(by f: Int) {
        width *= f
        height *= f
    }

    func contains(_ pt: Point) -> Bool {
        pt.x >= origin.x && pt.x < origin.x + width && pt.y >= origin.y && pt.y < origin.y + height
    }
}

struct Person {
    let name: String
    var age: Int
    var nickname: String? = nil
}

// Ownership: Swift copies here; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    let p = Point(x: 1, y: 2)
    print(p)
    print(p.x + p.y)
    var q = copy p
    q.x = 10
    print(p.x, q.x)

    var r = Rect(origin: Point(x: 0, y: 0), width: 4, height: 2)
    print(r.area)
    r.scale(by: 3)
    print(r.width, r.height, r.area)
    print(r.center)
    print(r.contains(Point(x: 5, y: 5)), r.contains(Point(x: 12, y: 1)))
    r.origin.x = 7
    print(r.origin)

    let ann = Person(name: "Ann", age: 30)
    print(ann)
    let bob = Person(name: "Bob", age: 25, nickname: "Bobby")
    print(bob)
    print(bob.nickname ?? "-", ann.nickname ?? "-")
}

run()
