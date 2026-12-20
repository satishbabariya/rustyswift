// flags: -swift-version 6
// error: sending 'b' risks causing data races
// error: sending 'b' into async let risks causing data races between async let uses and local uses
// error: access can happen concurrently
// error: sending 'p' risks causing data races
// error: sending 'p' into async let risks causing data races between nonisolated code and code in the current isolation context
// error: sending 'k' risks causing data races
// error: sending main actor-isolated 'k' into async let risks causing data races between nonisolated and main actor-isolated uses
// error: 'b' used after being passed as a 'sending' parameter; Later uses could race
// error: 'p' is passed as a 'sending' parameter; Uses in callee may race with code in the current isolation context
// error: main actor-isolated 'p' is passed as a 'sending' parameter; Uses in callee may race with later main actor-isolated uses
// error: sending value of non-Sendable type '() async -> ()' risks causing data races
// error: Passing value of non-Sendable type '() async -> ()' as a 'sending' argument to initializer 'init(name:priority:operation:)' risks causing races in between local and caller code
// error: region_isolation_sending.swift:43:19
// error: region_isolation_sending.swift:50:19
// error: region_isolation_sending.swift:56:25
// error: region_isolation_sending.swift:62:25
// error: region_isolation_sending.swift:68:5
// error: region_isolation_sending.swift:74:11
// error: region_isolation_sending.swift:79:5
// error: region_isolation_sending.swift:83:5
// error: region_isolation_sending.swift:87:5
// error: aborting due to 9 previous errors
// not-error: risks causing data races between code in the current isolation context and concurrent
// `async let x = e` runs `e` in a child task: the non-Sendable values it uses are sent there
// until `x` is read (awaited). An argument for a `sending` parameter (SE-0430) is sent to the
// callee for good. A value the calling code's isolation holds can be sent to neither
// (swiftc 6.4.4 reports these from its SIL pass).
final class Box {
    var n = 0
    var next: Box?
}

func count(_ b: Box) async -> Int { b.n }
func adopt(_ b: sending Box) { _ = b }
func adoptLater(_ b: sending Box) async { _ = b }
struct Shelf {
    func put(_ b: sending Box) { _ = b }
}

func readBeforeAwait() async {
    let b = Box()
    async let n = b.n
    b.n = 2
    print(await n)
}

func callBeforeAwait() async {
    let b = Box()
    async let n = count(b)
    print(b.n)
    print(await n)
}

func asyncLetParameter(_ p: Box) async {
    async let n = count(p)
    print(await n)
}

@MainActor func asyncLetMainParameter(_ p: Box) async {
    let k = p.next!
    async let n = count(k)
    print(await n)
}

func usedAfterSending() {
    let b = Box()
    adopt(b)
    print(b.n)
}

func sentTwice() async {
    let b = Box()
    await adoptLater(b)
    Shelf().put(b)
}

func sendingParameter(_ p: Box) {
    adopt(p)
}

@MainActor func sendingMainParameter(_ p: Box) {
    adopt(p)
}

func resent(_ b: sending Box) async {
    Task { b.n += 1 }
    print(b.n)
}
