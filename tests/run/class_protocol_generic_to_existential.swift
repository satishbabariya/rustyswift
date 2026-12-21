// A value of a generic `C: P` (`P` class-constrained) where `any P` is expected: the same
// object (`===`, downcasts), also in an optional or an array; `b as? C` by the class of a `C`
// at hand, as `C` may be an `any P` opened for it
protocol Command: AnyObject {
    var name: String { get }
    func merged(with next: Self) -> Self?
}
final class Text: Command {
    let name: String
    init(_ n: String) { name = n }
    func merged(with next: Text) -> Text? { Text(name + next.name) }
}
final class Value<V>: Command {
    let name: String
    let v: V
    init(_ n: String, _ v: V) { name = n; self.v = v }
    func merged(with next: Value<V>) -> Value<V>? { Value(name + next.name, next.v) }
}
func erase<C: Command>(_ a: C) -> any Command { a }
func maybe<C: Command>(_ a: C?) -> (any Command)? { a }
func twice<C: Command>(_ a: C) -> [any Command] { [a, a] }
func tryMerge<C: Command>(_ a: C, _ b: any Command) -> (any Command)? {
    guard let b = b as? C else { return nil }
    return a.merged(with: b)
}

let t = Text("t")
let e: any Command = t
print(erase(t) === t, erase(e) === t, maybe(t) === t, maybe(Optional<Text>.none) == nil)
print(twice(t).allSatisfy { $0 === t }, maybe(t)?.name ?? "-")
let v = Value("v", 3)
print(erase(v).name, erase(v) === v)
if let back = erase(e) as? Text { print("still a Text:", back.name) }

let xs: [any Command] = [Text("a"), Text("b"), Value("g", 1), Value("h", 2), Value("s", "x"), Text("c")]
for i in 0..<xs.count - 1 {
    print(i, tryMerge(xs[i], xs[i + 1])?.name ?? "-")
}

// (a concrete optional where `(any P)?` is expected, of a class or a struct)
protocol Shape { var area: Int { get } }
struct Square: Shape { let side: Int; var area: Int { side * side } }
func optShape(_ s: Square?) -> (any Shape)? { s }
func optCommand(_ t: Text?) -> (any Command)? { t }
print(optShape(Square(side: 3))?.area ?? 0, optShape(nil)?.area ?? 0, optCommand(t)?.name ?? "-")
