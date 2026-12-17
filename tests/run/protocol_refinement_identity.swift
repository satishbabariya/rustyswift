// #119: `x === nil` / `x !== nil` on optional class references
final class Node {
    var next: Node?
    weak var parent: Node?
}
let n = Node()
n.next = Node()
print(n.next === nil, n.next !== nil, n.next!.next === nil, nil === n.parent, n.next == nil)

// #121: a refined protocol's extension member is preferred over its parent's
protocol Animal {
    var name: String { get }
    func sound() -> String
}
extension Animal {
    func intro() -> String { "animal \(name)" }
    func sound() -> String { "..." }
}
protocol Pet: Animal {}
extension Pet {
    func intro() -> String { "pet \(name)" }
    func sound() -> String { "purr" }
    func greet() -> String { "hi, " + intro() }
}
protocol Dogish: Pet {}
extension Dogish {
    func sound() -> String { "woof" }
}
struct Dog: Dogish { let name: String }
struct Cat: Pet { let name: String }
struct Cow: Animal {
    let name: String
    func sound() -> String { "moo" }
}
struct Bird: Pet {
    let name: String
    func intro() -> String { "bird \(name)" }
}
final class Fox: Pet {
    let name: String
    init(name: String) { self.name = name }
}
func viaPet<T: Pet>(_ x: T) -> String { x.intro() + " / " + x.sound() }
print(Dog(name: "rex").intro(), Dog(name: "rex").sound(), Dog(name: "rex").greet())
print(Cat(name: "tom").intro(), Cat(name: "tom").sound())
print(Cow(name: "bess").intro(), Cow(name: "bess").sound())
print(Bird(name: "tweety").intro())
print(viaPet(Cat(name: "kit")), viaPet(Dog(name: "max")))
let pets: [any Pet] = [Dog(name: "rex"), Cat(name: "tom")]
for p in pets { print(p.greet(), p.sound()) }
print(Fox(name: "red").intro(), Fox(name: "red").greet())

// #122: `some P` values can be stored in generic types and passed on
protocol Shape {
    func area() -> Int
}
struct Square: Shape {
    let side: Int
    func area() -> Int { side * side }
}
struct Framed<S: Shape> {
    let inner: S
}
func make() -> some Shape { Square(side: 3) }
func describe<S: Shape>(_ s: S) -> String { "area \(s.area())" }
func wrap(_ s: some Shape) -> Int {
    let f = Framed(inner: s)
    return f.inner.area()
}
let shape = make()
print(describe(copy shape), wrap(shape), wrap(Square(side: 2)))
