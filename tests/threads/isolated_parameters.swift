// `isolated` parameters (SE-0313): a function with one runs on that actor, so it reaches the
// actor's state without `await`; a call from outside waits for the actor's turn. Many tasks
// call both kinds at once.
actor Counter {
    var value = 0
    func bump() -> Int { value += 1; return value }
}

func addTwice(_ c: isolated Counter) -> Int {
    c.value += 1
    return c.bump()
}

func addLater(_ c: isolated Counter, _ n: Int) async -> Int {
    for _ in 0..<n { c.value += 1 }
    await Task.yield()
    return c.value
}

@main
struct Main {
    static func main() async {
        let c = Counter()
        print(await addTwice(c))
        print(await addLater(c, 3))
        await withTaskGroup(of: Void.self) { g in
            for _ in 0..<200 { g.addTask { _ = await addTwice(c) } }
            for _ in 0..<50 { g.addTask { _ = await addLater(c, 2) } }
        }
        print(await c.value)
    }
}
