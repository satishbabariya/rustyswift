// `weak` and `unowned` references to `Sendable` class objects and to actors, read from tasks on
// other workers, and `any P` of a class-constrained protocol that refines `Sendable` sent to
// tasks. The references are `Arc`-backed (`WeakRef<C, Arc<C>>`), so they cross threads.

protocol Job: AnyObject, Sendable {
    var id: Int { get }
    func run() -> Int
}

final class Square: Job {
    let id: Int
    init(id: Int) { self.id = id }
    func run() -> Int { id * id }
}

final class Cube: Job {
    let id: Int
    init(id: Int) { self.id = id }
    func run() -> Int { id * id * id }
}

final class Config: Sendable {
    let scale: Int
    init(scale: Int) { self.scale = scale }
}

// an `unowned let` to another Sendable object, read on every worker
final class Scaled: Sendable {
    unowned let config: Config
    let value: Int
    init(config: Config, value: Int) {
        self.config = config
        self.value = value
    }
    func result() -> Int { config.scale * value }
}

actor Registry {
    var seen: [Int] = []
    func record(_ n: Int) { seen.append(n) }
    func sorted() -> [Int] { seen.sorted() }
}

final class Monitor {
    weak var registry: Registry?
    weak var config: Config?
    init(_ r: Registry, _ c: Config) {
        registry = r
        config = c
    }
}

func runJobs(_ jobs: [any Job], registry: Registry) async -> Int {
    await withTaskGroup(of: Int.self) { group in
        for job in jobs {
            group.addTask {
                let r = job.run()
                await registry.record(job.id)
                return r
            }
        }
        var total = 0
        for await r in group { total += r }
        return total
    }
}

func demo() async {
    let config = Config(scale: 3)
    let registry = Registry()
    let monitor = Monitor(registry, config)
    var jobs: [any Job] = []
    for i in 1...20 {
        if i % 2 == 0 {
            jobs.append(Square(id: i))
        } else {
            jobs.append(Cube(id: i))
        }
    }
    let total = await runJobs(jobs, registry: registry)
    print("total:", total)
    print("seen:", await registry.sorted().count)
    let squares = jobs.filter { $0 is Square }.count
    print("squares:", squares, "cubes:", jobs.compactMap { $0 as? Cube }.count)

    let items = (1...50).map { Scaled(config: config, value: $0) }
    let sum = await withTaskGroup(of: Int.self) { group in
        for item in items {
            group.addTask { item.result() }
        }
        var s = 0
        for await r in group { s += r }
        return s
    }
    print("scaled:", sum)

    weak var weakConfig = config
    let reads = await withTaskGroup(of: Int.self) { group in
        for _ in 0..<8 {
            group.addTask { [weak config] in config?.scale ?? -1 }
        }
        var s = 0
        for await r in group { s += r }
        return s
    }
    print("weak reads:", reads, weakConfig?.scale ?? -1)

    if let r = monitor.registry {
        await r.record(100)
    }
    print("monitor:", await registry.sorted().last ?? -1, monitor.config === config)
    weakConfig = nil
    print("cleared:", weakConfig == nil)
}

await demo()
