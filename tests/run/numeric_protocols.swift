func total<T: Numeric>(_ xs: [T]) -> T {
    var t: T = 0
    for x in xs { t += x }
    return t
}
func mean<T: FloatingPoint>(_ xs: [T]) -> T {
    var s: T = 0.0
    for x in xs { s += x }
    return s / T(xs.count)
}
func clamp<T: Comparable>(_ x: T, _ lo: T, _ hi: T) -> T { min(max(x, lo), hi) }
func countEven<T: BinaryInteger>(_ xs: [T]) -> Int { xs.filter { $0 % 2 == 0 }.count }
func dot<T: Numeric>(_ a: [T], _ b: [T]) -> T { zip(a, b).map { $0 * $1 }.reduce(0, +) }
print(total([1, 2, 3]), total([1.5, 2.5]), mean([1.0, 2.0, 4.5]), clamp(15, 0, 10), countEven([1, 2, 4, 7]), dot([1, 2], [3, 4]))
extension Array where Element: Numeric {
    func sum() -> Element { reduce(0, +) }
}
print([1, 2, 3].sum(), [0.5, 0.25].sum())
struct Vec2<T: SignedNumeric> { var x: T, y: T
    static func + (a: Vec2, b: Vec2) -> Vec2 { Vec2(x: a.x + b.x, y: a.y + b.y) }
    var negated: Vec2 { Vec2(x: -x, y: -y) }
}
let v = Vec2(x: 1, y: 2) + Vec2(x: 3, y: 4)
print(v.x, v.y, v.negated.x)

// a literal of a constrained Element
extension Array where Element: Numeric { func zero() -> Element { 0 } }
print([1, 2].zero(), [1.5].zero())
