// A class initializer that assigns a property the class does not declare: in a hierarchy the
// initializer is generic over the class's own type (`__S` in Rust), which the error calls
// `Self`.
// error: value of type 'Self' has no member 'name'
// not-error: __S
class Animal {
    init(name: String) { self.name = name }
    func kind() -> String { "animal" }
}
class Dog: Animal {
    override func kind() -> String { "dog" }
}
print(Dog(name: "rex").kind())
