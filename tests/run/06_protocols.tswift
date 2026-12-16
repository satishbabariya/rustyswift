protocol Describable {
    func describe() -> String
    var name: String { get }
}

extension Describable {
    func shout() -> String {
        describe() + "!"
    }
}

struct Dog: Describable {
    let breed: String
    var name: String { "dog" }
    func describe() -> String {
        "a \(breed) \(name)"
    }
}

struct Cat: Describable {
    var name: String { "cat" }
    func describe() -> String {
        "a \(name)"
    }
}

func introduce<T: Describable>(_ x: T) -> String {
    "This is " + x.describe()
}

extension Int {
    func squared() -> Int { self * self }
    var isEven: Bool { self % 2 == 0 }
}

print(introduce(Dog(breed: "corgi")))
print(Cat().shout())
print(7.squared())
print(10.isEven)
