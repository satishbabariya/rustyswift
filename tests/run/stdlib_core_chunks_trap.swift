// `chunks(ofCount:)` with a count that is not positive traps, as in swift-algorithms
// (`stdlib/Sequence.swift`).
// trap: Fatal error: chunks(ofCount:) needs a count greater than 0
let n = Int("0")!
print("start")
print([1, 2, 3].chunks(ofCount: n).count)
