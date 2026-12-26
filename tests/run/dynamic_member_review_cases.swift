enum Mode { case on, off }
struct State { var mode: Mode; var n: Int }
@dynamicMemberLookup
struct Box<T> {
    var value: T
    subscript<U>(dynamicMember kp: WritableKeyPath<T, U>) -> U {
        get { value[keyPath: kp] }
        set { value[keyPath: kp] = newValue }
    }
}
@dynamicMemberLookup
struct Cfg {
    var values: [String: String]
    subscript(dynamicMember key: String) -> String { values[key] ?? "?" }
}
@dynamicMemberLookup
class Settings {
    var store: [String: Int] = [:]
    subscript(dynamicMember key: String) -> Int {
        get { store[key] ?? 0 }
        set { store[key] = newValue }
    }
}
class Child: Settings {}
@dynamicMemberLookup
struct Counts {
    var description: String { "counts" }
    subscript(dynamicMember key: String) -> Int { key.count }
}
var b = Box(value: State(mode: .on, n: 1))
print(b.mode == .on, b.mode == .off)
b.n &+= 2
print(b.n)
let cfg = Cfg(values: ["host": "h"])
print(cfg.host + "!")
let c = Child()
c.volume = 4
print(c.volume)
var calls = 0
let s = Settings()
func pick() -> Settings { calls += 1; return s }
pick().level += 1
print(s.level, calls)
print(Counts().description, Counts().abc)
