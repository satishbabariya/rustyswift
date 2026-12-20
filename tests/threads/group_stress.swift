// Task groups under load: a wide fan-out, nested groups, and groups inside async let children.

func fanOut(_ n: Int) async -> Int {
    await withTaskGroup(of: Int.self) { group in
        for i in 0..<n {
            group.addTask {
                if i % 3 == 0 { await Task.yield() }
                return i
            }
        }
        var total = 0
        for await v in group { total += v }
        return total
    }
}

func tree(depth: Int, width: Int) async -> Int {
    if depth == 0 { return 1 }
    return await withTaskGroup(of: Int.self) { group in
        for _ in 0..<width {
            group.addTask { await tree(depth: depth - 1, width: width) }
        }
        var leaves = 0
        while let n = await group.next() { leaves += n }
        return leaves
    }
}

print("fan-out:", await fanOut(10_000))
print("leaves:", await tree(depth: 4, width: 6))

async let a = fanOut(1_000)
async let b = tree(depth: 3, width: 5)
print("together:", await a, await b)

// waitForAll, isEmpty and next() after the last child
let summary = await withTaskGroup(of: Int.self) { group in
    for i in 0..<100 { group.addTask { i } }
    await group.waitForAll()
    let empty = group.isEmpty
    let none = await group.next() == nil
    return "\(empty) \(none)"
}
print("drained:", summary)

// 50 rounds of a 200-child fan-out
var ok = 0
for _ in 0..<50 where await fanOut(200) == 19_900 { ok += 1 }
print("rounds:", ok)
