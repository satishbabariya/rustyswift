// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// `open` classes and members in one module: an open class with no subclass dispatches like any
// class with subclasses; an `open var` can be overridden with observers (#346, step 6).
open class Shape {
    open var sides: Int = 0
    public var name: String
    public init(name: String) { self.name = name }
    open func area() -> Double { 0 }
    open subscript(i: Int) -> Int { i * sides }
}

open class Square: Shape {
    public let side: Double
    public init(side: Double) {
        self.side = side
        super.init(name: "square")
    }
    open override func area() -> Double { side * side }
    open override var sides: Int {
        willSet { print("square sides \(sides) -> \(newValue)") }
    }
}

let s = Shape(name: "blob")
s.sides = 3
print(s.name, s.sides, s.area(), s[2])
let q = Square(side: 1.5)
q.sides = 5
let all: [Shape] = [s, q]
for x in borrow all {
    print(x.name, x.sides, x.area(), x[3])
}
