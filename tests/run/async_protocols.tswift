// `async` protocol requirements (met by structs, classes and actors, used through generics and
// `some`), and parameters of `async` function type.
enum StoreError: Error {
    case missing(String)
}

protocol Store {
    func get(_ key: String) async throws -> Int
    func put(_ key: String, _ value: Int) async
}

actor MemoryStore: Store {
    var data: [String: Int] = [:]
    func get(_ key: String) async throws -> Int {
        guard let v = data[key] else { throw StoreError.missing(key) }
        return v
    }
    func put(_ key: String, _ value: Int) async {
        data[key] = value
    }
}

class FixedStore: Store {
    func get(_ key: String) async throws -> Int { key.count }
    func put(_ key: String, _ value: Int) async {}
}

struct EmptyStore: Store {
    func get(_ key: String) async throws -> Int { throw StoreError.missing(key) }
    func put(_ key: String, _ value: Int) async {}
}

func roundTrip<S: Store>(_ store: S, _ key: String) async -> String {
    await store.put(copy key, 42)
    do {
        return "\(key) = \(try await store.get(copy key))"
    } catch StoreError.missing(let k) {
        return "\(k) missing"
    } catch {
        return "error"
    }
}

func peek(_ store: some Store) async throws -> Int {
    try await store.get("peek")
}

print(await roundTrip(MemoryStore(), "a"))
print(await roundTrip(FixedStore(), "abc"))
print(await roundTrip(EmptyStore(), "z"))
print(try await peek(FixedStore()))

// a parameter of `async` function type: `await` each call
func retry(times: Int, _ op: () async throws -> Int) async -> Int? {
    for _ in 0..<times {
        if let v = try? await op() {
            return v
        }
    }
    return nil
}

func measure(_ work: (Int) async -> Int) async -> Int {
    var total = 0
    for i in 1...3 {
        total += await work(i)
    }
    return total
}

func slowSquare(_ n: Int) async -> Int {
    await Task.yield()
    return n * n
}

var attempts = 0
let result = await retry(times: 5) {
    attempts += 1
    if attempts < 3 { throw StoreError.missing("try \(attempts)") }
    return attempts * 100
}
print(result ?? -1, attempts)
print(await retry(times: 2) { throw StoreError.missing("never") } ?? -1)
print(await measure { n in await slowSquare(n) })
