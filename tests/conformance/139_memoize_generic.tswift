// Memoisation with a generic cache: a struct keyed by any Hashable type, hit/miss counters,
// and recursive functions that thread the cache through an `inout` parameter.
// Ownership: keys and values used twice are passed as `copy` (valid Swift 5.9+).
struct Cache<Key: Hashable, Value> {
    private var store: [Key: Value] = [:]
    private(set) var hits = 0
    private(set) var misses = 0

    mutating func value(for key: Key, orCompute make: () -> Value) -> Value {
        if let v = store[copy key] {
            hits += 1
            return v
        }
        misses += 1
        let v = make()
        store[key] = copy v
        return v
    }

    var count: Int { store.count }
}

func fib(_ n: Int, _ cache: inout Cache<Int, Int>) -> Int {
    if n < 2 { return n }
    if let known = cache.peek(n) { return known }
    let v = fib(n - 1, &cache) + fib(n - 2, &cache)
    return cache.value(for: n) { v }
}

extension Cache {
    mutating func peek(_ key: Key) -> Value? {
        if let v = store[key] {
            hits += 1
            return v
        }
        return nil
    }
}

func paths(_ r: Int, _ c: Int, _ cache: inout Cache<String, Int>) -> Int {
    if r == 0 || c == 0 { return 1 }
    let key = "\(r),\(c)"
    if let known = cache.peek(copy key) { return known }
    let v = paths(r - 1, c, &cache) + paths(r, c - 1, &cache)
    return cache.value(for: key) { v }
}

var fibCache = Cache<Int, Int>()
print((0...10).map { fib($0, &fibCache) })
print("fib(80) =", fib(80, &fibCache))
print("entries \(fibCache.count), hits \(fibCache.hits), misses \(fibCache.misses)")

var gridCache = Cache<String, Int>()
print("paths 3x3:", paths(3, 3, &gridCache), "paths 10x10:", paths(10, 10, &gridCache))
print("entries \(gridCache.count)")

var squares = Cache<Int, String>()
for x in [3, 4, 3, 3, 5, 4] {
    _ = squares.value(for: x) { String(x * x) }
}
print(squares.value(for: 4) { "never" }, squares.hits, squares.misses)
