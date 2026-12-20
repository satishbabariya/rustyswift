// error: type 'Counter' does not conform to the 'Sendable' protocol
// error: required because `c` is used within this closure
// error: type '(Int) -> Int' does not conform to the 'Sendable' protocol
// not-error: Rc<
// not-error: SwiftSendable
// A `@Sendable` closure is `Fn + SwiftSendable` (an `Arc` when stored), so what it captures
// must be Sendable; a function type that is not `@Sendable` is not. (Swift: "capture of 'c'
// with non-Sendable type 'Counter' in a '@Sendable' closure".)
final class Counter { var n = 0 }
struct Rule { let f: (Int) -> Int }
func send<T: Sendable>(_ v: T) -> T { v }
func make(_ c: Counter) -> @Sendable () -> Int {
    return { c.n }
}
func check() {
    let r = send(Rule(f: { $0 }))
    print(r.f(1))
}
