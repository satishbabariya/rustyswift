// error: call can throw, but it is not marked with 'try' and the error is not handled
// not-error: cannot find trait
// A generic sequence's iterator may throw (Swift 5): the loop is `for try await`.
func count<S: AsyncSequence>(_ s: S) async -> Int {
    var n = 0
    for await _ in s {
        n += 1
    }
    return n
}
print(await count(AsyncStream<Int> { c in c.finish() }))
