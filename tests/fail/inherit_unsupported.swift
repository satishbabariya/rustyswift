// error: a generic or static subscript of a class in a hierarchy is not supported in rustyswift yet
// error: a member of a class in a hierarchy cannot be generic, `async` or return `some` type in rustyswift yet
// error: overriding a generic method that uses its class's type parameters, in a subclass that fixes them, is not supported in rustyswift yet
// error: a generic method of a class in a hierarchy that meets a protocol requirement is not supported in rustyswift yet
// not-error: __Class
protocol Named {
    var name: String { get }
}

class Animal: Named {
    let name: String
    init(name: String) { self.name = name }
    subscript<T>(i: T) -> Int { 0 }
    func me() -> some Named { Puppy(name: "p") }
}

class Shelf<T> {
    func map<U>(_ u: U) -> U { u }
    func pair<U>(_ u: U, _ t: T) -> (T, U) { (t, u) }
}

class IntShelf: Shelf<Int> {
    override func map<U>(_ u: U) -> U { u }
    override func pair<U>(_ u: U, _ t: Int) -> (Int, U) { (t, u) }
}

protocol Greeter {
    func greet<T>(_ x: T) -> String
}

class Host: Greeter {
    func greet<T>(_ x: T) -> String { "hi" }
}

class Guest: Host {}

class Dog: Animal {
    override init(name: String) { super.init(name: name) }
}

final class Puppy: Dog {}

let x: AnyObject = Dog(name: "rex")
if let a = x as? Animal { print(a.name) }
