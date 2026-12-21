// A generic parameter bound to a class with overridable type members: `T.kind`, `t.kind`
// (`t: T.Type`), `T.make()` reach the class `T` is, and `T.self` prints its name
class Component {
    class var kind: String { "component" }
    class func make() -> String { "c" }
}
class Health: Component {
    override class var kind: String { "health" }
}
final class Shield: Health {
    override class var kind: String { "shield" }
    override class func make() -> String { "s" }
}
func kindOf<T: Component>(_ t: T.Type) -> String { t.kind }
func describe<T: Component>(_ t: T.Type) -> String { "\(T.self): " + T.kind + T.make() }
func name<T>(_ t: T.Type) -> String { String(describing: t) }
print(kindOf(Health.self), kindOf(Component.self), kindOf(Shield.self))
print(describe(Shield.self), describe(Health.self), describe(Component.self))
print(name(Shield.self), name(Health.self), [name(Component.self)], name(Int.self))

final class Store {
    var parts: [String: Component] = [:]
    func add(_ c: Component) { parts[type(of: c).kind] = c }
    func get<T: Component>(_ t: T.Type) -> T? { parts[t.kind] as? T }
}
let s = Store()
s.add(Shield())
s.add(Health())
print(s.get(Shield.self) != nil, s.get(Health.self) != nil, s.get(Component.self) == nil)
