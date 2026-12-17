// A reverse-Polish calculator: switching over string tokens and typed errors.
enum CalcError: Error {
    case stackUnderflow
    case unknownToken(String)
    case divisionByZero
}

func evalRPN(_ expr: String) throws -> Int {
    var stack: [Int] = []
    for tok in expr.split(separator: " ") {
        if let n = Int(tok) {
            stack.append(n)
            continue
        }
        guard stack.count >= 2 else { throw CalcError.stackUnderflow }
        let b = stack.removeLast()
        let a = stack.removeLast()
        switch tok {
        case "+": stack.append(a + b)
        case "-": stack.append(a - b)
        case "*": stack.append(a * b)
        case "/":
            if b == 0 { throw CalcError.divisionByZero }
            stack.append(a / b)
        default:
            throw CalcError.unknownToken(String(tok))
        }
    }
    guard stack.count == 1 else { throw CalcError.stackUnderflow }
    return stack[0]
}

// Ownership: Swift copies here; rustyswift moves, so the program says `copy` (valid Swift 5.9+ on locals).
func run() {
    for e in ["3 4 + 2 *", "5 1 2 + 4 * + 3 -", "7 2 /", "1 +", "4 0 /", "2 3 ^"] {
        do {
            let v = try evalRPN(copy e)
            print("\(e) = \(v)")
        } catch {
            print("\(e): \(error)")
        }
    }
}

run()
