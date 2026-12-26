// Tokenizer + recursive descent parser + interpreter
enum Token: Equatable {
    case num(Double), ident(String), op(Character), lparen, rparen, let_, eq, semi
}
struct Lexer {
    let chars: [Character]
    var i = 0
    init(_ s: String) { chars = Array(s) }
    mutating func tokens() throws -> [Token] {
        var out: [Token] = []
        while i < chars.count {
            let c = chars[i]
            if c.isWhitespace { i += 1; continue }
            if c.isNumber || c == "." {
                var s = ""
                while i < chars.count, chars[i].isNumber || chars[i] == "." { s.append(chars[i]); i += 1 }
                guard let d = Double(s) else { throw ParseError.badNumber(s) }
                out.append(.num(d)); continue
            }
            if c.isLetter {
                var s = ""
                while i < chars.count, chars[i].isLetter || chars[i].isNumber { s.append(chars[i]); i += 1 }
                out.append(s == "let" ? .let_ : .ident(s)); continue
            }
            switch c {
            case "+", "-", "*", "/", "^": out.append(.op(c))
            case "(": out.append(.lparen)
            case ")": out.append(.rparen)
            case "=": out.append(.eq)
            case ";": out.append(.semi)
            default: throw ParseError.unexpected(c)
            }
            i += 1
        }
        return out
    }
}
enum ParseError: Error, CustomStringConvertible {
    case badNumber(String), unexpected(Character), expected(String), undefined(String)
    var description: String {
        switch self {
        case .badNumber(let s): return "bad number '\(s)'"
        case .unexpected(let c): return "unexpected '\(c)'"
        case .expected(let s): return "expected \(s)"
        case .undefined(let s): return "undefined \(s)"
        }
    }
}
indirect enum Node {
    case num(Double), variable(String), binary(Character, Node, Node), neg(Node)
}
struct Parser {
    var toks: [Token]; var pos = 0
    var peek: Token? { pos < toks.count ? toks[pos] : nil }
    mutating func advance() -> Token? { defer { pos += 1 }; return peek }
    static let prec: [Character: (Int, Bool)] = ["+": (1, false), "-": (1, false), "*": (2, false), "/": (2, false), "^": (3, true)]
    mutating func expr(_ minPrec: Int = 0) throws -> Node {
        var lhs = try unary()
        while case .op(let o)? = peek, let (p, right) = Parser.prec[o], p >= minPrec {
            _ = advance()
            let rhs = try expr(right ? p : p + 1)
            lhs = .binary(o, lhs, rhs)
        }
        return lhs
    }
    mutating func unary() throws -> Node {
        if case .op("-")? = peek { _ = advance(); return .neg(try unary()) }
        return try primary()
    }
    mutating func primary() throws -> Node {
        switch advance() {
        case .num(let d)?: return .num(d)
        case .ident(let s)?: return .variable(s)
        case .lparen?:
            let e = try expr()
            guard advance() == .rparen else { throw ParseError.expected(")") }
            return e
        default: throw ParseError.expected("operand")
        }
    }
}
func eval(_ n: Node, _ env: [String: Double]) throws -> Double {
    switch n {
    case .num(let d): return d
    case .variable(let v):
        guard let x = env[v] else { throw ParseError.undefined(v) }
        return x
    case .neg(let e): return -(try eval(e, env))
    case let .binary(o, a, b):
        let x = try eval(a, env), y = try eval(b, env)
        switch o {
        case "+": return x + y
        case "-": return x - y
        case "*": return x * y
        case "/": return x / y
        default:
            var r = 1.0
            for _ in 0..<Int(y) { r *= x }
            return r
        }
    }
}
func run(_ src: String) -> String {
    do {
        var lx = Lexer(src)
        let toks = try lx.tokens()
        var env: [String: Double] = [:]
        var results: [String] = []
        for stmt in toks.split(separator: .semi) {
            var s = Array(stmt)
            if s.first == .let_, case .ident(let name)? = s.dropFirst().first, s.count > 2, s[2] == .eq {
                var p = Parser(toks: Array(s[3...]))
                env[name] = try eval(try p.expr(), env)
                s = []
            } else {
                var p = Parser(toks: s)
                results.append(String(try eval(try p.expr(), env)))
            }
        }
        return results.joined(separator: ", ")
    } catch {
        return "error: \(error)"
    }
}
print(run("1 + 2 * 3"))
print(run("let x = 4; let y = x ^ 2 ^ 1; y - -x; (x + 1) * 2"))
print(run("2 ^ 3 ^ 2"))
print(run("1 + $"))
print(run("(1 + 2"))
print(run("z * 2"))
print(run("1..2"))
enum TT: Equatable { case a, b(Int), sep }
let xs: [TT] = [.a, .sep, .b(1), .a]
for part in xs.split(separator: .sep) {
    let s = Array(part)
    print(s.first == .a, part.first == .a, s.count)
}
