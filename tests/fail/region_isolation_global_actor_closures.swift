// flags: -swift-version 6
// error: sending 'b' risks causing data races
// error: 'b' is captured by a main actor-isolated closure. main actor-isolated uses in closure may race against later nonisolated uses
// error: access can happen concurrently
// error: sending 'p' risks causing data races
// error: 'p' is captured by a main actor-isolated closure. main actor-isolated uses in closure may race against code in the current isolation context
// error: 'b' is captured by a main actor-isolated closure. main actor-isolated uses in closure may race against later global actor 'G'-isolated uses
// error: global actor 'G'-isolated 'p' is captured by a main actor-isolated closure. main actor-isolated uses in closure may race against later global actor 'G'-isolated uses
// error: 'b' is captured by a main actor-isolated closure. main actor-isolated uses in closure may race against later actor-isolated uses
// error: 'self'-isolated 'p' is captured by a main actor-isolated closure. main actor-isolated uses in closure may race against later actor-isolated uses
// error: sending 'self' risks causing data races
// error: 'self' is captured by a main actor-isolated closure. main actor-isolated uses in closure may race against code in the current isolation context
// error: sending 'c' risks causing data races
// error: 'c' is captured by a main actor-isolated closure. main actor-isolated uses in closure may race against later nonisolated uses
// error: 'b' is captured by a main actor-isolated closure. main actor-isolated uses in closure may race against code in the current isolation context
// error: 'b' is captured by a global actor 'G'-isolated closure. global actor 'G'-isolated uses in closure may race against later nonisolated uses
// error: sending value of non-Sendable type 'Box' risks causing data races
// error: sending value of non-Sendable type 'Box' to main actor-isolated closure due to closure capture risks causing races in between main actor-isolated and nonisolated uses
// error: task or actor-isolated value cannot be sent
// error: region_isolation_global_actor_closures.swift:47:26
// error: region_isolation_global_actor_closures.swift:51:26
// error: region_isolation_global_actor_closures.swift:64:36
// error: region_isolation_global_actor_closures.swift:70:26
// error: region_isolation_global_actor_closures.swift:70:35
// error: region_isolation_global_actor_closures.swift:76:30
// error: region_isolation_global_actor_closures.swift:76:39
// error: region_isolation_global_actor_closures.swift:83:36
// error: region_isolation_global_actor_closures.swift:90:9
// error: region_isolation_global_actor_closures.swift:90:18
// error: region_isolation_global_actor_closures.swift:99:26
// error: region_isolation_global_actor_closures.swift:105:35
// error: region_isolation_global_actor_closures.swift:111:31
// error: region_isolation_global_actor_closures.swift:116:30
// error: region_isolation_global_actor_closures.swift:120:10
// error: region_isolation_global_actor_closures.swift:125:30
// error: aborting due to 16 previous errors
// not-error: passing closure as a 'sending' parameter
// `Task { @MainActor in … }` (and `Task.detached`, `group.addTask`): the closure runs on the
// global actor, so each non-Sendable value it captures is sent there on its own, reported at
// its first use in the closure. Code already on that actor sends nothing. A capture list's copy
// is a value without a name (swiftc 6.4.4 reports these from its SIL pass).
final class Box { var n = 0; var next: Box? = nil }
@globalActor actor G { static let shared = G() }

func local() async {
    let b = Box()
    Task { @MainActor in b.n += 1 }
    print(b.n)
}
func parameter(_ p: Box) async {
    Task { @MainActor in p.n += 1 }
}
func unused() async {
    let b = Box()
    Task { @MainActor in b.n += 1 }
}
@MainActor func sameActor(_ p: Box) async {
    Task { @MainActor in p.n += 1 }
    Task.detached { @MainActor in p.n += 1 }
    print(p.n)
}
func handle() async {
    let b = Box()
    let t = Task { @MainActor in b.n }
    _ = await t.value
    print(b.n)
}
@G func otherActor(_ p: Box) async {
    let b = Box()
    Task { @MainActor in b.n += p.n }
    print(b.n)
}
actor A {
    func mine(_ p: Box) {
        let b = Box()
        Task { @MainActor in b.n += p.n }
        print(b.n)
    }
}
final class K {
    var x = 0
    func implicitSelf() {
        Task { @MainActor in print(x) }
    }
}
func two() async {
    let b = Box()
    let c = Box()
    Task { @MainActor in
        b.n += c.n
    }
    print(c.n)
    print(b.n)
}
func merged() async {
    let b = Box()
    let c = Box()
    c.next = b
    Task { @MainActor in b.n += 1 }
    print(c.n)
}
func group() async {
    let b = Box()
    await withTaskGroup(of: Void.self) { g in
        g.addTask { @MainActor in b.n += 1 }
    }
    print(b.n)
}
func detached() async {
    let b = Box()
    Task.detached { @G in _ = b }
    print(b.n)
}
func listed() async {
    let b = Box()
    Task { @MainActor [b] in b.n += 1 }
    print(b.n)
}
func listedParameter(_ p: Box) async {
    Task { @MainActor [p] in p.n += 1 }
}
func loop() async {
    let b = Box()
    for _ in 0..<2 {
        Task { @MainActor in b.n += 1 }
    }
}
