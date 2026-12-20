// flags: -swift-version 6
// error: sending 'shared' risks causing data races
// error: sending main actor-isolated 'shared' to @concurrent global function 'work' risks causing data races between @concurrent and main actor-isolated uses
// error: sending main actor-isolated 'shared' to actor-isolated instance method 'keep' risks causing data races between actor-isolated and main actor-isolated uses
// error: sending 'b' risks causing data races
// error: sending 'b' to actor-isolated instance method 'keep' risks causing data races between actor-isolated and local main actor-isolated uses
// error: access can happen concurrently
// error: passing closure as a 'sending' parameter risks causing data races between main actor-isolated code and concurrent execution of the closure
// error: closure captures 'b' which is accessible to main actor-isolated code
// error: region_isolation_top_level.swift:31:14
// error: region_isolation_top_level.swift:32:20
// error: region_isolation_top_level.swift:35:17
// error: region_isolation_top_level.swift:40:15
// error: aborting due to 4 previous errors
// not-error: sending value of non-Sendable type
// Top-level code's variables are globals isolated to the main actor, and so are the closures in
// it that run there (`Task { }`, a task group's body). swiftc checks those closures (not the
// top-level statements themselves): a global may not be sent from them, nor a value made from
// one (swiftc 6.4.4 reports these from its SIL pass).
final class Box {
    var n = 0
    func add() { n += 1 }
}
actor Store { func keep(_ b: Box) { _ = b } }
func work(_ b: Box) async { b.add() }

let store = Store()
let shared = Box()
let boxes = [Box(), Box()]

Task { await work(shared) }
Task { await store.keep(shared) }
Task {
    let b = Box()
    await store.keep(b)
    print(b.n)
}
await withTaskGroup(of: Void.self) { group in
    for b in boxes {
        group.addTask { b.add() }
    }
}
print(shared.n)
