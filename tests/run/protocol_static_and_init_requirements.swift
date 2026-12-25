protocol Monoid { static var empty: Self { get }; static func <> (a: Self, b: Self) -> Self }
infix operator <>: AdditionPrecedence
extension Int: Monoid { static var empty: Int { 0 }; static func <> (a: Int, b: Int) -> Int { a + b } }
extension String: Monoid { static var empty: String { "" }; static func <> (a: String, b: String) -> String { a + b } }
extension Array: Monoid { static var empty: [Element] { [] }; static func <> (a: [Element], b: [Element]) -> [Element] { a + b } }
func concat<M: Monoid>(_ xs: [M]) -> M { xs.reduce(.empty, <>) }
print(concat([1, 2, 3]), concat(["a", "b"]), concat([[1], [2, 3]]))
protocol Defaultable { init() }
struct Config: Defaultable { var n = 1; init() {} }
func make<T: Defaultable>(_ t: T.Type) -> T { T() }
print(make(Config.self).n)
protocol Shape { static var sides: Int { get }; init(size: Double); var size: Double { get } }
struct Tri: Shape { static let sides = 3; let size: Double; init(size: Double) { self.size = size } }
struct Sq: Shape { static var sides: Int { 4 }; let size: Double; init(size: Double) { self.size = size } }
func perimeter<S: Shape>(_ s: S) -> Double { Double(S.sides) * s.size }
func build<S: Shape>(_ type: S.Type, _ n: Double) -> S { S(size: n) }
print(perimeter(Tri(size: 2)), perimeter(build(Sq.self, 1.5)), [Tri.sides, Sq.sides])
let types: [any Shape.Type] = [Tri.self, Sq.self]
print(types.map { $0.sides }, types.map { $0.init(size: 1).size })
