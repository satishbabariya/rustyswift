/// Why a document could not be parsed, with the 1-based line and column.
public enum ParseError: Error, CustomStringConvertible {
    case unexpectedEnd
    case unexpected(Character, line: Int, column: Int)
    case badNumber(String, line: Int)
    case badEscape(Character, line: Int)
    case trailing(line: Int, column: Int)

    public var description: String {
        switch self {
        case .unexpectedEnd: return "unexpected end of input"
        case .unexpected(let c, let line, let column): return "unexpected '\(c)' at \(line):\(column)"
        case .badNumber(let text, let line): return "bad number '\(text)' on line \(line)"
        case .badEscape(let c, let line): return "bad escape '\\\(c)' on line \(line)"
        case .trailing(let line, let column): return "trailing characters at \(line):\(column)"
        }
    }
}

/// A recursive-descent parser over the characters of a document.
struct Parser {
    let chars: [Character]
    var pos = 0
    var line = 1
    var column = 1

    init(_ text: String) {
        chars = Array(text)
    }

    var atEnd: Bool { pos >= chars.count }

    func peek() -> Character? {
        atEnd ? nil : chars[pos]
    }

    mutating func advance() -> Character {
        let c = chars[pos]
        pos += 1
        if c == "\n" {
            line += 1
            column = 1
        } else {
            column += 1
        }
        return c
    }

    mutating func skipSpace() {
        while let c = peek(), c == " " || c == "\n" || c == "\t" || c == "\r" {
            _ = advance()
        }
    }

    mutating func expect(_ want: Character) throws(ParseError) {
        skipSpace()
        guard let c = peek() else { throw ParseError.unexpectedEnd }
        if c != want { throw ParseError.unexpected(c, line: line, column: column) }
        _ = advance()
    }

    mutating func parseDocument() throws(ParseError) -> JSON {
        let v = try parseValue()
        skipSpace()
        if !atEnd { throw ParseError.trailing(line: line, column: column) }
        return v
    }

    mutating func parseValue() throws(ParseError) -> JSON {
        skipSpace()
        guard let c = peek() else { throw ParseError.unexpectedEnd }
        switch c {
        case "{": return try parseObject()
        case "[": return try parseArray()
        case "\"": return .string(try parseString())
        case "t": try keyword("true"); return .bool(true)
        case "f": try keyword("false"); return .bool(false)
        case "n": try keyword("null"); return .null
        default:
            if c == "-" || c.isNumber { return try parseNumber() }
            throw ParseError.unexpected(c, line: line, column: column)
        }
    }

    mutating func keyword(_ word: String) throws(ParseError) {
        for w in word {
            guard let c = peek() else { throw ParseError.unexpectedEnd }
            if c != w { throw ParseError.unexpected(c, line: line, column: column) }
            _ = advance()
        }
    }

    mutating func parseNumber() throws(ParseError) -> JSON {
        var text = ""
        let startLine = line
        while let c = peek(), c == "-" || c == "+" || c == "." || c == "e" || c == "E" || c.isNumber {
            text.append(advance())
        }
        guard let d = Double(text) else { throw ParseError.badNumber(text, line: startLine) }
        return .number(d)
    }

    mutating func parseString() throws(ParseError) -> String {
        try expect("\"")
        var out = ""
        while true {
            guard !atEnd else { throw ParseError.unexpectedEnd }
            let c = advance()
            if c == "\"" { break }
            if c == "\\" {
                guard !atEnd else { throw ParseError.unexpectedEnd }
                let e = advance()
                switch e {
                case "n": out.append("\n")
                case "t": out.append("\t")
                case "\"": out.append("\"")
                case "\\": out.append("\\")
                case "/": out.append("/")
                default: throw ParseError.badEscape(e, line: line)
                }
            } else {
                out.append(c)
            }
        }
        return out
    }

    mutating func parseArray() throws(ParseError) -> JSON {
        try expect("[")
        var items: [JSON] = []
        skipSpace()
        if peek() == "]" {
            _ = advance()
            return .array(items)
        }
        while true {
            items.append(try parseValue())
            skipSpace()
            guard let c = peek() else { throw ParseError.unexpectedEnd }
            _ = advance()
            if c == "]" { break }
            if c != "," { throw ParseError.unexpected(c, line: line, column: column - 1) }
        }
        return .array(items)
    }

    mutating func parseObject() throws(ParseError) -> JSON {
        try expect("{")
        var members: [Member] = []
        skipSpace()
        if peek() == "}" {
            _ = advance()
            return .object(members)
        }
        while true {
            skipSpace()
            let key = try parseString()
            try expect(":")
            let value = try parseValue()
            members.append(Member(key: key, value: value))
            skipSpace()
            guard let c = peek() else { throw ParseError.unexpectedEnd }
            _ = advance()
            if c == "}" { break }
            if c != "," { throw ParseError.unexpected(c, line: line, column: column - 1) }
        }
        return .object(members)
    }
}

/// Parses a whole document.
public func parse(_ text: String) throws(ParseError) -> JSON {
    var p = Parser(text)
    return try p.parseDocument()
}
