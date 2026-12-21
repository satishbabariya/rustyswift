// a class-constrained protocol with generic requirements: `T: Store`, a hierarchy, and `any Store`
protocol Store: AnyObject {
    var label: String { get }
    func put<T>(_ x: T) -> String
    func both<T: CustomStringConvertible>(_ a: T, _ b: T) -> [String]
}
final class Box: Store {
    let label = "box"
    func put<T>(_ x: T) -> String { "\(label): \(x)" }
    func both<T: CustomStringConvertible>(_ a: T, _ b: T) -> [String] { [a.description, b.description] }
}
class Base: Store {
    var label: String { "base" }
    func put<T>(_ x: T) -> String { "\(label) put \(x)" }
    func both<T: CustomStringConvertible>(_ a: T, _ b: T) -> [String] { [label, a.description, b.description] }
}
class Sub: Base {
    override var label: String { "sub" }
    override func put<T>(_ x: T) -> String { "sub! \(x)" }
}
func use<S: Store>(_ s: S) { print(s.put(1), s.both(2, 3)) }
use(Box()); use(Base()); use(Sub())
let xs: [any Store] = [Box(), Base(), Sub()]
for x in xs { print(x.label, x.put("hi"), x.both(1.5, 2.5)) }
let s: any Store = Sub()
print(s.put([1, 2]))
