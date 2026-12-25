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
