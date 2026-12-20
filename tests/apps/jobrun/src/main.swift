import std.collections.HashMap
import std.time.Duration
import std.time.Instant

let jobs = [
    Job(name: "fetch", program: "echo", args: ["fetched", "3", "sources"], after: [], expect: "fetched"),
    Job(name: "compile", program: "echo", args: ["compiled ok"], after: ["fetch"], expect: "ok"),
    Job(name: "lint", program: "echo", args: ["-n", "lint clean"], after: ["fetch"], expect: "clean"),
    Job(name: "test", program: "echo", args: ["12 passed"], after: ["compile"], expect: "0 failed"),
    Job(name: "docs", program: "rustyswift-no-such-tool", args: [], after: ["fetch"], expect: nil),
    Job(name: "package", program: "echo", args: ["package.tar"], after: ["test", "lint"], expect: nil),
    Job(name: "announce", program: "echo", args: ["done"], after: ["docs"], expect: nil),
]

let started = Instant.now()
let order = try plan(jobs)
print("plan: \(order.joined(separator: " -> "))")

var byName = HashMap<String, Job>()
for job in jobs {
    byName.insert(job.name, job)
}
var outcomes = HashMap<String, Outcome>()
var slowest = Duration.ZERO
for name in order {
    let job = byName.get(borrow name).unwrap()
    let failedDep = job.after.first { dep in
        if case .passed = outcomes.get(borrow dep).unwrap() { return false }
        return true
    }
    let outcome: Outcome
    if let dep = failedDep {
        outcome = .skipped(because: dep)
    } else {
        let (o, took) = execute(job.clone())
        slowest = slowest.max(took)
        outcome = o
    }
    switch outcome {
    case .passed(let output): print("ok    \(name, format: "<8") \(output)")
    case .failed(let reason): print("FAIL  \(name, format: "<8") \(reason)")
    case .skipped(let dep): print("skip  \(name, format: "<8") (needs \(dep))")
    }
    outcomes.insert(name, outcome)
}

var tally = [0, 0, 0]
for o in outcomes.values() {
    switch o {
    case .passed: tally[0] += 1
    case .failed: tally[1] += 1
    case .skipped: tally[2] += 1
    }
}
print("passed \(tally[0]), failed \(tally[1]), skipped \(tally[2])")
let total = started.elapsed()
print("timing: slowest job under 10s: \(slowest < Duration.from_secs(10)), whole run at least the slowest: \(total >= slowest)")

// plans that cannot run
let broken: [[Job]] = [
    [Job(name: "a", program: "echo", args: [], after: ["b"], expect: nil),
     Job(name: "b", program: "echo", args: [], after: ["a"], expect: nil),
     Job(name: "c", program: "echo", args: [], after: [], expect: nil)],
    [Job(name: "x", program: "echo", args: [], after: ["y"], expect: nil)],
]
for js in broken {
    do {
        print("plan: \(try plan(js))")
    } catch {
        print("error: \(error)")
    }
}
