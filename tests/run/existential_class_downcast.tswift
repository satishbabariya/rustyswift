// Downcasts from an `any P` of a protocol that is not class-constrained to a class, with or
// without subclasses (#392).
protocol Describable { func describe() -> String }
class Box: Describable {
    let id: Int
    init(id: Int) { self.id = id }
    func describe() -> String { "box \(id)" }
}
class Sub: Box {
    override func describe() -> String { "sub \(id)" }
    func extra() -> String { "extra \(id)" }
}
final class Leaf: Sub {}
final class Lone: Describable { func describe() -> String { "lone" } }
struct Plain: Describable { func describe() -> String { "plain" } }

let items: [any Describable] = [Box(id: 1), Sub(id: 2), Leaf(id: 3), Lone(), Plain()]
for d in borrow items {
    var s = d.describe() + ":"
    if let x = d as? Sub { s += " " + x.extra() }
    if d is Box { s += " box" }
    if d is Leaf { s += " leaf" }
    if let l = d as? Lone { s += " " + l.describe() }
    print(s)
}
let one: any Describable = Leaf(id: 9)
let forced = one as! Box
print(forced.describe(), (one as? Sub)?.extra() ?? "-")
func check(_ d: borrowing any Describable) -> Bool { d is Sub }
print(check(Plain()), check(Sub(id: 4)))

// generic classes, with a cast written with its type arguments
class Holder<T>: Describable {
    var value: T
    init(value: T) { self.value = value }
    func describe() -> String { "holder" }
}
class Wrapped<T>: Holder<T> {
    override func describe() -> String { "wrapped" }
}
class Num: Holder<Double> {
    func twice() -> Double { value * 2 }
}
let g: [any Describable] = [Wrapped<Double>(value: 1.5), Num(value: 2.0), Holder<Int>(value: 3)]
for d in borrow g {
    var s = d.describe() + ":"
    if let w = d as? Wrapped<Double> { s += " \(w.value)" }
    if d is Holder<Double> { s += " holder<Double>" }
    if let n = d as? Num { s += " \(n.twice())" }
    if let h = d as? Holder<Int> { s += " int \(h.value)" }
    print(s)
}
