// error: a requirement of class-constrained protocol 'Linked' that takes or returns 'Self' is not supported in rustyswift yet
// not-error: E0308
// not-error: E0053
// not-error: E0277
protocol Linked: AnyObject {
    func same(_ other: Self) -> Bool
    var next: Self? { get }
}
final class L: Linked {
    var next: L? = nil
    func same(_ other: L) -> Bool { other === self }
}
let l = L()
print(l.same(l), l.next == nil)
