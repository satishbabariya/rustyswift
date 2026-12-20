indirect enum Expr: CustomStringConvertible {
    case column(String)
    case literal(Value)
    case unary(String, Expr)
    case binary(String, Expr, Expr)
    case aggregate(String, Expr?)
    case isNull(Expr, negated: Bool)

    var description: String {
        switch self {
        case .column(let c): return c
        case .literal(let v): return v.sqlText
        case let .unary(op, e): return "\(op) \(e)"
        case let .binary(op, l, r): return "(\(l) \(op) \(r))"
        case .aggregate(let f, nil): return "\(f)(*)"
        case let .aggregate(f, .some(e)): return "\(f)(\(e))"
        case let .isNull(e, negated): return "\(e) IS \(negated ? "NOT " : "")NULL"
        }
    }

    var hasAggregate: Bool {
        switch self {
        case .aggregate: return true
        case .column, .literal: return false
        case .unary(_, let e), .isNull(let e, _): return e.hasAggregate
        case let .binary(_, l, r): return l.hasAggregate || r.hasAggregate
        }
    }
}

struct SelectItem {
    let expr: Expr
    let alias: String?
    var name: String { alias ?? expr.description }
}

struct Query {
    var items: [SelectItem] = []
    var star = false
    var table = ""
    var filter: Expr?
    var groupBy: [String] = []
    var orderBy: [(Expr, ascending: Bool)] = []
    var limit: Int?
}

/// A recursive-descent parser; precedence climbs from OR down to unary operators.
struct Parser {
    private let tokens: [(Token, Int)]
    private var i = 0

    init(_ tokens: [(Token, Int)]) { self.tokens = tokens }

    private var peek: Token { tokens[i].0 }
    private var offset: Int { tokens[i].1 }

    private mutating func advance() -> Token {
        let t = tokens[i].0
        if i < tokens.count - 1 { i += 1 }
        return t
    }

    private mutating func accept(_ t: Token) -> Bool {
        if peek == t {
            _ = advance()
            return true
        }
        return false
    }

    private mutating func expect(_ t: Token) throws(SQLError) {
        guard accept(t) else { throw SQLError(message: "expected \(t), found \(peek)", offset: offset) }
    }

    private mutating func identifier() throws(SQLError) -> String {
        if case .ident(let n) = peek {
            _ = advance()
            return n
        }
        throw SQLError(message: "expected a name, found \(peek)", offset: offset)
    }

    mutating func query() throws(SQLError) -> Query {
        var q = Query()
        try expect(.keyword("SELECT"))
        if accept(.symbol("*")) {
            q.star = true
        } else {
            repeat {
                let e = try expression()
                let alias: String? = accept(.keyword("AS")) ? try identifier() : nil
                q.items.append(SelectItem(expr: e, alias: alias))
            } while accept(.symbol(","))
        }
        try expect(.keyword("FROM"))
        q.table = try identifier()
        if accept(.keyword("WHERE")) { q.filter = try expression() }
        if accept(.keyword("GROUP")) {
            try expect(.keyword("BY"))
            repeat { q.groupBy.append(try identifier()) } while accept(.symbol(","))
        }
        if accept(.keyword("ORDER")) {
            try expect(.keyword("BY"))
            repeat {
                let e = try expression()
                let asc = accept(.keyword("DESC")) ? false : (accept(.keyword("ASC")) || true)
                q.orderBy.append((e, ascending: asc))
            } while accept(.symbol(","))
        }
        if accept(.keyword("LIMIT")) {
            guard case .number(let n) = advance() else { throw SQLError(message: "LIMIT needs a number", offset: offset) }
            q.limit = Int(n)
        }
        guard peek == .end else { throw SQLError(message: "unexpected \(peek)", offset: offset) }
        return q
    }

    mutating func expression() throws(SQLError) -> Expr { try or() }

    private mutating func or() throws(SQLError) -> Expr {
        var e = try and()
        while accept(.keyword("OR")) { e = .binary("OR", e, try and()) }
        return e
    }

    private mutating func and() throws(SQLError) -> Expr {
        var e = try not()
        while accept(.keyword("AND")) { e = .binary("AND", e, try not()) }
        return e
    }

    private mutating func not() throws(SQLError) -> Expr {
        if accept(.keyword("NOT")) { return .unary("NOT", try not()) }
        return try comparison()
    }

    private mutating func comparison() throws(SQLError) -> Expr {
        let l = try additive()
        if accept(.keyword("IS")) {
            let negated = accept(.keyword("NOT"))
            try expect(.keyword("NULL"))
            return .isNull(l, negated: negated)
        }
        if accept(.keyword("LIKE")) { return .binary("LIKE", l, try additive()) }
        for op in ["=", "!=", "<", "<=", ">", ">="] where accept(.symbol(op)) {
            return .binary(op, l, try additive())
        }
        return l
    }

    private mutating func additive() throws(SQLError) -> Expr {
        var e = try multiplicative()
        while true {
            if accept(.symbol("+")) { e = .binary("+", e, try multiplicative()) }
            else if accept(.symbol("-")) { e = .binary("-", e, try multiplicative()) }
            else { return e }
        }
    }

    private mutating func multiplicative() throws(SQLError) -> Expr {
        var e = try unary()
        while case .symbol(let s) = peek, ["*", "/", "%"].contains(s) {
            _ = advance()
            e = .binary(s, e, try unary())
        }
        return e
    }

    private mutating func unary() throws(SQLError) -> Expr {
        if accept(.symbol("-")) { return .unary("-", try unary()) }
        return try primary()
    }

    private mutating func primary() throws(SQLError) -> Expr {
        let at = offset
        switch advance() {
        case .number(let d): return .literal(.number(d))
        case .string(let s): return .literal(.text(s))
        case .keyword("NULL"): return .literal(.null)
        case .ident(let n): return .column(n)
        case .symbol("("):
            let e = try expression()
            try expect(.symbol(")"))
            return e
        case .keyword(let f) where ["COUNT", "SUM", "AVG", "MIN", "MAX"].contains(f):
            try expect(.symbol("("))
            if f == "COUNT" && accept(.symbol("*")) {
                try expect(.symbol(")"))
                return .aggregate(f, nil)
            }
            let arg = try expression()
            try expect(.symbol(")"))
            return .aggregate(f, arg)
        case let t:
            throw SQLError(message: "unexpected \(t)", offset: at)
        }
    }
}
