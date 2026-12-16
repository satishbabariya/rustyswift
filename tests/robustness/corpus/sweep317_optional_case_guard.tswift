enum State { case idle, running(Int), done }
var current: State? = .running(2)
if case .running(let n) = current, n > 1 { print("running", n) }
guard case .running = current else { fatalError() }
while case .running(let n) = current {
    current = n > 0 ? .running(n - 1) : .done
}
print(current == nil)
if case .done? = current { print("done") }
