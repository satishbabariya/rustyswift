// `.init(...)` where the expected type is known: arguments, annotations, optionals,
// nested generic types and classes.
struct P { let x: Int }
final class Box { let name: String; init(name: String) { self.name = name } }
var ps: [P] = []
ps.append(.init(x: 1))
let q: P = .init(x: 2)
func take(_ p: P) -> Int { p.x }
let maybe: P? = .init(x: 5)
let b: Box = .init(name: "box")
print(ps.count, q.x, take(.init(x: 3)), maybe!.x, b.name)
struct G<T> { struct E { let v: T }; var es: [E] = [] }
var g = G<Int>()
g.es.append(.init(v: 4))
print(g.es[0].v)
