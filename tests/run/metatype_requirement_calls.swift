// Static and initializer requirements called on a metatype value: `t.make()`, `t.init(v:)`,
// `t.label` with `t: T.Type`, and on a stored `S.Type`.
protocol Factory { static func make() -> Self; init(v: Int); static var label: String { get }; var v: Int { get } }
struct S: Factory { var v = 1; init(v: Int) { self.v = v }; static func make() -> S { S(v: 5) }; static var label: String { "S" } }
final class C: Factory { let v: Int; init(v: Int) { self.v = v }; static func make() -> C { C(v: 7) }; static var label: String { "C" } }
func fresh<T: Factory>(_ t: T.Type) -> T { t.make() }
func built<T: Factory>(_ t: T.Type, _ n: Int) -> T { t.init(v: n) }
func named<T: Factory>(_ t: T.Type) -> String { t.label }
let st = S.self
print(fresh(S.self).v, fresh(C.self).v, built(S.self, 3).v, built(C.self, 4).v, named(S.self), named(C.self), st.make().v, st.init(v: 9).v)
