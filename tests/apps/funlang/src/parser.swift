struct ParseError: Error, CustomStringConvertible {
    let message: String
    let line: Int
    var description: String { "parse error on line \(line): \(message)" }
}

/// A recursive-descent parser, one function per precedence level.
struct Parser {
    private let tokens: [(Token, Int)]
    private var index = 0

    init(tokens: [(Token, Int)]) {
        self.tokens = tokens
    }

    private var current: Token { tokens[index].0 }
    private var line: Int { tokens[index].1 }

    private mutating func advance() -> Token {
        let t = current
        if index < tokens.count - 1 { index += 1 }
        return t
    }

    private mutating func expect(_ t: Token, _ what: String) throws {
        guard current == t else {
            throw ParseError(message: "expected \(what), found \(current)", line: line)
        }
        _ = advance()
    }

    private mutating func match(op: String) -> Bool {
        if case .op(let o) = current, o == op {
            _ = advance()
            return true
        }
        return false
    }

    private mutating func match(keyword: String) -> Bool {
        if current == .keyword(keyword) {
            _ = advance()
            return true
        }
        return false
    }

    mutating func program() throws -> [Stmt] {
        var stmts: [Stmt] = []
        while current != .eof {
            stmts.append(try statement())
            if current != .eof { try expect(.semicolon, "';'") }
        }
        return stmts
    }

    private mutating func statement() throws -> Stmt {
        if match(keyword: "let") {
            guard case .ident(let name) = advance() else {
                throw ParseError(message: "expected a name after 'let'", line: line)
            }
            try expect(.op("="), "'='")
            return .define(name, try expression())
        }
        if case .ident(let name) = current, index + 1 < tokens.count, tokens[index + 1].0 == .op("=") {
            index += 2
            return .assign(name, try expression())
        }
        return .expr(try expression())
    }

    mutating func expression() throws -> Expr {
        if match(keyword: "if") {
            let c = try expression()
            guard match(keyword: "then") else { throw ParseError(message: "expected 'then'", line: line) }
            let t = try expression()
            guard match(keyword: "else") else { throw ParseError(message: "expected 'else'", line: line) }
            return .cond(c, t, try expression())
        }
        if match(keyword: "fn") {
            try expect(.lparen, "'('")
            var params: [String] = []
            while case .ident(let p) = current {
                params.append(p)
                _ = advance()
                if current == .comma { _ = advance() }
            }
            try expect(.rparen, "')'")
            try expect(.op("->"), "'->'")
            return .lambda(params, try expression())
        }
        return try logical()
    }

    private mutating func logical() throws -> Expr {
        var e = try equality()
        while true {
            if match(keyword: "and") {
                e = .binary("and", e, try equality())
            } else if match(keyword: "or") {
                e = .binary("or", e, try equality())
            } else {
                return e
            }
        }
    }

    /// One left-associative level: operands from `next`, joined by any of `ops`.
    private mutating func level(_ ops: [String], _ next: (inout Parser) throws -> Expr) throws -> Expr {
        var e = try next(&self)
        while case .op(let o) = current, ops.contains(o) {
            _ = advance()
            e = .binary(o, e, try next(&self))
        }
        return e
    }

    private mutating func equality() throws -> Expr {
        try level(["==", "!="]) { try $0.comparison() }
    }

    private mutating func comparison() throws -> Expr {
        try level(["<", ">", "<=", ">="]) { try $0.term() }
    }

    private mutating func term() throws -> Expr {
        try level(["+", "-", "++"]) { try $0.factor() }
    }

    private mutating func factor() throws -> Expr {
        try level(["*", "/", "%"]) { try $0.unary() }
    }

    private mutating func unary() throws -> Expr {
        if match(op: "-") { return .unary("-", try unary()) }
        if match(keyword: "not") { return .unary("not", try unary()) }
        return try call()
    }

    private mutating func call() throws -> Expr {
        var e = try primary()
        while current == .lparen {
            _ = advance()
            var args: [Expr] = []
            while current != .rparen {
                args.append(try expression())
                if current == .comma { _ = advance() } else { break }
            }
            try expect(.rparen, "')'")
            e = .call(e, args)
        }
        return e
    }

    private mutating func primary() throws -> Expr {
        let l = line
        switch advance() {
        case .number(let n): return .number(n)
        case .string(let s): return .string(s)
        case .ident(let name): return .variable(name)
        case .keyword("true"): return .bool(true)
        case .keyword("false"): return .bool(false)
        case .keyword("nil"): return .null
        case .lparen:
            let e = try expression()
            try expect(.rparen, "')'")
            return e
        case .lbrace:
            var stmts: [Stmt] = []
            var result: Expr? = nil
            while current != .rbrace {
                let s = try statement()
                if current == .semicolon {
                    _ = advance()
                    stmts.append(s)
                } else if case .expr(let e) = s {
                    result = e
                    break
                } else {
                    stmts.append(s)
                    break
                }
            }
            try expect(.rbrace, "'}'")
            return .block(stmts, result)
        case let t:
            throw ParseError(message: "unexpected \(t)", line: l)
        }
    }
}
