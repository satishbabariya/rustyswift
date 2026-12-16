// A recursive-descent parser: tokenizing digits into numbers with wholeNumberValue, parsing with
// precedence (unary minus, * and /, + and -) and parentheses, and errors as a thrown enum.
enum Tok: Equatable {
    case num(Int)
    case sym(Character)
}

enum ParseFailure: Error {
    case unexpected(String)
    case end
}

func tokenize(_ s: String) -> [Tok] {
    var out: [Tok] = []
    var n: Int? = nil
    for c in s {
        if let d = c.wholeNumberValue {
            n = (n ?? 0) * 10 + d
            continue
        }
        if let v = n {
            out.append(.num(v))
            n = nil
        }
        if c != " " {
            out.append(.sym(c))
        }
    }
    if let v = n {
        out.append(.num(v))
    }
    return out
}

struct Parser {
    let toks: [Tok]
    var pos = 0
    init(_ toks: [Tok]) {
        self.toks = toks
    }
    func peek() -> Tok? {
        pos < toks.count ? toks[pos] : nil
    }
    mutating func expr() throws -> Int {
        var v = try term()
        while let t = peek(), t == .sym("+") || t == .sym("-") {
            pos += 1
            let r = try term()
            v = t == .sym("+") ? v + r : v - r
        }
        return v
    }
    mutating func term() throws -> Int {
        var v = try factor()
        while let t = peek(), t == .sym("*") || t == .sym("/") {
            pos += 1
            let r = try factor()
            v = t == .sym("*") ? v * r : v / r
        }
        return v
    }
    mutating func factor() throws -> Int {
        guard let t = peek() else {
            throw ParseFailure.end
        }
        pos += 1
        switch t {
        case .num(let n):
            return n
        case .sym("-"):
            return -(try factor())
        case .sym("("):
            let v = try expr()
            guard peek() == .sym(")") else {
                throw ParseFailure.unexpected("missing )")
            }
            pos += 1
            return v
        case .sym(let c):
            throw ParseFailure.unexpected(String(c))
        }
    }
}

for src in ["1 + 2 * 3", "(1 + 2) * 3", "-4 + 10 / 3", "2 * (3 + 4) - -1", "12 / (2 + )", "(5", "7 % 2"] {
    var p = Parser(tokenize(copy src))
    do {
        let v = try p.expr()
        if p.pos < p.toks.count {
            print(src, "-> trailing input")
        } else {
            print(src, "->", v)
        }
    } catch {
        print(src, "-> error", error)
    }
}
