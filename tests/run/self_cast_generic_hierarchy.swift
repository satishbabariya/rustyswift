class Box<T> {
    let v: T
    init(_ v: T) { self.v = v }
    func same(_ o: Box<T>) -> Bool { o is Self }
    func each(_ xs: [Box<T>]) -> Int { xs.filter { $0 is Self }.count }
}
class Big<T>: Box<T> {}
let a = Box(1), g = Big(2)
print(g.same(a), g.same(g), a.same(g), g.each([a, g, Big(3)]))

protocol Shape { var n: Int { get } }
extension Shape {
    func pick(_ x: Any) -> Self? { x as? Self }
    func isMe(_ x: any Shape) -> Bool { x is Self }
}
struct Sq: Shape { let n: Int }
enum Kind: Shape { case one; var n: Int { 1 } }
class Node: Shape { var n: Int { 7 } }
class Leaf: Node { override var n: Int { 8 } }
let sq = Sq(n: 2)
print(sq.pick(Sq(n: 3))?.n ?? -1, sq.pick(Kind.one)?.n ?? -1, Kind.one.pick(Kind.one)?.n ?? -1, sq.isMe(Kind.one), Kind.one.isMe(Kind.one))
let nd = Node(), lf = Leaf()
print(lf.pick(nd)?.n ?? -1, nd.pick(lf)?.n ?? -1, lf.isMe(nd), nd.isMe(lf))
struct W { let x: Int; func same(_ a: Any) -> Bool { a is Self }; static func make(_ a: Any) -> Self? { a as? Self } }
print(W(x: 1).same(W(x: 2)), W(x: 1).same(3), W.make(W(x: 4))?.x ?? 0)
