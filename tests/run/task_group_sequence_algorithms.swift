// async pipeline: actor cache, async let, task groups with results ordering, AsyncStream
actor Cache<K: Hashable & Sendable, V: Sendable> {
    private var store: [K: V] = [:]; private(set) var hits = 0, misses = 0
    func value(for k: K, compute: @Sendable (K) async -> V) async -> V {
        if let v = store[k] { hits += 1; return v }
        misses += 1; let v = await compute(k); store[k] = v; return v
    }
}
func slowSquare(_ n: Int) async -> Int { await Task.yield(); return n * n }
let cache = Cache<Int, Int>()
for n in [2, 3, 2, 4, 3] { _ = await cache.value(for: n) { await slowSquare($0) } }
print(await cache.hits, await cache.misses)
async let a = slowSquare(5)
async let b = slowSquare(6)
print(await a + b)
let squares = await withTaskGroup(of: (Int, Int).self) { g in
    for i in 1...5 { g.addTask { (i, await slowSquare(i)) } }
    var out: [Int: Int] = [:]
    for await (i, s) in g { out[i] = s }
    return (1...5).map { out[$0]! }
}
print(squares)
let stream = AsyncStream<Int> { c in for i in 0..<4 { c.yield(i * 10) }; c.finish() }
var acc: [Int] = []
for await x in stream where x > 0 { acc.append(x) }
print(acc)
enum Fetch: Error { case notFound(Int) }
func fetch(_ id: Int) async throws -> String { if id == 3 { throw Fetch.notFound(id) }; return "item\(id)" }
let results = await withTaskGroup(of: Result<String, Error>.self) { g in
    for id in 1...4 { g.addTask { do { return .success(try await fetch(id)) } catch { return .failure(error) } } }
    return await g.reduce(into: [String]()) { acc, r in
        switch r { case .success(let s): acc.append(s); case .failure(let e): acc.append("err:\(e)") } }
}
print(results.sorted())
func sq(_ n: Int) async -> Int { await Task.yield(); return n * n }
enum E2: Error { case odd(Int) }
func checked(_ n: Int) async throws -> Int { if n == 7 { throw E2.odd(n) }; return n }
let total = await withTaskGroup(of: Int.self) { g in
    for i in 1...4 { g.addTask { await sq(i) } }
    return await g.reduce(0, +)
}
let has9 = await withTaskGroup(of: Int.self) { g -> Bool in
    for i in 1...4 { g.addTask { await sq(i) } }
    return await g.contains(9)
}
let mx = await withTaskGroup(of: Int.self) { g in
    for i in 1...4 { g.addTask { await sq(i) } }
    return await g.max()
}
let allPos = await withTaskGroup(of: Int.self) { g in
    for i in 1...4 { g.addTask { await sq(i) } }
    return await g.allSatisfy { $0 > 0 }
}
print(total, has9, mx!, allPos)
do {
    let s = try await withThrowingTaskGroup(of: Int.self) { g in
        for i in [1, 7, 3] { g.addTask { try await checked(i) } }
        return try await g.reduce(into: 0) { $0 += $1 }
    }
    print(s)
} catch { print("caught", error) }
let ok = try await withThrowingTaskGroup(of: Int.self) { g in
    for i in [1, 2, 3] { g.addTask { try await checked(i) } }
    return try await g.reduce(into: [Int]()) { $0.append($1) }.sorted()
}
print(ok)
