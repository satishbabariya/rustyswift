// Ownership: `var c = copy a` keeps `a` usable (valid Swift 5.9+).
// Operator overloading on user types: arithmetic, compound assignment, prefix minus,
// equality, scalar multiplication on both sides, and operators used as function values.

struct Vec: Equatable, CustomStringConvertible {
    var x: Int
    var y: Int

    static func + (a: Vec, b: Vec) -> Vec { Vec(x: a.x + b.x, y: a.y + b.y) }
    static func - (a: Vec, b: Vec) -> Vec { Vec(x: a.x - b.x, y: a.y - b.y) }
    static prefix func - (v: Vec) -> Vec { Vec(x: -v.x, y: -v.y) }
    static func * (k: Int, v: Vec) -> Vec { Vec(x: k * v.x, y: k * v.y) }
    static func * (v: Vec, k: Int) -> Vec { k * v }
    static func += (a: inout Vec, b: Vec) { a = a + b }
    static func * (a: Vec, b: Vec) -> Int { a.x * b.x + a.y * b.y }

    var description: String { "<\(x), \(y)>" }
}

let a = Vec(x: 1, y: 2)
let b = Vec(x: 3, y: -1)
print(a + b, a - b, -a, 3 * a, b * 2)
var c = copy a
c += b
c += Vec(x: 10, y: 10)
print(c, c == Vec(x: 14, y: 11), c != a)
print(a * b, (a + b) * (a - b), 2 * a * b)
let path = [Vec(x: 1, y: 0), Vec(x: 0, y: 1), Vec(x: -2, y: 0)]
print(path.reduce(Vec(x: 0, y: 0), +))
print(path.map { $0 * $0 }, path.contains(Vec(x: 0, y: 1)), path.map { $0 * 3 }.reduce(Vec(x: 0, y: 0), +))
