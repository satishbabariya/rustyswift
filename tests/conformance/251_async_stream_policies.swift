// A sensor feed over AsyncStream buffering policies: a "latest values" stream keeps the newest
// readings, a bounded queue drops the overflow, and onTermination reports how each stream ended.
struct Reading: CustomStringConvertible {
    let sensor: String
    let value: Int
    var description: String { "\(sensor)=\(value)" }
}

final class Stats {
    var enqueued = 0
    var dropped: [Int] = []
    var terminated = 0
    func record(_ r: AsyncStream<Reading>.Continuation.YieldResult) {
        switch r {
        case .enqueued: enqueued += 1
        case .dropped(let old): dropped.append(old.value)
        case .terminated: terminated += 1
        @unknown default: break
        }
    }
}

func feed(_ c: AsyncStream<Reading>.Continuation, _ sensor: String, _ values: [Int], _ stats: Stats) {
    for v in values {
        stats.record(c.yield(Reading(sensor: sensor, value: v)))
    }
}

// the newest three readings survive
let latestStats = Stats()
let (latest, latestIn) = AsyncStream.makeStream(of: Reading.self, bufferingPolicy: .bufferingNewest(3))
latestIn.onTermination = { how in print("latest ended:", how) }
feed(latestIn, "temp", [18, 19, 21, 24, 22], latestStats)
latestIn.finish()
feed(latestIn, "temp", [30], latestStats)
var kept: [String] = []
for await r in latest { kept.append(r.description) }
print("kept", kept)
print("enqueued", latestStats.enqueued, "dropped", latestStats.dropped, "terminated", latestStats.terminated)

// a bounded queue keeps the oldest two and reports the room left
let (queue, queueIn) = AsyncStream.makeStream(of: Reading.self, bufferingPolicy: .bufferingOldest(2))
for v in [1, 2, 3] {
    switch queueIn.yield(Reading(sensor: "door", value: v)) {
    case .enqueued(let remaining): print("door \(v) queued, room for \(remaining)")
    case .dropped(let r): print("door \(v) dropped (\(r))")
    case .terminated: print("door \(v) after the end")
    @unknown default: break
    }
}
queueIn.finish()
for await r in queue { print("handled", r) }

// a consumer that keeps up (it acknowledges each reading) gets them all, so nothing is dropped
let (live, liveIn) = AsyncStream.makeStream(of: Reading.self, bufferingPolicy: .bufferingOldest(1))
let (acks, acksIn) = AsyncStream.makeStream(of: Int.self)
let monitor = Task {
    var seen: [Int] = []
    for await r in live {
        seen.append(r.value)
        acksIn.yield(r.value)
    }
    return seen
}
var acked = acks.makeAsyncIterator()
for v in 1...3 {
    if case .dropped = liveIn.yield(Reading(sensor: "light", value: v)) { print("light \(v) dropped") }
    _ = await acked.next()
}
liveIn.finish()
print("monitor saw", await monitor.value)

// a throwing stream that fails, and a consumer that is cancelled
enum FeedError: Error { case disconnected }
let (alarms, alarmsIn) = AsyncThrowingStream.makeStream(of: Reading.self)
alarmsIn.onTermination = { how in
    if case .finished(let error) = how { print("alarms finished, failed:", error != nil) }
}
alarmsIn.yield(Reading(sensor: "smoke", value: 1))
alarmsIn.finish(throwing: FeedError.disconnected)
do {
    for try await r in alarms { print("alarm", r) }
} catch {
    print("alarms failed:", error)
}

let (ticks, tickIn) = AsyncStream.makeStream(of: Int.self)
tickIn.onTermination = { how in print("ticks ended:", how) }
let listener = Task {
    var count = 0
    for await _ in ticks { count += 1 }
    return count
}
tickIn.yield(1)
await Task.yield()
listener.cancel()
print("listener counted", await listener.value)
if case .terminated = tickIn.yield(2) { print("ticks no longer accepted") }
