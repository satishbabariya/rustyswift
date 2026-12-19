// A protocol refining CustomStringConvertible, with `description` from its extension or the
// type: structs, final classes, and class hierarchies (own and inherited descriptions)
protocol Named: CustomStringConvertible { var id: String { get } }
extension Named { var description: String { "<\(id)>" } }
struct S: Named { let id: String }
final class C: Named { let id: String; init(_ i: String) { id = i } }
print(S(id: "s"), C("c"), [S(id: "t")])
let xs: [any Named] = [S(id: "a"), C("b")]
print(xs.map(\.description))
class HA: Named { let id: String; init(_ i: String) { id = i } }
class HB: HA {}
let hs: [HA] = [HA("a"), HB("b")]
print(hs, HB("c"))
let hn: [any Named] = [HA("x"), HB("y")]
print(hn.map(\.description))
protocol Tagged: CustomStringConvertible { var tag: String { get } }
class OA: Tagged { let id: String; var tag: String { id }; init(_ i: String) { id = i }; var description: String { "A(\(id))" } }
class OB: OA { override var description: String { "B(\(id))" } }
let ys: [OA] = [OA("a"), OB("b")]
print(ys, OB("c"))
let ts: [any Tagged] = [OA("x"), OB("y")]
print(ts.map(\.description), "\(ts[1])")
