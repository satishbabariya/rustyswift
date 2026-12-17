import GraphKit

struct Job {
    let target: String
    let worker: Int
    let start: Int
    let end: Int
}

/// The set of targets to rebuild: the changed ones and everything that depends on them.
func dirtySet(_ g: borrowing Graph<String>, _ targets: borrowing [Target]) -> Set<String> {
    var dirty: Set<String> = []
    for t in borrow targets where t.changed {
        dirty.insert(copy t.name)
        for d in g.dependents(of: copy t.name) { dirty.insert(d) }
    }
    return dirty
}

/// List scheduling: whenever a worker is free, it takes the ready job with the largest cost
/// (ties by name). A job is ready once all its dirty dependencies have finished.
func simulate(_ g: borrowing Graph<String>, costs: borrowing [String: Int], dirty: borrowing Set<String>, workers: Int) -> [Job] {
    var finishedAt: [String: Int] = [:]
    var started: Set<String> = []
    var free = Array(repeating: 0, count: workers)
    var jobs: [Job] = []
    var clock = 0
    let wanted = dirty.count
    while jobs.count < wanted {
        var ready: [String] = []
        for n in g.nodes where dirty.contains(n) && !started.contains(n) {
            var ok = true
            for d in g.successors(n) where dirty.contains(d) {
                guard let f = finishedAt[d], f <= clock else {
                    ok = false
                    break
                }
            }
            if ok { ready.append(n) }
        }
        ready.sort { a, b in
            let ca = costs[a]!
            let cb = costs[b]!
            return ca != cb ? ca > cb : a < b
        }
        var assigned = false
        for w in 0..<workers where free[w] <= clock {
            if ready.isEmpty { break }
            let n = ready.removeFirst()
            let end = clock + costs[n]!
            started.insert(copy n)
            finishedAt[copy n] = end
            free[w] = end
            jobs.append(Job(target: n, worker: w, start: clock, end: end))
            assigned = true
        }
        if !assigned || ready.isEmpty {
            // advance to the next moment something finishes
            var next = Int.max
            for (_, f) in borrow finishedAt where f > clock { next = min(next, f) }
            if next == Int.max { break }
            clock = next
        }
    }
    return jobs
}

/// The cost of the longest dependency chain through dirty targets: a lower bound on the
/// makespan with unlimited workers.
func criticalPath(_ g: borrowing Graph<String>, costs: borrowing [String: Int], dirty: borrowing Set<String>, order: borrowing [String]) -> (Int, [String]) {
    var best: [String: Int] = [:]
    var via: [String: String] = [:]
    for n in borrow order where dirty.contains(n) {
        var b = 0
        for d in g.successors(n) where dirty.contains(d) {
            if best[d]! > b {
                b = best[d]!
                via[copy n] = d
            }
        }
        best[copy n] = b + costs[n]!
    }
    var top = ""
    var topCost = -1
    for n in borrow order where dirty.contains(n) {
        if best[n]! > topCost || (best[n]! == topCost && n < top) {
            topCost = best[n]!
            top = copy n
        }
    }
    var path = [copy top]
    var cur = top
    while let p = via[cur] {
        path.append(copy p)
        cur = p
    }
    return (max(topCost, 0), path.reversed())
}
