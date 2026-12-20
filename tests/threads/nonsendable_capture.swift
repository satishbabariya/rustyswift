// A task that captures a non-Sendable value (a class object, a closure) compiles in every mode.
// In threaded mode its future is not `Send`, so it stays on the worker that started it (§4 of
// the multi-threaded concurrency proposal); the results are the same. Swift 6 rejects `t`,
// since `c` is read after the task starts ("sending value of non-Sendable type ... risks causing
// data races"); with `--threads` that is a warning, as in swiftc's Swift 5 mode.

final class Counter {
    var n = 0
    func bump() { n += 1 }
}

func work() async -> [Int] {
    let c = Counter()
    let log: () -> Int = { c.n }
    let t = Task {
        for _ in 0..<1000 {
            c.bump()
            await Task.yield()
        }
        return log()
    }
    let d = Task.detached {
        let local = Counter()
        for _ in 0..<10 { local.bump() }
        return local.n
    }
    let first = await t.value
    let second = await d.value
    // a group whose children each own a class object
    let sizes = await withTaskGroup(of: Int.self) { group in
        for i in 0..<8 {
            group.addTask {
                let k = Counter()
                for _ in 0...i { k.bump() }
                await Task.yield()
                return k.n
            }
        }
        var all: [Int] = []
        for await s in group { all.append(s) }
        return all.sorted()
    }
    return [first, second, c.n] + sizes
}

print(await work())
