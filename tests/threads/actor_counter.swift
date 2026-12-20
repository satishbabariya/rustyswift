// An actor is an `Arc` with its own queue in threaded mode (stage 4): the tasks that reach it run
// on any worker, and its state is touched by one job at a time.

actor Counter {
    var value = 0
    func increment() { value += 1 }
    func add(_ n: Int) async {
        for _ in 0..<n {
            value += 1
            await Task.yield()
        }
    }
}

let counter = Counter()
await withTaskGroup(of: Void.self) { group in
    for _ in 0..<100 {
        group.addTask {
            for _ in 0..<100 { await counter.increment() }
        }
    }
}
print("group:", await counter.value)

var tasks: [Task<Void, Never>] = []
for _ in 0..<10 {
    tasks.append(Task { await counter.add(100) })
}
for t in tasks { await t.value }
print("tasks:", await counter.value)
