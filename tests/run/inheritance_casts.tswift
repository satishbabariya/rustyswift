// Class inheritance, step 5: `as?`, `as!` and `is` to classes with subclasses, `AnyObject`,
// `T: Base` constraints and `deinit` chains.
class Animal {
    let name: String
    var legs = 4
    init(name: String) { self.name = name }
    func speak() -> String { "..." }
}
class Dog: Animal {
    override func speak() -> String { "woof" }
    func fetch() -> String { "\(name) fetches" }
}
final class Puppy: Dog {
    override func speak() -> String { "yip" }
}
final class Cat: Animal {
    override func speak() -> String { "meow" }
}

func describe(_ a: borrowing Animal) -> String {
    var s = a.name
    if a is Dog { s += " is a dog" }
    if a is Puppy { s += ", a puppy" }
    if a is Cat { s += " is a cat" }
    return s
}

// generic over a class with subclasses: `[Dog]`, `[Puppy]` and `[Animal]` all fit
func chorus<T: Animal>(_ xs: [T]) -> String {
    xs.map { "\($0.name)(\($0.legs)): \($0.speak())" }.joined(separator: ", ")
}

func run() {
    let zoo: [Animal] = [Dog(name: "rex"), Cat(name: "tom"), Puppy(name: "bit"), Animal(name: "gen")]
    for a in borrow zoo {
        print(describe(a))
        if let d = a as? Dog {
            print("  ", d.fetch(), d.speak())
        }
    }
    print(chorus(copy zoo))
    print(chorus([Puppy(name: "p1"), Puppy(name: "p2")]))
    let dogs: [Dog] = [Dog(name: "d1"), Puppy(name: "d2")]
    print(chorus(dogs))

    // `as!` traps on a wrong class; on the right one it is the subclass
    let first = zoo[0] as! Dog
    print(first.fetch())

    // `AnyObject` downcasts to any class of the hierarchy
    let objects: [AnyObject] = [Puppy(name: "obj"), Cat(name: "kit")]
    for o in borrow objects {
        if let a = o as? Animal { print("animal", a.name, a.speak()) }
        if let d = o as? Dog { print("dog", d.fetch()) }
        print(o is Puppy, o is Cat)
    }

    // an upcast with `as`
    let up = Puppy(name: "up") as Animal
    print(up.speak(), up is Dog)
    // printing shows the dynamic class
    print(up, objects[1], zoo[0])
    print("\(zoo[2]) \(objects[0])")
    print("end of main")
}
run()

// `deinit` runs the subclass's body, then the superclass's
class Resource {
    let id: Int
    init(id: Int) { self.id = id }
    deinit { print("deinit Resource \(id)") }
}
class File: Resource {
    deinit { print("deinit File \(id)") }
}
final class LogFile: File {
    deinit { print("deinit LogFile \(id)") }
}
func scope() {
    var r: Resource? = LogFile(id: 1)
    print(r! is File, r! is LogFile, r!.id)
    r = nil
    var f: File? = File(id: 2)
    print(f! is LogFile)
    f = nil
    print("scope end")
}
scope()
print("done")
