// Throwing, failable and async initializer requirements, met by structs, final classes and a
// class hierarchy (`required init`), and called on a generic `T`.
struct E: Error {}
protocol Risky {
    init(v: Int) throws
    init?(text: String) throws
    init(slow: Int) async
    var v: Int { get }
}
struct S: Risky {
    let v: Int
    init(v: Int) throws { if v < 0 { throw E() }; self.v = v }
    init?(text: String) throws { if text == "bad" { throw E() }; guard let n = Int(text) else { return nil }; v = n }
    init(slow: Int) async { v = slow * 10 }
}
final class F: Risky {
    let v: Int
    init(v: Int) throws { if v < 0 { throw E() }; self.v = v }
    init?(text: String) throws { if text == "bad" { throw E() }; guard let n = Int(text) else { return nil }; v = n }
    init(slow: Int) async { v = slow * 10 }
}
func mk<T: Risky>(_ t: T.Type, _ n: Int) -> T? { try? T(v: n) }
func tx<T: Risky>(_ t: T.Type, _ s: String) -> String {
    var r = "threw"
    do { if let x = try T(text: s) { r = "ok \(x.v)" } else { r = "nil" } } catch {}
    return r
}
func sl<T: Risky>(_ t: T.Type, _ n: Int) async -> Int { await T(slow: n).v }
print(mk(S.self, 4)!.v, mk(S.self, -1) == nil, mk(F.self, 5)!.v)
print(tx(S.self, "1"), tx(S.self, "x"), tx(S.self, "bad"), tx(F.self, "2"), tx(F.self, "bad"))
print(await sl(S.self, 2), await sl(F.self, 3))
