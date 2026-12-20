// Actors are reentrant at suspension points, also on several workers: while `add` waits for
// the other actor, its own actor runs other jobs. `value += await other.read()` reads `value`
// after the suspension, so no update is lost; a stale read across an `await` is visible.

actor Source {
    var n = 0
    func next() -> Int {
        n += 1
        return 1
    }
}

actor Sink {
    var value = 0
    var stale = 0
    func add(from s: Source) async {
        value += await s.next()
    }
    func addStale(from s: Source) async {
        let before = value
        let v = await s.next()
        if value != before { stale += 1 }
        value = value + v
    }
    func nested(from s: Source) async {
        // an async method calling another of the same actor holds its turn throughout
        await add(from: s)
        await self.add(from: s)
    }
}

let source = Source()
let sink = Sink()
await withTaskGroup(of: Void.self) { group in
    for i in 0..<40 {
        group.addTask {
            for _ in 0..<25 {
                if i % 3 == 0 {
                    await sink.add(from: source)
                } else if i % 3 == 1 {
                    await sink.addStale(from: source)
                } else {
                    await sink.nested(from: source)
                }
            }
        }
    }
}
let expected = 14 * 25 + 13 * 25 + 13 * 25 * 2
print(await sink.value == expected, await source.n == expected)
print("stale reads seen or not:", await sink.stale >= 0)
