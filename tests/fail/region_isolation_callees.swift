// flags: -swift-version 6
// error: sending 'p' risks causing data races
// error: sending main actor-isolated 'p' to @concurrent instance method 'load()' risks causing data races between @concurrent and main actor-isolated uses
// error: sending 'q' risks causing data races
// error: sending main actor-isolated 'q' to @concurrent instance method 'take' risks causing data races between @concurrent and main actor-isolated uses
// error: sending main actor-isolated 'p' to @concurrent instance method 'take' risks causing data races between @concurrent and main actor-isolated uses
// error: sending main actor-isolated 'p' to @concurrent instance method 'put(into:)' risks causing data races between @concurrent and main actor-isolated uses
// error: sending main actor-isolated 'p' to @concurrent global function 'g1' risks causing data races between @concurrent and main actor-isolated uses
// error: sending main actor-isolated 'p' to @concurrent global function 'g3(o:)' risks causing data races between @concurrent and main actor-isolated uses
// error: sending 'self.mine' risks causing data races
// error: sending 'self'-isolated 'self.mine' to @concurrent instance method 'load()' risks causing data races between @concurrent and 'self'-isolated uses
// error: sending 'self'-isolated 'self.mine' to @concurrent instance method 'run' risks causing data races between @concurrent and 'self'-isolated uses
// error: sending 'x' risks causing data races
// error: sending 'self'-isolated 'x' to @concurrent instance method 'run' risks causing data races between @concurrent and 'self'-isolated uses
// error: sending 'self'-isolated 'self.mine' to @concurrent callee risks causing data races between @concurrent and 'self'-isolated uses
// error: sending 'b' risks causing data races
// error: sending 'b' to main actor-isolated instance method 'onMain()' risks causing data races between main actor-isolated and local nonisolated uses
// error: access can happen concurrently
// error: sending main actor-isolated 'p' to @concurrent callee risks causing data races between @concurrent and main actor-isolated uses
// error: sending 'b' to main actor-isolated callee risks causing data races between main actor-isolated and local nonisolated uses
// error: sending main actor-isolated 'p' to @concurrent instance method 'run' risks causing data races between @concurrent and main actor-isolated uses
// error: sending main actor-isolated 'x' to @concurrent instance method 'run' risks causing data races between @concurrent and main actor-isolated uses
// error: sending 'b' to main actor-isolated instance method 'run' risks causing data races between main actor-isolated and local nonisolated uses
// error: sending 'x' to main actor-isolated instance method 'run' risks causing data races between main actor-isolated code and code in the current isolation context
// error: sending value of non-Sendable type 'any Q' risks causing data races
// error: sending main actor-isolated value of non-Sendable type 'any Q' to @concurrent instance method 'run' risks causing races in between main actor-isolated and @concurrent uses
// error: passing closure as a 'sending' parameter risks causing data races between main actor-isolated code and concurrent execution of the closure
// error: closure captures 'x' which is accessible to main actor-isolated code
// error: region_isolation_callees.swift:66:17
// error: region_isolation_callees.swift:69:13
// error: region_isolation_callees.swift:73:13
// error: region_isolation_callees.swift:74:11
// error: region_isolation_callees.swift:75:11
// error: region_isolation_callees.swift:85:24
// error: region_isolation_callees.swift:88:17
// error: region_isolation_callees.swift:91:15
// error: region_isolation_callees.swift:96:13
// error: region_isolation_callees.swift:100:11
// error: region_isolation_callees.swift:102:11
// error: region_isolation_callees.swift:106:11
// error: region_isolation_callees.swift:110:13
// error: region_isolation_callees.swift:113:13
// error: region_isolation_callees.swift:117:13
// error: region_isolation_callees.swift:121:13
// error: region_isolation_callees.swift:125:25
// error: aborting due to 22 previous errors
// The callees that send what they are given: a nonisolated `async` method or protocol
// requirement called from isolated code takes its receiver too (`@concurrent`); a method of a
// global actor takes a non-Sendable receiver; a closure value runs with its type's isolation;
// a requirement of a `@MainActor` protocol is the main actor's. A class-bound existential
// receiver is sent as the value it opens (swiftc 6.4.4 reports these from its SIL pass).
final class Box {
    var n = 0
    func load() async -> Int { n }
    func take(_ o: Box) async {}
    func put(into o: Box) async {}
    @MainActor func onMain() async {}
}
protocol P { func run(_ b: Box) async }
protocol Q: AnyObject { func run(_ b: Box) async }
@MainActor protocol MP { func run(_ b: Box) async }
func g1(_ o: Box) async {}
func g3(o: Box) async {}

@MainActor func receiver(_ p: Box) async {
    _ = await p.load()
}
@MainActor func receiverAndArgument(_ p: Box, _ q: Box) async {
    await p.take(q)
}
@MainActor func names(_ p: Box) async {
    let b = Box()
    await b.put(into: p)
    await g1(p)
    await g3(o: p)
}
@MainActor func disconnected() async {
    let b = Box()
    _ = await b.load()
    print(b.n)
}
actor A {
    var mine = Box()
    func property() async {
        _ = await mine.load()
    }
    func requirement(x: any P) async {
        await x.run(mine)
    }
    func closure(f: (Box) async -> Void) async {
        await f(mine)
    }
}
func globalActorMethod() async {
    let b = Box()
    await b.onMain()
    print(b.n)
}
@MainActor func closureValue(_ p: Box, f: (Box) async -> Void) async {
    await f(p)
    let g: (Box) async -> Void = { _ in }
    await g(p)
}
func mainActorClosureValue(f: @MainActor (Box) async -> Void) async {
    let b = Box()
    await f(b)
    print(b.n)
}
@MainActor func existential(_ p: Box, x: any P) async {
    await x.run(p)
}
@MainActor func generic<T: P>(_ p: Box, x: T) async {
    await x.run(p)
}
func mainActorProtocol(x: any MP) async {
    let b = Box()
    await x.run(b)
    print(b.n)
}
@MainActor func classBound(x: any Q) async {
    await x.run(Box())
}
@MainActor func inGroup(_ xs: [any P]) async {
    await withTaskGroup(of: Void.self) { g in
        for x in xs { g.addTask { await x.run(Box()) } }
    }
}
