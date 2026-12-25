protocol Parse { init?(text: String) }
struct C: Parse { let v: Int; init?(text: String) { guard let v = Int(text) else { return nil }; self.v = v } }
func all<T: Parse>(_ xs: [String], _ t: T.Type) -> [T] { xs.compactMap { T(text: $0) } }
print(all(["1", "x"], C.self).map(\.v))
protocol P2 { init?(_ s: String) }
struct D: P2 { let s: String; init?(_ s: String) { if s.isEmpty { return nil }; self.s = s } }
func all2<T: P2>(_ xs: [String]) -> [T] { xs.compactMap { T($0) } }
let ds: [D] = all2(["a", ""]); print(ds.map(\.s))
