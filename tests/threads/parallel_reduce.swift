// Order-independent: the results are joined or sorted before they are printed, so every worker
// count prints the same.

func collatzSteps(_ n: Int) -> Int {
    var x = n
    var steps = 0
    while x != 1 {
        x = x % 2 == 0 ? x / 2 : 3 * x + 1
        steps += 1
    }
    return steps
}

func longestChain(in range: Range<Int>) async -> (Int, Int) {
    var best = (1, 0)
    for n in range {
        let s = collatzSteps(n)
        if s > best.1 { best = (n, s) }
    }
    return best
}

// constants: a `static let` can be read on any worker
enum Chunks {
    static let count = 8
    static let size = 20_000
}

// a task group: one child per chunk, results reduced in completion order (max is order-free)
let chunks = Chunks.count
let best = await withTaskGroup(of: (Int, Int).self) { group in
    for c in 0..<chunks {
        group.addTask { await longestChain(in: max(1, c * Chunks.size)..<(c + 1) * Chunks.size) }
    }
    var best = (1, 0)
    for await r in group where r.1 > best.1 || (r.1 == best.1 && r.0 < best.0) {
        best = r
    }
    return best
}
print("longest chain below \(chunks * Chunks.size): \(best.0) (\(best.1) steps)")

// every child's result, sorted
let squares = await withTaskGroup(of: Int.self) { group in
    for i in 1...20 {
        group.addTask { i * i }
    }
    var all: [Int] = []
    for await v in group { all.append(v) }
    return all.sorted()
}
print(squares)

// async let: two children joined
func sum(_ r: ClosedRange<Int>) async -> Int { r.reduce(0, +) }
async let low = sum(1...500_000)
async let high = sum(500_001...1_000_000)
print("sum:", await low + high)

// detached tasks joined in creation order
var handles: [Task<Int, Never>] = []
for i in 0..<10 {
    handles.append(Task.detached { collatzSteps(27 + i) })
}
var steps: [Int] = []
for h in handles { steps.append(await h.value) }
print(steps)

// a throwing group: the error comes out whichever worker threw it
enum Bad: Error { case odd(Int) }
do {
    let total = try await withThrowingTaskGroup(of: Int.self) { group in
        for i in 0..<16 {
            group.addTask {
                if i == 13 { throw Bad.odd(i) }
                return i
            }
        }
        var t = 0
        for try await v in group { t += v }
        return t
    }
    print("total", total)
} catch {
    print("caught", error)
}
