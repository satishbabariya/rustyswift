// A closure value used by tasks started in a loop, or used again after a task captured it:
// each task gets its own reference to the closure, as in Swift, where closures are reference
// values. The same holds for what an `async let` reads.

final class Scale: Sendable {
    let factor: Int
    init(factor: Int) { self.factor = factor }
}

func fanOut(_ work: @escaping @Sendable (Int) -> Int) async -> Int {
    await withTaskGroup(of: Int.self) { group in
        for i in 0..<4 { group.addTask { work(i) } }
        var sum = 0
        for await v in group { sum += v }
        return sum
    }
}

func repeated(_ op: @escaping @Sendable () async -> Int) async -> Int {
    var tasks: [Task<Int, Never>] = []
    for _ in 0..<3 { tasks.append(Task { await op() }) }
    var sum = 0
    for t in tasks { sum += await t.value }
    return sum + (await op())
}

func pipeline() async {
    let scale = Scale(factor: 3)
    let offset = 10
    let apply: @Sendable (Int) -> Int = { $0 * scale.factor + offset }
    var handles: [Task<Int, Never>] = []
    for i in 0..<3 { handles.append(Task { apply(i) }) }
    var total = 0
    for h in handles { total += await h.value }
    print("apply:", total, apply(1))

    // a closure literal without a type annotation
    let doubled = { @Sendable in scale.factor * 2 }
    for _ in 0..<2 { _ = await Task { doubled() }.value }
    print("doubled:", doubled())

    let later: @Sendable () async -> Int = { await Task { offset }.value }
    let t = Task { await later() }
    print("later:", await t.value, await later())

    // `async let` reads values that are used afterwards
    let words = ["swift", "rust"]
    async let count = words.count
    async let longest = words.map { $0.count }.max() ?? 0
    print("async let:", await count, await longest, words, scale.factor)
}

print("fanOut:", await fanOut { $0 * $0 })
print("repeated:", await repeated { 7 })
await pipeline()

let greet: @Sendable (String) -> String = { "hi \($0)" }
let greetings = await withTaskGroup(of: String.self) { group in
    for name in ["ann", "bo"] { group.addTask { greet(name) } }
    var out: [String] = []
    for await s in group { out.append(s) }
    return out.sorted()
}
print(greetings, greet("cy"))
