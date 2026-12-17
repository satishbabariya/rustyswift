struct ParseError: Error, CustomStringConvertible {
    let message: String
    var description: String { message }
}

/// expr    := 'let' name '=' expr 'in' expr | 'if' expr 'then' expr 'else' expr
///          | 'fn' '(' names ')' '->' expr | compare
/// compare := sum (('==' | '<=' | '<') sum)?
/// sum     := product (('+' | '-') product)*
/// product := unary (('*' | '/' | '%') unary)*
/// unary   := '-' unary | call
/// call    := atom ('(' args ')')*
final class Parser {
    private let tokens: [Token]
    private var pos = 0

    init(tokens: [Token]) {
        self.tokens = tokens
    }

    private var current: Token { tokens[pos] }

    private func advance() {
        if pos < tokens.count - 1 { pos += 1 }
    }

    private func expect(_ token: Token) throws(ParseError) {
        guard current == token else {
            throw ParseError(message: "expected \(token), found \(current)")
        }
        advance()
    }

    private func name() throws(ParseError) -> String {
        guard case .name(let n) = current else {
            throw ParseError(message: "expected a name, found \(current)")
        }
        advance()
        return n
    }

    func parseProgram() throws(ParseError) -> Node {
        let e = try expr()
        guard current == .end else {
            throw ParseError(message: "unexpected \(current) after expression")
        }
        return e
    }

    func expr() throws(ParseError) -> Node {
        switch current {
        case .keyword("let"):
            advance()
            let n = try name()
            try expect(.op("="))
            let value = try expr()
            try expect(.keyword("in"))
            return LetIn(n, value, try expr())
        case .keyword("if"):
            advance()
            let c = try expr()
            try expect(.keyword("then"))
            let t = try expr()
            try expect(.keyword("else"))
            return IfThen(c, t, try expr())
        case .keyword("fn"):
            advance()
            try expect(.lparen)
            var params: [String] = []
            if current != .rparen {
                params.append(try name())
                while current == .comma {
                    advance()
                    params.append(try name())
                }
            }
            try expect(.rparen)
            try expect(.arrow)
            return Lambda(params, try expr())
        default:
            return try compare()
        }
    }

    private func compare() throws(ParseError) -> Node {
        let left = try sum()
        switch current {
        case .equalEqual:
            advance()
            return Binary("==", left, try sum())
        case .lessEqual:
            advance()
            return Binary("<=", left, try sum())
        case .op("<"):
            advance()
            return Binary("<", left, try sum())
        default:
            return left
        }
    }

    private func sum() throws(ParseError) -> Node {
        var left = try product()
        while case .op(let c) = current, c == "+" || c == "-" {
            advance()
            left = Binary(String(c), left, try product())
        }
        return left
    }

    private func product() throws(ParseError) -> Node {
        var left = try unary()
        while case .op(let c) = current, c == "*" || c == "/" || c == "%" {
            advance()
            left = Binary(String(c), left, try unary())
        }
        return left
    }

    private func unary() throws(ParseError) -> Node {
        if current == .op("-") {
            advance()
            return Negate(try unary())
        }
        return try call()
    }

    private func call() throws(ParseError) -> Node {
        var node = try atom()
        while current == .lparen {
            advance()
            var args: [Node] = []
            if current != .rparen {
                args.append(try expr())
                while current == .comma {
                    advance()
                    args.append(try expr())
                }
            }
            try expect(.rparen)
            node = Call(node, args)
        }
        return node
    }

    private func atom() throws(ParseError) -> Node {
        switch current {
        case .number(let n):
            advance()
            return Literal(n)
        case .name(let n):
            advance()
            return Variable(n)
        case .lparen:
            advance()
            let e = try expr()
            try expect(.rparen)
            return e
        default:
            throw ParseError(message: "unexpected \(current)")
        }
    }
}
