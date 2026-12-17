// A hand-written tokenizer for arithmetic expressions.
enum Token: Equatable {
    case number(Int)
    case identifier(String)
    case op(Character)
    case lparen, rparen
}

enum LexError: Error {
    case unexpected(Character, Int)
}

func tokenize(_ src: String) throws -> [Token] {
    var tokens: [Token] = []
    let chars = Array(src)
    var i = 0
    while i < chars.count {
        let c = chars[i]
        if c == " " {
            i += 1
            continue
        }
        if c.isNumber {
            var n = 0
            while i < chars.count && chars[i].isNumber {
                n = n * 10 + chars[i].wholeNumberValue!
                i += 1
            }
            tokens.append(.number(n))
            continue
        }
        if c.isLetter {
            var name = ""
            while i < chars.count && (chars[i].isLetter || chars[i].isNumber) {
                name.append(chars[i])
                i += 1
            }
            tokens.append(.identifier(name))
            continue
        }
        switch c {
        case "+", "-", "*", "/": tokens.append(.op(c))
        case "(": tokens.append(.lparen)
        case ")": tokens.append(.rparen)
        default: throw LexError.unexpected(c, i)
        }
        i += 1
    }
    return tokens
}

func describe(_ t: Token) -> String {
    switch t {
    case .number(let n): return "NUM(\(n))"
    case .identifier(let s): return "ID(\(s))"
    case .op(let c): return "OP(\(c))"
    case .lparen: return "LP"
    case .rparen: return "RP"
    }
}

for src in ["x1 + 42*(y - 7)", "a / b2", "3 $ 4"] {
    do {
        let toks = try tokenize(src)
        print(toks.map { describe($0) }.joined(separator: " "))
        print("count: \(toks.count)")
    } catch LexError.unexpected(let c, let pos) {
        print("error: unexpected '\(c)' at \(pos)")
    } catch {
        print("other")
    }
}
print(try! tokenize("1+2") == [.number(1), .op("+"), .number(2)])
