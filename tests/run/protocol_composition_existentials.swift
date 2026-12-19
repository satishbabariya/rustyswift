protocol Shape { var area: Double { get }; var name: String { get } }
protocol Scalable { mutating func scale(by f: Double) }
struct Circle: Shape, Scalable { var r: Double; var area: Double { .pi * r * r }; let name = "circle"; mutating func scale(by f: Double) { r *= f } }
struct Rect: Shape, Scalable { var w, h: Double; var area: Double { w * h }; var name: String { w == h ? "square" : "rect" }; mutating func scale(by f: Double) { w *= f; h *= f } }
extension Shape { func describe() -> String { "\(name) \(area, format: ".2")" } }
extension Array where Element: Shape { var totalArea: Double { reduce(0) { $0 + $1.area } } }
func largest(_ xs: [any Shape]) -> (any Shape)? { xs.max { $0.area < $1.area } }
func makeUnit() -> some Shape { Rect(w: 1, h: 1) }
func grow<T: Shape & Scalable>(_ x: inout T, _ f: Double) { x.scale(by: f) }
var shapes: [any Shape] = [Circle(r: 1), Rect(w: 2, h: 3), makeUnit()]
for s in shapes { print(s.describe()) }
print(largest(shapes)?.name ?? "-")
var c = Circle(r: 2)
let before = c
grow(&c, 2)
print(before.r, c.r)
let rects = [Rect(w: 1, h: 2), Rect(w: 3, h: 3)]
print(rects.totalArea, rects.sorted(by: { $0.area > $1.area }).map(\.name))
var scalables: [any Scalable & Shape] = [Circle(r: 1), Rect(w: 1, h: 1)]
for i in scalables.indices { scalables[i].scale(by: 3) }
print(scalables.map { Int($0.area) })
protocol Named2 { var name: String { get } }
protocol Aged2 { var age: Int { get } }
struct Person2: Named2, Aged2, Equatable { let name: String; let age: Int }
struct Dog2: Named2, Aged2 { let name: String; let age: Int }
func card(_ x: any Named2 & Aged2) -> String { "\(x.name) (\(x.age))" }
func gen(_ x: some Named2 & Aged2) -> Int { x.age * 2 }
let mixed: [any Named2 & Aged2] = [Person2(name: "Ann", age: 30), Dog2(name: "Rex", age: 4)]
print(mixed.map(card))
print(gen(Dog2(name: "Fido", age: 3)))
let n: any Named2 = mixed[1]
print(n.name)
var copy = mixed
copy.append(Person2(name: "Bo", age: 1))
print(mixed.count, copy.count, copy.map(\.name))
let oldest = mixed.max { $0.age < $1.age }
print(oldest.map(card) ?? "-")
