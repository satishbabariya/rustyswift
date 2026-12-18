// In an optimized build (`-O`), `assert` and `assertionFailure` are removed, as in Swift: neither
// their conditions nor their messages are evaluated. `precondition` is still checked.
// flags: -O
// trap: Fatal error: done
func trace(_ label: String) -> Bool {
    print("evaluated \(label)")
    return false
}
assert(trace("assert condition"), "assert message")
assertionFailure("assertionFailure \(trace("assertionFailure message"))")
precondition(!trace("precondition condition"), "never shown")
print("asserts are off")
preconditionFailure("done")
