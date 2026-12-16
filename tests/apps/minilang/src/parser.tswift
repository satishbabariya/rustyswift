/// Statements by recursive descent, expressions by precedence climbing.
struct Parser {
    private let tokens: [Token]
    private var pos = 0

    init(_ tokens: [Token]) {
        self.tokens = tokens
    }

    private var peek: Tok { tokens[pos].tok }
    private var line: Int { tokens[pos].line }

    private mutating func advance() -> Tok {
        let t = tokens[pos].tok
        if pos < tokens.count - 1 { pos += 1 }
        return t
    }

    private func isOp(_ s: String) -> Bool { peek == .op(s) }
    private func isKeyword(_ s: String) -> Bool { peek == .keyword(s) }

    private mutating func expect(_ s: String) throws(LangError) {
        if peek != .op(copy s) && peek != .keyword(copy s) { throw LangError(line: line, message: "expected `\(s)`, found \(describe(peek))") }
        _ = advance()
    }

    private func describe(_ t: Tok) -> String {
        switch t {
        case .number(let v): return "number \(v)"
        case .string: return "a string"
        case .ident(let n): return "`\(n)`"
        case .keyword(let k): return "`\(k)`"
        case .op(let o): return "`\(o)`"
        case .eof: return "end of input"
        }
    }

    private mutating func identifier() throws(LangError) -> String {
        if case .ident(let n) = peek {
            _ = advance()
            return n
        }
        throw LangError(line: line, message: "expected a name, found \(describe(peek))")
    }

    mutating func program() throws(LangError) -> [Stmt] {
        var out: [Stmt] = []
        while peek != .eof { out.append(try statement()) }
        return out
    }

    private mutating func block() throws(LangError) -> [Stmt] {
        try expect("{")
        var out: [Stmt] = []
        while !isOp("}") {
            if peek == .eof { throw LangError(line: line, message: "missing `}`") }
            out.append(try statement())
        }
        _ = advance()
        return out
    }

    private mutating func statement() throws(LangError) -> Stmt {
        let l = line
        if isKeyword("let") {
            _ = advance()
            let name = try identifier()
            try expect("=")
            let v = try expression(0)
            try expect(";")
            return .letDecl(name, v)
        }
        if isKeyword("fn") {
            _ = advance()
            let name = try identifier()
            let params = try parameters()
            return .function(name, params, try block())
        }
        if isKeyword("if") {
            _ = advance()
            let cond = try expression(0)
            let then = try block()
            var other: [Stmt] = []
            if isKeyword("else") {
                _ = advance()
                other = isKeyword("if") ? [try statement()] : try block()
            }
            return .ifElse(cond, then, other)
        }
        if isKeyword("while") {
            _ = advance()
            let cond = try expression(0)
            return .whileLoop(cond, try block())
        }
        if isKeyword("return") {
            _ = advance()
            let v: Expr = isOp(";") ? .nilValue : try expression(0)
            try expect(";")
            return .returnStmt(v)
        }
        let e = try expression(0)
        if isOp("=") {
            _ = advance()
            let v = try expression(0)
            try expect(";")
            switch e {
            case .variable(let n, _): return .assign(n, v, line: l)
            case .index(let target, let i, _): return .setIndex(target, i, v, line: l)
            default: throw LangError(line: l, message: "cannot assign to this expression")
            }
        }
        try expect(";")
        return .expr(e)
    }

    private mutating func parameters() throws(LangError) -> [String] {
        try expect("(")
        var ps: [String] = []
        while !isOp(")") {
            ps.append(try identifier())
            if !isOp(")") { try expect(",") }
        }
        _ = advance()
        return ps
    }

    private func precedence(_ t: Tok) -> Int? {
        switch t {
        case .keyword("or"): return 1
        case .keyword("and"): return 2
        case .op("==") , .op("!="): return 3
        case .op("<"), .op("<="), .op(">"), .op(">="): return 4
        case .op("+"), .op("-"): return 5
        case .op("*"), .op("/"), .op("%"): return 6
        default: return nil
        }
    }

    private mutating func expression(_ minPrec: Int) throws(LangError) -> Expr {
        var lhs = try unary()
        while let p = precedence(peek), p > minPrec {
            let l = line
            let op: String
            switch advance() {
            case .op(let o): op = o
            case .keyword(let k): op = k
            default: op = "?"
            }
            let rhs = try expression(p)
            lhs = .binary(op, lhs, rhs, line: l)
        }
        return lhs
    }

    private mutating func unary() throws(LangError) -> Expr {
        let l = line
        if isOp("-") {
            _ = advance()
            return .unary("-", try unary(), line: l)
        }
        if isKeyword("not") {
            _ = advance()
            return .unary("not", try unary(), line: l)
        }
        return try postfix()
    }

    private mutating func postfix() throws(LangError) -> Expr {
        var e = try primary()
        while true {
            let l = line
            if isOp("(") {
                _ = advance()
                var args: [Expr] = []
                while !isOp(")") {
                    args.append(try expression(0))
                    if !isOp(")") { try expect(",") }
                }
                _ = advance()
                e = .call(e, args, line: l)
            } else if isOp("[") {
                _ = advance()
                let i = try expression(0)
                try expect("]")
                e = .index(e, i, line: l)
            } else {
                return e
            }
        }
    }

    private mutating func primary() throws(LangError) -> Expr {
        let l = line
        switch advance() {
        case .number(let v): return .number(v)
        case .string(let s): return .string(s)
        case .keyword("true"): return .bool(true)
        case .keyword("false"): return .bool(false)
        case .keyword("nil"): return .nilValue
        case .keyword("fn"):
            let ps = try parameters()
            return .lambda(ps, try block())
        case .ident(let n): return .variable(n, line: l)
        case .op("("):
            let e = try expression(0)
            try expect(")")
            return e
        case .op("["):
            var items: [Expr] = []
            while !isOp("]") {
                items.append(try expression(0))
                if !isOp("]") { try expect(",") }
            }
            _ = advance()
            return .list(items)
        case let t:
            throw LangError(line: l, message: "unexpected \(describe(t))")
        }
    }
}
