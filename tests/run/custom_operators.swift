precedencegroup ExponentPrecedence { higherThan: MultiplicationPrecedence associativity: right }
infix operator **: ExponentPrecedence
infix operator <>: AdditionPrecedence
infix operator |>: ForwardPipe
precedencegroup ForwardPipe { associativity: left lowerThan: TernaryPrecedence }
prefix operator +/-
postfix operator %%
func ** (b: Int, e: Int) -> Int { e == 0 ? 1 : b * (b ** (e - 1)) }
func |> <A, B>(x: A, f: (A) -> B) -> B { f(x) }
prefix func +/- (x: Double) -> Double { x.squareRoot() }
postfix func %% (x: Double) -> Double { x / 100 }
protocol Monoid { static var empty: Self { get }; static func <> (a: Self, b: Self) -> Self }
extension String: Monoid { static var empty: String { "" }; static func <> (a: String, b: String) -> String { a + b } }
struct V: Monoid, CustomStringConvertible {
    var x = 0, y = 0
    static var empty: V { V() }
    static func <> (a: V, b: V) -> V { V(x: a.x + b.x, y: a.y + b.y) }
    var description: String { "V(\(x), \(y))" }
}
func concatAll<M: Monoid>(_ xs: [M]) -> M { xs.reduce(M.empty, <>) }
print(2 ** 3 ** 2, 2 * 3 ** 2)
print(concatAll(["a", "b", "c"]), concatAll([V(x: 1), V(y: 2)]))
print("ab" <> "cd" <> "ef", V(x: 1) <> V(x: 2, y: 3))
print(16 |> { $0 + 1 } |> { "<\($0)>" })
print(+/-16.0, 50.0%%)
struct W: CustomStringConvertible { var x = 0; var description: String { "W\(x)" } }
infix operator <+>=: AssignmentPrecedence
infix operator <+>: AdditionPrecedence
func <+> (a: W, b: W) -> W { W(x: a.x + b.x) }
func <+>= (a: inout W, b: W) { a = a <+> b }
extension W { static func ^^= (a: inout W, b: Int) { a.x *= b } }
infix operator ^^=: AssignmentPrecedence
var v = W(x: 1)
v <+>= W(x: 2)
v ^^= 10
print(v)
infix operator ~>
func ~> (a: Int, b: Int) -> Bool { a > b }
print(3 ~> 2)
print(+/-25.0, 3 ~> 4, -(2 ** 2))
