class N { let v: Int; var kids: [N] = []; init(_ v: Int) { self.v = v }
    func f1(_ x: Int) -> N? { v == x ? self : nil }
    func f2(_ x: Int) -> N? { v == x ? self : kids.first }
    func f3(_ x: Int) -> N? { v == x ? self : kids.lazy.compactMap { $0.f3(x) }.first }
    func f4(_ x: Int) -> N? { kids.isEmpty ? kids.first : self }
}
struct S { let v = 2 }
func g2(_ b: Bool, _ o: S, _ ks: [S]) -> S? { b ? o : ks.first }
let n = N(1); n.kids = [N(2)]
print(n.f1(1)!.v, n.f2(3)!.v, n.f3(2)!.v, n.f4(0)!.v, n.f3(9) == nil)
let x = n.v > 5 ? n : n.kids.first
let y: N? = true ? n : [N]().first
print(x!.v, y!.v, g2(false, S(), [])  == nil)
