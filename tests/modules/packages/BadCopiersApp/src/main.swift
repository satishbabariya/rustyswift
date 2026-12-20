import Copiers

// A client overrides a library class's `open` generic method through the method's slot (#423),
// which exists when each type parameter is constrained by one protocol and is only the type of
// parameters passed by value. Other shapes keep the library's closed-world dispatch, so a
// client cannot override them yet (CopiersApp has the supported overrides).
// error-at: main.swift:12
// error: overriding a generic method of another module's class is not supported in rustyswift yet when its result's type mentions its type parameter `T`
// not-error: overriding an `async` method
// not-error: main.swift:13
final class Letter: Memo {
    override func twice<T: CustomStringConvertible>(_ t: T) -> [T] { [t] }
    override func stamp<T: CustomStringConvertible>(_ t: T) -> String { "letter" }
    override func render() async -> String { "letter" }
}

print(Letter(title: "l").kind())
