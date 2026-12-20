// The same requirements met by a class hierarchy: a subclass inherits the `required` inits.
struct E: Error {}
protocol Risky {
    init(v: Int) throws
    init?(text: String) throws
    var v: Int { get }
}
protocol Slow { init(slow: Int) async; var v: Int { get } }
class K: Risky {
    let v: Int
    required init(v: Int) throws { if v < 0 { throw E() }; self.v = v }
    required init?(text: String) throws { if text == "bad" { throw E() }; guard let n = Int(text) else { return nil }; v = n }
    func name() -> String { "K\(v)" }
}
class L: K { override func name() -> String { "L\(v)" } }
final class P: Slow {
    let v: Int
    init(slow: Int) async { v = slow + 1 }
}
func mk<T: Risky>(_ t: T.Type, _ n: Int) -> T? { try? T(v: n) }
func tx<T: Risky>(_ t: T.Type, _ s: String) -> String {
    var r = "threw"
    do { if let x = try T(text: s) { r = "ok \(x.v)" } else { r = "nil" } } catch {}
    return r
}
func sl<T: Slow>(_ t: T.Type, _ n: Int) async -> Int { await T(slow: n).v }
print(mk(K.self, 4)!.name(), mk(L.self, 4)!.name(), mk(L.self, -1) == nil)
print(tx(K.self, "1"), tx(L.self, "x"), tx(L.self, "bad"), tx(L.self, "7"))
print(await sl(P.self, 2))
