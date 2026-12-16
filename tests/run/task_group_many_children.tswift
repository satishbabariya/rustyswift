// A task group with many children: adding a child is amortized O(1), and cancelling still
// reaches the children that are running (#319).
let total = await withTaskGroup(of: Int.self) { group in
    for i in 0..<50_000 {
        group.addTask { i % 7 }
    }
    var sum = 0
    for await v in group {
        sum += v
    }
    return sum
}
print(total)

let cancelled = await withTaskGroup(of: Bool.self) { group in
    for i in 0..<2_000 {
        group.addTask {
            if i % 2 == 0 {
                return false
            }
            try? await Task.sleep(nanoseconds: 50_000_000)
            return Task.isCancelled
        }
    }
    group.cancelAll()
    var n = 0
    for await c in group where c {
        n += 1
    }
    return n
}
print(cancelled)
