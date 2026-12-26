enum Either<L, R> {
    case left(L), right(R)
    func map<T>(_ f: (R) -> T) -> Either<L, T> {
        switch self { case .left(let l): return .left(l); case .right(let r): return .right(f(r)) }
    }
    func flatMap<T>(_ f: (R) -> Either<L, T>) -> Either<L, T> {
        switch self { case .left(let l): return .left(l); case .right(let r): return f(r) }
    }
    var right: R? { if case .right(let r) = self { return r }; return nil }
}
extension Either: Equatable where L: Equatable, R: Equatable {}
func parseInt(_ s: String) -> Either<String, Int> { Int(s).map { .right($0) } ?? .left("not int: \(s)") }
func half(_ n: Int) -> Either<String, Int> { n % 2 == 0 ? .right(n / 2) : .left("odd: \(n)") }
print(parseInt("8").flatMap(half).flatMap(half).map { $0 * 10 })
print(parseInt("6").flatMap(half).flatMap(half))
print(parseInt("z").flatMap(half) == .left("not int: z"), parseInt("4").right ?? -1)
func compose<A, B, C>(_ f: @escaping (A) -> B, _ g: @escaping (B) -> C) -> (A) -> C { { g(f($0)) } }
infix operator >>>: AdditionPrecedence
func >>> <A, B, C>(f: @escaping (A) -> B, g: @escaping (B) -> C) -> (A) -> C { compose(f, g) }
let pipeline = { (s: String) in s.count } >>> { $0 * 2 } >>> { "len2=\($0)" }
print(pipeline("hello"))
func curry<A, B, C>(_ f: @escaping (A, B) -> C) -> (A) -> (B) -> C { { a in { b in f(a, b) } } }
let add = curry(+) as (Int) -> (Int) -> Int
print([1, 2, 3].map(add(10)))
let counter: () -> Int = { var c = 0; return { c += 1; return c } }()
print(counter(), counter(), counter())
