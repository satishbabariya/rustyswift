protocol Named: AnyObject {
    var name: String { get }
    func greet() -> String
}
protocol Shape {
    func area() -> Double
    var label: String { get }
}
class Base: Named, Shape, CustomStringConvertible {
    let name: String
    var label: String { "base" }
    init(name: String) { self.name = name }
    func greet() -> String { "hi \(name)" }
    func area() -> Double { 1 }
    var description: String { "Base(\(name))" }
}
class Mid: Base {
    override func greet() -> String { "hey \(name) (\(super.greet()))" }
    override func area() -> Double { 2 }
    override var description: String { "Mid(\(name))" }
}
final class Leaf: Mid {
    override var label: String { "leaf" }
}
protocol Walker { func walk() -> String }
class Other: Base, Walker {
    func walk() -> String { "walking \(name)" }
}
func greetAll<T: Named>(_ xs: [T]) -> [String] { xs.map { $0.greet() } }
func total<T: Shape>(_ xs: [T]) -> Double { xs.map { $0.area() }.reduce(0, +) }
let items: [Base] = [Base(name: "b"), Mid(name: "m"), Leaf(name: "l"), Other(name: "o")]
for x in borrow items { print(x, x.greet(), x.area(), x.label) }
let named: [any Named] = [Mid(name: "n1"), Leaf(name: "n2")]
for n in borrow named { print(n.name, n.greet()) }
let shapes: [any Shape] = [Base(name: "s1"), Leaf(name: "s2")]
for s in borrow shapes { print(s.area(), s.label) }
print(greetAll(copy items), greetAll([Leaf(name: "x")]))
print(total(copy items))
let w: any Walker = Other(name: "w")
print(w.walk())
print("\(items[1])")
if let o = items[3] as? Other { print(o.walk()) }
