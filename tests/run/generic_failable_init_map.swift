// A generic failable, throwing initializer inside a larger `try` expression: `try T(text: s).map
// { $0.v }`, also on a metatype value.
struct E: Error {}
protocol R { init?(text: String) throws; var v: Int { get } }
struct S: R { let v: Int; init?(text: String) throws { if text == "b" { throw E() }; v = 1 } }
func f<T: R>(_ t: T.Type, _ s: String) -> String { do { return try T(text: s).map { "\($0.v)" } ?? "nil" } catch { return "bad" } }
func g<T: R>(_ t: T.Type, _ s: String) -> String { do { return try t.init(text: s).map { "\($0.v)" } ?? "nil" } catch { return "bad" } }
print(f(S.self, "a"), f(S.self, "b"), g(S.self, "a"))
