indirect enum Expr: CustomStringConvertible {
    case num(Double)
    case variable(String)
    case binary(Character, Expr, Expr)
    case call(String, [Expr])
    var description: String {
        switch self {
        case .num(let v): return v == v.rounded() ? String(Int(v)) : String(v)
        case .variable(let n): return n
        case let .binary(op, l, r): return "(\(l) \(op) \(r))"
        case let .call(f, args): return "\(f)(\(args.map(\.description).joined(separator: ", ")))"
        }
    }
}
enum ParseError: Error { case unexpected(String, at: Int), end }
struct Lexer {
    let chars: [Character]
    var pos = 0
    init(_ s: String) { chars = Array(s) }
    mutating func skipSpaces() { while pos < chars.count, chars[pos].isWhitespace { pos += 1 } }
    mutating func peek() -> Character? { skipSpaces(); return pos < chars.count ? chars[pos] : nil }
    mutating func next() -> Character? { let c = peek(); if c != nil { pos += 1 }; return c }
    mutating func number() -> Double {
        let start = pos
        while pos < chars.count, chars[pos].isNumber || chars[pos] == "." { pos += 1 }
        return Double(String(chars[start..<pos]))!
    }
    mutating func ident() -> String {
        let start = pos
        while pos < chars.count, chars[pos].isLetter { pos += 1 }
        return String(chars[start..<pos])
    }
}
struct Parser {
    var lx: Lexer
    static let prec: [Character: Int] = ["+": 1, "-": 1, "*": 2, "/": 2, "^": 3]
    mutating func parse() throws -> Expr {
        let e = try expr(0)
        if let c = lx.peek() { throw ParseError.unexpected(String(c), at: lx.pos) }
        return e
    }
    mutating func expr(_ minPrec: Int) throws -> Expr {
        var lhs = try atom()
        while let op = lx.peek(), let p = Parser.prec[op], p >= minPrec {
            _ = lx.next()
            let rhs = try expr(op == "^" ? p : p + 1)
            lhs = .binary(op, lhs, rhs)
        }
        return lhs
    }
    mutating func atom() throws -> Expr {
        guard let c = lx.peek() else { throw ParseError.end }
        if c.isNumber { return .num(lx.number()) }
        if c.isLetter {
            let name = lx.ident()
            if lx.peek() == "(" {
                _ = lx.next()
                var args: [Expr] = []
                if lx.peek() != ")" {
                    repeat { args.append(try expr(0)) } while lx.peek() == "," && lx.next() != nil
                }
                guard lx.next() == ")" else { throw ParseError.unexpected("missing )", at: lx.pos) }
                return .call(name, args)
            }
            return .variable(name)
        }
        if c == "(" {
            _ = lx.next()
            let e = try expr(0)
            guard lx.next() == ")" else { throw ParseError.unexpected("missing )", at: lx.pos) }
            return e
        }
        throw ParseError.unexpected(String(c), at: lx.pos)
    }
}
func eval(_ e: Expr, _ env: [String: Double]) -> Double? {
    switch e {
    case .num(let v): return v
    case .variable(let n): return env[n]
    case let .binary(op, l, r):
        guard let a = eval(l, env), let b = eval(r, env) else { return nil }
        switch op {
        case "+": return a + b
        case "-": return a - b
        case "*": return a * b
        case "/": return b == 0 ? nil : a / b
        default: return pow(a, b)
        }
    case let .call(f, args):
        let vs = args.compactMap { eval($0, env) }
        guard vs.count == args.count else { return nil }
        switch f {
        case "max": return vs.max()
        case "min": return vs.min()
        case "sqrt": return vs.first.map { $0.squareRoot() }
        default: return nil
        }
    }
}
let env = ["x": 3.0, "y": 4.0]
for src in ["1 + 2 * 3", "sqrt(x*x + y*y)", "2 ^ 3 ^ 2", "max(x, y, 10) / 4", "(1 + 2", "z + 1", "1 / 0", "3 $"] {
    var p = Parser(lx: Lexer(src))
    do {
        let e = try p.parse()
        if let v = eval(e, env) { print(e, "=", v) } else { print(e, "= undefined") }
    } catch ParseError.unexpected(let what, let at) {
        print("parse error: \(what) at \(at)")
    } catch {
        print("error: \(error)")
    }
}
