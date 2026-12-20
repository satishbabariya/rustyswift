// error: mutation of captured var 'total' in concurrently-executing code
// not-error: `Fn` closure
// A `@Sendable` closure may run concurrently with itself, so it cannot mutate what it captured
// (Swift's message).
func each(_ xs: [Int], _ body: @Sendable (Int) -> Void) {
    for x in xs { body(x) }
}
func sum(_ xs: [Int]) -> Int {
    var total = 0
    each(xs) { total += $0 }
    return total
}
print(sum([1, 2]))
