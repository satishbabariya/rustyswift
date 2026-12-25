import Plane
struct Square: Shape {
    let s: Double
    var area: Double { s * s }
    func scaled(by f: Double) -> Square { Square(s: s * f) }
}
print(Circle(r: 1), Square(s: 2).bigger())
print(totalArea([Square(s: 1), Square(s: 3)]), totalArea([Circle(r: 1)]))
let p = Polygon([(1, 2), (5, 0), (3, 3)])
print(p.maxX!, Polygon<Double>([]).maxX as Any)
print(Units.allCases.map { "\($0.rawValue)=\($0.factor)" }, Units(rawValue: "cm")!)
let shapes: [any Shape] = [Circle(r: 2), Square(s: 1)]
print(shapes.map(\.area))
