// flags: --threads 2
// error: stored property 'log' of '@unchecked Sendable' class 'Cache' has non-Sendable type 'Log', which cannot be shared between threads
// error: static property 'plain' is not concurrency-safe because it is nonisolated global shared mutable state
// error: a 'lazy' stored property of '@unchecked Sendable' class 'Cache' is not supported with `--threads` yet
// error: 'nonisolated' cannot be applied to mutable stored properties
// not-error: 'hits'
// not-error: 'count'
// With `--threads`, an `@unchecked Sendable` class is shared between threads, so what it stores
// must be Sendable: RustySwift cannot share a non-Sendable object (an `Rc`). swiftc trusts the
// programmer and accepts this property. `nonisolated(unsafe)` turns the global-state check off;
// plain `nonisolated` does not, and swiftc also says "'nonisolated' cannot be applied to
// mutable stored properties".
final class Log { var lines: [String] = [] }

final class Cache: @unchecked Sendable {
    var count = 0
    let log = Log()
    lazy var name = "cache"
}

enum Stats {
    nonisolated(unsafe) static var hits = 0
    nonisolated static var plain = 0
}
print(Cache().count, Stats.hits)
