// `@unchecked Sendable` classes and `nonisolated(unsafe)` declarations: Swift turns its
// Sendable checks off for them, so a `@Sendable` closure or a task may capture and change them.

final class Counter: @unchecked Sendable {
    private var value = 0
    var history: [Int] = []
    var label = "counter"

    func bump(by n: Int) -> Int {
        value += n
        history.append(value)
        return value
    }
    var current: Int { value }
}

// not final, but nothing inherits from it
class Registry: @unchecked Sendable {
    var names: [String: Int] = [:]
    func register(_ name: String) -> Int {
        let id = names.count + 1
        names[name] = id
        return id
    }
}

final class Config: Sendable {
    let name: String
    nonisolated(unsafe) var retries = 0
    init(name: String) { self.name = name }
}

nonisolated(unsafe) var requests = 0

enum Metrics {
    nonisolated(unsafe) static var calls = 0
    static func record() { calls += 1 }
}

actor Server {
    nonisolated(unsafe) var lastPath = ""
    var served = 0
    func serve(_ path: String) -> Int {
        served += 1
        return served
    }
}

struct Envelope<T: Sendable>: Sendable {
    let payload: T
}

func runAll(_ jobs: [@Sendable () -> Int]) -> [Int] {
    jobs.map { $0() }
}

let counter = Counter()
let registry = Registry()
let config = Config(name: "api")

let jobs: [@Sendable () -> Int] = [
    { counter.bump(by: 2) },
    { counter.bump(by: 3) },
    { registry.register("alpha") },
    { registry.register("beta") },
    { config.retries += 1; return config.retries },
]
print(runAll(jobs))
print(counter.current, counter.history, counter.label)
print(registry.names.sorted { $0.key < $1.key })

let task = Task {
    counter.bump(by: 10) + registry.register("gamma")
}
print(await task.value)

requests += 1
Metrics.record()
Metrics.record()
print(requests, Metrics.calls, config.name, config.retries)

let server = Server()
server.lastPath = "/index"
print(await server.serve(server.lastPath), server.lastPath)

let env = Envelope(payload: counter)
print(env.payload.current)
