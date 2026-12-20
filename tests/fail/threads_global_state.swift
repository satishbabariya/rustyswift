// flags: --threads 2
// error: static property 'level' is not concurrency-safe because it is nonisolated global shared mutable state
// error: static property 'hits' is not concurrency-safe because it is nonisolated global shared mutable state
// not-error: 'name'
// not-error: 'screen'
// not-error: 'depth'
// In threaded mode, Swift 6's rule for mutable global state: a `static var` must be isolated
// to a global actor (or be a task-local). A `let` is fine.
@globalActor actor Ledger { static let shared = Ledger() }
enum Config {
    static var level = 1
    static let name = "x"
    @MainActor static var screen = 0
    @TaskLocal static var depth = 0
}
struct Stats { static var hits = 0 }
extension Stats { @Ledger static var misses = 0 }
print(Config.name)
