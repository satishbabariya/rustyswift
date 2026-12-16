indirect enum Expr {
    case num(Int)
    case neg(Expr)
    case add(Expr, Expr)
    case mul(lhs: Expr, rhs: Expr)

    var isDoubleNeg: Bool {
        if case .neg(.neg(_)) = self { return true }
        return false
    }
    func simplified() -> Expr {
        switch self {
        case .neg(.neg(let inner)): return inner.simplified()
        case .add(.num(0), let x), .add(let x, .num(0)): return x.simplified()
        case .mul(lhs: .num(1), rhs: let x): return x.simplified()
        case .mul(lhs: .num(0), rhs: _): return .num(0)
        case .add(.neg(.num(let a)), .num(let b)) where a == b: return .num(0)
        default: return self
        }
    }
}
func show(_ e: Expr) -> String {
    switch e {
    case .num(let n): return "\(n)"
    case .neg(let x): return "-(\(show(x)))"
    case .add(let a, let b): return "\(show(a)) + \(show(b))"
    case .mul(let a, let b): return "\(show(a)) * \(show(b))"
    }
}
let exprs: [Expr] = [
    .neg(.neg(.num(4))),
    .add(.num(0), .num(7)),
    .mul(lhs: .num(1), rhs: .add(.num(2), .num(0))),
    .mul(lhs: .num(0), rhs: .num(9)),
    .add(.neg(.num(3)), .num(3)),
    .add(.neg(.num(3)), .num(4)),
]
for e in exprs {
    print(show(copy e), "=>", show(e.simplified()), e.isDoubleNeg)
}
let e = Expr.neg(.neg(.neg(.num(1))))
if case .neg(.neg(.neg(let x))) = e { print("triple", show(x)) }
