// An Array of a subclass where an Array of its superclass is expected: assigned, passed to a
// `[Entity]` parameter, and still usable after; dispatch picks each element's own override
class Entity {
    let id: Int
    init(id: Int) { self.id = id }
    func show() -> String { "e\(id)" }
}
class Player: Entity { override func show() -> String { "p\(id)" } }
class Boss: Player { override func show() -> String { "B\(id)" } }

let ps = [Player(id: 1), Boss(id: 2)]
let es: [Entity] = ps
print(es.map { $0.show() })
func all(_ xs: [Entity]) -> String { xs.map { $0.show() }.joined(separator: ",") }
print(all(ps), ps.count)
let bosses = [Boss(id: 3)]
var mixed: [Entity] = [Entity(id: 0)]
mixed += bosses as [Entity]
mixed.append(contentsOf: ps as [Entity])
print(mixed.map { $0.show() })
let maybe: Entity? = ps.first
print(maybe!.show())
// a borrowing optional argument keeps its value usable after the call
func peek(_ x: borrowing Entity?) -> String { x?.show() ?? "none" }
let d: Entity? = Boss(id: 4)
print(peek(d), d!.show())
// an explicit cast to a generic superclass uses the written arguments
class Box<T> {
    let v: T
    init(_ v: T) { self.v = v }
    func show() -> String { "box" }
}
class Labeled<T>: Box<T> { override func show() -> String { "labeled" } }
let ls = [Labeled(7), Labeled(8)]
let bs = ls as [Box<Int>]
print(bs.map { $0.show() }, bs[1].v + 1)
