import Numerics

enum Value {
    case vector([Double])
    case matrix(Matrix)
}

enum CommandError: Error, CustomStringConvertible {
    case unknown(String)
    case usage(String)
    case undefined(String)
    case wrongKind(String, expected: String)
    case number(String)

    var description: String {
        switch self {
        case .unknown(let c): return "unknown command `\(c)`"
        case .usage(let u): return "usage: \(u)"
        case .undefined(let n): return "`\(n)` is not defined"
        case .wrongKind(let n, let expected): return "`\(n)` is not a \(expected)"
        case .number(let t): return "`\(t)` is not a number"
        }
    }
}

final class Session {
    private var vars: [String: Value] = [:]
    private(set) var log: [String] = []

    func emit(_ line: String) {
        log.append(line)
    }

    func vector(_ name: String) throws(CommandError) -> [Double] {
        guard let v = vars[name] else { throw CommandError.undefined(name) }
        switch v {
        case .vector(let xs): return xs
        case .matrix: throw CommandError.wrongKind(name, expected: "vector")
        }
    }

    func matrix(_ name: String) throws(CommandError) -> Matrix {
        guard let v = vars[name] else { throw CommandError.undefined(name) }
        switch v {
        case .matrix(let m): return m
        case .vector: throw CommandError.wrongKind(name, expected: "matrix")
        }
    }

    func define(_ name: String, _ v: Value) {
        vars[name] = v
    }

    var names: [String] { vars.keys.sorted() }

    func describe(_ name: String) -> String {
        switch vars[name]! {
        case .vector(let xs): return "vector[\(xs.count)]"
        case .matrix(let m): return "matrix \(m.rows)x\(m.cols)"
        }
    }
}

func numbers(_ words: ArraySlice<String>) throws(CommandError) -> [Double] {
    var out: [Double] = []
    for w in words {
        guard let d = Double(w) else { throw CommandError.number(w) }
        out.append(d)
    }
    return out
}
