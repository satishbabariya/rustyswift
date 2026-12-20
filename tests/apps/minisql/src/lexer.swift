enum Token: Equatable, CustomStringConvertible {
    case keyword(String)
    case ident(String)
    case number(Double)
    case string(String)
    case symbol(String)
    case end

    var description: String {
        switch self {
        case .keyword(let k): return k
        case .ident(let n): return n
        case .number(let d): return formatNumber(d)
        case .string(let s): return "'\(s)'"
        case .symbol(let s): return s
        case .end: return "end of input"
        }
    }
}

let keywords: Set<String> = [
    "SELECT", "FROM", "WHERE", "AND", "OR", "NOT", "GROUP", "BY", "ORDER", "ASC", "DESC",
    "LIMIT", "AS", "COUNT", "SUM", "AVG", "MIN", "MAX", "NULL", "IS", "LIKE",
]

struct SQLError: Error, CustomStringConvertible {
    let message: String
    let offset: Int
    var description: String { "error at \(offset): \(message)" }
}

struct Lexer {
    private let chars: [Character]
    private var pos = 0

    init(_ text: String) { chars = Array(text) }

    mutating func tokens() throws(SQLError) -> [(Token, Int)] {
        var out: [(Token, Int)] = []
        while true {
            skipSpace()
            let start = pos
            guard pos < chars.count else {
                out.append((.end, pos))
                return out
            }
            let c = chars[pos]
            if c.isLetter || c == "_" {
                var word = ""
                while pos < chars.count, chars[pos].isLetter || chars[pos].isNumber || chars[pos] == "_" {
                    word.append(chars[pos])
                    pos += 1
                }
                let upper = word.uppercased()
                out.append((keywords.contains(upper) ? .keyword(upper) : .ident(word), start))
            } else if c.isNumber {
                var text = ""
                while pos < chars.count, chars[pos].isNumber || chars[pos] == "." {
                    text.append(chars[pos])
                    pos += 1
                }
                guard let d = Double(text) else { throw SQLError(message: "bad number \(text)", offset: start) }
                out.append((.number(d), start))
            } else if c == "'" {
                pos += 1
                var s = ""
                while pos < chars.count, chars[pos] != "'" {
                    s.append(chars[pos])
                    pos += 1
                }
                guard pos < chars.count else { throw SQLError(message: "unterminated string", offset: start) }
                pos += 1
                out.append((.string(s), start))
            } else {
                let two = pos + 1 < chars.count ? String(chars[pos...pos + 1]) : ""
                if ["<=", ">=", "!=", "<>"].contains(two) {
                    out.append((.symbol(two == "<>" ? "!=" : two), start))
                    pos += 2
                } else if "=<>*,()+-/%".contains(c) {
                    out.append((.symbol(String(c)), start))
                    pos += 1
                } else {
                    throw SQLError(message: "unexpected character \(c)", offset: start)
                }
            }
        }
    }

    private mutating func skipSpace() {
        while pos < chars.count, chars[pos].isWhitespace { pos += 1 }
    }
}

func formatNumber(_ d: Double) -> String {
    if d == d.rounded() && abs(d) < 1e12 { return String(Int(d)) }
    let scaled = (d * 100).rounded() / 100
    return "\(scaled)"
}
