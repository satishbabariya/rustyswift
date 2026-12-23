// Dynamic dispatch of type members through metatypes: `type(of: obj).m()`, `Self.m()` and a bare
// `m()` in instance and type members (an inherited class method sees the subclass's overrides),
// `self` in a class method, closures in a class method, `Self(...)` / `self.init()` factories,
// `[Base.Type]`, a stored `static var` shared by the hierarchy
class Animal {
    static var created = 0
    class var sound: String { "..." }
    class var legs: Int { 4 }
    class func describe() -> String { "\(self) says \(sound) on \(legs) legs" }
    class func loud() -> String {
        let f = { (n: Int) -> String in String(repeating: sound, count: n) }
        return f(2) + "!" + Self.sound
    }
    static func census() -> String {
        created += 1
        return "\(Self.self) #\(created): \(describe())"
    }
    class func create() -> Self { return self.init() }
    required init() { Animal.created += 0 }
    func speak() -> String { "\(Self.sound) x\(Self.legs)" }
}
class Bird: Animal {
    override class var sound: String { "tweet" }
    override class var legs: Int { 2 }
}
class Parrot: Bird {
    override class var sound: String { "hello " + super.sound }
    override class func describe() -> String { "Parrot! " + super.describe() }
}
final class Dog: Animal {
    override class var sound: String { "woof" }
    func fetch() -> String { "fetching: \(Self.sound) \(type(of: self).legs)" }
}
for t in [Animal.self, Bird.self, Parrot.self, Dog.self] as [Animal.Type] {
    print(t.describe())
    print(t.loud())
    print(t.census())
    let a = t.create()
    print(a.speak(), type(of: a))
}
let p = Parrot()
let tp = type(of: p)
print(tp.sound, tp.describe())
print(Dog().fetch())
print(Parrot.census(), Animal.created)
