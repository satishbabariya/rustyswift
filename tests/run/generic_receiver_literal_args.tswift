// A literal argument for a parameter typed by the receiver's type parameter (#391): the
// receiver's type argument types it (`Box<Double>` takes `4` as `4.0`).
struct Box<T> {
    var value: T
    mutating func put(_ v: T) { value = v }
    func with(_ v: T, times n: Int) -> [T] { Array(repeating: v, count: n) }
}
var bx = Box<Double>(value: 1)
bx.put(4)
print(bx.value, bx.with(2, times: 2))
let m = Box<String?>(value: "a")
print(m.value ?? "nil")
var bd = Box(value: 2.5)
bd.put(3)
print(bd.value)
final class Cell<T> {
    var v: T
    init(_ v: T) { self.v = v }
    func set(_ x: T) { v = x }
}
let c = Cell<Double>(1)
c.set(2)
print(c.v)
final class Holder<T> {
    var value: T
    init(value: T) { self.value = value }
    func put(_ v: T) { value = v }
    func get() -> T { value }
}
let o = Holder<Int?>(value: 4)
o.put(nil)
print(o.get() ?? -1)
struct Pair<A, B> {
    var a: A
    var b: B
    static func make(_ a: A, _ b: B) -> Pair<A, B> { Pair(a: a, b: b) }
}
let p = Pair<Double, String?>.make(1, "x")
print(p.a, p.b ?? "")
