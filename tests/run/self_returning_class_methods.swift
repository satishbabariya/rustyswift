// `-> Self` in a class hierarchy's methods (fluent builders), and a struct's observed
// property whose type comes from its literal
class Animal {
    let name: String
    init(name: String) { self.name = name }
    func speak() -> String { name }
}
class Dog: Animal {
    var tricks: [String] = []
    func learn(_ t: String) -> Self { tricks.append(t); return self }
}
final class Puppy: Dog {
    override func speak() -> String { "\(name)!" }
}
let p = Puppy(name: "rex")
_ = p.learn("sit").learn("roll")
print(p.tricks, p.speak())

class Node<T> {
    var items: [T] = []
    func add(_ x: T) -> Self { items.append(x); return self }
}
class Named<T>: Node<T> {}
let n = Named<Int>()
_ = n.add(1).add(2)
print(n.items)

struct Counter {
    var value = 0 { didSet { if value > 3 { value = 3 } } }
    var label = "c" { willSet { print("label ->", newValue) } }
}
var c = Counter()
c.value = 10
c.label = "d"
print(c.value, c.label)
