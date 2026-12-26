indirect enum Expr: Equatable, CustomStringConvertible {
    case num(Int), v(String)
    case add(Expr, Expr), mul(Expr, Expr), neg(Expr)
    var description: String {
        switch self {
        case .num(let n): return "\(n)"
        case .v(let s): return s
        case let .add(a, b): return "(\(a) + \(b))"
        case let .mul(a, b): return "\(a) * \(b)"
        case .neg(let e): return "-\(e)"
        }
    }
    func simplified() -> Expr {
        switch self {
        case let .add(a, b):
            switch (a.simplified(), b.simplified()) {
            case (.num(0), let x), (let x, .num(0)): return x
            case let (.num(x), .num(y)): return .num(x + y)
            case let (x, y): return .add(x, y)
            }
        case let .mul(a, b):
            switch (a.simplified(), b.simplified()) {
            case (.num(0), _), (_, .num(0)): return .num(0)
            case (.num(1), let x), (let x, .num(1)): return x
            case let (.num(x), .num(y)): return .num(x * y)
            case let (x, y): return .mul(x, y)
            }
        case .neg(.neg(let e)): return e.simplified()
        case .neg(let e): if case .num(let n) = e.simplified() { return .num(-n) }; return .neg(e.simplified())
        default: return self
        }
    }
    func eval(_ env: [String: Int]) -> Int? {
        switch self {
        case .num(let n): return n
        case .v(let s): return env[s]
        case let .add(a, b): guard let x = a.eval(env), let y = b.eval(env) else { return nil }; return x + y
        case let .mul(a, b): return a.eval(env).flatMap { x in b.eval(env).map { x * $0 } }
        case .neg(let e): return e.eval(env).map(-)
        }
    }
    func deriv(_ x: String) -> Expr {
        switch self {
        case .num: return .num(0)
        case .v(let s): return .num(s == x ? 1 : 0)
        case let .add(a, b): return .add(a.deriv(x), b.deriv(x))
        case let .mul(a, b): return .add(.mul(a.deriv(x), b), .mul(a, b.deriv(x)))
        case .neg(let e): return .neg(e.deriv(x))
        }
    }
}
let e: Expr = .add(.mul(.num(3), .mul(.v("x"), .v("x"))), .add(.mul(.num(0), .v("y")), .neg(.neg(.v("x")))))
print(e); print(e.simplified())
print(e.eval(["x": 2, "y": 5]) ?? -1, e.eval(["x": 2]) ?? -1)
print(e.deriv("x").simplified())
print(Expr.num(1) == .num(1), Expr.add(.num(1), .v("a")) == .add(.num(1), .v("b")))
enum Suit: CaseIterable { case s, h, d, c }
struct Card: Hashable { let rank: Int; let suit: Suit }
let deck = Set(Suit.allCases.flatMap { s in (1...13).map { Card(rank: $0, suit: s) } })
print(deck.count, deck.contains(Card(rank: 12, suit: .h)), deck.filter { $0.rank > 10 }.count)
