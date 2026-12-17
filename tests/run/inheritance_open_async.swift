// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// `open` `async` methods of a class hierarchy: a boxed-future slot dispatches them, so another
// module's subclass can override them too (tests/modules/packages/CopiersApp) (#346).
open class Shape {
    public let name: String
    public init(name: String) { self.name = name }
    open func area(scale: Int) async -> Int { 0 }
    open func log(_ line: String) async { print(name + ": " + line) }
    open func label() async -> String { "shape " + name }
}

open class Rect: Shape {
    let w: Int
    let h: Int
    public init(name: String, w: Int, h: Int) {
        self.w = w
        self.h = h
        super.init(name: name)
    }
    open override func area(scale: Int) async -> Int { w * h * scale }
    open override func label() async -> String { "rect(" + (await super.label()) + ")" }
}

final class Square: Rect {
    init(name: String, side: Int) { super.init(name: name, w: side, h: side) }
    override func label() async -> String { "square " + (await super.label()) }
    override func log(_ line: String) async { print("[square] " + line) }
}

final class Dot: Shape {}

func total<S: Shape>(_ shapes: [S]) async -> Int {
    var sum = 0
    for s in borrow shapes {
        sum += await s.area(scale: 2)
    }
    return sum
}

let shapes: [Shape] = [Shape(name: "s"), Rect(name: "r", w: 2, h: 3), Square(name: "q", side: 4), Dot(name: "d")]
for s in borrow shapes {
    print(await s.label(), await s.area(scale: 1))
    await s.log("hi")
}
print(await total(copy shapes))
let r: Rect = Square(name: "z", side: 1)
print(await r.label())
