// Actors created by tasks on other workers and called from yet others: an actor is an `Arc`
// with its own queue in threaded mode, so it can be handed to any task.

actor Tally {
    let name: String
    var count = 0
    init(name: String) { self.name = name }
    func bump(_ n: Int) -> Int {
        count += n
        return count
    }
    func snapshot() -> (String, Int) { (name, count) }
}

// made on workers
let made = await withTaskGroup(of: Tally.self) { group in
    for i in 0..<6 {
        group.addTask { Tally(name: "t\(i)") }
    }
    var ts: [Tally] = []
    for await t in group { ts.append(t) }
    return ts
}
// used from detached tasks on any worker
let users = (0..<24).map { i in
    Task.detached {
        var last = 0
        for k in 0..<100 {
            last = await made[(i + k) % made.count].bump(1)
        }
        return last > 0
    }
}
var allPositive = true
for u in users { allPositive = await u.value && allPositive }
var rows: [String] = []
var sum = 0
for t in made {
    let (n, c) = await t.snapshot()
    rows.append(n)
    sum += c
}
print(rows.sorted(), sum, allPositive)
