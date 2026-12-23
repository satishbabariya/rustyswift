// opening an `any P` whose requirements take and return `Self` (SE-0352)
protocol Shape {
    var area: Double { get }
    func scaled(by k: Double) -> Self
    func same(as other: Self) -> Bool
}
struct Sq: Shape {
    var s: Double
    var area: Double { s * s }
    func scaled(by k: Double) -> Sq { Sq(s: s * k) }
    func same(as other: Sq) -> Bool { s == other.s }
}
func describe<T: Shape>(_ x: T) -> String { "area \(x.area) same \(x.same(as: x)) \(x.scaled(by: 2).area)" }
let s: any Shape = Sq(s: 1)
print(s.scaled(by: 3).area)
func total(_ x: some Shape) -> Double { x.scaled(by: 2).area }
let shapes: [any Shape] = [Sq(s: 1), Sq(s: 2)]
for s in shapes {
    print(describe(s), total(s))
}
