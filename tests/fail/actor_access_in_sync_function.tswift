// error: actor-isolated property 'value' can not be referenced from a nonisolated context
// error: call to actor-isolated instance method 'reset()' in a synchronous nonisolated context
actor Counter {
    var value = 0
    func reset() { value = 0 }
}
func peek(_ c: Counter) -> Int {
    c.reset()
    return c.value
}
print(peek(Counter()))
