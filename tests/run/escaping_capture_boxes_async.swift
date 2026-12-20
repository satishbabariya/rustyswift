// Escaping closures share the variables they change in async code: an async function, a
// returned async closure, a task's body and a task group's results.

final class Bus {
    var handlers: [(Int) -> Void] = []
    func subscribe(_ h: @escaping (Int) -> Void) { handlers.append(h) }
    func publish(_ v: Int) { for h in handlers { h(v) } }
}

func tick() async -> Int { 7 }

func collect(_ bus: Bus) async -> Int {
    var sum = 0
    bus.subscribe { sum += $0 }
    let v = await tick()
    bus.publish(v)
    bus.publish(1)
    sum *= 2
    bus.publish(await tick())
    return sum
}

func makeAsyncCounter() -> () async -> Int {
    var n = 0
    return {
        n += await tick()
        return n
    }
}

@main
struct App {
    static func main() async {
        let bus = Bus()
        print(await collect(bus))
        let next = makeAsyncCounter()
        print(await next(), await next())

        let t = Task { () -> Int in
            var hits = 0
            let b = Bus()
            b.subscribe { hits += $0 }
            b.publish(3)
            b.publish(await tick())
            return hits
        }
        print(await t.value)

        var seen: [Int] = []
        let b2 = Bus()
        b2.subscribe { seen.append($0) }
        await withTaskGroup(of: Int.self) { g in
            for i in 1...3 { g.addTask { i * 10 } }
            for await v in g { b2.publish(v) }
        }
        print(seen.sorted())
    }
}
