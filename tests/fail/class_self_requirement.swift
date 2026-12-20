// error: method 'renamed' in non-final class 'Node' must return 'Self' to conform to protocol 'Named'
// error: method 'make()' in non-final class 'Node' must return 'Self' to conform to protocol 'Spawning'
// error: method 'smaller()' in non-final class 'Leaf' must return 'Self' to conform to protocol 'Shrinking'
// error: initializer requirement 'init(name:)' can only be satisfied by a 'required' initializer in non-final class 'Node'
// error: initializer requirement 'init(size:)' can only be satisfied by a 'required' initializer in the definition of non-final class 'Leaf'
// error: constructing an object of class type 'Self' with a metatype value must use a 'required' initializer
// Swift's rules for a class that may have subclasses meeting requirements that produce
// `Self`: a subclass inherits the conformance, so the witness must return `Self` (or be in a
// `final` class) and an initializer requirement needs a `required` initializer.
protocol Named {
    var name: String { get }
    init(name: String)
    func renamed(_ n: String) -> Self
}
protocol Spawning {
    static func make() -> Self
}
protocol Shrinking {
    func smaller() -> Self?
}
protocol Sized: Shrinking {
    init(size: Int)
}
class Node: Named, Spawning {
    var name: String
    init(name: String) { self.name = name }
    func renamed(_ n: String) -> Node { Node(name: n) }
    static func make() -> Node { Node(name: "new") }
}
class Leaf: Sized {
    var size: Int
    required init() { size = 0 }
    func smaller() -> Leaf? { nil }
    func grown() -> Self { Self(other: self) }
    init(other: Leaf) { size = other.size + 1 }
}
extension Leaf {
    convenience init(size: Int) { self.init(); self.size = size }
}
