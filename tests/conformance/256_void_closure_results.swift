// A one-expression closure whose function type returns `Void` discards the value of its
// expression, also where the closure's type comes from the standard library: `forEach`, a
// task group of `Void` children.

func record(_ x: Int, into log: inout [Int]) -> Int {
    log.append(x)
    return log.count
}

var log: [Int] = []
[3, 1, 2].forEach { _ = record($0, into: &log) }
print(log)

final class Sink {
    var items: [String] = []
    @discardableResult
    func add(_ s: String) -> Int {
        items.append(s)
        return items.count
    }
}

let sink = Sink()
["a", "b"].forEach { sink.add($0) }
Set(["c"]).forEach { sink.add($0) }
(1...2).forEach { sink.add("n\($0)") }
["k": 1].forEach { sink.add("\($0.key)=\($0.value)") }
print(sink.items)

let numbers = AsyncStream<Int> { continuation in
    [10, 20, 30].forEach { continuation.yield($0) }
    continuation.finish()
}
for await n in numbers {
    print("got", n)
}

let (stream, continuation) = AsyncStream.makeStream(of: Int.self)
await withTaskGroup(of: Void.self) { group in
    for i in 1...3 {
        group.addTask { continuation.yield(i * i) }
    }
}
continuation.finish()
var total = 0
for await v in stream { total += v }
print("total", total)
