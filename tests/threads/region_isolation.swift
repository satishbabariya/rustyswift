// flags: -swift-version 6
// Programs Swift 6's region isolation accepts (swiftc 6.4.4 builds this file with
// `-swift-version 6`): a non-Sendable value moves into a task when nothing uses it afterwards,
// and Sendable values (numbers, strings, Sendable classes, actors) are shared freely. With
// `-swift-version 6` rustyswiftc reports what swiftc reports, so this file must compile; each
// task whose future is not `Send` stays on its worker (§4 of the multi-threaded concurrency
// proposal).
final class Counter {
    var n = 0
    func bump() { n += 1 }
}
final class Settings: Sendable {
    let step: Int
    init(step: Int) { self.step = step }
}
struct Point { var x = 0; var y = 0 }

actor Totals {
    private var values: [String: Int] = [:]
    func record(_ key: String, _ v: Int) { values[key] = v }
    func sorted() -> [String] { values.keys.sorted().map { "\($0)=\(values[$0]!)" } }
    // `Task { }` here uses `self`, so it runs on this actor: nothing is sent
    func spawnLocal() async {
        let c = Counter()
        let t = Task {
            c.bump()
            self.values["local"] = c.n
        }
        await t.value
        c.bump()
    }
}

// the task takes `c`; nothing uses it afterwards
func moved(_ totals: Totals) async {
    let c = Counter()
    let t = Task.detached {
        for _ in 0..<5 { c.bump() }
        await totals.record("moved", c.n)
    }
    await t.value
}

// a new object per iteration, each moved into its own child
func perChild(_ totals: Totals) async {
    let sum = await withTaskGroup(of: Int.self) { group in
        for i in 1...4 {
            let c = Counter()
            for _ in 0..<i { c.bump() }
            group.addTask { c.n * 10 }
        }
        var total = 0
        for await v in group { total += v }
        return total
    }
    await totals.record("perChild", sum)
}

// Sendable captures: a number, a string, a struct of numbers, a Sendable class, an actor
func sendables(_ totals: Totals, _ settings: Settings) async {
    let k = 7
    let name = "sendables"
    let p = Point(x: 1, y: 2)
    let t = Task.detached {
        await totals.record(name, k * settings.step + p.x + p.y)
    }
    await t.value
    print(k)
}

// the use and the task are on different paths
func branches(_ totals: Totals, _ flag: Bool) async {
    let c = Counter()
    if flag {
        let t = Task { c.bump(); await totals.record("branch", c.n) }
        await t.value
    } else {
        c.bump()
        await totals.record("branch", 0)
    }
}

// `_ = c` does not use `c`; a value read before the task is a copy
func discarded(_ totals: Totals) async {
    let c = Counter()
    c.bump()
    let before = c.n
    let t = Task { c.bump(); await totals.record("discarded", c.n + before) }
    _ = c
    await t.value
}

// code on the main actor: `Task { }` inherits it, so the task shares the main actor's values
@MainActor func onMain(_ totals: Totals) async {
    let c = Counter()
    let t = Task { c.bump() }
    await t.value
    c.bump()
    await totals.record("main", c.n)
}

let totals = Totals()
await moved(totals)
await perChild(totals)
await sendables(totals, Settings(step: 3))
await branches(totals, true)
await discarded(totals)
await onMain(totals)
await totals.spawnLocal()
for line in await totals.sorted() { print(line) }
