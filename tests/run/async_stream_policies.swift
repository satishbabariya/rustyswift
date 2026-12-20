// AsyncStream / AsyncThrowingStream: buffering policies (`.unbounded`, `.bufferingOldest(n)`,
// `.bufferingNewest(n)`), what `yield` returns (`.enqueued(remaining:)`, `.dropped`,
// `.terminated`), `onTermination` (`.finished`, `.cancelled`, a throwing stream's error), and
// `makeStream(of:bufferingPolicy:)`.
// buffering policies and yield results
func describe(_ r: AsyncStream<Int>.Continuation.YieldResult) -> String {
    switch r {
    case .enqueued(let remaining):
        return "enqueued \(remaining == Int.max ? "unlimited" : String(remaining))"
    case .dropped(let v):
        return "dropped \(v)"
    case .terminated:
        return "terminated"
    @unknown default:
        return "unknown"
    }
}

let (oldest, oc) = AsyncStream.makeStream(of: Int.self, bufferingPolicy: .bufferingOldest(2))
for i in 1...4 { print("oldest", describe(oc.yield(i))) }
oc.finish()
print("oldest after finish", describe(oc.yield(5)))
for await v in oldest { print("got", v) }

let newest = AsyncStream(Int.self, bufferingPolicy: .bufferingNewest(2)) { c in
    for i in 1...4 { print("newest", describe(c.yield(i))) }
    c.finish()
}
var seen: [Int] = []
for await v in newest { seen.append(v) }
print(seen)

let unbounded = AsyncStream<String> { c in
    print(describe2(c.yield("a")))
    c.finish()
}
func describe2(_ r: AsyncStream<String>.Continuation.YieldResult) -> String {
    if case .enqueued(let n) = r { return n == Int.max ? "room" : "full" }
    return "other"
}
for await s in unbounded { print(s) }

// onTermination
let (s1, c1) = AsyncStream<Int>.makeStream()
c1.onTermination = { termination in
    print("terminated:", termination)
    switch termination {
    case .finished: print("finished normally")
    case .cancelled: print("cancelled")
    @unknown default: break
    }
}
c1.yield(1)
c1.finish()
for await v in s1 { print("s1", v) }

enum Failure: Error { case broken }
let (s2, c2) = AsyncThrowingStream.makeStream(of: Int.self, throwing: Error.self, bufferingPolicy: .unbounded)
c2.onTermination = { t in
    if case .finished(let e) = t { print("throwing stream finished, error:", e != nil) }
}
c2.yield(10)
c2.finish(throwing: Failure.broken)
do {
    for try await v in s2 { print("s2", v) }
} catch {
    print("caught", error)
}

// the consumer's task is cancelled
let (s3, c3) = AsyncStream<Int>.makeStream()
c3.onTermination = { t in print("s3 ended:", t) }
let consumer = Task {
    var n = 0
    for await _ in s3 { n += 1 }
    return n
}
c3.yield(1)
await Task.yield()
consumer.cancel()
print("consumed", await consumer.value)
print("after cancel:", describe(c3.yield(2)))

// the stream goes away with its consumer: `yield` then returns `.terminated`
func consumeOne(_ s: AsyncStream<Int>) async -> Int? {
    for await v in s { return v }
    return nil
}
func handOff() async -> (Int?, AsyncStream<Int>.Continuation) {
    let (s, c) = AsyncStream<Int>.makeStream()
    c.onTermination = { t in print("s4 ended:", t) }
    c.yield(7)
    return (await consumeOne(s), c)
}
let (first, c4) = await handOff()
print("first", first ?? -1)
print("after drop:", describe(c4.yield(8)))

// more forms
let s5 = AsyncStream<Int>(bufferingPolicy: .bufferingNewest(1)) { c in
    for i in [1, 2, 3] { c.yield(i) }
    print(c.yield(4))
    c.finish()
    print(c.yield(5))
}
for await v in s5 { print(v) }

let (t6, tc) = AsyncStream.makeStream(of: String.self, bufferingPolicy: .bufferingOldest(1))
print(tc.yield("a"))
print(tc.yield("b"))
let r = tc.yield("c")
switch r {
case .enqueued: print("enqueued")
case .dropped(let x): print("dropped", x)
case .terminated: print("terminated")
}
tc.onTermination = { print("ended", $0) }
tc.finish()
for await v in t6 { print(v) }

let (u7, uc) = AsyncThrowingStream<Int, Error>.makeStream()
uc.onTermination = { t in print("u:", t) }
uc.finish()
for try await _ in u7 {}
let task = Task { uc.yield(1) }
print(await task.value)
