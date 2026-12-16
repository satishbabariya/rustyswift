// Operator functions, Comparable via <, operator references, custom subscripts.
struct Vec2: Equatable {
    var x: Double, y: Double

    static func + (a: Vec2, b: Vec2) -> Vec2 { Vec2(x: a.x + b.x, y: a.y + b.y) }
    static func * (a: Vec2, k: Double) -> Vec2 { Vec2(x: a.x * k, y: a.y * k) }
    static prefix func - (v: Vec2) -> Vec2 { Vec2(x: -v.x, y: -v.y) }
}

let a = Vec2(x: 1, y: 2), b = Vec2(x: 0.5, y: -1)
print(a + b)
print(a * 3)
print(-a)
print(a + b == Vec2(x: 1.5, y: 1))

struct Version: Comparable {
    let major: Int, minor: Int
    static func < (l: Version, r: Version) -> Bool {
        (l.major, l.minor) < (r.major, r.minor)
    }
}

let vs = [Version(major: 1, minor: 10), Version(major: 1, minor: 2), Version(major: 0, minor: 9)]
print(vs.sorted().map { "\($0.major).\($0.minor)" })
print(vs.max()!.minor)

struct Matrix {
    var data: [Int]
    let cols: Int
    subscript(r: Int, c: Int) -> Int {
        get { data[r * cols + c] }
        set { data[r * cols + c] = newValue }
    }
}

var m = Matrix(data: [1, 2, 3, 4], cols: 2)
m[1, 0] = 30
print(m[0, 1], m[1, 0], m.data)
print([3, 1, 2].reduce(0, +), [3, 1, 2].sorted(by: >))
