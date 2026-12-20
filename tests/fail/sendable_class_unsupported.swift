// error: 'weak' references to 'Sendable' class 'Token' are not supported yet
// error: 'unowned' references to 'Sendable' class 'Token' are not supported yet
// error: a value of 'Sendable' class 'Token' cannot be converted to 'AnyObject' yet
// error: 'Sendable' class 'Handle' cannot conform to class-constrained protocol 'Closable' yet
// error: 'Sendable' class 'Failure' cannot conform to 'Error' yet
// error: rustyswift does not support 'async' '@Sendable' function types in 'Sendable' classes yet
// A `Sendable` class is an `Arc` (docs/design/proposals/multithreaded-concurrency.md): weak and
// unowned references to it, `AnyObject`, class-constrained protocols and async `@Sendable`
// properties (an `Rc` until the threaded runtime) are not supported yet.
final class Token: Sendable {
    let id: Int
    init(id: Int) { self.id = id }
    func later() -> () -> Int { { [weak self] in self?.id ?? 0 } }
}
final class Owner {
    weak var token: Token?
    unowned let other: Token
    init(other: Token) { self.other = other }
}
protocol Closable: AnyObject { func close() }
final class Handle: Closable, Sendable { func close() {} }
final class Failure: Error, Sendable {}
let object: AnyObject = Token(id: 1)
final class Job: Sendable {
    let work: @Sendable () async -> Int
    init(work: @escaping @Sendable () async -> Int) { self.work = work }
}
