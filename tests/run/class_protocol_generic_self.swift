// generic requirements with protocol-extension defaults next to `Self` requirements, a generic
// class, casts to `any Sink`
protocol Sink: AnyObject {
    var name: String { get }
    func take<T>(_ x: T) -> String
    func same(_ o: Self) -> Bool
}
extension Sink {
    func take<T>(_ x: T) -> String { "\(name) default \([x].count)" }
    func both<T>(_ a: T, _ b: T) -> String { take(a) + " / " + take(b) }
}
final class A: Sink {
    let name = "a"
    func same(_ o: A) -> Bool { o === self }
}
class B: Sink {
    var name: String { "b" }
    func take<T>(_ x: T) -> String { "B took \(x)" }
    func same(_ o: B) -> Bool { o === self }
}
final class Gen<E>: Sink {
    let v: E
    init(_ v: E) { self.v = v }
    var name: String { "gen \(v)" }
    func same(_ o: Gen<E>) -> Bool { o === self }
}
let a = A()
let sinks: [any Sink] = [a, B(), Gen(3)]
for s in sinks { print(s.name, s.take(1), s.take("q"), s.both(true, false)) }
print(sinks[0] === a, sinks[1] === a)
let anyv: Any = B()
if let s = anyv as? any Sink { print("cast", s.take([1])) }
print(anyv is any Sink, a is any Sink)
func g<S: Sink>(_ s: S) -> String { s.take(2.5) + (s.same(s) ? " same" : "") }
print(g(a), g(B()), g(Gen("x")))
