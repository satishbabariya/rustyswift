/// The tokens of the language.
enum Token: Equatable, CustomStringConvertible {
    case number(Double)
    case string(String)
    case ident(String)
    case keyword(String)
    case op(String)
    case lparen, rparen, lbrace, rbrace, comma, semicolon
    case eof

    var description: String {
        switch self {
        case .number(let n): return "number(\(n))"
        case .string(let s): return "string(\"\(s)\")"
        case .ident(let s): return "ident(\(s))"
        case .keyword(let k): return "keyword(\(k))"
        case .op(let o): return "op(\(o))"
        case .lparen: return "("
        case .rparen: return ")"
        case .lbrace: return "{"
        case .rbrace: return "}"
        case .comma: return ","
        case .semicolon: return ";"
        case .eof: return "<eof>"
        }
    }
}

struct LexError: Error, CustomStringConvertible {
    let message: String
    let line: Int
    var description: String { "lex error on line \(line): \(message)" }
}

let keywords: Set<String> = ["let", "fn", "if", "then", "else", "true", "false", "nil", "and", "or", "not"]

/// Splits source text into tokens, with the line each one starts on.
struct Lexer {
    private let chars: [Character]
    private var pos = 0
    private var line = 1

    init(_ source: String) {
        chars = Array(source)
    }

    private var current: Character? { pos < chars.count ? chars[pos] : nil }
    private func peek(_ offset: Int = 1) -> Character? {
        pos + offset < chars.count ? chars[pos + offset] : nil
    }

    mutating func tokenize() throws -> [(Token, Int)] {
        var out: [(Token, Int)] = []
        while let c = current {
            if c == "\n" {
                line += 1
                pos += 1
            } else if c.isWhitespace {
                pos += 1
            } else if c == "#" {
                while let d = current, d != "\n" { pos += 1 }
            } else if c.isNumber {
                out.append((number(), line))
            } else if c.isLetter || c == "_" {
                let word = identifier()
                out.append((keywords.contains(word) ? .keyword(word) : .ident(word), line))
            } else if c == "\"" {
                out.append((try string(), line))
            } else {
                out.append((try symbol(c), line))
            }
        }
        out.append((.eof, line))
        return out
    }

    private mutating func number() -> Token {
        var text = ""
        var seenDot = false
        while let c = current, c.isNumber || (c == "." && !seenDot && peek()?.isNumber == true) {
            if c == "." { seenDot = true }
            text.append(c)
            pos += 1
        }
        return .number(Double(text)!)
    }

    private mutating func identifier() -> String {
        var text = ""
        while let c = current, c.isLetter || c.isNumber || c == "_" {
            text.append(c)
            pos += 1
        }
        return text
    }

    private mutating func string() throws -> Token {
        pos += 1
        var text = ""
        while let c = current, c != "\"" {
            if c == "\\", let n = peek() {
                switch n {
                case "n": text.append("\n")
                case "t": text.append("\t")
                default: text.append(n)
                }
                pos += 2
                continue
            }
            if c == "\n" { line += 1 }
            text.append(c)
            pos += 1
        }
        guard current == "\"" else { throw LexError(message: "unterminated string", line: line) }
        pos += 1
        return .string(text)
    }

    private mutating func symbol(_ c: Character) throws -> Token {
        let two = peek().map { String(c) + String($0) } ?? ""
        if ["==", "!=", "<=", ">=", "->", "++"].contains(two) {
            pos += 2
            return .op(two)
        }
        pos += 1
        switch c {
        case "(": return .lparen
        case ")": return .rparen
        case "{": return .lbrace
        case "}": return .rbrace
        case ",": return .comma
        case ";": return .semicolon
        case "+", "-", "*", "/", "%", "<", ">", "=": return .op(String(c))
        default: throw LexError(message: "unexpected character '\(c)'", line: line)
        }
    }
}
