// A subclass adopts a protocol through members a superclass declared before (#378): calls
// dispatch, through the class, the protocol, generics and `super`.
protocol Speaker { func speak() -> String }
protocol Named { var title: String { get } }
class Animal {
    let name: String
    init(name: String) { self.name = name }
    func speak() -> String { "..." }
    var title: String { "animal \(name)" }
    func intro() -> String { "\(title): \(speak())" }
}
class Dog: Animal, Speaker, Named {
    override func speak() -> String { "woof" }
    func twice() -> String { speak() + " " + self.speak() + " " + title }
}
final class Puppy: Dog {
    override func speak() -> String { "yip, " + super.speak() }
    override var title: String { "puppy \(name)" }
    func all() -> String { speak() + "|" + self.title }
}
func loud<T: Animal>(_ x: T) -> String { x.speak() + "!" + x.title }
func hear(_ d: borrowing Dog) -> String { d.speak() + "/" + d.title }
let dogs: [Dog] = [Dog(name: "a"), Puppy(name: "b")]
print(dogs.map { $0.speak() }, dogs.map { $0.title })
let pup = Puppy(name: "c")
print(pup.all(), pup.twice(), pup.intro())
print(loud(copy pup), loud(Animal(name: "z")), hear(pup))
let a: Animal = Puppy(name: "e")
print(a.speak(), a.title, a.intro())
if let d = a as? Dog { print(d.twice()) }
let maybe: Dog? = Dog(name: "o")
print(maybe?.speak() ?? "none", maybe?.title ?? "")

// a settable property requirement
protocol Labeled { var label: String { get set } }
class Base {
    var stored = "s"
    var label: String {
        get { stored }
        set { stored = newValue }
    }
    init() {}
}
class Mid: Base, Labeled {}
final class Leaf: Mid {}
var m: Mid = Leaf()
m.label = "x"
print(m.label)

// through the protocols: `any P` and `T: P`, with a sibling class that adopts it too
final class Cat: Animal, Speaker {}
func talk<T: Speaker>(_ x: T) -> String { x.speak() }
let s: [any Speaker] = [Dog(name: "x"), Puppy(name: "y"), Cat(name: "z")]
for x in borrow s { print(x.speak()) }
print(talk(Puppy(name: "q")), talk(Cat(name: "c")))
let n: any Named = Puppy(name: "n")
print(n.title)

// the settable requirement through `T: P` and `any P`
func relabel<T: Labeled>(_ x: inout T, _ s: String) { x.label += s }
var leaf = Leaf()
relabel(&leaf, "!")
var anyL: any Labeled = leaf
anyL.label = "via any"
print(leaf.label)
