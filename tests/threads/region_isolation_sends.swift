// flags: -swift-version 6
// Sends Swift 6's region isolation accepts (swiftc 6.4.4 builds this file with
// `-swift-version 6`): a non-Sendable value passed to an actor, to a global actor's function,
// into an `async let` or as a `sending` argument, when nothing uses it afterwards (or only after
// it is replaced, or after the `async let` is read); a `sending` parameter is a value nothing
// else holds, so a task may take it; and a `{ @Sendable in … }` value may be shared.
final class Box {
    var n = 0
    func add(_ k: Int) { n += k }
}

actor Store {
    private var boxes: [String: Box] = [:]
    func keep(_ name: String, _ b: Box) { boxes[name] = b }
    nonisolated func peek(_ b: Box) -> Int { b.n }
    func report() -> [String] { boxes.keys.sorted().map { "\($0)=\(boxes[$0]!.n)" } }
}

@MainActor enum Screen { static var total = 0 }
@MainActor func onMain(_ b: Box) { Screen.total += b.n }
func plain(_ b: Box) async -> Int { b.n * 2 }
func adopt(_ store: Store, _ b: sending Box) async { await store.keep("adopted", b) }

// the last use of `b` sends it
func handOff(_ store: Store) async {
    let b = Box()
    b.add(1)
    print("peek:", store.peek(b))
    await store.keep("handOff", b)
}

// a new value replaces the one that was sent
func replaced(_ store: Store) async {
    var b = Box()
    b.add(2)
    await store.keep("replaced", b)
    b = Box()
    b.add(5)
    print("replaced:", b.n)
}

// reading the `async let` waits for its child: the value is the caller's again
func asyncLet() async {
    let b = Box()
    b.add(3)
    async let doubled = plain(b)
    let d = await doubled
    b.add(d)
    print("async let:", b.n)
}

// a `sending` parameter may go to a task
func detach(_ b: sending Box) async -> Int {
    let t = Task { b.add(10); return b.n }
    return await t.value
}

func mainActor() async {
    let b = Box()
    b.add(4)
    await onMain(b)
    print("main:", await Screen.total)
}

let store = Store()
await handOff(store)
await replaced(store)
await asyncLet()
print("detached:", await detach(Box()))
await adopt(store, Box())
await mainActor()
let scale = 3
let scaled = { @Sendable (x: Int) in x * scale }
let top = Task {
    let b = Box()
    b.add(scaled(2))
    await store.keep("top", b)
}
await top.value
for line in await store.report() { print(line) }
