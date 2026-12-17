// error: expression is 'async' but is not marked with 'await'
// error: calls to instance method 'increment(by:)' from outside of its actor context are implicitly asynchronous
// error: property access is 'async'
// not-error: Future
actor Counter {
    var value = 0
    func increment(by n: Int) -> Int {
        value += n
        return value
    }
}
let c = Counter()
print(c.increment(by: 2))
print(c.value)
