final class Entity: CustomStringConvertible, Hashable {
    let id: Int
    let name: String
    private(set) var components: [String: Component] = [:]
    var tags: Set<String> = []
    init(_ id: Int, _ name: String) { self.id = id; self.name = name }

    @discardableResult
    func add(_ c: Component) -> Entity {
        c.owner = self
        components[type(of: c).kind] = c
        return self
    }
    func get<T: Component>(_ t: T.Type) -> T? { components[t.kind] as? T }
    func has(_ kinds: String...) -> Bool { kinds.allSatisfy { components[$0] != nil } }
    func remove(_ kind: String) -> Component? { components.removeValue(forKey: kind) }

    var description: String {
        let cs = components.keys.sorted().map { "\(components[$0]!)" }.joined(separator: ", ")
        return "#\(id) \(name) {\(cs)}"
    }
    static func == (a: Entity, b: Entity) -> Bool { a === b }
    func hash(into h: inout Hasher) { h.combine(id) }
}
