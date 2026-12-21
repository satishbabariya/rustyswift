struct Oops: Error {}
protocol Tree: AnyObject {
    var name: String { get }
    func kids() -> [String: Self]
    func pair(_ o: Self) -> (Self, Int)
    func nested(_ xs: [Self?]) -> [[Self]]
    func checked(_ o: Self?) throws -> Self
}
final class T: Tree {
    let name: String
    init(_ n: String) { name = n }
    func kids() -> [String: T] { ["k": T(name + "k")] }
    func pair(_ o: T) -> (T, Int) { (self, o.name.count) }
    func nested(_ xs: [T?]) -> [[T]] { [xs.compactMap { $0 }, [self]] }
    func checked(_ o: T?) throws -> T { guard o != nil else { throw Oops() }; return self }
}
protocol Ranked: AnyObject { func better(_ o: Self) throws -> Self; func pairUp(_ o: (Self, Int)) -> Int; func lookup(_ d: [String: Self]) -> Int }
class R: Ranked {
    let v: Int
    init(_ v: Int) { self.v = v }
    func better(_ o: R) throws -> Self { if o.v == v { throw Oops() }; return self }
    func pairUp(_ o: (R, Int)) -> Int { o.0.v + o.1 }
    func lookup(_ d: [String: R]) -> Int { d.values.map { $0.v }.reduce(0, +) }
}
class S: R {}
func go<X: Tree>(_ x: X) -> String {
    let p = x.pair(x)
    let n = x.nested([x, nil, x])
    let k = x.kids()["k"]!.name
    let c = (try? x.checked(nil)) == nil
    return "\(p.0.name) \(p.1) \(n.map { $0.count }) \(k) \(c) \(try! x.checked(x).name)"
}
func rank<X: Ranked>(_ a: X, _ b: X) -> String { "\((try? a.better(b)) != nil) \(a.pairUp((b, 1))) \(a.lookup(["a": a, "b": b]))" }
print(go(T("t")))
let (pt, _) = T("v").pair(T("w"))
print(pt.name, T("q").kids().count)
let xs: [any Tree] = [T("a"), T("b")]
for x in xs { print(x.kids().keys.sorted(), x.name) }
print(rank(R(1), R(2)), rank(S(3), S(3)), S(4).pairUp((R(5), 2)), S(1).lookup(["x": R(2)]))
let s = S(7)
let sb: S = try! s.better(R(8))
print(sb.v)
for x in xs { print(x.kids()["k"]!.name, x.kids().values.first!.kids().count) }
