// error: call to main actor-isolated global function 'log' in a synchronous nonisolated context
// error: call to main actor-isolated global function 'label(b:)' in a synchronous nonisolated context
// error: call to main actor-isolated instance method 'add' in a synchronous nonisolated context
// not-error: 'label(a:)'
// Overloads may differ in isolation: a call is checked against the one it calls, chosen by its
// labels and then by its argument types.
func log(_ s: String) -> String { s }
@MainActor func log(_ x: Int) -> Int { x }
func label(a: Int) -> Int { a }
@MainActor func label(b: Int) -> Int { b }
struct Ledger {
    func add(_ s: String) {}
    @MainActor func add(_ n: Int) {}
}
func sync(_ l: Ledger) {
    _ = log("ok")
    _ = log(1)
    _ = label(a: 1)
    _ = label(b: 2)
    l.add("ok")
    l.add(3)
}
