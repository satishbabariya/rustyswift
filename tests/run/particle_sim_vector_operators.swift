// struct-heavy simulation: particles, vectors with operators, Codable-free serialization
struct Vec2: Equatable, CustomStringConvertible {
    var x, y: Double
    static let zero = Vec2(x: 0, y: 0)
    static func + (a: Vec2, b: Vec2) -> Vec2 { Vec2(x: a.x + b.x, y: a.y + b.y) }
    static func - (a: Vec2, b: Vec2) -> Vec2 { Vec2(x: a.x - b.x, y: a.y - b.y) }
    static func * (a: Vec2, k: Double) -> Vec2 { Vec2(x: a.x * k, y: a.y * k) }
    static func += (a: inout Vec2, b: Vec2) { a = a + b }
    static prefix func - (a: Vec2) -> Vec2 { Vec2(x: -a.x, y: -a.y) }
    var length: Double { (x * x + y * y).squareRoot() }
    var description: String { "(\(x), \(y))" }
}
struct Particle { var pos: Vec2; var vel: Vec2; let mass: Double }
struct World {
    var ps: [Particle]; let gravity = Vec2(x: 0, y: -10); let floor = 0.0
    mutating func step(_ dt: Double) {
        for i in ps.indices {
            ps[i].vel += gravity * dt
            ps[i].pos += ps[i].vel * dt
            if ps[i].pos.y < floor { ps[i].pos.y = floor; ps[i].vel = Vec2(x: ps[i].vel.x * 0.9, y: -ps[i].vel.y * 0.5) }
        }
    }
    var centerOfMass: Vec2 {
        let m = ps.reduce(0) { $0 + $1.mass }
        return ps.reduce(.zero) { $0 + $1.pos * $1.mass } * (1 / m)
    }
}
var w = World(ps: [Particle(pos: Vec2(x: 0, y: 10), vel: Vec2(x: 1, y: 0), mass: 1), Particle(pos: Vec2(x: 5, y: 2), vel: Vec2(x: -1, y: 3), mass: 3)])
for t in 1...20 { w.step(0.1); if t % 5 == 0 { print(t, w.ps.map { "\($0.pos.x.rounded()) \(($0.pos.y * 100).rounded() / 100)" }) } }
print(w.centerOfMass.length > 0, -Vec2(x: 1, y: 2), Vec2.zero == Vec2(x: 0, y: 0))
