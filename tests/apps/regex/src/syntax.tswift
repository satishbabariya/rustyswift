/// A set of characters: ranges and named classes, maybe negated.
struct CharSet {
    var ranges: [(Character, Character)] = []
    var digits = false
    var words = false
    var spaces = false
    var negated = false

    func contains(_ c: Character) -> Bool {
        var hit = false
        for (lo, hi) in borrow ranges where c >= lo && c <= hi { hit = true }
        if digits && c.isNumber { hit = true }
        if words && (c.isLetter || c.isNumber || c == "_") { hit = true }
        if spaces && c.isWhitespace { hit = true }
        return hit != negated
    }
}

indirect enum Node {
    case empty
    case char(Character)
    case any
    case set(CharSet)
    case start
    case end
    case concat([Node])
    case alt([Node])
    case star(Node)
    case plus(Node)
    case optional(Node)
    case group(Int, Node)
}

struct RegexError: Error, CustomStringConvertible {
    let offset: Int
    let message: String

    var description: String { "at \(offset): \(message)" }
}

/// Recursive descent: alt := concat ('|' concat)* ; concat := repeat* ; repeat := atom [*+?]
struct RegexParser {
    private let chars: [Character]
    private var pos = 0
    private(set) var groups = 0

    init(_ pattern: borrowing String) {
        chars = Array(pattern)
    }

    mutating func parse() throws(RegexError) -> Node {
        let n = try alternation()
        if pos < chars.count {
            throw RegexError(offset: pos, message: "unexpected `\(chars[pos])`")
        }
        return n
    }

    private var atEnd: Bool { pos >= chars.count }

    private mutating func alternation() throws(RegexError) -> Node {
        var options = [try concatenation()]
        while !atEnd && chars[pos] == "|" {
            pos += 1
            options.append(try concatenation())
        }
        return options.count == 1 ? options[0] : .alt(options)
    }

    private mutating func concatenation() throws(RegexError) -> Node {
        var parts: [Node] = []
        while !atEnd && chars[pos] != "|" && chars[pos] != ")" {
            parts.append(try repetition())
        }
        if parts.isEmpty { return .empty }
        return parts.count == 1 ? parts[0] : .concat(parts)
    }

    private mutating func repetition() throws(RegexError) -> Node {
        let start = pos
        var n = try atom()
        while !atEnd {
            switch chars[pos] {
            case "*": n = .star(n)
            case "+": n = .plus(n)
            case "?": n = .optional(n)
            default: return n
            }
            if case .start = n { throw RegexError(offset: start, message: "nothing to repeat") }
            pos += 1
        }
        return n
    }

    private mutating func atom() throws(RegexError) -> Node {
        let c = chars[pos]
        pos += 1
        switch c {
        case ".": return .any
        case "^": return .start
        case "$": return .end
        case "*", "+", "?": throw RegexError(offset: pos - 1, message: "nothing to repeat")
        case "(":
            groups += 1
            let index = groups
            let inner = try alternation()
            if atEnd || chars[pos] != ")" { throw RegexError(offset: pos, message: "missing `)`") }
            pos += 1
            return .group(index, inner)
        case "[": return .set(try bracket())
        case "\\": return try escape()
        default: return .char(c)
        }
    }

    private mutating func escape() throws(RegexError) -> Node {
        if atEnd { throw RegexError(offset: pos, message: "trailing backslash") }
        let c = chars[pos]
        pos += 1
        var s = CharSet()
        switch c {
        case "d": s.digits = true
        case "D": s.digits = true; s.negated = true
        case "w": s.words = true
        case "W": s.words = true; s.negated = true
        case "s": s.spaces = true
        case "S": s.spaces = true; s.negated = true
        case "n": return .char("\n")
        case "t": return .char("\t")
        default: return .char(c)
        }
        return .set(s)
    }

    private mutating func bracket() throws(RegexError) -> CharSet {
        let open = pos - 1
        var s = CharSet()
        if !atEnd && chars[pos] == "^" {
            s.negated = true
            pos += 1
        }
        var first = true
        while true {
            if atEnd { throw RegexError(offset: open, message: "missing `]`") }
            var c = chars[pos]
            if c == "]" && !first { break }
            first = false
            pos += 1
            if c == "\\" && !atEnd {
                let e = chars[pos]
                pos += 1
                switch e {
                case "d": s.digits = true; continue
                case "w": s.words = true; continue
                case "s": s.spaces = true; continue
                default: c = e
                }
            }
            if pos + 1 < chars.count && chars[pos] == "-" && chars[pos + 1] != "]" {
                let hi = chars[pos + 1]
                if hi < c { throw RegexError(offset: pos, message: "bad range \(c)-\(hi)") }
                s.ranges.append((c, hi))
                pos += 2
            } else {
                s.ranges.append((c, c))
            }
        }
        pos += 1
        return s
    }
}
