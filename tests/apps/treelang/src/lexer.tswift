enum Token: Equatable, CustomStringConvertible {
    case number(Int)
    case name(String)
    case op(Character)
    case arrow
    case equalEqual
    case lessEqual
    case keyword(String)
    case lparen, rparen, comma
    case end

    var description: String {
        switch self {
        case .number(let n): return "\(n)"
        case .name(let s): return copy s
        case .op(let c): return String(c)
        case .arrow: return "->"
        case .equalEqual: return "=="
        case .lessEqual: return "<="
        case .keyword(let k): return copy k
        case .lparen: return "("
        case .rparen: return ")"
        case .comma: return ","
        case .end: return "end of input"
        }
    }
}

struct LexError: Error, CustomStringConvertible {
    let message: String
    var description: String { message }
}

let keywords: Set<String> = ["let", "in", "if", "then", "else", "fn"]

func tokenize(_ source: borrowing String) throws(LexError) -> [Token] {
    var tokens: [Token] = []
    let chars = Array(source)
    var i = 0
    while i < chars.count {
        let c = chars[i]
        if c == " " || c == "\n" {
            i += 1
        } else if c.isNumber {
            var value = 0
            while i < chars.count, let d = chars[i].wholeNumberValue {
                value = value * 10 + d
                i += 1
            }
            tokens.append(.number(value))
        } else if c.isLetter {
            var word = ""
            while i < chars.count && (chars[i].isLetter || chars[i].isNumber) {
                word.append(chars[i])
                i += 1
            }
            tokens.append(keywords.contains(word) ? .keyword(word) : .name(word))
        } else if c == "-" && i + 1 < chars.count && chars[i + 1] == ">" {
            tokens.append(.arrow)
            i += 2
        } else if c == "=" && i + 1 < chars.count && chars[i + 1] == "=" {
            tokens.append(.equalEqual)
            i += 2
        } else if c == "<" && i + 1 < chars.count && chars[i + 1] == "=" {
            tokens.append(.lessEqual)
            i += 2
        } else if "+-*/%<=".contains(c) {
            tokens.append(.op(c))
            i += 1
        } else if c == "(" {
            tokens.append(.lparen)
            i += 1
        } else if c == ")" {
            tokens.append(.rparen)
            i += 1
        } else if c == "," {
            tokens.append(.comma)
            i += 1
        } else {
            throw LexError(message: "unexpected character '\(c)' at \(i)")
        }
    }
    tokens.append(.end)
    return tokens
}
