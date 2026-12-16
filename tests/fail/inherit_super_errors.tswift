// error: 'super.init' isn't called on all paths before returning from initializer
// error: 'super' members cannot be referenced in a root class
// error: 'self' used before 'super.init' call
// error: cannot assign to value: 'speak' is a method
// not-error: __Class
class Animal {
    let name: String
    init(name: String) { self.name = name }
    func speak() -> String { super.speak() }
}

class Dog: Animal {
    let tricks: Int
    init(tricks: Int) {
        self.tricks = tricks
    }
}

class Cat: Animal {
    let lives: Int
    init() {
        lives = 9
        print(self.name)
        super.init(name: "cat")
    }
}

class Parrot: Animal {
    func mute() { super.speak = "" }
}
