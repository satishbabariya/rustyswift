// generic requirements of class-constrained protocols that take or return 'Self'
protocol Picker: AnyObject {
    var name: String { get }
    func pick<T>(_ x: T, _ others: [Self]) -> Self
}
protocol Tagger: AnyObject {
    var name: String { get }
    func tagged<T: CustomStringConvertible>(_ t: T) -> (Self, String)
}
final class A: Picker, Tagger {
    let name: String
    init(_ n: String) { name = n }
    func pick<T>(_ x: T, _ others: [A]) -> A { others.first ?? self }
    func tagged<T: CustomStringConvertible>(_ t: T) -> (A, String) { (self, name + t.description) }
}
class B: Picker {
    var name: String { "b" }
    func pick<T>(_ x: T, _ others: [B]) -> Self { self }
}
final class C: B { override var name: String { "c" } }
func run<P: Picker>(_ p: P, _ q: P) { print(p.pick(1, [q]).name, p.pick("s", []).name) }
func tag<P: Tagger>(_ p: P) { print(p.tagged(3).1, p.tagged(4).0.name) }
run(A("a"), A("a2"))
run(B(), C())
run(C(), C())
tag(A("t"))
let b: B = C()
print(b.pick(1.5, []).name)
let ps: [any Picker] = [A("x"), C()]
for p in ps { print(p.name) }
