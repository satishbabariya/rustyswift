// Sleeps on several workers: each task wakes after its own deadline; the results are joined in
// creation order.

func nap(_ ms: UInt64, _ tag: String) async -> String {
    try? await Task.sleep(nanoseconds: ms * 1_000_000)
    return tag
}

let tasks = (0..<12).map { i in
    Task.detached { await nap(UInt64((12 - i) * 3), "t\(i)") }
}
var tags: [String] = []
for t in tasks { tags.append(await t.value) }
print(tags)

// sleeping children of a group, read back sorted
let woke = await withTaskGroup(of: Int.self) { group in
    for i in 0..<20 {
        group.addTask {
            try? await Task.sleep(nanoseconds: UInt64(i % 5) * 2_000_000)
            return i
        }
    }
    var all: [Int] = []
    for await i in group { all.append(i) }
    return all.sorted()
}
print(woke)
