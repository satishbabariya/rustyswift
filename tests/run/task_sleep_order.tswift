// Sleepers wake in deadline order (ties in the order they started sleeping), and
// `Task.yield()` lets every ready task run first. The order is the same on every run.
class Trace {
    var events: [String] = []
    func add(_ e: String) { events.append(e) }
}

func nap(_ ms: Int, _ name: String, _ trace: Trace) async {
    try? await Task.sleep(for: .milliseconds(ms))
    trace.add(name)
}

let trace = Trace()
let a = Task { await nap(3, "three", copy trace) }
let b = Task { await nap(1, "one", copy trace) }
let c = Task { await nap(2, "two-a", copy trace) }
let d = Task { await nap(2, "two-b", copy trace) }
await a.value
await b.value
await c.value
await d.value
print(trace.events)

func worker(_ name: String, _ trace: Trace) async {
    for i in 1...3 {
        trace.add("\(name)\(i)")
        await Task.yield()
    }
}
let ping = Task { await worker("ping", copy trace) }
let pong = Task { await worker("pong", copy trace) }
await ping.value
await pong.value
print(Array(trace.events.dropFirst(4)))

try await Task.sleep(nanoseconds: 1_000_000)
print("done")
