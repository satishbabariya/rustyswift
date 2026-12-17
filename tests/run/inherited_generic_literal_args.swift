// Literal arguments for parameters typed by a generic superclass's type parameter, through a
// subclass that binds it (#391): `class Num: Holder<Double>` passes `1` as `1.0`.
class Holder<T> {
    var value: T
    init(value: T) { self.value = value }
    convenience init(twice v: T, _ unused: Int) { self.init(value: v) }
    func put(_ v: T) { value = v }
    func replaced(with v: T) -> T { let old = value; value = v; return old }
}
class Num: Holder<Double> {
    func twice() -> Double { value * 2 }
}
class Pair<U>: Holder<U> {}
final class Deep: Num {}

let n = Num(value: 1)
n.put(3)
print(n.twice(), n.replaced(with: 4), n.value)
let c = Num(twice: 5, 0)
print(c.value)
let p = Pair<Double>(value: 2)
p.put(5)
print(p.value)
let d = Deep(value: 7)
d.put(8)
print(d.twice())
let h = Holder<Double>(value: 2)
h.put(4)
print(h.value)
