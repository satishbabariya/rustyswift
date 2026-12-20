// error: actor-isolated property 'count' can not be referenced from a nonisolated context
// error: call to actor-isolated instance method 'bump()' in a synchronous nonisolated context
// error: actor-isolated property 'count' can not be referenced from a Sendable closure
// error: actor-isolated property 'count' can not be mutated from a Sendable closure
// error: actor-isolated property 'count' can not be mutated from a nonisolated context
// error: expression is 'async' but is not marked with 'await'
// A nonisolated method, a `@Sendable` closure and a detached task are not isolated to the actor
// `self` is: its state is reached as from outside (swiftc 6 reports the same errors).
actor Counter {
    var count = 0
    func bump() { count += 1 }
    nonisolated func peek() -> Int { count }
    nonisolated func poke() { bump() }
    func share() {
        let read: @Sendable () -> Int = { self.count }
        let write: @Sendable () -> Void = { self.count = 2 }
        _ = (read, write)
        Task.detached { self.count = 3 }
        Task.detached { print(self.count) }
    }
}
