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
