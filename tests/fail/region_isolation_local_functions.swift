// flags: -swift-version 6
// error: sending value of non-Sendable type '() async -> ()' risks causing data races
// error: Passing value of non-Sendable type '() async -> ()' as a 'sending' argument to initializer 'init(name:priority:operation:)' risks causing races in between local and caller code
// error: access can happen concurrently
// error: passing closure as a 'sending' parameter risks causing data races between code in the current isolation context and concurrent execution of the closure
// error: closure captures 'p' which is accessible to code in the current isolation context
// error: sending 'b' risks causing data races
// error: 'b' is captured by a nonisolated closure. nonisolated uses in closure may race against later nonisolated uses
// error: region_isolation_local_functions.swift:32:5
// error: region_isolation_local_functions.swift:47:5
// error: region_isolation_local_functions.swift:53:5
// error: region_isolation_local_functions.swift:59:5
// error: region_isolation_local_functions.swift:66:5
// error: region_isolation_local_functions.swift:73:5
// error: region_isolation_local_functions.swift:80:5
// error: region_isolation_local_functions.swift:85:5
// error: region_isolation_local_functions.swift:89:26
// error: region_isolation_local_functions.swift:96:5
// error: aborting due to 10 previous errors
// A nested function uses what it captures wherever it is called or used as a value: a call
// merges its captures with its arguments and result, a task's closure that calls it captures
// them (reported where the nested function uses them), and a later call is a use. A local
// closure value sent to a task is used by a later call (swiftc 6.4.4 reports these from its
// SIL pass).
final class Box { var n = 0; var next: Box? = nil }

func linked() async {
    let b = Box()
    let c = Box()
    func link() { c.next = b }
    link()
    Task { b.n += 1 }
    print(c.n)
}
func notCalled() async {
    let b = Box()
    let c = Box()
    func link() { c.next = b }
    Task { b.n += 1 }
    print(c.n)
}
func arguments() async {
    let b = Box()
    let c = Box()
    func link(_ x: Box, _ y: Box) { x.next = y }
    link(c, b)
    Task { b.n += 1 }
    print(c.n)
}
func calledAfter() async {
    let b = Box()
    func use() { print(b.n) }
    Task { b.n += 1 }
    use()
}
func calledInTask() async {
    let b = Box()
    func use() { print(b.n) }
    Task { use() }
    print(b.n)
}
func throughAnother() async {
    let b = Box()
    func use() { print(b.n) }
    func use2() { use() }
    Task { use2() }
    print(b.n)
}
func asValue() async {
    let b = Box()
    func use() { print(b.n) }
    let g = use
    Task { b.n += 1 }
    g()
}
func result() async {
    let b = Box()
    func make() -> Box { b }
    let c = make()
    Task { b.n += 1 }
    print(c.n)
}
func parameter(_ p: Box) async {
    func use() { print(p.n) }
    Task { use() }
}
func mainActorClosure() async {
    let b = Box()
    func use() { print(b.n) }
    Task { @MainActor in use() }
    print(b.n)
}
func closureValue() async {
    let x = 5
    let work = { print(x) }
    Task { work() }
    work()
}
