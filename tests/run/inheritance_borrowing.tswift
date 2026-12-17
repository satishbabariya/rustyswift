// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// `borrowing` parameters of classes with subclasses: subscripted, passed on, given the element
// of a `for x in borrow xs` loop, a subclass's object, or another `borrowing` parameter (#379).
class A {
    let tag: String
    init(tag: String) { self.tag = tag }
    subscript(i: Int) -> Int { i }
    func m() -> String { "A" }
}
class B: A {
    override subscript(i: Int) -> Int { i * 2 }
    override func m() -> String { "B" }
}
final class C: B {
    override func m() -> String { "C" }
}
func f(_ a: borrowing A) -> Int { a[3] }
func g(_ a: borrowing A) -> String { a.m() + "\(a[1])" }
func h(_ a: borrowing A) -> String { g(a) + "/" + a.tag }
func k(_ b: borrowing B) -> String { h(b) }
func leaf(_ c: borrowing C) -> String { "\(c[5])" + h(c) }
func io(_ a: inout A) -> String { a = C(tag: "new"); return g(a) }
class Holder {
    let n: Int
    init(_ a: borrowing A) { n = a[10] }
}
let xs: [A] = [A(tag: "a"), B(tag: "b"), C(tag: "c")]
for x in borrow xs {
    print(f(x), g(x), h(x), x[2])
}
let b = B(tag: "bb")
print(k(b), f(b), g(b))
let c = C(tag: "cc")
print(leaf(c), f(c))
var v: A = A(tag: "old")
print(io(&v), v.tag)
print(Holder(xs[1]).n)
