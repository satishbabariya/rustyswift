// Top-level lets used by functions, nested functions capturing locals (#68),
// switch over a borrowing parameter (#65), W<Int>? (#67).
let limit = 10
let names = ["a", "b"]
let scale: Double = 1.5
let greeting = "hi \(limit)"
struct P { var x: Int; var y: Int }
let origin = P(x: 0, y: limit)
func check(_ x: Int) -> Bool { x < limit }
func show() { print(names, names.count, scale * 2.0, greeting, origin.y) }
func shadow(_ limit: Int) -> Int { limit + 1 }
print(check(3), check(30), limit)
show()
print(shadow(1))
var total = 0
for n in names { total += n.count }
print(total)
func outer() -> Int {
    let k = 3
    func helper(_ x: Int) -> Int { x * k }
    func add(a: Int, b: Int) -> Int { a + b + k }
    func pure(_ x: Int) -> Int { x + 1 }
    return helper(4) + add(a: 1, b: 2) + pure(0)
}
func counter() -> Int {
    var count = 0
    func bump() { count += 1 }
    bump()
    bump()
    return count
}
func fact(_ n: Int) -> Int {
    func go(_ n: Int, _ acc: Int) -> Int { n <= 1 ? acc : go(n - 1, acc * n) }
    return go(n, 1)
}
print(outer(), counter(), fact(5))
enum Shape { case circle(Double), rect(w: Double, h: Double), named(String, Int) }
func area(_ s: borrowing Shape) -> Double {
    switch s {
    case .circle(let r) where r > 10.0: return 0.0
    case .circle(let r): return 3.0 * r * r
    case let .rect(w, h): return w * h
    case .named(let n, 0): return Double(n.count)
    case .named(_, let k): return Double(k)
    }
}
func kind(_ n: borrowing Int) -> String {
    switch n {
    case 0: return "zero"
    case 1...9: return "small"
    default: return "big"
    }
}
func word(_ s: borrowing String) -> Int {
    switch s {
    case "a": return 1
    default: return s.count
    }
}
func opt(_ o: borrowing String?) -> String {
    switch o {
    case .some(let v): return copy v
    case .none: return "none"
    }
}
let sh = Shape.named("abc", 0)
print(area(Shape.circle(1.0)), area(Shape.rect(w: 2.0, h: 3.0)), area(sh), area(Shape.named("x", 4)))
print(kind(0), kind(5), kind(50), word("a"), word("xyz"), opt(Optional("q")), opt(nil))
print(sh)
struct Wrap<T> { var v: T }
let w: Wrap<Int>? = nil
let a: Array<Int>? = nil
let r: Result<Int, Never>? = nil
let q: [Wrap<Int>?] = [nil, Wrap(v: 1)]
print(w == nil, a, r == nil, q.count)
