/// A scope: its own bindings and the scope it is nested in.
final class Environment {
    private var values: [String: Value] = [:]
    let parent: Environment?
    let depth: Int

    init(parent: Environment? = nil) {
        self.parent = parent
        self.depth = (parent?.depth ?? -1) + 1
    }

    func define(_ name: String, _ value: Value) {
        values[name] = value
    }

    func lookup(_ name: String) -> Value? {
        if let v = values[name] { return v }
        return parent?.lookup(name)
    }

    /// Assigns to the innermost scope that binds `name`.
    func assign(_ name: String, _ value: Value) -> Bool {
        var scope: Environment? = self
        while let s = scope {
            if s.values[name] != nil {
                s.values[name] = value
                return true
            }
            scope = s.parent
        }
        return false
    }

    var names: [String] { values.keys.sorted() }
}

/// A function value: its parameters, its body and the scope it was created in.
final class Closure {
    let params: [String]
    let body: Expr
    let env: Environment
    var name: String

    init(params: [String], body: Expr, env: Environment, name: String = "<lambda>") {
        self.params = params
        self.body = body
        self.env = env
        self.name = name
    }
}

struct Builtin {
    let name: String
    let arity: Int?
    let run: ([Value]) throws -> Value
}

enum Value: CustomStringConvertible {
    case number(Double)
    case string(String)
    case bool(Bool)
    case null
    case closure(Closure)
    case builtin(Builtin)
    case list([Value])

    var description: String {
        switch self {
        case .number(let n): return formatNumber(n)
        case .string(let s): return s
        case .bool(let b): return b ? "true" : "false"
        case .null: return "nil"
        case .closure(let c): return "<fn \(c.name)/\(c.params.count)>"
        case .builtin(let b): return "<builtin \(b.name)>"
        case .list(let xs): return "[" + xs.map { $0.repr }.joined(separator: ", ") + "]"
        }
    }

    /// Strings quoted, as inside a list.
    var repr: String {
        if case .string(let s) = self { return "\"\(s)\"" }
        return description
    }

    var typeName: String {
        switch self {
        case .number: return "number"
        case .string: return "string"
        case .bool: return "bool"
        case .null: return "nil"
        case .closure, .builtin: return "function"
        case .list: return "list"
        }
    }

    var isTruthy: Bool {
        switch self {
        case .bool(let b): return b
        case .null: return false
        case .number(let n): return n != 0
        default: return true
        }
    }
}

func == (a: Value, b: Value) -> Bool {
    switch (a, b) {
    case let (.number(x), .number(y)): return x == y
    case let (.string(x), .string(y)): return x == y
    case let (.bool(x), .bool(y)): return x == y
    case (.null, .null): return true
    case let (.list(xs), .list(ys)): return xs.count == ys.count && zip(xs, ys).allSatisfy { $0 == $1 }
    case let (.closure(x), .closure(y)): return x === y
    default: return false
    }
}

enum RuntimeError: Error, CustomStringConvertible {
    case undefined(String)
    case typeMismatch(op: String, String, String)
    case notCallable(String)
    case arity(name: String, expected: Int, got: Int)
    case divisionByZero
    case tooDeep(Int)
    case custom(String)

    var description: String {
        switch self {
        case .undefined(let n): return "undefined variable '\(n)'"
        case let .typeMismatch(op, l, r): return "cannot apply '\(op)' to \(l) and \(r)"
        case .notCallable(let t): return "a \(t) is not callable"
        case let .arity(name, expected, got): return "\(name) takes \(expected) argument\(expected == 1 ? "" : "s"), got \(got)"
        case .divisionByZero: return "division by zero"
        case .tooDeep(let d): return "call depth exceeded \(d)"
        case .custom(let m): return m
        }
    }
}
