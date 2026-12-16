protocol Animal {
    var name: String { get }
    func sound() -> String
}
extension Animal {
    func intro() -> String { "animal \(name)" }
    func sound() -> String { "..." }
    func describe() -> String { "[" + intro() + "]" }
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
    func intro() -> String { "dog \(name)" }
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
func viaAnimal<T: Animal>(_ x: T) -> String { x.intro() + " / " + x.sound() }
func viaPet<T: Pet>(_ x: T) -> String { x.intro() + " / " + x.sound() }
func viaSome(_ x: some Pet) -> String { x.intro() }
let dog = Dog(name: "rex")
print(dog.intro(), dog.sound(), dog.greet(), dog.describe())
print(Cat(name: "tom").intro(), Cat(name: "tom").sound(), Cow(name: "bess").intro(), Cow(name: "bess").sound())
print(Bird(name: "tweety").intro(), Bird(name: "tweety").greet())
print(viaAnimal(Dog(name: "max")), "|", viaPet(Dog(name: "max")), "|", viaPet(Cat(name: "kit")), "|", viaSome(Cat(name: "kit")))
let animals: [any Animal] = [Dog(name: "rex"), Cat(name: "tom")]
for a in animals { print(a.intro(), a.sound()) }
let pets: [any Pet] = [Dog(name: "rex"), Cat(name: "tom")]
for p in pets { print(p.intro(), p.greet(), p.sound()) }
print(Fox(name: "red").intro(), Fox(name: "red").greet(), viaAnimal(Fox(name: "red")))

// receivers whose static type comes from context
let cats = [Cat(name: "a"), Cat(name: "b")]
print(cats.map { $0.intro() }, cats.map { c in c.intro() })
let maybe: Cat? = Cat(name: "m")
print(maybe?.intro() ?? "none", maybe!.intro())
let d: [String: Cat] = ["k": Cat(name: "k")]
print(d["k"]!.intro(), d["k"]?.intro() ?? "")
