// #128: `where` guards over non-Copyable pattern bindings
enum Token {
    case word(String)
    case num(Int)
    case pair(String, [Int])
}

func isLong(_ s: String) -> Bool { s.count > 3 }

struct Lexer {
    var tokens: [Token]
    func describe() -> [String] {
        var out: [String] = []
        for t in borrow tokens {
            switch t {
            case .word(let w) where w.isEmpty: out.append("empty")
            case .word(let w) where isLong(w): out.append("long \(w)")
            case .word(let w): out.append("word \(w)")
            case .num(let n) where n > 9: out.append("big \(n)")
            case .num(let n): out.append("num \(n)")
            case .pair(let k, let vs) where vs.count > 1 && k != "x": out.append("\(k):\(vs.count)")
            case .pair(let k, _): out.append("pair \(k)")
            }
        }
        return out
    }
}

let lx = Lexer(tokens: [.word(""), .word("hi"), .word("hello"), .num(3), .num(42), .pair("a", [1, 2]), .pair("x", [1, 2])])
print(lx.describe())

enum ParseError: Error {
    case bad(String)
}
func check(_ s: String) throws -> Int {
    if s.count < 5 { throw ParseError.bad(s) }
    return s.count
}
for s in ["abc", "a", "abcdef"] {
    do {
        print(try check(s))
    } catch ParseError.bad(let text) where text.count > 2 {
        print("bad long", text)
    } catch {
        print("other", error)
    }
}
let opt: String? = "swift"
switch opt {
case let s? where s.hasPrefix("sw"): print("starts", s)
default: print("no")
}
