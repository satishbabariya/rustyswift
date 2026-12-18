// `assertionFailure` stops a debug build with Swift's message.
// trap: Fatal error: unexpected state 2
enum State { case idle, running, done }
func code(_ s: State) -> Int {
    switch s {
    case .idle: return 0
    case .running: return 1
    case .done:
        assertionFailure("unexpected state \(2)")
        return -1
    }
}
print(code(.running))
print(code(.done))
