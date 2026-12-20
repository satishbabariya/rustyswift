// Global actors: `@MainActor` and a `@globalActor` of the program on functions, types, members
// and closures; `nonisolated`; `MainActor.run`; awaiting isolated code from elsewhere.
@globalActor actor Storage {
    static let shared = Storage()
}

enum Counter {
    @MainActor static var value = 0
    @MainActor static func bump() -> Int {
        value += 1
        return value
    }
}

@Storage func save(_ item: String) -> String { "saved \(item)" }

@MainActor final class Screen {
    var title = "home"
    let id: Int
    init(id: Int) { self.id = id }
    func render() -> String { "[\(id)] \(title)" }
    nonisolated func describe() -> String { "screen \(id)" }
    @Storage func persist() -> String { "persisted \(id)" }
}

@Storage final class Cache {
    var entries: [String] = []
    nonisolated init() {}
    func add(_ e: String) -> Int {
        entries.append(e)
        return entries.count
    }
}

func background(_ screen: Screen, _ cache: Cache) async {
    print(await Counter.bump())
    print(await save("report"))
    print(await screen.render())
    print(screen.describe(), screen.id)
    print(await screen.persist())
    print(await cache.add("a"), await cache.add("b"))
    let t = await screen.title
    print(t)
    await MainActor.run {
        screen.title = "settings"
        Counter.value += 10
    }
    print(await screen.render(), await Counter.value)
}

@MainActor func onMain(_ screen: Screen) {
    screen.title = "main"
    print(screen.render(), Counter.bump())
    Task {
        print("task on main:", Counter.bump())
    }
}

let screen = Screen(id: 7)
let cache = Cache()
print(screen.render())
await background(screen, cache)
onMain(screen)
let detached = Task.detached {
    await Counter.bump()
}
print("detached:", await detached.value)
let closure: () -> Void = { @MainActor in
    print("closure", Counter.value)
}
closure()
await Task.yield()
await Task.yield()
