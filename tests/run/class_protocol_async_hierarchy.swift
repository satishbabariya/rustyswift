// a class-constrained protocol with an 'async' requirement that classes of a hierarchy adopt,
// as 'any Maker'
protocol Maker: AnyObject {
    var name: String { get }
    func make() async -> String
}
final class A: Maker {
    let name: String
    init(_ n: String) { name = n }
    func make() async -> String { name + "!" }
}
class B: Maker {
    var name: String { "b" }
    func make() async -> String { "bb" }
}
func run<M: Maker>(_ m: M) async { print(await m.make()) }
await run(A("a"))
await run(B())
let xs: [any Maker] = [A("x"), B()]
for x in xs { print(await x.make()) }
final class C2: B { override func make() async -> String { "c2" } }
let ys: [any Maker] = [C2(), B()]
for y in ys { print(await y.make()) }
