// flags: -swift-version 6
// error: sending value of non-Sendable type '() async -> ()' risks causing data races
// error: sending value of non-Sendable type '() async -> Int' risks causing data races
// error: sending value of non-Sendable type '() async throws -> Int' risks causing data races
// error: Passing value of non-Sendable type '() async -> ()' as a 'sending' argument to initializer 'init(name:priority:operation:)' risks causing races in between local and caller code
// error: Passing value of non-Sendable type '() async -> ()' as a 'sending' argument to static method 'detached(name:priority:operation:)' risks causing races in between local and caller code
// error: Passing value of non-Sendable type '() async -> Int' as a 'sending' argument to instance method 'addTask(priority:operation:)' risks causing races in between local and caller code
// error: access can happen concurrently
// error: region_isolation_sent.swift:29:13
// error: region_isolation_sent.swift:36:10
// error: region_isolation_sent.swift:43:15
// error: region_isolation_sent.swift:51:9
// error: region_isolation_sent.swift:58:5
// error: region_isolation_sent.swift:65:5
// error: region_isolation_sent.swift:71:17
// error: aborting due to 7 previous errors
// not-error: risks causing data races between
// Swift 6's region isolation (SE-0414): a task's closure is a `sending` parameter, so a
// non-Sendable local it captures must not be used after the task starts (swiftc 6.4.4 reports
// these from its SIL pass, at these positions).
final class Counter {
    var n = 0
    func bump() { n += 1 }
}
struct Tally { let counter: Counter; var label = "t" }

func readAfter() async {
    let c = Counter()
    let t = Task { c.bump() }
    await t.value
    print(c.n)
}

func detachedThenCall() {
    let c = Counter()
    Task.detached { c.bump() }
    c.bump()
}

func childThenRead() async {
    await withTaskGroup(of: Int.self) { group in
        let c = Counter()
        group.addTask { c.n }
        print(c.n)
    }
}

func inALoop() {
    let c = Counter()
    for _ in 0..<3 {
        Task { c.bump() }
    }
}

func throughAStruct() {
    let c = Counter()
    let tally = Tally(counter: c)
    Task { print(tally.label) }
    print(c.n)
}

func throughAClosure() async {
    let c = Counter()
    let read = { c.n }
    Task { () async throws -> Int in read() }
    c.bump()
}

func twoTasks() async {
    let c = Counter()
    let first = Task { c.bump() }
    let second = Task { c.bump() }
    await first.value
    await second.value
}
