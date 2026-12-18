// `swap` comes from `stdlib/Swap.swift` (written in RustySwift, the crate `rustyswift_core`),
// declared `swap<T: ~Copyable & ~Escapable>` as in Swift's standard library: the values are
// exchanged, never copied. `~Copyable` on a generic parameter drops its implicit `Clone`.
final class Box {
    let name: String
    init(_ name: String) { self.name = name }
}
struct Token: ~Copyable {
    let id: Int
}
func exchange<T: ~Copyable>(_ a: inout T, _ b: inout T) {
    swap(&a, &b)
}
var a = 1
var b = 2
swap(&a, &b)
print(a, b)
var s1 = "left"
var s2 = "right"
swap(&s1, &s2)
print(s1, s2)
var xs = [1, 2]
var ys = [3]
swap(&xs, &ys)
print(xs, ys)
var p = Box("p")
var q = Box("q")
swap(&p, &q)
print(p.name, q.name)
var t1 = Token(id: 1)
var t2 = Token(id: 2)
exchange(&t1, &t2)
print(t1.id, t2.id)
