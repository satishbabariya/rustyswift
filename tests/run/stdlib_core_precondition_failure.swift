// `preconditionFailure` stops the program with Swift's message, in every build.
// trap: Fatal error: no element 4
func element(_ xs: [Int], _ i: Int) -> Int {
    guard i < xs.count else {
        preconditionFailure("no element \(i)")
    }
    return xs[i]
}
print(element([1, 2], 1))
print(element([1, 2], 4))
