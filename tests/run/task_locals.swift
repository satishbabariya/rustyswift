// Task-local values: `@TaskLocal static var`, `$x.withValue(v) { … }` with synchronous, async
// and throwing bodies, and inheritance into `Task { }`, `async let` and task groups but not
// `Task.detached`.
enum Trace {
    @TaskLocal static var id: Int = 0
    @TaskLocal static var name: String = "none"
    @TaskLocal static var user: String? = nil

    // inside the type: `id`, `Self.id`, and a nested binding of `$id`
    static func describe() -> String {
        "\(name)#\(id) \(Self.id) \(Trace.$id.withValue(9) { id })"
    }
}

enum CheckError: Error { case tooDeep(Int) }

func work(_ tag: String) async -> String {
    await Task.yield()
    return "\(tag): \(Trace.describe())"
}

func check() throws -> Int {
    if Trace.id > 2 { throw CheckError.tooDeep(Trace.id) }
    return Trace.id
}

func checked(_ d: Int) async throws -> [Int] {
    try await Trace.$id.withValue(d) {
        await Task.yield()
        let here = try check()
        return [here, Trace.id * 10]
    }
}

print(Trace.id, Trace.name, Trace.user ?? "anonymous")
let r = Trace.$id.withValue(5) { Trace.id + 1 }
print(r, Trace.id)
Trace.$user.withValue("ann") { print(Trace.user ?? "anonymous") }

await Trace.$name.withValue("req") {
    print(await work("direct"))
    await Trace.$id.withValue(42) {
        async let a = work("async let")
        let t = Task { await work("task") }
        let d = Task.detached { await work("detached") }
        print(await a)
        print(await t.value)
        print(await d.value)
        let lines = await withTaskGroup(of: String.self) { group in
            group.addTask { await work("child") }
            var out: [String] = []
            for await l in group { out.append(l) }
            return out
        }
        print(lines)
    }
    print(await work("after"))
}
print(await work("outside"))

// a binding belongs to its task: another task running meanwhile does not see it
let other = Task {
    await Task.yield()
    return Trace.id
}
await Trace.$id.withValue(7) {
    await Task.yield()
    await Task.yield()
    print("inside", Trace.id)
}
print("other", await other.value)
// and the other way round: a task's binding, alive while it is suspended, does not reach main
let bound = Task {
    await Trace.$id.withValue(3) {
        await Task.yield()
        await Task.yield()
        return Trace.id
    }
}
await Task.yield()
print("main", Trace.id)
print("bound", await bound.value)

print(try await checked(2))
do {
    _ = try await checked(4)
} catch {
    print("caught", error)
}
print(try Trace.$id.withValue(1, operation: { try check() }))
