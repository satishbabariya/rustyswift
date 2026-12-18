// trap: Fatal error: no item at 7
// `_trap(message)`, the trap the standard library's RustySwift part uses
// (docs/design/proposals/stdlib-in-rustyswift.md §5.7): a `Never` function, reported at the caller
// of the `@track_caller` function that calls it.

@track_caller
func require(_ ok: Bool, _ why: String) {
    if !ok { _trap("Requirement failed: \(why)") }
}

@track_caller
func fail(_ why: String) -> Never {
    _trap("Fatal error: \(why)")
}

func item(_ xs: [String], _ i: Int) -> String {
    guard i < xs.count else { fail("no item at \(i)") }
    return xs[i]
}

let xs = ["a", "b"]
require(xs.count == 2, "two items")
print(item(xs, 1))
let n = xs.isEmpty ? 0 : xs.count
print(n)
print(item(xs, 7))
