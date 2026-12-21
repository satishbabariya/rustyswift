protocol System: AnyObject {
    var name: String { get }
    var priority: Int { get }
    func update(_ world: World, dt: Double)
}

extension System {
    var priority: Int { 0 }
    func log(_ s: String) { print("  [\(name)] \(s)") }
}

final class World {
    private var nextID = 1
    private(set) var entities: [Entity] = []
    private var systems: [any System] = []
    var time = 0.0

    func spawn(_ name: String, _ cs: Component...) -> Entity {
        let e = Entity(nextID, name)
        nextID += 1
        for c in cs { e.add(c) }
        entities.append(e)
        return e
    }
    func despawn(where pred: (Entity) -> Bool) -> [String] {
        let gone = entities.filter(pred).map(\.name)
        entities.removeAll(where: pred)
        return gone
    }
    func add(_ s: any System) {
        systems.append(s)
        systems.sort { $0.priority > $1.priority }
    }
    func query(_ kinds: String...) -> [Entity] { entities.filter { e in kinds.allSatisfy { e.has($0) } } }
    func all<T: Component>(_ t: T.Type) -> [T] { entities.compactMap { $0.get(t) } }
    func step(_ dt: Double) {
        time += dt
        for s in systems { s.update(self, dt: dt) }
        for e in entities { for c in e.components.values where c.enabled { c.tick(dt) } }
    }
    var systemNames: [String] { systems.map { "\($0.name)(\($0.priority))" } }
}
