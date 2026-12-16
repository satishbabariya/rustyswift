enum Light: Equatable {
    case red, green
    var isRed: Bool { self == .red }
    mutating func toggle() { self = self == .red ? .green : .red }
}
extension Int {
    func times(_ f: () -> Void) { for _ in 0..<self { f() } }
}
struct P { var x: Int
    func moved(_ d: Int) -> P { var c = self; c.x += d; return c }
    func same() -> P { self }
}
var l = Light.red
l.toggle()
print(l.isRed)
2.times { print("hi") }
print(P(x: 1).moved(2).same().x)
let a = [1, 2, 3]
let b = [10, 20, 30]
print(zip(copy a, copy b).map { $1 - $0 })
print(zip(a, b).filter { x, y in x + y > 20 }.count)
let d = ["x": 1]
d.forEach { (k, v) in print(k, v) }
