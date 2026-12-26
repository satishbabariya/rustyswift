struct Login { let user: String }
struct Logout { let user: String; let reason: String }
final class EventBus {
    private var handlers: [ObjectIdentifier: [(Any) -> Void]] = [:]
    func on<E>(_ type: E.Type, _ h: @escaping (E) -> Void) {
        handlers[ObjectIdentifier(type), default: []].append { any in if let e = any as? E { h(e) } }
    }
    func emit<E>(_ e: E) { handlers[ObjectIdentifier(E.self)]?.forEach { $0(e) } }
}
let bus = EventBus(); var log: [String] = []
bus.on(Login.self) { log.append("in:\($0.user)") }
bus.on(Logout.self) { log.append("out:\($0.user):\($0.reason)") }
bus.on(Login.self) { e in log.append("audit:\(e.user.count)") }
bus.emit(Login(user: "ann")); bus.emit(Logout(user: "ann", reason: "idle")); bus.emit(42)
print(log)
let things: [Any] = [1, "two", 3.0, Login(user: "z"), [1, 2], Optional<Int>.none as Any]
for t in things {
    switch t {
    case let i as Int: print("int", i)
    case let s as String: print("str", s)
    case let d as Double: print("dbl", d)
    case let l as Login: print("login", l.user)
    case let a as [Int]: print("arr", a.count)
    default: print("other")
    }
}
final class Reg {
    var hs: [(Int) -> Void] = []
    func on(_ h: @escaping (Int) -> Void) { hs.append { x in h(x * 2) } }
    func on2(_ h: @escaping (Int) -> Void) { hs.append(h) }
    func fire(_ v: Int) { hs.forEach { $0(v) } }
}
let r = Reg(); r.on { print("a", $0) }; r.on2 { print("b", $0) }; r.fire(5)
let anyFns: [(Any) -> Void] = [{ print("got", $0) }]
let v = 3
anyFns.forEach { $0(v) }
anyFns[0]("s")
