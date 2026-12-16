// Protocols on classes: class-constrained existentials, forwarding conformances, casts.
protocol Named {
    var name: String { get }
}

protocol Animal: AnyObject {
    var name: String { get }
    func speak() -> String
}

extension Animal {
    func intro() -> String { "\(name) says \(speak())" }
}

final class Dog: Animal, Named {
    let name: String
    var tricks = 0
    init(name: String) { self.name = name }
    func speak() -> String { "woof" }
}

final class Cat: Animal {
    var name: String { "cat" }
    func speak() -> String { "meow" }
    init() {}
}

final class Zoo {
    var animals: [any Animal] = []
    var star: (any Animal)?
    func add(_ a: any Animal) {
        animals.append(a)
    }
}

func loud<T: Animal>(_ a: borrowing T) -> String {
    a.speak().uppercased()
}

func label<T: Named>(_ x: borrowing T) -> String {
    "<\(x.name)>"
}

let d = Dog(name: "rex")
let zoo = Zoo()
zoo.add(copy d)
zoo.add(Cat())
let a: any Animal = Cat()
zoo.star = copy d
print(zoo.animals.map { $0.intro() })
print(loud(d), loud(a), label(d))
print(zoo.star?.name ?? "-", zoo.animals.count)
let objs: [AnyObject] = [copy d, Cat()]
print(objs[0] === d, objs[1] is Cat, objs[0] is Cat)
if let dd = zoo.animals[0] as? Dog {
    dd.tricks += 1
}
print(d.tricks, zoo.animals[1])
let c = zoo.animals[1] as! Cat
print(c.speak())
