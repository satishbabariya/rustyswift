// error: a throwing task group's results are read with `for try await`
func f(_ n: Int) async throws -> Int { n }
let s = try await withThrowingTaskGroup(of: Int.self) { group in
    group.addTask { try await f(1) }
    var sum = 0
    for await v in group {
        sum += v
    }
    return sum
}
print(s)
