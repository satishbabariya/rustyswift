// The checks of `stdlib/Assert.swift` take `@autoclosure` arguments, as in Swift: a message is
// built only when its check fails. In a debug build (the default) `assert` is checked.
// trap: Assertion failed: n is 3
func trace(_ label: String) -> String {
    print("evaluated \(label)")
    return label
}
var n = 3
precondition(n == 3, "precondition message \(trace("p"))")
precondition(n > 0)
assert(n == 3, "assert message \(trace("a"))")
assert(n > 0)
print("checks passed")
let reason = "n is \(n)"
assert(n != 3, reason)
print("not reached")
