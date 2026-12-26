protocol Shape { var area: Double { get }; var name: String { get } }
extension Shape { var name: String { String(describing: type(of: self)) } }
class Polygon: Shape, CustomStringConvertible {
    let sides: Int
    init(sides: Int) { self.sides = sides }
    var area: Double { 0 }
    var description: String { "\(name)(\(sides) sides, area \(area))" }
    class func make() -> Polygon { Polygon(sides: 0) }
}
class Rect: Polygon {
    let w: Double, h: Double
    init(w: Double, h: Double) { self.w = w; self.h = h; super.init(sides: 4) }
    override var area: Double { w * h }
    override class func make() -> Polygon { Rect(w: 1, h: 1) }
}
final class Square: Rect {
    init(_ s: Double) { super.init(w: s, h: s) }
    override var description: String { "Square! " + super.description }
}
struct Circle: Shape { let r: Double; var area: Double { 3 * r * r } }
let shapes: [Shape] = [Rect(w: 2, h: 3), Square(2), Circle(r: 1), Polygon(sides: 5)]
for s in shapes { print(s.name, s.area) }
print(shapes.map(\.area).max()!, shapes.sorted { $0.area < $1.area }.map(\.name))
let polys: [Polygon] = [Rect(w: 1, h: 2), Square(3)]
for p in polys { print(p) }
let types: [Polygon.Type] = [Polygon.self, Rect.self]
print(types.map { $0.make().area })
if let sq = polys.last as? Square { print("square", sq.w) }
print(polys.filter { $0 is Square }.count, shapes.compactMap { $0 as? Rect }.count)
