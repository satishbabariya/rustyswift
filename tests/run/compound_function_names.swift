// Functions named with their argument labels as values (`P.init(a:b:)`, `add(_:_:)`,
// `s.hasPrefix(_:)`), and initializers named explicitly (`P.init(a: 1, b: "x")`)
struct P { let a: Int; let b: String }
func add(_ x: Int, _ y: Int) -> Int { x + y }
func scale(_ x: Int, by k: Int) -> Int { x * k }
print(zip([1, 2], ["x", "y"]).map(P.init(a:b:)).map(\.b), [1, 2].map(String.init(describing:)))
print([(1, 2), (3, 4)].map(add(_:_:)), [1, 2, 3].reduce(0, add(_:_:)))
let f = scale(_:by:)
print(f(3, 4), ["ab", "cd", "ax"].filter("abc".hasPrefix(_:)))
let p = P.init(a: 1, b: "x")
print(p.a)
let q = [1,2].map { P.init(a: $0, b: "y") }
print(q.count)
