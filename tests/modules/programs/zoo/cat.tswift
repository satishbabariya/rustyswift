struct Cat {
    var name: String
}

// The conformance is added in a different file than the protocol and the type.
extension Cat: Animal {
    func sound() -> String { "meow" }
}

final class Shelter {
    var animals: [String] = []
    func admit(_ name: String) {
        animals.append(name)
    }
}

func describeLegs() -> String { "\(legs) legs" }

// A class conforming to a protocol of another file: `[any Animal]` holding it can be copied.
final class Parrot: Animal {
    var name: String
    init(name: String) { self.name = name }
    func sound() -> String { "squawk" }
}
