// `self.init(…)` in an extension of a standard type delegates to its initializer, failable
// or not; `Double.self` binds a generic's metatype parameter
protocol D { init?(s: String) }
extension Int: D { init?(s: String) { self.init(s) } }
extension Double: D { init?(s: String) { self.init(s) } }
extension Int {
    init?(hex: String) { self.init(hex, radix: 16) }
    init(twice n: Int) { self.init(n * 2) }
}
func parse<T: D>(_ t: T.Type, _ s: String) -> T? { T(s: s) }
print(Int(s: "12") ?? -1, Int(s: "x") ?? -1, parse(Double.self, "2.5") ?? 0, Int(hex: "ff") ?? 0, Int(twice: 4))
