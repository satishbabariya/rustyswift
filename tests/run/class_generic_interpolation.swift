// A generic class's methods print values of its unconstrained type parameters, as Swift does
class Box<T> {
    let v: T
    init(_ v: T) { self.v = v }
    func show() -> String { "box \(v)" }
    func dump() { print("dump", v) }
}
class Labeled<T>: Box<T> { override func show() -> String { "labeled \(v)" } }
struct P { let x: Int }
let bs: [Box<Int>] = [Labeled(7), Box(8)]
print(bs.map { $0.show() })
Box("hi").dump()
print(Box(P(x: 1)).show())
print(Box([1, 2]).show(), Box(Optional(3)).show())
