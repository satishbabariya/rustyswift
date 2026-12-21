class Base {
    var up: Base?
    init(_ up: Base? = nil) { self.up = up }
    func parent() -> Self? { up as? Self }
    func isMine(_ x: Base) -> Bool { x is Self }
    func force(_ x: Base) -> Self { x as! Self }
    func anyCast(_ x: Any) -> Self? { x as? Self }
    func objCast(_ x: AnyObject) -> Bool { x is Self }
}
class Sub: Base {}
final class Leaf: Sub {}
let b = Base()
let s = Sub(b)
print(s.parent() == nil, Sub(s).parent() != nil, b.parent() == nil, Base(s).parent() != nil)
print(s.isMine(b), s.isMine(Leaf()), b.isMine(s), Leaf().isMine(s))
print(s.force(Leaf()) is Leaf, s.anyCast(b) == nil, s.anyCast(s) != nil, s.anyCast(3) == nil)
print(s.objCast(b), s.objCast(Leaf()))
