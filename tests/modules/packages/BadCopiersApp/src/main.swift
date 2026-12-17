import Copiers

// The library dispatches its generic methods among the classes it knows, so a client cannot
// override them yet (#346). Its `open` `async` methods can be overridden (CopiersApp).
// error-at: main.swift:9
// error: overriding a generic method of another module's class is not supported in rustyswift yet
// not-error: overriding an `async` method
final class Letter: Memo {
    override func stamp<T: CustomStringConvertible>(_ t: T) -> String { "letter" }
    override func render() async -> String { "letter" }
}

print(Letter(title: "l").kind())
