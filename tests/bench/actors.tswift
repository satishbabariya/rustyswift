// actors and task groups: many child tasks do a little work each and report to an actor; the
// totals are read back with `await`. Measures the cost of tasks, awaits and actor calls.
actor Tally {
    var count = 0
    var sum = 0
    var buckets = [Int](repeating: 0, count: 16)

    func record(_ value: Int) {
        count += 1
        sum = sum &+ value
        buckets[value & 15] += 1
    }

    func snapshot() -> (Int, Int, Int) {
        (count, sum, buckets.max() ?? 0)
    }
}

func work(_ seed: Int) async -> Int {
    var x = seed
    for _ in 0..<1000 {
        x = (x &* 1103515245 &+ 12345) & 0x7fffffff
    }
    return x
}

let tally = Tally()
var checksum = 0
for round in 0..<20 {
    let total = await withTaskGroup(of: Int.self) { group in
        for i in 0..<10_000 {
            let shared = copy tally
            group.addTask {
                let v = await work(round * 10_000 + i)
                await shared.record(v)
                return v & 0xff
            }
        }
        var t = 0
        for await v in group {
            t += v
        }
        return t
    }
    checksum = checksum &+ total
}
let (count, sum, top) = await tally.snapshot()
print("tasks: \(count), sum: \(sum), top bucket: \(top), checksum: \(checksum)")
