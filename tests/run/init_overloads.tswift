// Initializers overloaded by parameter type (#326): struct, class (designated and convenience,
// with `self.init` delegation), enum, generic and failable inits, resolved by argument types.
struct P {
    var v: String
    init(_ x: Int) { v = "i\(x)" }
    init(_ x: String) { v = "s" + x }
    init(_ x: Double, scale: Int = 1) { v = "d\(x * Double(scale))" }
    init(_ b: Bool) { self.init(b ? 1 : 0) }
}
print(P(1).v, P("a").v, P(2.5).v, P(true).v, P.init("z").v)
let ps = [P(3), P("q")]
print(ps.map { $0.v })

class Temp {
    var c: Double
    init(celsius: Double) { c = celsius }
    init(celsius: Int) { c = Double(celsius) + 0.5 }
    convenience init(_ s: String) { self.init(celsius: Double(s.count)) }
    convenience init(_ n: Int) { self.init(celsius: n) }
}
print(Temp(celsius: 3).c, Temp(celsius: 3.0).c, Temp("abcd").c, Temp(7).c)

enum Shape {
    case circle(Double), square(Double)
    init(_ r: Double) { self = .circle(r) }
    init(_ side: Int) { self = .square(Double(side)) }
}
func describe(_ s: Shape) -> String {
    switch s {
    case .circle(let r): return "circle \(r)"
    case .square(let a): return "square \(a)"
    }
}
print(describe(Shape(2.0)), describe(Shape(3)))

struct Box<T> {
    var items: [T]
    init(_ x: T) { items = [x] }
    init(_ xs: [T]) { items = xs }
}
print(Box(1).items.count, Box([1, 2, 3]).items.count)

struct Opt {
    var n: Int
    init?(_ s: String) { guard let v = Int(s) else { return nil }; n = v }
    init(_ n: Int) { self.n = n }
}
if let o = Opt("12") { print(o.n) }
print(Opt("x") == nil ? "nil" : "some", Opt(5).n)
struct Outer {
    struct Inner {
        var s: String
        init(_ x: Int) { s = "int" }
        init(_ x: String) { s = "str" }
    }
}
struct S { var a: Int }
extension S {
    init(_ x: Int) { a = x }
    init(_ x: String) { a = x.count }
}
print(Outer.Inner(1).s, Outer.Inner("x").s, S(a: 1).a, S(4).a, S("abc").a)
let xs = [1, 2].map { S($0) }
print(xs.map { $0.a })
