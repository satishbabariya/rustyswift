// 'async' (and 'async throws') requirements of a class-constrained protocol that take or return
// 'Self', with a protocol extension's default, in a hierarchy and on 'any Maker'
struct Oops: Error {}
protocol Maker: AnyObject {
    var name: String { get }
    func make() async -> Self
    func check(_ o: Self) async throws -> Bool
    func again() async -> Self?
}
extension Maker {
    func again() async -> Self? { await make() }
}
final class A: Maker {
    let name: String
    init(_ n: String) { name = n }
    func make() async -> A { A(name + "!") }
    func check(_ o: A) async throws -> Bool { if o.name.isEmpty { throw Oops() }; return o.name == name }
}
class B: Maker {
    var name: String { "b" }
    func make() async -> Self { self }
    func check(_ o: B) async throws -> Bool { o === self }
}
final class C: B {
    override var name: String { "c" }
    override func check(_ o: B) async throws -> Bool { false }
}
func run<M: Maker>(_ m: M) async {
    let n = await m.make()
    print(n.name, (try? await m.check(n)) ?? false, await m.again()?.name ?? "-")
}
await run(A("a"))
await run(B())
await run(C())
do { _ = try await A("x").check(A("")) } catch { print("caught") }
let xs: [any Maker] = [A("x"), B(), C()]
for x in xs { print(await x.make().name, await x.again()?.name ?? "-") }
let b: B = C()
print(await b.make().name, try await b.check(B()))
