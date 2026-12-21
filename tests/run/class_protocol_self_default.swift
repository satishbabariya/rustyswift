protocol Named: AnyObject {
    var name: String { get }
    func me() -> Self
    func same(_ o: Self) -> Bool
    var twin: Self? { get }
}
extension Named {
    func me() -> Self { self }
    func same(_ o: Self) -> Bool { o === self }
    var twin: Self? { self }
}
final class L: Named { let name = "l" }
class B: Named { var name: String { "b" } }
class S: B { override var name: String { "s" } }
class O: Named {
    let name = "o"
    func me() -> Self { print("own"); return self }
}
func g<T: Named>(_ t: T) -> String { "\(t.me().name) \(t.same(t)) \(t.twin?.name ?? "-")" }
print(g(L()), g(B()), g(S()), g(O()))
let s = S()
let s2: S = s.me()
print(s2.name, s.same(s), B().same(s))
let xs: [any Named] = [L(), S(), O()]
for x in xs { print(x.me().name, x.twin?.name ?? "-") }
