// Recursive indirect enum with methods: an arithmetic expression tree that can be
// evaluated against a variable binding, simplified by algebraic rules, and printed.
// Ownership: shared subtrees are reused with `copy` (valid Swift 5.9+).
indirect enum Expr {
    case num(Int)
    case v(String)
    case add(Expr, Expr)
    case mul(Expr, Expr)

    func eval(_ x: Int) -> Int {
        switch self {
        case .num(let n): return n
        case .v: return x
        case .add(let a, let b): return a.eval(x) + b.eval(x)
        case .mul(let a, let b): return a.eval(x) * b.eval(x)
        }
    }

    func simplified() -> Expr {
        switch self {
        case .add(let a, let b):
            let l = a.simplified()
            let r = b.simplified()
            switch (copy l, copy r) {
            case (.num(0), _): return r
            case (_, .num(0)): return l
            case (.num(let p), .num(let q)): return .num(p + q)
            default: return .add(l, r)
            }
        case .mul(let a, let b):
            let l = a.simplified()
            let r = b.simplified()
            switch (copy l, copy r) {
            case (.num(0), _), (_, .num(0)): return .num(0)
            case (.num(1), _): return r
            case (_, .num(1)): return l
            case (.num(let p), .num(let q)): return .num(p * q)
            default: return .mul(l, r)
            }
        default:
            return self
        }
    }

    var text: String {
        switch self {
        case .num(let n): return n < 0 ? "(\(n))" : "\(n)"
        case .v(let name): return name
        case .add(let a, let b): return "(\(a.text) + \(b.text))"
        case .mul(let a, let b): return "\(a.text) * \(b.text)"
        }
    }

    var size: Int {
        switch self {
        case .num, .v: return 1
        case .add(let a, let b), .mul(let a, let b): return 1 + a.size + b.size
        }
    }
}

let x = Expr.v("x")
let e1 = Expr.add(.mul(.num(1), copy x), .mul(.num(0), .v("y")))
let e2 = Expr.mul(.add(.num(2), .num(3)), .add(copy x, .num(0)))
let e3 = Expr.add(.mul(copy x, copy x), .add(.num(-4), .num(4)))
for e in [e1, e2, e3] {
    let s = e.simplified()
    print(e.text, "=>", s.text)
    print(e.size, s.size, e.eval(3), s.eval(3))
}
