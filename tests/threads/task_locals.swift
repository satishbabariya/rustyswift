// Task-local values follow their task from worker to worker; children inherit them, detached
// tasks start without them.

enum Trace {
    @TaskLocal static var id: Int = 0
    @TaskLocal static var name: String = "none"
}

func report() async -> String {
    await Task.yield()
    return "\(Trace.name)#\(Trace.id)"
}

let lines = await Trace.$name.withValue("job") {
    await withTaskGroup(of: String.self) { group in
        for i in 1...6 {
            group.addTask {
                await Trace.$id.withValue(i) {
                    await report()
                }
            }
        }
        group.addTask { await report() }
        var all: [String] = []
        for await l in group { all.append(l) }
        return all.sorted()
    }
}
print(lines)

let outside = await Trace.$id.withValue(42) {
    async let child = report()
    let detached = Task.detached { await report() }
    return [await child, await detached.value]
}
print(outside, Trace.id)
