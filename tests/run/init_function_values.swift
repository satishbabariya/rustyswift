func apply<A, B>(_ x: A, _ f: (A) -> B) -> B { f(x) }
print(apply(5, String.init))
print([1, 2].map(String.init))
let f: (Int) -> String = String.init
print(f(7))
struct P { let x: Int; init(_ x: Int) { self.x = x } }
print([1, 2].map(P.init).map(\.x))
print(apply(3, P.init).x)
let g = P.init
print(g(9).x)
