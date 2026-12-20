// error: rustyswift does not support 'async' '@Sendable' function types in 'Sendable' classes yet
// A `Sendable` class is an `Arc` (docs/design/proposals/multithreaded-concurrency.md): an async
// `@Sendable` property (an `Rc` until the threaded runtime) is not supported yet. (`weak` and
// `unowned` references to it, `AnyObject`, class-constrained protocols and `Error` are:
// conformance programs 273 and 275.)
final class Job: Sendable {
    let work: @Sendable () async -> Int
    init(work: @escaping @Sendable () async -> Int) { self.work = work }
}
