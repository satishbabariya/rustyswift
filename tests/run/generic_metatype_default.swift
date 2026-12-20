// A generic `as type: T.Type = T.self` default, and annotated `guard let`/`if let` bindings
// that choose a generic callee's result type
protocol D { init?(s: String) }
extension Int: D { init?(s: String) { guard let v = Int(s) else { return nil }; self = v } }
extension String: D { init?(s: String) { self = s } }
struct R {
    let m: [String: String]
    func get<T: D>(_ k: String, as type: T.Type = T.self) -> T? { m[k].flatMap { T(s: $0) } }
}
func read(_ r: R) -> String? {
    guard let n: Int = r.get("n"), let s: String = r.get("s") else { return nil }
    return s + String(n * 2)
}
let r = R(m: ["n": "21", "s": "x"])
print(read(r) ?? "none", read(R(m: [:])) ?? "none")
if let n: Int = r.get("n") { print(n + 1) }
let b = r.get("n", as: Int.self)
print(b ?? 0)
