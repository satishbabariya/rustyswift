// A task body may change a class object it captured: classes are reference types, so the
// task and the code that created it share the object.

final class Counter {
    var count = 0
    var history: [Int] = []
}

struct Tally {
    let counter: Counter
    var label: String
}

func run() async {
    let counter = Counter()
    let first = Task {
        counter.count += 1
        counter.history.append(counter.count)
    }
    await first.value
    let tally = Tally(counter: counter, label: "tally")
    let second = Task {
        tally.counter.count += 10
        tally.counter.history.append(tally.counter.count)
        return tally.label
    }
    print(await second.value)
    let counters = [Counter(), Counter()]
    let third = Task {
        counters[1].count = 7
        for c in counters { c.history.append(c.count) }
    }
    await third.value
    print(counter.count, counter.history)
    print(counters.map { $0.history })
}

func sum() async -> Int {
    let shared = Counter()
    await withTaskGroup(of: Void.self) { group in
        for i in 1...4 {
            group.addTask { shared.count += i }
        }
    }
    return shared.count
}

print(await sum())
await run()
