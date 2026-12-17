// Ownership: `copy` (valid Swift 5.9+) gives each child task its own copy of the key.
// Searching shards in parallel and stopping at the first hit: each child checks for
// cancellation between steps, the parent cancels the rest once one shard answers. The output
// names the shard that holds the key, which does not depend on which child runs first.
struct Shard {
    let id: Int
    let keys: [String]
}

func search(_ shard: Shard, for key: String) async throws -> Int? {
    for (i, k) in shard.keys.enumerated() {
        try Task.checkCancellation()
        await Task.yield()
        if k == key {
            return shard.id * 1000 + i
        }
    }
    return nil
}

func findFirst(_ key: String, in shards: [Shard]) async -> String {
    do {
        return try await withThrowingTaskGroup(of: Int?.self) { group in
            for shard in shards {
                group.addTask { try await search(shard, for: copy key) }
            }
            while let result = try await group.next() {
                if let location = result {
                    group.cancelAll()
                    return "\(key) found in shard \(location / 1000) at \(location % 1000)"
                }
            }
            return "\(key) not found"
        }
    } catch {
        return "\(key): \(error)"
    }
}

func makeShards() -> [Shard] {
    var shards: [Shard] = []
    for id in 0..<4 {
        var keys: [String] = []
        for j in 0..<5 {
            keys.append("k\(id * 5 + j)")
        }
        shards.append(Shard(id: id, keys: keys))
    }
    return shards
}

print(await findFirst("k7", in: makeShards()))
print(await findFirst("k19", in: makeShards()))
print(await findFirst("k0", in: makeShards()))
print(await findFirst("k42", in: makeShards()))

// a task cancelled before it starts its search reports the cancellation
let task = Task { () -> String in
    do {
        let r = try await search(Shard(id: 9, keys: ["a", "b"]), for: "b")
        return "found \(r ?? -1)"
    } catch is CancellationError {
        return "search cancelled"
    } catch {
        return "unexpected \(error)"
    }
}
task.cancel()
print(await task.value)
