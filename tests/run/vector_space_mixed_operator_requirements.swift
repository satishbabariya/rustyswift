protocol VectorSpace {
    static var zero: Self { get }
    static func + (lhs: Self, rhs: Self) -> Self
    static func * (lhs: Double, rhs: Self) -> Self
}
extension VectorSpace {
    func scaled(by k: Double) -> Self { k * self }
    static func average(_ xs: [Self]) -> Self {
        (1.0 / Double(xs.count)) * xs.reduce(.zero, +)
    }
}
struct V3: VectorSpace, CustomStringConvertible {
    var x = 0.0, y = 0.0, z = 0.0
    static var zero: V3 { V3() }
    static func + (a: V3, b: V3) -> V3 { V3(x: a.x + b.x, y: a.y + b.y, z: a.z + b.z) }
    static func * (k: Double, v: V3) -> V3 { V3(x: k * v.x, y: k * v.y, z: k * v.z) }
    var description: String { "<\(x) \(y) \(z)>" }
}
struct Particle<V: VectorSpace> {
    var pos: V
    var vel: V
    let mass: Double
    mutating func step(_ dt: Double) { pos = pos + dt * vel }
    func momentum() -> V { mass * vel }
}
var p = Particle(pos: V3.zero, vel: V3(x: 1, y: 2, z: 3), mass: 2)
p.step(0.5)
print(p.pos, p.momentum())
print(V3(x: 1, y: 1, z: 1).scaled(by: 3))
print(V3.average([V3(x: 2, y: 0, z: 0), V3(x: 0, y: 4, z: 0)]))
