// a requirement returning `Self` leaves `any Shape` usable (the member is `where Self: Sized`)
protocol Shape {
    var area: Double { get }
    func scaled(by k: Double) -> Self
}
struct Sq: Shape {
    var s: Double
    var area: Double { s * s }
    func scaled(by k: Double) -> Sq { Sq(s: s * k) }
}
struct Ci: Shape {
    var r: Double
    var area: Double { 3 * r * r }
    func scaled(by k: Double) -> Ci { Ci(r: r * k) }
}
let shapes: [any Shape] = [Sq(s: 1), Ci(r: 1)]
print(shapes.map { $0.area })
print(Sq(s: 2).scaled(by: 2).area)
