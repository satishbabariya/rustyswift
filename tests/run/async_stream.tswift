// `AsyncStream` / `AsyncThrowingStream`: a producer yields through the continuation, the
// consumer reads with `for await`. Finishing, or dropping the last continuation, ends the loop;
// cancelling the consumer ends it too.
let numbers = AsyncStream<Int> { continuation in
    Task {
        for i in 1...4 {
            continuation.yield(i * 10)
            await Task.yield()
        }
        continuation.finish()
    }
}
var total = 0
for await n in numbers {
    total += n
}
print("total", total)

let (stream, continuation) = AsyncStream.makeStream(of: String.self)
continuation.yield("a")
continuation.yield("b")
continuation.finish()
continuation.yield("dropped after finish")
for await s in stream {
    print(s)
}

// no `finish()`: the stream ends when its continuation is released
let letters = AsyncStream(Character.self) { c in
    for ch in "xyz" {
        c.yield(ch)
    }
}
var seen = ""
for await ch in letters {
    seen.append(ch)
}
print(seen)

enum Bad: Error { case boom }
let throwing = AsyncThrowingStream<Int, Error> { c in
    c.yield(1)
    c.yield(2)
    c.finish(throwing: Bad.boom)
}
do {
    for try await v in throwing {
        print("got", v)
    }
} catch {
    print("stream failed:", error)
}

// a consumer cancelled while waiting ends its loop
let (events, sink) = AsyncStream.makeStream(of: Int.self)
let consumer = Task { () -> Int in
    var n = 0
    for await _ in events {
        n += 1
    }
    return n
}
sink.yield(1)
sink.yield(2)
await Task.yield()
consumer.cancel()
print("consumed before cancel:", await consumer.value)
