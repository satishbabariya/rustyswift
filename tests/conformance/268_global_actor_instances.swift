// A global actor's `shared` instance is one object: its state persists between calls, and code
// isolated to the global actor and the instance's own methods take turns on one executor.
// Closures isolated to the global actor (`{ @Journal in … }`, a `@Journal` function type) run
// on it too. Inside an actor, a child task (`async let`) reads `self`'s state with an implicit
// `await`. A class's `static let` singleton is made once.
@globalActor actor Journal {
    static let shared = Journal()
    private var lines: [String] = []
    func write(_ s: String) { lines.append(s) }
    func all() -> [String] { lines }
}

enum Pages { @Journal static var count = 0 }

@Journal func turnPage(_ note: String) async {
    Pages.count += 1
    await Journal.shared.write("page \(Pages.count): \(note)")
}

@MainActor final class Registry {
    static let main = Registry()
    var names: [String] = []
}

actor Shelf {
    private var books: [String] = []
    func add(_ b: String) { books.append(b) }
    func inventory() async -> String {
        async let n = self.books.count
        async let first = self.books.first ?? "none"
        return "\(await n) books, first \(await first)"
    }
}

let annotate: @Sendable @Journal () async -> Void = { Pages.count += 10 }
let stamp = { @Sendable @Journal () async -> Void in Pages.count += 100 }

await turnPage("opening")
await Journal.shared.write("aside")
await annotate()
await stamp()
await turnPage("closing")
await Task { @Journal in Pages.count += 1000 }.value
for l in await Journal.shared.all() { print(l) }
print("count:", await Pages.count)

Registry.main.names.append("a")
Registry.main.names.append("b")
print(Registry.main.names, Registry.main === Registry.main)

let shelf = Shelf()
await shelf.add("Dune")
await shelf.add("Emma")
print(await shelf.inventory())
