// error: stored property 'count' of 'Sendable'-conforming class 'Counter' is mutable
// error: stored property 'cache' of 'Sendable'-conforming class 'Lazy' is mutable
// error: stored property 'item' of 'Sendable'-conforming generic class 'Box' is mutable
// A `Sendable` class shares its storage between threads, so its stored properties must be
// `let`s (Swift 6's rule; Swift 5 warns).
final class Counter: Sendable {
    let name: String
    var count = 0
    init(name: String) { self.name = name }
}
final class Lazy: Sendable {
    lazy var cache = 1
}
final class Box<T: Sendable>: Sendable {
    var item: T
    init(item: T) { self.item = item }
}
