// Ownership: `twice` reads the inout value into `f`, so it passes `copy value` (valid Swift 5.9+).
// inout through nested properties and array elements, mutating methods on elements,
// inout parameters of generic and tuple type, and swapping elements with swapAt.
struct Vec2 {
    var x: Int
    var y: Int

    mutating func scale(_ k: Int) {
        x *= k
        y *= k
    }
}

struct Body {
    var pos: Vec2
    var vel: Vec2
    var history: [Vec2] = []

    mutating func step() {
        history.append(Vec2(x: pos.x, y: pos.y))
        pos.x += vel.x
        pos.y += vel.y
    }
}

func reflect(_ v: inout Vec2) {
    v.x = -v.x
}

func addTo(_ n: inout Int, _ d: Int) {
    n += d
}

func twice<T>(_ value: inout T, _ f: (T) -> T) {
    value = f(f(copy value))
}

func normalize(_ pair: inout (lo: Int, hi: Int)) {
    if pair.lo > pair.hi {
        let t = pair.lo
        pair.lo = pair.hi
        pair.hi = t
    }
}

var bodies = [
    Body(pos: Vec2(x: 0, y: 0), vel: Vec2(x: 1, y: 2)),
    Body(pos: Vec2(x: 10, y: 10), vel: Vec2(x: -3, y: 0)),
]
for _ in 0..<3 {
    for i in bodies.indices {
        bodies[i].step()
    }
}
reflect(&bodies[1].vel)
bodies[1].step()
bodies[0].vel.scale(10)
bodies[0].step()
addTo(&bodies[0].pos.y, 1000)
addTo(&bodies[1].history[0].x, -10)
for b in bodies {
    print(b.pos, b.vel.x, b.vel.y, b.history.count, b.history[0].x)
}
var counter = 5
twice(&counter) { $0 * 3 }
var label = "a"
twice(&label) { $0 + $0 }
var nums = [3, 1, 2]
twice(&nums) { $0.map { $0 + 1 } }
print(counter, label, nums)
var range = (lo: 9, hi: 4)
normalize(&range)
print(range.lo, range.hi)
var matrix = [[1, 2], [3, 4], [5, 6]]
addTo(&matrix[2][1], 60)
matrix.swapAt(0, 2)
matrix[1].swapAt(0, 1)
print(matrix)
