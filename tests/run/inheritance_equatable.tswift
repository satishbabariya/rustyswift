// Equatable and Hashable in a class hierarchy: a base's `==` and `hash(into:)` used on
// subclass values, mixed operands, Set and Dictionary keys, a global `==` with `borrowing`.
class Animal: Hashable {
    let name: String
    init(name: String) { self.name = name }
    static func == (lhs: Animal, rhs: Animal) -> Bool { lhs.name == rhs.name }
    func hash(into hasher: inout Hasher) { hasher.combine(name) }
}
class Dog: Animal {
    var tricks = 0
    override func hash(into hasher: inout Hasher) {
        print("hashing dog \(name)")
        super.hash(into: &hasher)
    }
}
final class Puppy: Dog {}
final class Cat: Animal {}

let a: Animal = Dog(name: "rex")
let b: Animal = Animal(name: "rex")
print(a == b, a != b)
let d1 = Dog(name: "x")
let d2 = Dog(name: "x")
print(d1 == d2)
let p1 = Puppy(name: "p")
print(p1 == Puppy(name: "p"), p1 == Puppy(name: "q"))
print(d1 == b, b == d1, Cat(name: "rex") == b)
print(d1.name)
let s: Set<Animal> = [Animal(name: "a"), Cat(name: "c"), Cat(name: "a")]
print(s.count)
let zoo: [Animal] = [Dog(name: "z"), Cat(name: "y")]
print(zoo.contains(Cat(name: "y")), zoo.firstIndex(of: Cat(name: "z")) ?? -1)
var dict: [Animal: Int] = [:]
dict[Cat(name: "k")] = 1
dict[Animal(name: "k")] = 2
print(dict.count, dict[Animal(name: "k")] ?? 0)
let dogs: Set<Dog> = [Dog(name: "a"), Puppy(name: "a")]
print(dogs.count)

// a global `==` on a hierarchy, with `borrowing` operands
class Shape: Equatable {
    let sides: Int
    init(sides: Int) { self.sides = sides }
}
func == (lhs: borrowing Shape, rhs: borrowing Shape) -> Bool { lhs.sides == rhs.sides }
final class Square: Shape {
    init() { super.init(sides: 4) }
}
let sq = Square()
let q: Shape = Shape(sides: 4)
print(sq == q, q == Square(), Shape(sides: 3) != q)
print(sq.sides)
