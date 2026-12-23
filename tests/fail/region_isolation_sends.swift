// flags: -swift-version 6
// error: sending 'self.mine' risks causing data races
// error: sending 'self'-isolated 'self.mine' to actor-isolated instance method 'keep' risks causing data races between actor-isolated and 'self'-isolated uses
// error: sending 'b' risks causing data races
// error: sending 'b' to actor-isolated instance method 'keep' risks causing data races between actor-isolated and local nonisolated uses
// error: access can happen concurrently
// error: sending 'a' risks causing data races
// error: sending 'a' to actor-isolated instance method 'keepBoth' risks causing data races between actor-isolated and local nonisolated uses
// error: sending 'b' to actor-isolated instance method 'keepBoth' risks causing data races between actor-isolated and local nonisolated uses
// error: sending 'b' to main actor-isolated global function 'show' risks causing data races between main actor-isolated and local nonisolated uses
// error: sending 'b' to global actor 'Ledger'-isolated global function 'post' risks causing data races between global actor 'Ledger'-isolated and local nonisolated uses
// error: sending 'b' to actor-isolated initializer 'init(seed:)' risks causing data races between actor-isolated and local nonisolated uses
// error: sending value of non-Sendable type 'Box' risks causing data races
// error: sending value of non-Sendable type 'Box' to actor-isolated instance method 'keep' risks causing data races between actor-isolated and local nonisolated uses
// error: sending 'p' risks causing data races
// error: sending 'p' to actor-isolated instance method 'keep' risks causing data races between actor-isolated code and code in the current isolation context
// error: sending main actor-isolated 'p' to @concurrent global function 'work' risks causing data races between @concurrent and main actor-isolated uses
// error: region_isolation_sends.swift:52:21
// error: region_isolation_sends.swift:63:13
// error: region_isolation_sends.swift:70:13
// error: region_isolation_sends.swift:77:13
// error: region_isolation_sends.swift:83:11
// error: region_isolation_sends.swift:89:11
// error: region_isolation_sends.swift:95:13
// error: region_isolation_sends.swift:103:17
// error: region_isolation_sends.swift:109:13
// error: region_isolation_sends.swift:114:13
// error: region_isolation_sends.swift:118:11
// error: aborting due to 12 previous errors
// not-error: passing closure as a 'sending' parameter
// A non-Sendable value passed to code with another isolation is sent there (SE-0414): to an
// actor's method or initializer, to a function isolated to a global actor, and from isolated
// code to a `@concurrent` (nonisolated `async`) function. The sent value, and every value in its
// region, must not be used afterwards; a value the calling code's isolation holds (a parameter,
// an actor's state) must not be sent at all (swiftc 6.4.4 reports these from its SIL pass).
final class Box {
    var n = 0
    var next: Box?
}
final class Holder {
    let box: Box
    init(_ box: Box) { self.box = box }
}

actor Store {
    var mine = Box()
    init(seed: Box) { _ = seed }
    func keep(_ b: Box) { _ = b }
    func keepBoth(_ a: Box, _ b: Box) { _ = a; _ = b }

    func giveAway(_ other: Store) async {
        await other.keep(mine)
    }
}

@MainActor func show(_ b: Box) { _ = b }
@globalActor actor Ledger { static let shared = Ledger() }
@Ledger func post(_ b: Box) { _ = b }
func work(_ b: Box) async { _ = b }

func usedAfter(_ s: Store) async {
    let b = Box()
    await s.keep(b)
    print(b.n)
}

func throughHolder(_ s: Store) async {
    let b = Box()
    let h = Holder(b)
    await s.keep(b)
    print(h.box.n)
}

func eachArgument(_ s: Store) async {
    let a = Box()
    let b = Box()
    await s.keepBoth(a, b)
    print(a.n, b.n)
}

func toMainActor() async {
    let b = Box()
    await show(b)
    b.n = 1
}

func toGlobalActor() async {
    let b = Box()
    await post(b)
    b.n = 2
}

func intoInit() async {
    let b = Box()
    let s = Store(seed: b)
    print(b.n)
    _ = s
}

func inLoop(_ s: Store) async {
    let b = Box()
    for _ in 0..<2 {
        await s.keep(b)
    }
}

func element(_ s: Store) async {
    let boxes = [Box()]
    await s.keep(boxes[0])
    print(boxes.count)
}

func parameter(_ s: Store, _ p: Box) async {
    await s.keep(p)
}

@MainActor func mainParameter(_ p: Box) async {
    await work(p)
}
