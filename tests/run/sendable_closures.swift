// `@Sendable` closure types (docs/design/proposals/multithreaded-concurrency.md, stage 2): a
// stored synchronous one is an `Arc<dyn Fn + Send + Sync>`, so a struct or a `Sendable` class
// that stores one is `Sendable`. An async one is lowered as any async closure for now.
final class Pipeline: Sendable {
    let name: String
    let step: @Sendable (Int) -> Int
    let check: @Sendable (Int) -> Bool
    init(name: String, step: @escaping @Sendable (Int) -> Int, check: @escaping @Sendable (Int) -> Bool) {
        self.name = name
        self.step = step
        self.check = check
    }
    func run(_ x: Int) async -> String {
        let y = step(x)
        return check(y) ? "\(name): \(y) ok" : "\(name): \(y) rejected"
    }
}

struct Handlers {
    var onEvent: @Sendable (String) -> String
    var plain: (String) -> String
}

typealias Transform = @Sendable (Int) -> Int

func send<T: Sendable>(_ v: T) -> T { v }
func apply(_ f: @Sendable (Int) -> Int, to x: Int) -> Int { f(x) }
func applyAsync(_ f: @escaping @Sendable (Int) async -> Int, to x: Int) async -> Int {
    let t = Task { await f(x) }
    return await t.value
}
func make(_ k: Int) -> @Sendable (Int) -> Int { { $0 * k } }
func call(_ f: (Int) -> Int) -> Int { f(1) }
func callAsync(_ f: (Int) async -> Int) async -> Int { await f(1) }

func parallelSum(_ xs: [Int], _ f: @escaping @Sendable (Int) async -> Int) async -> Int {
    await withTaskGroup(of: Int.self) { group in
        for x in xs { group.addTask { await f(x) } }
        var total = 0
        for await r in group { total += r }
        return total
    }
}

let limit = 10
let p = Pipeline(name: "double", step: { $0 * 2 }, check: { v in v < limit })
print(await send(p).run(3), await p.run(7))

var h = Handlers(onEvent: { "event \($0)" }, plain: { $0 })
print(h.onEvent("a"), h.plain("b"))
h.onEvent = { "changed \($0)" }
let ev = h.onEvent
print(ev("c"))

let fs: [Transform] = [{ $0 + 1 }, make(3)]
print(fs.map { $0(5) }, apply(fs[0], to: 1), apply({ $0 - 1 }, to: 1))
let af: @Sendable (Int) async -> Int = { $0 * 10 }
print(await af(4), await applyAsync(af, to: 2), await applyAsync({ $0 + 100 }, to: 1))
print(await parallelSum([1, 2, 3]) { $0 * $0 })

// a `@Sendable` closure where one that is not `@Sendable` is expected
let s: @Sendable (Int) -> Int = { $0 + 1 }
let plain: (Int) -> Int = s
let plainAsync: (Int) async -> Int = af
print(call(s), plain(2), await callAsync(af), await plainAsync(3))
let maybe: Transform? = s
print(maybe?(4) ?? 0)

// actors are Sendable: a `@Sendable` closure may capture one
actor Tally {
    var n = 0
    func add(_ x: Int) { n += x }
    nonisolated func name() -> String { "tally" }
}
struct Reporter { let report: @Sendable () -> String }
func reporter(for t: Tally) -> @Sendable () -> String { { "report of \(t.name())" } }
let tally = Tally()
let r = Reporter(report: { tally.name() })
let rs = send(r)
await tally.add(3)
print(rs.report(), reporter(for: tally)(), await tally.n)
let job: @Sendable () async -> Int = { await tally.add(1); return await tally.n }
print(await Task { await job() }.value)
