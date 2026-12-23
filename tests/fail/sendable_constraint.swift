// error: type 'Counter' does not conform to the 'Sendable' protocol
// error: required because it appears within the type `Holder`
// not-error: SwiftSendable
// `T: Sendable` accepts value types of Sendable values, Sendable classes and actors; not a
// class that is not Sendable, nor a struct holding one. The message is Swift's, about the
// class (Swift names the struct for the second call).
final class Counter { var n = 0 }
struct Holder { let c: Counter }
func share<T: Sendable>(_ value: T) -> T { value }
let c = share(Counter())
let h = share(Holder(c: Counter()))
