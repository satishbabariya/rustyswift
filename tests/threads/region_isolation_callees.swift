// flags: -swift-version 6
// Programs Swift 6's region isolation accepts (swiftc 6.4.4 builds this file with
// `-swift-version 6`): a `Task { @MainActor in … }` that takes values nothing uses afterwards,
// or that already runs on the main actor; nested functions a task calls, which own copies of
// what they capture; a nonisolated `async` method of a local value called from the main actor;
// closure values and protocol requirements called with values the caller made.
final class Box {
    var n = 0
    func load() async -> Int { n }
    func bump(_ k: Int) async { n += k }
}
protocol Job { func run(_ b: Box) async -> Int }
struct Doubler: Job { func run(_ b: Box) async -> Int { b.n * 2 } }
@MainActor protocol Screen { func show(_ b: Box) async -> String }
@MainActor final class Label: Screen { func show(_ b: Box) async -> String { "box \(b.n)" } }

func handOff() async -> Int {
    let b = Box()
    b.n = 4
    let t = Task { @MainActor in b.n += 1; return b.n }
    return await t.value
}

@MainActor func onMain(_ p: Box) async -> Int {
    let t = Task { @MainActor in p.n += 10; return p.n }
    return await t.value
}

func nested() async -> String {
    let x = 5
    let label = "n"
    func describe() -> String { "\(label)=\(x)" }
    func twice() -> String { describe() + "," + describe() }
    let t = Task.detached { twice() }
    async let a = describe()
    return await t.value + ";" + a + ";" + describe()
}

@MainActor func concurrentMethod() async -> Int {
    let b = Box()
    b.n = 7
    _ = await b.load()
    await b.bump(1)
    return await b.load()
}

@MainActor func values() async -> Int {
    let job: any Job = Doubler()
    let f: @Sendable (Box) async -> Int = { await $0.load() + 1 }
    let b = Box()
    b.n = 3
    let c = Box()
    c.n = 6
    return await job.run(b) + f(c)
}

func screen(_ label: Label) async -> String {
    let s: any Screen = label
    let b = Box()
    b.n = 2
    return await s.show(b)
}

print("handOff:", await handOff())
print("onMain:", await onMain(Box()))
print("nested:", await nested())
print("concurrent:", await concurrentMethod())
print("values:", await values())
print("screen:", await screen(Label()))
