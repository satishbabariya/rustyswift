final class Movement: System {
    let name = "move"
    var priority: Int { 10 }
    var bounds: (w: Double, h: Double)
    init(bounds: (w: Double, h: Double)) { self.bounds = bounds }
    func update(_ world: World, dt: Double) {
        for e in world.query("position", "velocity") {
            guard let p = e.get(Position.self), let v = e.get(Velocity.self) else { continue }
            p.x += v.dx * dt
            p.y += v.dy * dt
            if p.x < 0 || p.x > bounds.w { v.dx = -v.dx; p.x = min(max(p.x, 0), bounds.w); log("\(e.name) bounced x") }
            if p.y < 0 || p.y > bounds.h { v.dy = -v.dy; p.y = min(max(p.y, 0), bounds.h); log("\(e.name) bounced y") }
        }
    }
}

final class Combat: System {
    let name = "combat"
    var priority: Int { 5 }
    var hits: [(attacker: String, target: String, dmg: Int)] = []
    func update(_ world: World, dt: Double) {
        let fighters = world.entities.filter { $0.tags.contains("hostile") }
        for a in fighters {
            guard let ap = a.get(Position.self) else { continue }
            for t in world.entities where t !== a && !t.tags.contains("hostile") {
                guard let tp = t.get(Position.self) else { continue }
                let d = abs(ap.x - tp.x) + abs(ap.y - tp.y)
                if d <= 3, let h: Health = t.get(Shield.self) ?? t.get(Health.self) {
                    let before = h.hp
                    h.damage(7)
                    hits.append((a.name, t.name, before - h.hp))
                    log("\(a.name) hits \(t.name): \(h)")
                }
            }
        }
    }
}

final class Reaper: System {
    let name = "reaper"
    func update(_ world: World, dt: Double) {
        let dead = world.despawn { e in
            switch e.components["shield"] ?? e.components["health"] {
            case let h as Health: return !h.alive
            default: return false
            }
        }
        if !dead.isEmpty { log("removed \(dead.joined(separator: ", "))") }
    }
}

func report(_ world: World) {
    for e in world.entities.sorted(by: { $0.id < $1.id }) { print("  \(e)") }
}
