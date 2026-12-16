// Ownership: the functions borrow the tree; parts reused in a new tree are passed as `copy` (valid Swift 5.9+).
// A recursive indirect enum for arithmetic expressions with variables: evaluation with an
// environment, simplification rules with nested patterns, derivative, and printing.
indirect enum Expr {
    case num(Int)
    case variable(String)
    case add(Expr, Expr)
    case mul(Expr, Expr)
    case neg(Expr)
    case pow(Expr, Int)
}

func show(_ e: borrowing Expr) -> String {
    switch e {
    case .num(let n): return n < 0 ? "(\(n))" : "\(n)"
    case .variable(let v): return copy v
    case let .add(a, .neg(b)): return "(\(show(a)) - \(show(b)))"
    case let .add(a, b): return "(\(show(a)) + \(show(b)))"
    case let .mul(a, b): return "\(show(a))*\(show(b))"
    case .neg(let a): return "-\(show(a))"
    case let .pow(a, n): return "\(show(a))^\(n)"
    }
}

func eval(_ e: borrowing Expr, _ env: borrowing [String: Int]) -> Int? {
    switch e {
    case .num(let n):
        return n
    case .variable(let v):
        return env[copy v]
    case let .add(a, b):
        guard let x = eval(a, env), let y = eval(b, env) else { return nil }
        return x + y
    case let .mul(a, b):
        guard let x = eval(a, env), let y = eval(b, env) else { return nil }
        return x * y
    case .neg(let a):
        return eval(a, env).map { -$0 }
    case let .pow(a, n):
        guard let x = eval(a, env) else { return nil }
        var r = 1
        for _ in 0..<n {
            r *= x
        }
        return r
    }
}

func simplify(_ e: borrowing Expr) -> Expr {
    switch e {
    case let .add(a, b):
        switch (simplify(a), simplify(b)) {
        case (.num(0), let y): return y
        case (let x, .num(0)): return x
        case let (.num(x), .num(y)): return .num(x + y)
        case let (x, y): return .add(x, y)
        }
    case let .mul(a, b):
        switch (simplify(a), simplify(b)) {
        case (.num(0), _), (_, .num(0)): return .num(0)
        case (.num(1), let y): return y
        case (let x, .num(1)): return x
        case let (.num(x), .num(y)): return .num(x * y)
        case let (x, y): return .mul(x, y)
        }
    case .neg(.neg(let a)):
        return simplify(a)
    case .neg(let a):
        if case .num(let n) = simplify(a) {
            return .num(-n)
        }
        return .neg(simplify(a))
    case let .pow(a, n) where n == 0:
        _ = a
        return .num(1)
    case let .pow(a, 1):
        return simplify(a)
    case let .pow(a, n):
        return .pow(simplify(a), n)
    default:
        return copy e
    }
}

func derive(_ e: borrowing Expr, _ x: String) -> Expr {
    switch e {
    case .num:
        return .num(0)
    case .variable(let v):
        return .num(v == x ? 1 : 0)
    case let .add(a, b):
        return .add(derive(a, copy x), derive(b, x))
    case let .mul(a, b):
        return .add(.mul(derive(a, copy x), copy b), .mul(copy a, derive(b, x)))
    case .neg(let a):
        return .neg(derive(a, x))
    case let .pow(a, n):
        return .mul(.mul(.num(n), .pow(copy a, n - 1)), derive(a, x))
    }
}

let x = Expr.variable("x")
let y = Expr.variable("y")
let f = Expr.add(.mul(.num(3), .pow(copy x, 2)), .add(.neg(.mul(.num(2), copy y)), .num(7)))
let env = ["x": 4, "y": 5]
print(show(f))
print(eval(f, env)!, eval(f, ["x": 1]) == nil)
let df = derive(f, "x")
print(show(df))
print(show(simplify(df)), eval(df, env)!)
print(show(simplify(.add(.num(0), .mul(.num(1), .neg(.neg(y)))))))
print(show(simplify(.mul(.add(.num(2), .num(3)), .pow(x, 0)))))
print(show(simplify(.neg(.add(.num(2), .num(-9))))))
