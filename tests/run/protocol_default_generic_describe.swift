// a protocol's generic default (and extension method) interpolates a value of an unconstrained
// type parameter: it prints through `ts_describe_any`, as a generic witness's does
protocol Sink: AnyObject {
    var name: String { get }
    func take<T>(_ x: T) -> String
}
extension Sink {
    func take<T>(_ x: T) -> String { "\(name) default \(x)" }
    func log<T>(_ xs: [T], _ y: T?) -> String { "\(xs) \(String(describing: y)) \(xs.count)" }
}
final class A: Sink { let name = "a" }
struct P: CustomStringConvertible { var description: String { "P!" } }
print(A().take(1), A().take("s"), A().take(P()), A().take([1, 2]))
print(A().log([P()], P()), A().log([1.5], nil))
let s: any Sink = A()
print(s.take(3))
protocol Plain { func show<T>(_ x: T) -> String }
extension Plain { func show<T>(_ x: T) -> String { "<\(x)>" } }
struct Q: Plain {}
print(Q().show(Optional(3)), Q().show(P()))
