// error: call to main actor-isolated initializer 'init()' in a synchronous nonisolated context
// error: call to main actor-isolated initializer 'init(title:)' in a synchronous nonisolated context
// error: call to main actor-isolated initializer 'init(_:)' in a synchronous nonisolated context
// error: main actor-isolated initializer 'init(title:)' cannot be called from outside of the actor
// not-error: 'init(id:)'
// Initializers of a main-actor type are isolated to it, also the implicit ones (Swift 6's
// errors, which swiftc 6 reports in both language modes).
@MainActor final class View {
    var title: String
    init(title: String) { self.title = title }
    init(_ n: Int) { self.title = "\(n)" }
    nonisolated init(id: Int) { self.title = "#\(id)" }
}
@MainActor struct Badge { var text = "" }
func build() {
    _ = Badge()
    _ = View(title: "a")
    _ = View.init(1)
    _ = View(id: 2)
}
func load() async {
    _ = View(title: "b")
    _ = await View(title: "c")
}
