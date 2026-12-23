protocol Named: AnyObject { var name: String { get } }
extension Named {
    func adopt(_ x: AnyObject) -> Self? { x as? Self }
    func kin(_ x: any Named) -> Bool { x is Self }
    func any(_ x: Any) -> Bool { x is Self }
}
class A: Named { var name: String { "a" } }
class B: A { override var name: String { "b" } }
final class C: Named { let name = "c" }
let a = A(), b = B(), c = C()
let ab: A = b
print(a.adopt(b)?.name ?? "-", b.adopt(a)?.name ?? "-", c.adopt(a)?.name ?? "-", c.adopt(c)?.name ?? "-")
print(a.kin(b), b.kin(a), ab.kin(a), c.kin(c), c.kin(a))
print(a.any(b), b.any(a), c.any(c), a.any(3))
func gen<T>(_ x: AnyObject, _ t: T.Type) -> T? { x as? T }
let g1: A? = gen(b, A.self), g2: B? = gen(a, B.self), g3: C? = gen(c, C.self)
print(g1?.name ?? "-", g2?.name ?? "-", g3?.name ?? "-")
