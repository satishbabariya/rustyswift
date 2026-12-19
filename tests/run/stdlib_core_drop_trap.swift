// `dropFirst(_:)` with a negative count traps at the program's call (`stdlib/Sequence.swift`;
// `fatalError`, `@track_caller`).
// trap: Fatal error: Can't drop a negative number of elements
let n = Int("-1")!
print("start")
print(Array((1...3).prefix(2)), Array((1...3).dropFirst(1)))
print(Array((1...3).dropFirst(n)))
