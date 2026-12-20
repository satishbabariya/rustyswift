// error: a value of 'Sendable' class 'Token' cannot be converted to 'AnyObject' yet
// error: 'Sendable' class 'Handle' cannot conform to class-constrained protocol 'Closable' yet
// error: 'Sendable' class 'Failure' cannot conform to 'Error' yet
// error: rustyswift does not support 'async' '@Sendable' function types in 'Sendable' classes yet
// A `Sendable` class is an `Arc` (docs/design/proposals/multithreaded-concurrency.md): `AnyObject`
// (an `Rc<dyn ClassObject>`), class-constrained protocols that do not refine `Sendable`, `Error`
// and async `@Sendable` properties (an `Rc` until the threaded runtime) are not supported yet.
// (`weak` and `unowned` references to it are supported: conformance program 273.)
final class Token: Sendable {
    let id: Int
    init(id: Int) { self.id = id }
}
protocol Closable: AnyObject { func close() }
final class Handle: Closable, Sendable { func close() {} }
final class Failure: Error, Sendable {}
let object: AnyObject = Token(id: 1)
final class Job: Sendable {
    let work: @Sendable () async -> Int
    init(work: @escaping @Sendable () async -> Int) { self.work = work }
}
