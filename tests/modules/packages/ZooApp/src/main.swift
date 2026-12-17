import Zoo

// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

// a subclass of a library's open class: overrides, `super`, an observed override of an
// `open var`, a subscript override, a method that takes a closure, a deinit after the
// library's
class Cat: Animal {
    var lives = 9
    override func speak() -> String { "meow (\(lives), was \(super.speak()))" }
    override var kind: String { "cat/" + super.kind }
    override var legs: Int {
        didSet { print("cat legs \(oldValue) -> \(legs)") }
    }
    override subscript(i: Int) -> String { "cat " + super[i] }
    override func perform(_ act: (String) -> String) -> String { "cat: " + super.perform(act) }
    deinit {
        if loud { print("cat gone") }
    }
}

// two levels in this module, below a library subclass
class Parrot: Bird {
    let words: [String]
    init(name: String, words: [String]) {
        self.words = words
        super.init(name: name, wings: 2)
    }
    override func speak() -> String { words.joined(separator: ", ") + " / " + super.speak() }
}

final class Macaw: Parrot {
    override var kind: String { "macaw" }
}

func run() {
    let c = Cat(name: "tom")
    c.legs = 3
    c.visits += 1
    print(c.intro(), c.visits, c[1])
    let pets: [Animal] = [Animal(name: "generic"), Dog(name: "rex"), c, Parrot(name: "polly", words: ["hi", "bye"]), Macaw(name: "max", words: ["ara"])]
    for p in borrow pets {
        print(p.intro(), p[0])
    }
    print(pets[2][0], pets[3][7])
    print(pets[1].perform { $0 + "!" }, pets[2].perform { $0 + "?" })
    print(loudest(pets[4]))
    print(chorus(pets))
    do {
        let t = Cat(name: "tmp")
        t.loud = true
        print(t.speak())
        t.visits += 1
    }
    print("end")
}
run()
