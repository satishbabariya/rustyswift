// Global-actor isolation, checked as Swift checks it (swiftc 6's messages, in either language mode).
// error: call to main actor-isolated global function 'add(_:to:)' in a synchronous nonisolated context
// error: call to main actor-isolated instance method 'render(times:)' in a synchronous nonisolated context
// error: call to main actor-isolated static method 'make()' in a synchronous nonisolated context
// error: main actor-isolated static property 'count' can not be referenced from a nonisolated context
// error: main actor-isolated static property 'count' can not be mutated from a nonisolated context
// error: main actor-isolated property 'title' can not be mutated from a nonisolated context
// error: global actor 'DB'-isolated property 'items' can not be referenced from a nonisolated context
// error: main actor-isolated property 'title' can not be referenced from global actor 'DB'
// error: call to global actor 'DB'-isolated global function 'store' in a synchronous main actor-isolated context
// error: global actor 'DB'-isolated property 'items' can not be mutated from the main actor
// error: main actor-isolated property 'title' cannot be accessed from outside of the actor
// error: global actor 'DB'-isolated instance method 'put' cannot be called from outside of the actor
// error: main actor-isolated global function 'bump()' cannot be called from outside of the actor
// error: call to main actor-isolated global function 'bump()' in a synchronous nonisolated context
// not-error: let 'id'
@globalActor actor DB {
    static let shared = DB()
}
@MainActor func add(_ a: Int, to b: Int) -> Int { a + b }
@MainActor func bump() -> Int { 1 }
@DB func store(_ x: Int) -> Int { x * 2 }
@MainActor final class View {
    var title = "t"
    let id = 3
    static var count = 0
    func render(times: Int) -> String { title }
    static func make() -> View { View() }
    nonisolated func plain() -> String {
        // a nonisolated member of a main-actor class is outside the actor
        bump().description
    }
}
@DB final class Store {
    var items: [Int] = []
    func put(_ x: Int) {}
}
func sync(_ v: View, _ s: Store) {
    _ = add(1, to: 2)
    _ = v.render(times: 1)
    _ = View.make()
    _ = View.count
    View.count = 1
    _ = v.id
    v.title = "y"
    _ = s.items
}
@DB func onDB(_ v: View) {
    _ = v.title
}
@MainActor func onMain(_ s: Store) {
    _ = store(1)
    s.items = []
}
func asyncCtx(_ v: View, _ s: Store) async {
    _ = v.title
    s.put(1)
    Task.detached { _ = bump() }
}
