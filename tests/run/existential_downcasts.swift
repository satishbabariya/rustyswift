// `as?`, `as!` and `is` from `any P` to a concrete type, in expressions, `switch` and `for case`
protocol Event { var timestamp: Int { get } }
struct Click: Event { let timestamp: Int; let x: Int, y: Int }
struct Key: Event { let timestamp: Int; let code: String }
enum Tick: Event { case once; var timestamp: Int { 0 } }
final class Resize: Event {
    let timestamp: Int
    var width: Int
    init(_ t: Int, width: Int) { timestamp = t; self.width = width }
}
final class EventBus {
    private var handlers: [String: [(any Event) -> Void]] = [:]
    func on(_ name: String, _ h: @escaping (any Event) -> Void) { handlers[name, default: []].append(h) }
    func emit(_ name: String, _ e: any Event) { handlers[name]?.forEach { $0(e) } }
}
var log: [String] = []
let bus = EventBus()
bus.on("click") { e in
    if let c = e as? Click { log.append("click \(c.x),\(c.y)@\(c.timestamp)") }
}
bus.on("key") { e in
    guard let k = e as? Key else { return }
    log.append("key \(k.code)")
}
bus.emit("click", Click(timestamp: 1, x: 3, y: 4))
bus.emit("key", Key(timestamp: 2, code: "q"))
bus.emit("key", Click(timestamp: 3, x: 0, y: 0))
print(log)
let r = Resize(4, width: 640)
let evs: [any Event] = [Click(timestamp: 1, x: 5, y: 6), Key(timestamp: 2, code: "a"), Tick.once, r]
for e in evs {
    switch e {
    case let c as Click: print("click", c.x)
    case is Key: print("a key")
    case let z as Resize where z.width > 100: print("wide", z.width)
    default: print("other", e.timestamp)
    }
}
print(evs.filter { $0 is Click }.count, (evs[1] as! Key).code, (evs[0] as? Key)?.code ?? "-")
for case let k as Key in evs { print("for case", k.code) }
for case is Tick in evs { print("a tick") }
print(evs.compactMap { $0 as? Click }.map(\.x))
// a downcast class value is the same object
if let z = evs[3] as? Resize { z.width = 800 }
print(r.width)
// the copy of a struct is a copy
var c = evs[0] as! Click
c = Click(timestamp: 9, x: 9, y: 9)
print((evs[0] as! Click).x, c.x)
