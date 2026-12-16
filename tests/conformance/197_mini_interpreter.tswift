// A small statement interpreter: lines of the form `let x = a op b`, `print x` and
// `add x n`, executed against a variable environment, with errors for unknown variables
// and malformed lines reported per line.
enum RunError: Error {
    case unknownVariable(String)
    case badLine(Int)
}

struct Machine {
    var env: [String: Int] = [:]
    var output: [String] = []

    func value(_ tok: String) throws -> Int {
        if let n = Int(tok) {
            return n
        }
        guard let v = env[tok] else {
            throw RunError.unknownVariable(tok)
        }
        return v
    }

    mutating func run(_ line: String, _ number: Int) throws {
        let parts = line.split(separator: " ").map { String($0) }
        if parts.count == 2 && parts[0] == "print" {
            let v = try value(parts[1])
            output.append("\(parts[1]) = \(v)")
        } else if parts.count == 3 && parts[0] == "add" {
            let cur = try value(parts[1])
            let delta = try value(parts[2])
            env[parts[1]] = cur + delta
        } else if parts.count == 6 && parts[0] == "let" && parts[2] == "=" {
            let a = try value(parts[3])
            let b = try value(parts[5])
            var r = 0
            switch parts[4] {
            case "+": r = a + b
            case "-": r = a - b
            case "*": r = a * b
            case "/": r = b == 0 ? 0 : a / b
            default: throw RunError.badLine(number)
            }
            env[parts[1]] = r
        } else {
            throw RunError.badLine(number)
        }
    }
}

let program = [
    "let x = 6 * 7",
    "let y = x - 2",
    "print y",
    "add y 10",
    "print y",
    "let z = y / 0",
    "print z",
    "print w",
    "let q = x % 5",
    "jump 3",
    "let r = x + y",
    "print r",
]

var m = Machine()
var errors = 0
for (i, line) in program.enumerated() {
    do {
        try m.run(line, i + 1)
    } catch RunError.unknownVariable(let name) {
        errors += 1
        print("line \(i + 1): unknown variable \(name)")
    } catch RunError.badLine(let n) {
        errors += 1
        print("line \(n): cannot parse")
    } catch {
        print("unexpected")
    }
}
print(m.output.joined(separator: "; "))
print("errors: \(errors), vars: \(m.env.keys.sorted().joined(separator: ","))")
