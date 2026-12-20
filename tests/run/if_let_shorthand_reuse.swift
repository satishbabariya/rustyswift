// `if let p` (shorthand) on an optional class reference that is used again afterwards.
final class LN { var next: LN?; weak var prev: LN?; let k: Int; init(_ k: Int) { self.k = k } }
func f(_ node: LN, _ q: LN) {
    let p = node.prev
    if let p { p.next = q }
    q.prev = p
    let r = node.next
    if let r = r { r.prev = q }
    q.next = r
}
let a = LN(1), b = LN(2), q = LN(3)
a.next = b; b.prev = a
f(b, q)
print(q.prev!.k, a.next!.k)
