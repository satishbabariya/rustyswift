// `split` with a negative `maxSplits` traps, as in Swift (`stdlib/Sequence.swift`).
// trap: Fatal error: Must take zero or more splits
let n = Int("-1")!
print("start")
print([1, 0, 2].split(maxSplits: n, whereSeparator: { $0 == 0 }).count)
