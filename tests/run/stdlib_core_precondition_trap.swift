// `precondition` from `stdlib/` stops the program with Swift's message.
// trap: Precondition failed: index 5 out of 0..<3
func element(_ xs: [Int], _ i: Int) -> Int {
    precondition(i >= 0 && i < xs.count, "index \(i) out of 0..<\(xs.count)")
    return xs[i]
}
print(element([1, 2, 3], 1))
print(element([1, 2, 3], 5))
