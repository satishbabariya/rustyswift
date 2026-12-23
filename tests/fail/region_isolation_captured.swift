// flags: -swift-version 6
// error: passing closure as a 'sending' parameter risks causing data races between code in the current isolation context and concurrent execution of the closure
// error: closure captures 'c' which is accessible to code in the current isolation context
// error: closure captures 'self' which is accessible to code in the current isolation context
// error: closure captures 'shared' which is accessible to code in the current isolation context
// error: passing closure as a 'sending' parameter risks causing data races between main actor-isolated code and concurrent execution of the closure
// error: closure captures main actor-isolated 'p'
// error: passing closure as a 'sending' parameter risks causing data races between global actor 'Ledger'-isolated code and concurrent execution of the closure
// error: closure captures global actor 'Ledger'-isolated 'p'
// error: passing closure as a 'sending' parameter risks causing data races between 'self'-isolated code and concurrent execution of the closure
// error: closure captures 'self'-isolated 'p'
// error: region_isolation_captured.swift:32:5
// error: region_isolation_captured.swift:36:10
// error: region_isolation_captured.swift:42:15
// error: region_isolation_captured.swift:49:9
// error: region_isolation_captured.swift:52:9
// error: region_isolation_captured.swift:57:10
// error: region_isolation_captured.swift:61:10
// error: region_isolation_captured.swift:66:14
// error: aborting due to 8 previous errors
// not-error: sending value of non-Sendable type
// A task's closure that captures what the code starting it can still reach (a parameter, a
// value its own closure captured, a non-Sendable `self`) is an error at once in Swift 6,
// whether or not it is used afterwards (swiftc 6.4.4 reports these from its SIL pass).
final class Counter {
    var n = 0
    func bump() { n += 1 }
}
@globalActor actor Ledger { static let shared = Ledger() }

func parameter(_ c: Counter) {
    Task { c.bump() }
}

func detachedParameter(_ c: Counter) {
    Task.detached { c.bump() }
}

func captured() async {
    let shared = Counter()
    await withTaskGroup(of: Void.self) { group in
        group.addTask { shared.n += 1 }
    }
}

final class Model {
    var count = 0
    func refresh() {
        Task { self.count += 1 }
    }
    func reload() {
        Task { count += 1 }
    }
}

@MainActor func onMain(_ p: Counter) {
    Task.detached { p.bump() }
}

@Ledger func onLedger(_ p: Counter) {
    Task.detached { p.bump() }
}

actor Bank {
    func audit(_ p: Counter) {
        Task.detached { p.bump() }
    }
}
