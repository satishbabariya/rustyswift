// Task-local values bound with `withValue` and inherited by child tasks.
enum RequestContext {
    @TaskLocal static var requestID: String = "none"
    @TaskLocal static var depth: Int = 0
}

func log(_ message: String) {
    print("[\(RequestContext.requestID) d\(RequestContext.depth)] \(message)")
}

func fetchUser(_ id: Int) async -> String {
    await Task.yield()
    // (children may run in any order: the context goes into the result, not the output)
    return "user\(id)@\(RequestContext.requestID)/d\(RequestContext.depth)"
}

func handle(_ request: String) async -> [String] {
    await RequestContext.$requestID.withValue(request) {
        log("start")
        let names = await RequestContext.$depth.withValue(RequestContext.depth + 1) {
            async let first = fetchUser(1)
            let rest = await withTaskGroup(of: String.self) { group in
                for id in 2...3 {
                    group.addTask { await fetchUser(id) }
                }
                var names: [String] = []
                for await name in group {
                    names.append(name)
                }
                return names.sorted()
            }
            return [await first] + rest
        }
        log("done with \(names.count) users")
        return names
    }
}

log("before")
print(await handle("req-1"))
log("after")

let unrelated = Task.detached {
    RequestContext.requestID
}
let inherited = await RequestContext.$requestID.withValue("req-2") {
    let t = Task { RequestContext.requestID }
    return await t.value
}
print(await unrelated.value, inherited)
print(RequestContext.$depth.withValue(5) { RequestContext.depth * 2 })
