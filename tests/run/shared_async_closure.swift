// An `@escaping` async closure parameter that several tasks call: each task holds its own
// reference to the one closure, and the calls may overlap.
func fanOut(_ count: Int, _ op: @escaping (Int) async -> Int) async -> Int {
    var tasks: [Task<Int, Never>] = []
    for i in 0..<count {
        tasks.append(Task { await op(i) })
    }
    var total = 0
    for t in tasks {
        total += await t.value
    }
    return total + (await op(100))
}

let offset = 10
print(await fanOut(4) { i in
    await Task.yield()
    return i * offset
})

// `copy x` in an escaping closure: the closure gets its own copy when it is created
func later(_ op: @escaping () async -> String) async -> String {
    await op()
}
let name = "rustyswift"
print(await later { (copy name).uppercased() })
print(name)

// `for x in await f()` iterates an awaited array (it is not `for await`)
func load() async -> [Int] {
    [3, 1, 2]
}
for x in await load() {
    print(x)
}
