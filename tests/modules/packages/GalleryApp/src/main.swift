import Gallery

class Square: Shape {
    override class var sides: Int { 4 }
    override class func name() -> String { "square (not a " + super.name() + ")" }
    override func area() -> Int { 16 }
}

class Right: Triangle {
    override class func name() -> String { "right " + super.name() }
    class func hypotenuse() -> String { "c of a \(name())" }
}

print(Shape.describe(), Square.describe(), Right.describe())
print(report(Square.self), report(Triangle.self), Right.hypotenuse())
let s = Shape.make(Square.self)
print(type(of: s), s.area(), type(of: s).sides)
let ts: [Shape.Type] = [Shape.self, Square.self, Right.self, type(of: hexagon())]
for t in ts {
    print(t, t.name(), t.sides, type(of: t.init()))
}
