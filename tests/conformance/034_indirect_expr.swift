// An indirect enum expression tree with an evaluator and a printer.
indirect enum Expr {
    case num(Int)
    case add(Expr, Expr)
    case mul(Expr, Expr)
    case neg(Expr)
}

func eval(_ e: Expr) -> Int {
    switch e {
    case .num(let n): return n
    case .add(let a, let b): return eval(a) + eval(b)
    case .mul(let a, let b): return eval(a) * eval(b)
    case .neg(let a): return -eval(a)
    }
}

func show(_ e: Expr) -> String {
    switch e {
    case .num(let n): return n < 0 ? "(\(n))" : "\(n)"
    case .add(let a, let b): return "(\(show(a)) + \(show(b)))"
    case .mul(let a, let b): return "\(show(a)) * \(show(b))"
    case .neg(let a): return "-\(show(a))"
    }
}

// Ownership: Swift copies here; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    let e = Expr.mul(.add(.num(2), .num(3)), .neg(.num(4)))
    print(show(copy e))
    print(eval(e))
    let big = Expr.add(.mul(.num(6), .num(7)), .add(.num(-1), .num(1)))
    print(show(copy big), "=", eval(big))
}

run()
