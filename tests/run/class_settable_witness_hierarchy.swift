protocol P { var x: Int { get set } }
class A: P {
    var store = 0
    var x: Int { get { store } set { store = newValue; print("A set", newValue) } }
}
class B: A {
    override var x: Int { get { super.x * 10 } set { print("B set", newValue); super.x = newValue } }
}
func bump<T: P>(_ v: inout T) { v.x = v.x + 1 }
var a = A(); bump(&a); print(a.x)
var b: A = B(); b.x = 3; print(b.x)
class S: P { var x = 0 }
class S2: S {}
var s = S2(); bump(&s); print(s.x)
var bb = B(); bump(&bb); print(bb.x)
var asA: A = B(); bump(&asA); print(asA.x)
var items: [any P] = [A(), B(), S2()]
for i in items.indices { items[i].x = 2 }
print(items.map { $0.x })
