protocol Animal { var name: String { get } }
struct Dog: Animal { let name: String }
class Cat: Animal { let name: String; init(name: String) { self.name = name } }
final class Lion: Cat {}
let zoo: [Animal] = [Dog(name: "rex"), Cat(name: "tom"), Lion(name: "leo")]
print(zoo.map { "\(type(of: $0))" })
let byKind = Dictionary(grouping: zoo) { String(describing: type(of: $0)) }
print(byKind.keys.sorted())
let x: Any = 3
print(type(of: x))
let things: [Any] = [1, "s", 2.5, Dog(name: "a"), [1, 2]]
print(things.map { "\(type(of: $0))" })
let one: Animal = Lion(name: "z")
print(type(of: one))
protocol Q { func f() -> Int }
struct Outer { struct Inner: Q { func f() -> Int { 1 } } }
func dynamicType(_ value: Any) -> Any.Type { type(of: value) }
func show(_ a: borrowing any Q) { print(type(of: a)) }
let v2: Any = Outer.Inner()
print(type(of: v2), dynamicType(3))
let p2: any Q = Outer.Inner()
print(type(of: p2))
show(Outer.Inner())
class Feline { }
final class Tiger: Feline { }
let base: Feline = Tiger()
let anyv: Any = base
print(type(of: anyv))
