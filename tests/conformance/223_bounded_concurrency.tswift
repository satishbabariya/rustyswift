// Ownership: `copy` (valid Swift 5.9+) gives each job its own reference to the gauge actor
// and each run its own copy of the job list.
// Bounded concurrency: processing many jobs with at most `limit` running at once. The group
// starts `limit` children, then adds one more each time one finishes. An actor tracks how many
// run at the same moment, so the program can check the bound; results are sorted.
actor Gauge {
    var running = 0
    var peak = 0

    func enter() {
        running += 1
        peak = max(peak, running)
    }

    func leave() {
        running -= 1
    }
}

func process(_ job: Int, gauge: Gauge) async -> Int {
    await gauge.enter()
    for _ in 0..<(job % 4) {
        await Task.yield()
    }
    await gauge.leave()
    return job * job
}

func runAll(_ jobs: [Int], limit: Int) async -> (results: [Int], peak: Int) {
    let gauge = Gauge()
    var results: [Int] = []
    await withTaskGroup(of: Int.self) { group in
        var next = 0
        while next < min(limit, jobs.count) {
            let job = jobs[next]
            let g = copy gauge
            group.addTask { await process(job, gauge: g) }
            next += 1
        }
        while let r = await group.next() {
            results.append(r)
            if next < jobs.count {
                let job = jobs[next]
                let g = copy gauge
                group.addTask { await process(job, gauge: g) }
                next += 1
            }
        }
    }
    return (results.sorted(), await gauge.peak)
}

let jobs = Array(1...12)
for limit in [1, 3, 20] {
    let (results, peak) = await runAll(copy jobs, limit: limit)
    print("limit \(limit): \(results.count) results, sum \(results.reduce(0, +)), within bound: \(peak <= limit), peak > 0: \(peak > 0)")
}
let (first, _) = await runAll([5, 2, 9], limit: 2)
print(first)
