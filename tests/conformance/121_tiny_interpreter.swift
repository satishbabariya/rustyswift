// A tiny interpreter: tokenizer, recursive-descent parser producing indirect enums, and a
// tree-walking evaluator with variables, while/if blocks and runtime errors.
// Ownership: functions borrow the AST; strings used twice are passed as `copy` (valid Swift 5.9+).
enum Token: Equatable {
    case num(Int)
    case ident(String)
    case sym(String)
    case end
}

indirect enum Expr {
    case num(Int)
    case variable(String)
    case unary(String, Expr)
    case binary(String, Expr, Expr)
}

indirect enum Stmt {
    case letDecl(String, Expr)
    case assign(String, Expr)
    case printStmt(Expr)
    case ifStmt(Expr, [Stmt], [Stmt])
    case whileStmt(Expr, [Stmt])
}

enum LangError: Error {
    case unexpected(String)
    case undefined(String)
    case divideByZero
}

func tokenize(_ src: String) -> [Token] {
    var tokens: [Token] = []
    let chars = Array(src)
    var i = 0
    while i < chars.count {
        let c = chars[i]
        if c.isWhitespace {
            i += 1
        } else if c.isNumber {
            var n = 0
            while i < chars.count, let d = chars[i].wholeNumberValue {
                n = n * 10 + d
                i += 1
            }
            tokens.append(.num(n))
        } else if c.isLetter {
            var name = ""
            while i < chars.count && (chars[i].isLetter || chars[i].isNumber) {
                name.append(chars[i])
                i += 1
            }
            tokens.append(.ident(name))
        } else {
            let two = i + 1 < chars.count ? String([c, chars[i + 1]]) : ""
            if ["==", "!=", "<=", ">="].contains(two) {
                tokens.append(.sym(two))
                i += 2
            } else {
                tokens.append(.sym(String(c)))
                i += 1
            }
        }
    }
    tokens.append(.end)
    return tokens
}

struct Parser {
    var tokens: [Token]
    var pos = 0

    var current: Token { tokens[pos] }

    mutating func expect(_ s: String) throws {
        guard current == .sym(copy s) else {
            throw LangError.unexpected("expected \(s)")
        }
        pos += 1
    }

    mutating func program() throws -> [Stmt] {
        var out: [Stmt] = []
        while current != .end && current != .sym("}") {
            out.append(try statement())
        }
        return out
    }

    mutating func block() throws -> [Stmt] {
        try expect("{")
        let body = try program()
        try expect("}")
        return body
    }

    mutating func statement() throws -> Stmt {
        guard case .ident(let word) = current else {
            throw LangError.unexpected("statement")
        }
        pos += 1
        switch word {
        case "let":
            guard case .ident(let name) = current else { throw LangError.unexpected("name") }
            pos += 1
            try expect("=")
            let e = try expression()
            try expect(";")
            return .letDecl(name, e)
        case "print":
            let e = try expression()
            try expect(";")
            return .printStmt(e)
        case "if":
            let cond = try expression()
            let then = try block()
            var otherwise: [Stmt] = []
            if current == .ident("else") {
                pos += 1
                otherwise = try block()
            }
            return .ifStmt(cond, then, otherwise)
        case "while":
            let cond = try expression()
            return .whileStmt(cond, try block())
        default:
            try expect("=")
            let e = try expression()
            try expect(";")
            return .assign(word, e)
        }
    }

    mutating func expression() throws -> Expr {
        var lhs = try additive()
        while case .sym(let op) = current, ["<", ">", "==", "!=", "<=", ">="].contains(op) {
            pos += 1
            lhs = .binary(op, lhs, try additive())
        }
        return lhs
    }

    mutating func additive() throws -> Expr {
        var lhs = try term()
        while case .sym(let op) = current, op == "+" || op == "-" {
            pos += 1
            lhs = .binary(op, lhs, try term())
        }
        return lhs
    }

    mutating func term() throws -> Expr {
        var lhs = try factor()
        while case .sym(let op) = current, op == "*" || op == "/" || op == "%" {
            pos += 1
            lhs = .binary(op, lhs, try factor())
        }
        return lhs
    }

    mutating func factor() throws -> Expr {
        let t = current
        pos += 1
        switch t {
        case .num(let n): return .num(n)
        case .ident(let name): return .variable(name)
        case .sym("-"): return .unary("-", try factor())
        case .sym("("):
            let e = try expression()
            try expect(")")
            return e
        default: throw LangError.unexpected("factor")
        }
    }
}

struct Interpreter {
    var env: [String: Int] = [:]
    var output: [String] = []

    func eval(_ e: borrowing Expr) throws -> Int {
        switch e {
        case .num(let n):
            return n
        case .variable(let name):
            guard let v = env[copy name] else { throw LangError.undefined(copy name) }
            return v
        case .unary(_, let inner):
            return try -eval(inner)
        case .binary(let op, let l, let r):
            let a = try eval(l)
            let b = try eval(r)
            switch op {
            case "+": return a + b
            case "-": return a - b
            case "*": return a * b
            case "/", "%":
                if b == 0 { throw LangError.divideByZero }
                return op == "/" ? a / b : a % b
            case "<": return a < b ? 1 : 0
            case ">": return a > b ? 1 : 0
            case "<=": return a <= b ? 1 : 0
            case ">=": return a >= b ? 1 : 0
            case "==": return a == b ? 1 : 0
            default: return a != b ? 1 : 0
            }
        }
    }

    mutating func run(_ stmts: borrowing [Stmt]) throws {
        for i in 0..<stmts.count {
            switch stmts[i] {
            case .letDecl(let name, let e):
                env[name] = try eval(e)
            case .assign(let name, let e):
                guard env[copy name] != nil else { throw LangError.undefined(name) }
                env[name] = try eval(e)
            case .printStmt(let e):
                output.append(String(try eval(e)))
            case .ifStmt(let c, let a, let b):
                try run(try eval(c) != 0 ? a : b)
            case .whileStmt(let c, let body):
                while try eval(c) != 0 {
                    try run(body)
                }
            }
        }
    }
}

let source = """
let n = 10; let a = 0; let b = 1; let i = 0;
while i < n { let t = a + b; a = b; b = t; i = i + 1; }
print a;
if a > 50 { print 1; } else { print 0; }
let f = 1; let k = 5;
while k > 0 { f = f * k; k = k - 1; }
print f;
print (2 + 3) * 4 - 10 / 3;
print -7 % 3;
print 3 >= 3 == 1;
"""
let programs = [source, "let x = 1; print x / (x - 1);", "print y + 1;", "let z = 2; z = z * ;", "q = 4;"]
for p in programs {
    var parser = Parser(tokens: tokenize(p))
    var interp = Interpreter()
    do {
        let stmts = try parser.program()
        try interp.run(stmts)
        print(interp.output.joined(separator: " "))
    } catch LangError.undefined(let name) {
        print("error: undefined variable \(name)")
    } catch LangError.unexpected(let what) {
        print("syntax error: \(what) at token \(parser.pos)")
    } catch {
        print("runtime error: \(error)")
    }
}
