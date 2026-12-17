// A generic parallel map built on a task group: each element is transformed in its own child
// task, results are tagged with their index and put back in input order. A throwing variant
// stops at the first failure. The order of completion never shows in the output.
enum ConvertError: Error {
    case negative(Int)
}

func parallelMap<T, R>(_ items: [T], _ transform: @escaping @Sendable (T) async -> R) async -> [R] {
    var slots: [R?] = Array(repeating: nil, count: items.count)
    await withTaskGroup(of: (Int, R).self) { group in
        for (i, item) in items.enumerated() {
            group.addTask { (i, await transform(item)) }
        }
        for await (i, r) in group {
            slots[i] = r
        }
    }
    return slots.map { $0! }
}

func slowSquare(_ n: Int) async -> Int {
    for _ in 0..<(n % 3) {
        await Task.yield()
    }
    return n * n
}

func describe(_ n: Int) async -> String {
    await Task.yield()
    return n % 2 == 0 ? "even \(n)" : "odd \(n)"
}

func checkedRoot(_ n: Int) async throws -> Int {
    if n < 0 { throw ConvertError.negative(n) }
    var r = 0
    while (r + 1) * (r + 1) <= n { r += 1 }
    return r
}

print(await parallelMap([1, 2, 3, 4, 5], slowSquare))
print(await parallelMap([7, 8], describe))

func roots(_ values: [Int]) async -> String {
    do {
        let out = try await withThrowingTaskGroup(of: (Int, Int).self) { group in
            for (i, v) in values.enumerated() {
                group.addTask { (i, try await checkedRoot(v)) }
            }
            var pairs: [(Int, Int)] = []
            for try await pair in group {
                pairs.append(pair)
            }
            return pairs.sorted { $0.0 < $1.0 }.map { $0.1 }
        }
        return "roots \(out)"
    } catch ConvertError.negative(let n) {
        return "cannot take the root of \(n)"
    } catch {
        return "unexpected \(error)"
    }
}

print(await roots([1, 4, 10, 16]))
print(await roots([9, -4, 25]))

// sum of squares, computed in parallel, equals the sequential answer
var sequential = 0
for n in 1...20 {
    sequential += n * n
}
let parallel = await parallelMap(Array(1...20), slowSquare).reduce(0, +)
print(parallel, parallel == sequential)
