// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

enum ShapeError: Error {
    case negative
}

class Shape {
    let name: String
    init?(name: String) {
        if name.isEmpty { return nil }
        self.name = name
    }
    func area() -> Double { 0.0 }
    func describe() -> String { "\(name) with area \(area())" }
    func me() -> Shape { self }
}

class Rect: Shape {
    let w: Double
    let h: Double
    init?(w: Double, h: Double) {
        self.w = w
        self.h = h
        super.init(name: "rect")
    }
    override func area() -> Double { w * h }
}

final class Square: Rect {
    init?(side: Double) {
        super.init(w: side, h: side)
    }
    override func describe() -> String { "square: " + super.describe() }
}

class Base {
    var log: [String] = []
    init(tag: Int) throws {
        if tag < 0 { throw ShapeError.negative }
        log.append("base \(tag)")
    }
    func record(_ s: String) { log.append(s) }
    func run() -> Int {
        let f = { self.record("closure") }
        f()
        return log.count
    }
}

class Child: Base {
    let extra: Int
    init(extra: Int) throws {
        self.extra = extra
        try super.init(tag: extra)
        record("child \(extra)")
    }
}

if let s = Square(side: 2.0) {
    print(s.describe())
    let shape: Shape = s.me()
    print(shape.area())
    print(shape === s)
}
print(Rect(w: 1.0, h: 3.0)!.describe())
print(Shape(name: "") == nil)

do {
    let c = try Child(extra: 3)
    print(c.run(), c.log, c.extra)
    let b: Base = c
    b.record("via base")
    print(b.log)
    let any: AnyObject = b
    print(any)
} catch {
    print("error:", error)
}
do {
    _ = try Child(extra: -1)
} catch {
    print("error:", error)
}

var maybe: Shape? = Rect(w: 2.0, h: 2.0)
print(maybe?.area() ?? -1)
maybe = nil
print(maybe == nil)

func total(_ shapes: [Shape]) -> Double {
    var t = 0.0
    for s in shapes { t += s.area() }
    return t
}
print(total([Rect(w: 1.0, h: 2.0)!, Square(side: 3.0)!, Shape(name: "dot")!]))
