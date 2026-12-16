// Task groups: children run concurrently; results arrive in completion order, so this
// program prints only order-independent results (sums, sorted arrays, counts).
enum ScanError: Error {
    case corrupt(String)
}

func wordCount(_ text: String) async -> Int {
    await Task.yield()
    return text.split(separator: " ").count
}

func scan(_ name: String) async throws -> Int {
    await Task.yield()
    if name.hasPrefix("bad") { throw ScanError.corrupt(name) }
    return name.count
}

let pages = ["the quick brown fox", "jumps over", "the lazy dog"]

let words = await withTaskGroup(of: Int.self) { group in
    for page in copy pages {
        group.addTask { await wordCount(copy page) }
    }
    var total = 0
    for await n in group {
        total += n
    }
    return total
}
print("words: \(words)")

let lengths = await withTaskGroup(of: (String, Int).self) { group in
    for page in copy pages {
        group.addTask { (copy page, await wordCount(copy page)) }
    }
    var out: [String] = []
    while let (page, n) = await group.next() {
        out.append("\(n) \(page)")
    }
    return out.sorted()
}
print(lengths)

func scanAll(_ names: [String]) async throws -> Int {
    try await withThrowingTaskGroup(of: Int.self) { group in
        for name in names {
            group.addTask { try await scan(copy name) }
        }
        var sum = 0
        for try await n in group {
            sum += n
        }
        return sum
    }
}

print(try await scanAll(["alpha", "beta"]))
do {
    print(try await scanAll(["alpha", "bad-sector", "gamma"]))
} catch ScanError.corrupt(let name) {
    print("corrupt: \(name)")
} catch {
    print("other")
}

let finished = try await withThrowingTaskGroup(of: Int.self) { group in
    group.addTask { try await scan("one") }
    group.addTask { try await scan("three") }
    try await group.waitForAll()
    return group.isEmpty
}
print("all done: \(finished)")

let cancelledChildren = await withTaskGroup(of: Bool.self) { group in
    group.cancelAll()
    for _ in 0..<3 {
        group.addTask { Task.isCancelled }
    }
    var count = 0
    for await c in group where c {
        count += 1
    }
    return count
}
print("cancelled children: \(cancelledChildren)")

// children still running when the body returns are awaited before the group returns
let early = await withTaskGroup(of: Int.self) { group in
    group.addTask {
        try? await Task.sleep(for: .milliseconds(2))
        print("slow child finished")
        return 2
    }
    group.addTask { 1 }
    return await group.next() ?? 0
}
print("first: \(early)")

// the group's body runs in place: it may update the enclosing function's variables
var total = 0
var batches = 0
await withTaskGroup(of: Int.self) { group in
    for i in 1...4 {
        group.addTask { i * 10 }
    }
    for await v in group {
        total += v
    }
    batches += 1
}
print(total, batches)
