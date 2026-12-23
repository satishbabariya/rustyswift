// A protocol used as `any P` whose extension gives a default for a `Self` requirement
// (`func merged(with: Self) -> Self { self }`); `$0 as? P` with a generic `P` recovers values of
// one conformer; `type(of: p)` of an element of a borrowed `[any P]` is its dynamic type; and
// `for t: any P.Type in [A.self, B.self]` types the literal by the annotation.
protocol Plugin {
    static var id: String { get }
    static func make() -> Self
    var weight: Int { get }
    func merged(with other: Self) -> Self
}

extension Plugin {
    func merged(with other: Self) -> Self { self }
}

struct Light: Plugin {
    static let id = "light"
    static func make() -> Light { Light() }
    var weight: Int { 1 }
}

struct Heavy: Plugin {
    static let id = "heavy"
    var weight = 10
    static func make() -> Heavy { Heavy() }
    func merged(with other: Heavy) -> Heavy { Heavy(weight: weight + other.weight) }
}

struct Registry {
    private(set) var active: [any Plugin] = []
    mutating func add(_ t: any Plugin.Type) { active.append(t.make()) }
    func ids() -> [String] {
        var out: [String] = []
        for p in active { out.append("\(type(of: p).id)/\(p.weight)") }
        return out
    }
    func all<P: Plugin>(_ t: P.Type) -> [P] { active.compactMap { $0 as? P } }
}

var r = Registry()
for t: any Plugin.Type in [Light.self, Heavy.self, Light.self] {
    r.add(t)
}
print(r.ids())
print(r.all(Light.self).count, r.all(Heavy.self).map { $0.weight })
print(Light().merged(with: Light()).weight, Heavy().merged(with: Heavy(weight: 5)).weight)
func combine<P: Plugin>(_ a: P, _ b: P) -> P { a.merged(with: b) }
print(combine(Heavy(weight: 2), Heavy(weight: 3)).weight)
