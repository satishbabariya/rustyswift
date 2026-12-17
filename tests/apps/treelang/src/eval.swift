enum Value: CustomStringConvertible {
    case int(Int)
    case bool(Bool)
    case closure(Lambda, Env)

    var description: String {
        switch self {
        case .int(let n): return "\(n)"
        case .bool(let b): return b ? "true" : "false"
        case .closure(let f, _): return "<fn/\(f.params.count)>"
        }
    }
}

enum EvalError: Error, CustomStringConvertible {
    case unbound(String)
    case typeMismatch(String)
    case divisionByZero
    case arity(expected: Int, got: Int)
    case tooDeep

    var description: String {
        switch self {
        case .unbound(let n): return "unbound name '\(n)'"
        case .typeMismatch(let what): return "type mismatch: \(what)"
        case .divisionByZero: return "division by zero"
        case .arity(let e, let g): return "expected \(e) arguments, got \(g)"
        case .tooDeep: return "recursion too deep"
        }
    }
}

/// A scope: a chain of frames, each holding one binding.
final class Env {
    let name: String
    var value: Value
    let parent: Env?

    init(name: String, value: Value, parent: Env?) {
        self.name = name
        self.value = value
        self.parent = parent
    }

    func lookup(_ n: String) -> Value? {
        var frame: Env? = self
        while let f = frame {
            if f.name == n { return f.value }
            frame = f.parent
        }
        return nil
    }
}

final class Interpreter {
    private(set) var steps = 0
    private var depth = 0
    let maxDepth: Int

    init(maxDepth: Int = 200) {
        self.maxDepth = maxDepth
    }

    func int(_ node: Node, _ env: borrowing Env?) throws(EvalError) -> Int {
        let v = try eval(node, env)
        guard case .int(let n) = v else { throw EvalError.typeMismatch("expected a number, got \(v)") }
        return n
    }

    func eval(_ node: Node, _ env: borrowing Env?) throws(EvalError) -> Value {
        steps += 1
        switch node {
        case let lit as Literal:
            return .int(lit.value)
        case let v as Variable:
            if v.name == "true" { return .bool(true) }
            if v.name == "false" { return .bool(false) }
            guard let value = env?.lookup(v.name) else { throw EvalError.unbound(v.name) }
            return value
        case let neg as Negate:
            return .int(-(try int(neg.operand, env)))
        case let b as Binary:
            return try binary(b, env)
        case let l as LetIn:
            let value = try eval(l.value, env)
            let scope = Env(name: l.name, value: value, parent: copy env)
            // a function literal bound by `let` can call itself: it closes over its own scope
            if l.value is Lambda, case .closure(let f, _) = scope.value {
                scope.value = .closure(f, copy scope)
            }
            return try eval(l.body, scope)
        case let c as IfThen:
            let cond = try eval(c.condition, env)
            guard case .bool(let flag) = cond else { throw EvalError.typeMismatch("condition is \(cond)") }
            return try eval(flag ? c.then : c.otherwise, env)
        case let f as Lambda:
            return .closure(f, copy env ?? Env(name: "", value: .int(0), parent: nil))
        case let call as Call:
            return try apply(call, env)
        default:
            throw EvalError.typeMismatch("unknown node \(node)")
        }
    }

    private func binary(_ b: Binary, _ env: borrowing Env?) throws(EvalError) -> Value {
        let l = try int(b.left, env)
        let r = try int(b.right, env)
        switch b.op {
        case "+": return .int(l + r)
        case "-": return .int(l - r)
        case "*": return .int(l * r)
        case "/", "%":
            if r == 0 { throw EvalError.divisionByZero }
            return .int(b.op == "/" ? l / r : l % r)
        case "==": return .bool(l == r)
        case "<=": return .bool(l <= r)
        case "<": return .bool(l < r)
        default: throw EvalError.typeMismatch("operator \(b.op)")
        }
    }

    private func apply(_ call: Call, _ env: borrowing Env?) throws(EvalError) -> Value {
        let callee = try eval(call.callee, env)
        guard case .closure(let f, let captured) = callee else {
            throw EvalError.typeMismatch("\(callee) is not a function")
        }
        if f.params.count != call.args.count {
            throw EvalError.arity(expected: f.params.count, got: call.args.count)
        }
        var scope: Env? = copy captured
        for (p, a) in zip(f.params, call.args) {
            scope = Env(name: p, value: try eval(a, env), parent: scope)
        }
        depth += 1
        defer { depth -= 1 }
        if depth > maxDepth { throw EvalError.tooDeep }
        return try eval(f.body, scope)
    }
}
