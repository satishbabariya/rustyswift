// Stress: 10,000 increments of one actor from 100 tasks spread over the workers, half through a
// synchronous method (each call takes the actor's turn) and half through an `async` one (whose
// body holds the turn between suspension points).

actor Counter {
    var value = 0
    var peak = 0
    func increment() { value += 1 }
    func incrementTwice() async {
        value += 1
        await Task.yield()
        value += 1
        if value > peak { peak = value }
    }
}

let counter = Counter()
await withTaskGroup(of: Void.self) { group in
    for i in 0..<100 {
        group.addTask {
            if i % 2 == 0 {
                for _ in 0..<100 { await counter.increment() }
            } else {
                for _ in 0..<50 { await counter.incrementTwice() }
            }
        }
    }
}
print(await counter.value, await counter.peak <= 10_000)
