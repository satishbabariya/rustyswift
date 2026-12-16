// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

class Animal {
    func sound() -> String { "..." }
    init() {}
}
class Dog: Animal {
    override init() { super.init() }
    override func sound() -> String { "woof" }
}
class Cat: Animal {
    override init() { super.init() }
    override func sound() -> String { "meow" }
}
final class Kitten: Cat {
    override init() { super.init() }
    override func sound() -> String { "mew" }
}
let xs = [Dog(), Cat(), Kitten()]
let flag = xs.count > 2
for x in xs { print(x.sound()) }
let cats = [Cat(), Kitten()]
print(cats.map { $0.sound() })
let pick = flag ? Dog() : Cat()
print(pick.sound())
func loud(_ a: borrowing Animal) -> String { a.sound().uppercased() }
let k = Kitten()
print(loud(k))
print(loud(k))
let up = k as Animal
print(up.sound())
let some: Animal = Dog()
if let c = some as? Kitten { print("kitten", c.sound()) } else { print("not a kitten") }
let other: Animal = Kitten()
if let c = other as? Kitten { print("kitten", c.sound()) }
print(other is Kitten, some is Kitten)
