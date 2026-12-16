// Ownership: `copy` (valid Swift 5.9+) keeps the text for the result line.
// A tokenizer and evaluator that keeps its helper types nested: `Lexer.Token`,
// `Lexer.Failure` and `Calculator.Operator`. Inside each type the nested names are used
// unqualified; outside they are written `Lexer.Token`.
struct Lexer {
    enum Token: Equatable, CustomStringConvertible {
        case number(Int)
        case op(Character)
        case open, close

        var description: String {
            switch self {
            case .number(let n): return "\(n)"
            case .op(let c): return String(c)
            case .open: return "("
            case .close: return ")"
            }
        }
    }

    struct Failure: Error, CustomStringConvertible {
        let offset: Int
        let found: Character

        var description: String { "unexpected '\(found)' at \(offset)" }
    }

    let source: [Character]

    init(_ text: String) {
        source = Array(text)
    }

    func tokens() throws -> [Token] {
        var out: [Token] = []
        var i = 0
        while i < source.count {
            let c = source[i]
            if let d = c.wholeNumberValue {
                var n = d
                while i + 1 < source.count, let next = source[i + 1].wholeNumberValue {
                    n = n * 10 + next
                    i += 1
                }
                out.append(.number(n))
            } else if "+-*/".contains(c) {
                out.append(Token.op(c))
            } else if c == "(" {
                out.append(.open)
            } else if c == ")" {
                out.append(.close)
            } else if c != " " {
                throw Failure(offset: i, found: c)
            }
            i += 1
        }
        return out
    }
}

struct Calculator {
    enum Operator {
        case add, subtract, multiply, divide

        init?(_ c: Character) {
            switch c {
            case "+": self = .add
            case "-": self = .subtract
            case "*": self = .multiply
            case "/": self = .divide
            default: return nil
            }
        }

        var precedence: Int {
            switch self {
            case .add, .subtract: return 1
            case .multiply, .divide: return 2
            }
        }

        func apply(_ a: Int, _ b: Int) -> Int {
            switch self {
            case .add: return a + b
            case .subtract: return a - b
            case .multiply: return a * b
            case .divide: return a / b
            }
        }
    }

    var tokens: [Lexer.Token]
    var pos = 0

    init(_ tokens: [Lexer.Token]) {
        self.tokens = tokens
    }

    mutating func expression(_ minPrecedence: Int) -> Int {
        var lhs = primary()
        while pos < tokens.count, case .op(let c) = tokens[pos], let op = Operator(c), op.precedence >= minPrecedence {
            pos += 1
            let rhs = expression(op.precedence + 1)
            lhs = op.apply(lhs, rhs)
        }
        return lhs
    }

    mutating func primary() -> Int {
        let t = tokens[pos]
        pos += 1
        switch t {
        case .number(let n):
            return n
        case .open:
            let v = expression(1)
            pos += 1
            return v
        default:
            return 0
        }
    }
}

func evaluate(_ text: String) -> String {
    do {
        let tokens = try Lexer(copy text).tokens()
        var calc = Calculator(tokens)
        return "\(text) = \(calc.expression(1))"
    } catch let e as Lexer.Failure {
        return "\(text): \(e)"
    } catch {
        return "\(text): \(error)"
    }
}

print(try Lexer("12 * (3 + 4)").tokens())
print(evaluate("12 * (3 + 4)"))
print(evaluate("100 / 5 / 2 - 3"))
print(evaluate("2 + 3 * 4 - (6 - 1)"))
print(evaluate("7 % 2"))
let first: Lexer.Token = .number(12)
print(first == Lexer.Token.number(12), Calculator.Operator("*")?.precedence ?? 0)
