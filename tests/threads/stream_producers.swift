// Streams in threaded mode: an `AsyncStream`'s continuation is Sendable, so producer tasks on
// several workers yield into one stream (through a `@Sendable` closure) while a consumer task on another drains it. A checked
// continuation is resumed from another task; a throwing stream ends with its error.

enum Feed: Error { case closed }

func produce(_ producers: Int, _ each: Int) async -> (Int, Int) {
    let (stream, continuation) = AsyncStream<Int>.makeStream()
    let consumer = Task.detached {
        var count = 0
        var sum = 0
        for await v in stream {
            count += 1
            sum += v
        }
        return (count, sum)
    }
    await withTaskGroup(of: Void.self) { group in
        for p in 0..<producers {
            group.addTask {
                // (a `@Sendable` closure may capture the continuation: it is Sendable)
                let send: @Sendable (Int) -> Void = { continuation.yield($0) }
                for i in 0..<each {
                    send(p * each + i)
                    if i % 64 == 0 { await Task.yield() }
                }
            }
        }
    }
    continuation.finish()
    return await consumer.value
}

func answer() async -> Int {
    await withCheckedContinuation { (k: CheckedContinuation<Int, Never>) in
        Task.detached { k.resume(returning: 42) }
    }
}

func failing() async -> String {
    let s = AsyncThrowingStream<Int, Error> { c in
        c.yield(1)
        c.yield(2)
        c.finish(throwing: Feed.closed)
    }
    var got: [Int] = []
    do {
        for try await v in s { got.append(v) }
        return "no error"
    } catch {
        return "\(got) then \(error)"
    }
}

let (count, sum) = await produce(8, 1000)
print(count, sum)
print(await answer())
print(await failing())
