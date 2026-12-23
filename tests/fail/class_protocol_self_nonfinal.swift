// error: protocol 'P' requirement 'v' cannot be satisfied by a non-final class ('C') because it uses 'Self' in a non-parameter, non-result type position
// error: protocol 'P' requirement 'h()' cannot be satisfied by a non-final class ('C') because it uses 'Self' in a non-parameter, non-result type position
// not-error: E0308
// not-error: requirement 'f
// not-error: requirement 'g
// not-error: requirement 'w
protocol P: AnyObject {
    func f(_ x: [Self])
    func g(_ x: Self?)
    var v: [Self] { get }
    var w: Self? { get }
    func h() -> [Self]
}
class C: P {
    func f(_ x: [C]) {}
    func g(_ x: C?) {}
    var v: [C] { [] }
    var w: Self? { nil }
    func h() -> [C] { [] }
}
