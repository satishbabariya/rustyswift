// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

class Animal {
    let name: String
    var legs = 4
    init(name: String) {
        self.name = name
    }
    func speak() -> String { "..." }
    func intro() -> String { "\(name) says \(speak())" }
    var summary: String { "\(name) (\(legs) legs)" }
}

class Dog: Animal {
    var tricks = 0
    override init(name: String) {
        tricks = 1
        super.init(name: name)
        tricks += 1
    }
    override func speak() -> String { "woof x\(tricks) (super: \(super.speak()))" }
    func fetch() -> String { "\(name) fetched" }
}

final class Puppy: Dog {
    let age: Int
    init(name: String, age: Int) {
        self.age = age
        super.init(name: name)
        legs = 4
    }
    override func speak() -> String { "yip (\(age)) / " + super.speak() }
}

class Bird: Animal {
    init() {
        super.init(name: "tweety")
        legs = 2
    }
    override var summary: String { "bird " + super.summary }
}

let a = Animal(name: "generic")
print(a.intro())
let d = Dog(name: "rex")
print(d.intro())
print(d.fetch())
let p = Puppy(name: "bit", age: 1)
print(p.intro())
print(p.fetch())
print(p.age)
let zoo: [Animal] = [a, copy d, copy p, Bird()]
for x in zoo {
    print(x.summary, x.speak())
}
func describe(_ x: Animal) -> String { x.intro() }
print(describe(copy p))
var best: Animal = copy d
print(best.name)
best = copy p
print(best.name)
d.legs = 3
print(d.summary)
let dogs: [Dog] = [d, p]
print(dogs.map { $0.fetch() })
