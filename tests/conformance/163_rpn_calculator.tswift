// A reverse-Polish calculator: tokens as an enum with a failable initializer from text, a
// stack machine, and errors reported through Result<Int, CalcError>.
enum Token {
    case number(Int)
    case op(Character)
    init?(_ text: String) {
        if let n = Int(text) {
            self = .number(n)
        } else if text.count == 1, "+-*/".contains(text.first!) {
            self = .op(text.first!)
        } else {
            return nil
        }
    }
}

enum CalcError: Error {
    case badToken(String)
    case underflow
    case divideByZero
    case leftover(Int)
}

func evaluate(_ src: String) -> Result<Int, CalcError> {
    var stack: [Int] = []
    for piece in src.split(separator: " ") {
        guard let t = Token(String(piece)) else {
            return .failure(.badToken(String(piece)))
        }
        switch t {
        case .number(let n):
            stack.append(n)
        case .op(let c):
            guard stack.count >= 2 else {
                return .failure(.underflow)
            }
            let b = stack.removeLast()
            let a = stack.removeLast()
            switch c {
            case "+": stack.append(a + b)
            case "-": stack.append(a - b)
            case "*": stack.append(a * b)
            default:
                if b == 0 {
                    return .failure(.divideByZero)
                }
                stack.append(a / b)
            }
        }
    }
    if stack.count != 1 {
        return .failure(.leftover(stack.count))
    }
    return .success(stack[0])
}

for src in ["3 4 + 2 *", "5 1 2 + 4 * + 3 -", "1 +", "4 0 /", "2 x", "1 2 3", "-7 2 /"] {
    switch evaluate(copy src) {
    case .success(let v): print(src, "=", v)
    case .failure(let e): print(src, "error:", e)
    }
}
