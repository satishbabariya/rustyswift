// `any P` for a protocol with initializer and static requirements: values of `any Shape` work as
// for any protocol, and `any Shape.Type` calls the requirements (`t.init(size:)`, `t.kind`).
struct Bad: Error {}
protocol Shape {
    init(size: Int)
    init?(text: String)
    init(checked: Int) throws
    static func unit() -> Self
    static func named(_ n: String) -> String
    static var kind: String { get }
    var area: Int { get }
}
extension Shape { static func describe() -> String { "a \(kind)" } }
struct Sq: Shape {
    let s: Int
    init(size: Int) { s = size }
    init?(text: String) { guard let n = Int(text) else { return nil }; s = n }
    init(checked: Int) throws { if checked < 0 { throw Bad() }; s = checked }
    static func unit() -> Sq { Sq(size: 1) }
    static func named(_ n: String) -> String { "sq \(n)" }
    static var kind: String { "square" }
    var area: Int { s * s }
}
final class Ring: Shape {
    let r: Int
    init(size: Int) { r = size }
    init?(text: String) { guard let n = Int(text) else { return nil }; r = n }
    init(checked: Int) throws { if checked < 0 { throw Bad() }; r = checked }
    static func unit() -> Ring { Ring(size: 1) }
    static func named(_ n: String) -> String { "ring \(n)" }
    static var kind: String { "ring" }
    var area: Int { 3 * r * r }
}
func build(_ t: any Shape.Type, _ n: Int) -> any Shape { t.init(size: n) }
func parse(_ t: any Shape.Type, _ s: String) -> Int { t.init(text: s)?.area ?? -1 }
func checked(_ t: any Shape.Type, _ n: Int) -> String {
    do { return "ok \(try t.init(checked: n).area)" } catch { return "threw" }
}
let types: [any Shape.Type] = [Sq.self, Ring.self]
for t in types {
    print(t, t.kind, t.describe(), t.named("x"), build(t, 2).area, t.unit().area, parse(t, "3"), parse(t, "z"), checked(t, 1), checked(t, -1))
}
let one: any Shape = Ring(size: 2)
let tt = type(of: one)
print(tt, tt.kind, tt.init(size: 4).area)
var m: any Shape.Type = Sq.self
print(m.kind)
m = Ring.self
print(m.kind)

let shapes: [any Shape] = [Sq(size: 3), Ring(size: 1)]
print(shapes.map { $0.area })
func total(_ xs: [any Shape]) -> Int { xs.reduce(0) { $0 + $1.area } }
print(total(shapes), Sq.describe())
var copy = shapes
copy.append(Sq.unit())
print(copy.count, shapes.count)
func make<T: Shape>(_ t: T.Type) -> any Shape { T(size: 2) }
func erase<T: Shape>(_ t: T.Type) -> any Shape.Type { t }
func eraseSelf<T: Shape>(_ t: T.Type) -> any Shape.Type { T.self }
print(make(Sq.self).area, erase(Ring.self).kind, eraseSelf(Sq.self).init(size: 3).area)
