// Optionals of a class and its subclass: `a ?? b` where the superclass's optional is expected
// (each side upcast, a call's type parameter steered by it), also through optional chains and
// in `if let h: Base = …`; `opt.map { $0.field }` on an optional object leaves it usable
class Health { var hp = 1 }
final class Shield: Health { var absorb = 3 }
final class Entity {
    var parts: [Health] = [Shield()]
    func get<T: Health>(_ t: T.Type) -> T? { parts.first { $0 is T } as? T }
}
let e: Entity? = Entity()
let h = e?.get(Health.self) ?? e?.get(Shield.self)
let h2: Health? = e?.get(Shield.self) ?? e?.get(Health.self)
print(h?.hp ?? 0, h2?.hp ?? 0)
let t = Entity()
if let x: Health = t.get(Shield.self) ?? t.get(Health.self) { print("bound", x.hp) }
if true, let x: Health = t.get(Shield.self) ?? t.get(Health.self) { print("bound again", x.hp) }

let shields = t.parts.compactMap { $0 as? Shield }
print(shields.first.map { $0.absorb } ?? -1)
let one: Shield? = shields.first
print(one.map { $0.absorb * 2 } ?? 0, one != nil, one?.absorb ?? 0)
