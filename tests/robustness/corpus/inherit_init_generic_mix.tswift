// Robustness (#346, step 8): failable and required inits, a class generic over its own subclass, chained subscripts, deinit order.
class P { init?(n: Int) { if n < 0 { return nil } }; required init() {} }
class Q: P { override init?(n: Int) { super.init(n: n) }; required init() { super.init() } }
class R<T>: Q { var t: T? = nil; required init() { super.init() } }
class S: R<S> { subscript(i: Int) -> S { self } }
let s = S()
let q: Q? = Q(n: -1)
let r = R<Int>()
print(s[0][1] === s, q == nil, r.t)
for x in [S(), S()] as [P] { print(x is R<S>, x as? S) }
class T1 { deinit { print("t1") } }
class T2<X>: T1 { var x: X; init(_ x: X) { self.x = x }; deinit { print("t2") } }
do { let _: T1 = T2(T2(1)) }
