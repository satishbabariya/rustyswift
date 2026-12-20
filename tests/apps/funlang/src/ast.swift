/// The syntax tree. Expressions nest, so the enum is `indirect`.
indirect enum Expr: CustomStringConvertible {
    case number(Double)
    case string(String)
    case bool(Bool)
    case null
    case variable(String)
    case unary(String, Expr)
    case binary(String, Expr, Expr)
    case call(Expr, [Expr])
    case lambda([String], Expr)
    case cond(Expr, Expr, Expr)
    case block([Stmt], Expr?)

    var description: String {
        switch self {
        case .number(let n): return formatNumber(n)
        case .string(let s): return "\"\(s)\""
        case .bool(let b): return "\(b)"
        case .null: return "nil"
        case .variable(let v): return v
        case let .unary(op, e): return "(\(op) \(e))"
        case let .binary(op, l, r): return "(\(op) \(l) \(r))"
        case let .call(f, args): return "(call \(f)\(args.map { " \($0)" }.joined()))"
        case let .lambda(ps, body): return "(fn [\(ps.joined(separator: " "))] \(body))"
        case let .cond(c, t, e): return "(if \(c) \(t) \(e))"
        case let .block(stmts, result):
            let parts = stmts.map { $0.description } + (result.map { [$0.description] } ?? [])
            return "{\(parts.joined(separator: "; "))}"
        }
    }
}

enum Stmt: CustomStringConvertible {
    case define(String, Expr)
    case assign(String, Expr)
    case expr(Expr)

    var description: String {
        switch self {
        case let .define(n, e): return "let \(n) = \(e)"
        case let .assign(n, e): return "\(n) = \(e)"
        case .expr(let e): return e.description
        }
    }
}

func formatNumber(_ n: Double) -> String {
    if n == n.rounded() && abs(n) < 1e15 {
        return String(Int(n))
    }
    return String(n)
}
