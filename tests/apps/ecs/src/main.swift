// An entity-component system: a component class hierarchy, entities, systems behind a class-constrained protocol, downcasts.

let world = World()
world.add(Reaper())
world.add(Movement(bounds: (w: 20, h: 10)))
world.add(Combat())
print("systems:", world.systemNames.joined(separator: " "))

let hero = world.spawn("hero", Position(2, 2), Velocity(1, 0.5), Shield(20, absorb: 4), Regen(rate: 2))
let orc = world.spawn("orc", Position(8, 3), Velocity(-1, 0), Health(12))
orc.tags.insert("hostile")
_ = world.spawn("rock", Position(19, 9))
world.spawn("bat", Position(7, 1), Velocity(0, 3), Health(5)).tags.insert("critter")

print("t=0")
report(world)
for i in 1...4 {
    world.step(1)
    print("t=\(Int(world.time)) after step \(i)")
    report(world)
}

let healths = world.all(Health.self)
print("health components:", healths.map { "\(type(of: $0).kind):\($0.hp)" }.sorted())
let shields = world.entities.compactMap { $0.get(Shield.self) }
print("shields:", shields.count, shields.first.map { $0.absorb } ?? -1)
let comps: [Component] = world.entities.flatMap { $0.components.values }
var counts: [String: Int] = [:]
for c in comps {
    switch c {
    case is Shield: counts["shield", default: 0] += 1
    case let h as Health where h.hp < h.maxHP: counts["hurt", default: 0] += 1
    case is Health: counts["healthy", default: 0] += 1
    case let p as Position where p.x > 10: counts["east", default: 0] += 1
    default: counts["other", default: 0] += 1
    }
}
print("counts:", counts.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" }.joined(separator: " "))
if let combat = world.systemNames.first(where: { $0.hasPrefix("combat") }) { print("found", combat) }
let removed = hero.remove("regen")
print("removed regen:", removed.map { "\($0)" } ?? "none", "owner alive:", removed?.owner != nil)
let set: Set<Entity> = Set(world.entities)
print("unique entities:", set.count, set.contains(hero), set.contains(orc))
print("despawned:", world.despawn { $0.get(Velocity.self) == nil }.joined(separator: ","))
print("left:", world.entities.map(\.name))
