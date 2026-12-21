// a settable 'Self' property of a class-constrained protocol: final classes' stored properties,
// set through 'T: Node' and on the class
protocol Node: AnyObject {
    var name: String { get }
    var link: Self? { get set }
}
final class A: Node {
    let name: String
    var link: A?
    init(_ n: String) { name = n }
}
final class B: Node {
    let name: String
    var link: B?
    init(_ n: String) { name = n }
}
func hook<N: Node>(_ a: N, _ b: N) { a.link = b; print(a.link?.name ?? "-") }
hook(A("a1"), A("a2"))
hook(B("b1"), B("c1"))
let xs: [any Node] = [A("x"), B("y")]
for x in xs { print(x.name, x.link?.name ?? "-") }
let a = A("p"); a.link = A("q"); print(a.link!.name)
var n: any Node = a
print(n.link?.name ?? "-")
