// Ownership: `power` reuses `x` in every iteration, so it says `copy x` (valid Swift 5.9+).
// Static protocol requirements returning `Self`: a Monoid over Int, String, a struct and Array,
// generic folds that use `M.identity` and `M.combine`.
protocol Monoid {
    static var identity: Self { get }
    static func combine(_ a: Self, _ b: Self) -> Self
}

extension Int: Monoid {
    static var identity: Int { 0 }
    static func combine(_ a: Int, _ b: Int) -> Int { a + b }
}

extension String: Monoid {
    static var identity: String { "" }
    static func combine(_ a: String, _ b: String) -> String { a + b }
}

struct MaxInt: Monoid {
    var v: Int
    static var identity: MaxInt { MaxInt(v: Int.min) }
    static func combine(_ a: MaxInt, _ b: MaxInt) -> MaxInt { a.v >= b.v ? a : b }
}

extension Array: Monoid {
    static var identity: [Element] { [] }
    static func combine(_ a: [Element], _ b: [Element]) -> [Element] { a + b }
}

func fold<M: Monoid>(_ xs: [M]) -> M {
    var acc = M.identity
    for x in xs {
        acc = M.combine(acc, x)
    }
    return acc
}

func foldMap<T, M: Monoid>(_ xs: [T], _ f: (T) -> M) -> M {
    xs.reduce(M.identity) { M.combine($0, f($1)) }
}

func power<M: Monoid>(_ x: M, _ n: Int) -> M {
    var acc = M.identity
    for _ in 0..<n {
        acc = M.combine(acc, copy x)
    }
    return acc
}

print(fold([1, 2, 3, 4]), fold(["a", "b", "c"]), fold([Int]()))
print(fold([MaxInt(v: 3), MaxInt(v: 9), MaxInt(v: -2)]).v, fold([MaxInt]()).v == Int.min)
print(fold([[1], [2, 3], [], [4]]))
print(foldMap(["apple", "fig"]) { $0.count }, foldMap([1, 2, 3]) { String($0) })
print(power("ab", 3), power(5, 4), power([0], 2))
