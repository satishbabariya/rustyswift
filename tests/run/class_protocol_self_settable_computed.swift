// a settable 'Self' property with a computed witness, set in a protocol extension, through
// 'T: Node' and on a 'let' of the class
protocol Node: AnyObject {
    var name: String { get }
    var link: Self? { get set }
}
extension Node {
    func chain() -> String { name + "->" + (link?.name ?? "nil") }
    func relink(_ o: Self) { link = o }
}
final class A: Node {
    let name: String
    private var store: A?
    var link: A? { get { store } set { print("set", newValue?.name ?? "nil"); store = newValue } }
    init(_ n: String) { name = n }
}
let a = A("a"), b = A("b")
a.relink(b)
print(a.chain(), b.chain())
func swap2<N: Node>(_ x: N, _ y: N) { let t = x.link; x.link = y.link; y.link = t }
swap2(a, b)
print(a.chain(), b.chain())
a.link = nil
print(a.chain())
