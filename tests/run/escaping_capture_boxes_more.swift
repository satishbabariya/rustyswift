// Variables shared by escaping closures, declared in a function, a nested function, a returned
// closure and in top-level code, and reached through stored values and enum payloads.

struct Job { let name: String; let run: () -> Void }
enum Event { case idle, fire(() -> Int) }

final class Hub {
    var registry: [() -> Void] = []
    func later(_ f: @escaping () -> Void) { registry.append(f) }
}

func work(_ hub: Hub) -> [Job] {
    var log = ""
    var count = 0
    func note(_ s: String) { log += s; count += 1 }
    hub.later { note("a") }
    let jobs = [Job(name: "x", run: { note("x") }), Job(name: "y", run: { count += 10 })]
    let e = Event.fire({ count += 100; return count })
    for j in jobs { j.run() }
    if case .fire(let f) = e { print("fire", f()) }
    hub.registry.forEach { $0() }
    print(log, count)
    defer { print("deferred", count) }
    return jobs
}

func adder() -> (Int) -> (Int) -> Int {
    var calls = 0
    return { a in
        calls += 1
        return { b in calls += 1; return a + b + calls }
    }
}

let js = work(Hub())
js[1].run()
let ad = adder()
let f5 = ad(5)
print(f5(1), f5(1), ad(0)(0))

// top-level code
var clicks = 0
let handlers: [() -> Void] = [{ clicks += 1 }, { clicks *= 3 }]
for h in handlers { h() }
print("clicks", clicks)
var word = "a"
var appenders: [(String) -> Void] = []
appenders.append { word += $0 }
appenders[0]("b"); word += "c"; appenders[0]("d")
print(word)

// a closure that does not escape uses the shared variable and a class reference in place
final class Cell { var v = 2 }
func mixed(_ hub: Hub) {
    var n = 0
    let cell = Cell()
    hub.later { n += 1 }
    [1, 2].forEach { n += $0 * cell.v }
    hub.registry.forEach { $0() }
    cell.v += 1
    print("mixed", n, cell.v)
}
mixed(Hub())
