struct Vec2<T: Numeric>: Equatable, CustomStringConvertible {
    var x: T, y: T
    static func + (a: Vec2, b: Vec2) -> Vec2 { Vec2(x: a.x + b.x, y: a.y + b.y) }
    static func * (a: Vec2, k: T) -> Vec2 { Vec2(x: a.x * k, y: a.y * k) }
    static prefix func - (a: Vec2) -> Vec2 { Vec2(x: 0 - a.x, y: 0 - a.y) }
    func dot(_ o: Vec2) -> T { x * o.x + y * o.y }
    var description: String { "(\(x), \(y))" }
}
let a = Vec2(x: 1, y: 2), b = Vec2(x: 3, y: 4)
print(a + b, a * 3, -a, a.dot(b), Vec2(x: 0.5, y: 1.5) * 2)
protocol Monoid { static var empty: Self { get }; static func <> (a: Self, b: Self) -> Self }
infix operator <>: AdditionPrecedence
extension Int: Monoid { static var empty: Int { 0 }; static func <> (a: Int, b: Int) -> Int { a + b } }
extension String: Monoid { static var empty: String { "" }; static func <> (a: String, b: String) -> String { a + b } }
extension Array: Monoid { static var empty: [Element] { [] }; static func <> (a: [Element], b: [Element]) -> [Element] { a + b } }
func concatAll<M: Monoid>(_ xs: [M]) -> M { xs.reduce(M.empty, <>) }
print(concatAll([1, 2, 3]), concatAll(["a", "b"]), concatAll([[1], [2, 3]]))
protocol Copyable { func copy() -> Self }
final class Doc: Copyable { var text: String; init(_ t: String) { text = t }; func copy() -> Doc { Doc(text) } }
let d1 = Doc("hi"); let d2 = d1.copy(); d2.text += "!"
print(d1.text, d2.text, d1 === d2)
