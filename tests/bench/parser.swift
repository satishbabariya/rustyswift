// recursive-descent parser: tokenize arithmetic expressions into an enum, parse them into an
// indirect enum tree, and evaluate the tree.
enum Token: Equatable {
    case number(Int)
    case plus, minus, star, slash, lparen, rparen
}

indirect enum Node {
    case number(Int)
    case binary(Character, Node, Node)
    case negate(Node)
}

func tokenize(_ text: borrowing String) -> [Token] {
    var tokens: [Token] = []
    var value = 0
    var inNumber = false
    for c in borrow text {
        if let d = c.wholeNumberValue {
            value = value * 10 + d
            inNumber = true
            continue
        }
        if inNumber {
            tokens.append(.number(value))
            value = 0
            inNumber = false
        }
        switch c {
        case "+": tokens.append(.plus)
        case "-": tokens.append(.minus)
        case "*": tokens.append(.star)
        case "/": tokens.append(.slash)
        case "(": tokens.append(.lparen)
        case ")": tokens.append(.rparen)
        default: break
        }
    }
    if inNumber {
        tokens.append(.number(value))
    }
    return tokens
}

struct Parser {
    var tokens: [Token]
    var pos = 0

    mutating func peek() -> Token? {
        pos < tokens.count ? tokens[pos] : nil
    }

    mutating func expression() -> Node {
        var left = term()
        while let t = peek(), t == .plus || t == .minus {
            pos += 1
            let right = term()
            left = .binary(t == .plus ? "+" : "-", left, right)
        }
        return left
    }

    mutating func term() -> Node {
        var left = factor()
        while let t = peek(), t == .star || t == .slash {
            pos += 1
            let right = factor()
            left = .binary(t == .star ? "*" : "/", left, right)
        }
        return left
    }

    mutating func factor() -> Node {
        guard let t = peek() else {
            return .number(0)
        }
        pos += 1
        switch t {
        case .number(let n):
            return .number(n)
        case .minus:
            return .negate(factor())
        case .lparen:
            let inner = expression()
            pos += 1
            return inner
        default:
            return .number(0)
        }
    }
}

func evaluate(_ node: borrowing Node) -> Int {
    switch node {
    case .number(let n):
        return n
    case .negate(let inner):
        return -evaluate(inner)
    case .binary(let op, let l, let r):
        let a = evaluate(l)
        let b = evaluate(r)
        switch op {
        case "+": return a &+ b
        case "-": return a &- b
        case "*": return a &* b
        default: return b == 0 ? 0 : a / b
        }
    }
}

var seed = 11
func next() -> Int {
    seed = (seed &* 1103515245 &+ 12345) & 0x7fffffff
    return seed >> 8
}

func generate(_ depth: Int) -> String {
    if depth == 0 || next() % 4 == 0 {
        return String(next() % 1000)
    }
    let ops = ["+", "-", "*", "/"]
    let op = ops[next() % 4]
    let left = generate(depth - 1)
    let right = generate(depth - 1)
    return next() % 3 == 0 ? "(\(left) \(op) -\(right))" : "(\(left) \(op) \(right))"
}

var expressions: [String] = []
for _ in 0..<2000 {
    expressions.append(generate(10))
}
var total = 0
var nodes = 0
for _ in 0..<5 {
    for text in borrow expressions {
        let tokens = tokenize(text)
        nodes += tokens.count
        var parser = Parser(tokens: tokens)
        let tree = parser.expression()
        total = total &+ evaluate(tree)
    }
}
print("tokens: \(nodes), total: \(total)")
