// A protocol with `async` requirements used as `any P`: in arrays, parameters, stored
// properties, captured by tasks; conformers are structs, classes and actors; a protocol
// extension supplies a default; requirements take arguments and throw.
protocol Job {
    var id: Int { get }
    func run() async throws -> String
    func scaled(_ factor: Int, label: String) async -> Int
    func describe() async -> String
}

extension Job {
    func describe() async -> String { "job \(id)" }
}

struct SleepJob: Job {
    let id: Int
    let label: String
    func run() async throws -> String {
        try await Task.sleep(nanoseconds: 1_000)
        return "\(label)#\(id)"
    }
    func scaled(_ factor: Int, label: String) async -> Int { id * factor }
}

struct FailingJob: Job {
    let id: Int
    struct Boom: Error { let code: Int }
    func run() async throws -> String { throw Boom(code: id) }
    func scaled(_ factor: Int, label: String) async -> Int { -factor }
    func describe() async -> String { "failing \(id)" }
}

final class CountingJob: Job {
    let id: Int
    var runs = 0
    init(id: Int) { self.id = id }
    func run() async throws -> String {
        runs += 1
        return "counted \(runs)"
    }
    func scaled(_ factor: Int, label: String) async -> Int { factor + runs }
}

actor Tally {
    var total = 0
    func add(_ n: Int) { total += n }
}

struct Scheduler {
    var jobs: [any Job] = []
    let fallback: any Job

    func runAll() async -> [String] {
        var out: [String] = []
        for job in jobs {
            do {
                out.append(try await job.run())
            } catch let b as FailingJob.Boom {
                out.append("boom \(b.code)")
            } catch {
                out.append("other")
            }
        }
        return out
    }
}

func total(_ jobs: [any Job], factor: Int) async -> Int {
    var sum = 0
    for j in jobs { sum += await j.scaled(factor, label: "x") }
    return sum
}

let counting = CountingJob(id: 3)
let jobs: [any Job] = [SleepJob(id: 1, label: "a"), FailingJob(id: 2), counting]
let scheduler = Scheduler(jobs: jobs, fallback: SleepJob(id: 9, label: "z"))
print(await scheduler.runAll())
print(await scheduler.runAll().last ?? "")
print(await total(jobs, factor: 10))
for j in jobs { print(await j.describe()) }
print(try await scheduler.fallback.run())

let tally = Tally()
let copy = jobs
await withTaskGroup(of: Int.self) { group in
    for job in copy {
        group.addTask { await job.scaled(2, label: "g") }
    }
    for await n in group { await tally.add(n) }
}
print(await tally.total)
