enum Tok: Equatable {
    case number(Double)
    case string(String)
    case ident(String)
    case keyword(String)
    case op(String)
    case eof
}

struct Token {
    let tok: Tok
    let line: Int
}

struct LangError: Error, CustomStringConvertible {
    let line: Int
    let message: String

    var description: String { "line \(line): \(message)" }
}

let keywords: Set<String> = ["let", "fn", "if", "else", "while", "return", "true", "false", "nil", "and", "or", "not"]

func lex(_ source: borrowing String) throws(LangError) -> [Token] {
    let cs = Array(source)
    var out: [Token] = []
    var i = 0
    var line = 1
    while i < cs.count {
        let c = cs[i]
        if c == "\n" {
            line += 1
            i += 1
        } else if c == " " || c == "\t" {
            i += 1
        } else if c == "#" {
            while i < cs.count && cs[i] != "\n" { i += 1 }
        } else if c.isNumber {
            var j = i
            while j < cs.count && (cs[j].isNumber || cs[j] == ".") { j += 1 }
            let text = String(cs[i..<j])
            guard let v = Double(text) else { throw LangError(line: line, message: "bad number \(text)") }
            out.append(Token(tok: .number(v), line: line))
            i = j
        } else if c.isLetter || c == "_" {
            var j = i
            while j < cs.count && (cs[j].isLetter || cs[j].isNumber || cs[j] == "_") { j += 1 }
            let word = String(cs[i..<j])
            out.append(Token(tok: keywords.contains(word) ? .keyword(word) : .ident(word), line: line))
            i = j
        } else if c == "\"" {
            var j = i + 1
            var s = ""
            while j < cs.count && cs[j] != "\"" {
                if cs[j] == "\\" && j + 1 < cs.count {
                    s.append(cs[j + 1] == "n" ? "\n" : cs[j + 1])
                    j += 2
                } else {
                    s.append(cs[j])
                    j += 1
                }
            }
            if j >= cs.count { throw LangError(line: line, message: "unterminated string") }
            out.append(Token(tok: .string(s), line: line))
            i = j + 1
        } else {
            let two = i + 1 < cs.count ? String(cs[i...(i + 1)]) : ""
            if ["==", "!=", "<=", ">=", "->"].contains(two) {
                out.append(Token(tok: .op(two), line: line))
                i += 2
            } else if "+-*/%<>=(){}[],;.".contains(c) {
                out.append(Token(tok: .op(String(c)), line: line))
                i += 1
            } else {
                throw LangError(line: line, message: "unexpected character `\(c)`")
            }
        }
    }
    out.append(Token(tok: .eof, line: line))
    return out
}
