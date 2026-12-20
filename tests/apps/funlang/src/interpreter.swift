/// Evaluates statements in a global scope that holds the builtins.
final class Interpreter {
    let globals = Environment()
    private(set) var output: [String] = []
    private(set) var calls = 0
    private var depth = 0
    let maxDepth: Int

    init(maxDepth: Int = 200) {
        self.maxDepth = maxDepth
        installBuiltins()
    }

    private func installBuiltins() {
        let print = Builtin(name: "print", arity: nil) { [unowned self] args in
            self.output.append(args.map { $0.description }.joined(separator: " "))
            return .null
        }
        let builtins: [Builtin] = [
            print,
            Builtin(name: "len", arity: 1) { args in
                switch args[0] {
                case .string(let s): return .number(Double(s.count))
                case .list(let xs): return .number(Double(xs.count))
                default: throw RuntimeError.custom("len of a \(args[0].typeName)")
                }
            },
            Builtin(name: "list", arity: nil) { .list($0) },
            Builtin(name: "head", arity: 1) { args in
                guard case .list(let xs) = args[0], let f = xs.first else { throw RuntimeError.custom("head of an empty list") }
                return f
            },
            Builtin(name: "tail", arity: 1) { args in
                guard case .list(let xs) = args[0], !xs.isEmpty else { throw RuntimeError.custom("tail of an empty list") }
                return .list(Array(xs.dropFirst()))
            },
            Builtin(name: "cons", arity: 2) { args in
                guard case .list(let xs) = args[1] else { throw RuntimeError.custom("cons onto a \(args[1].typeName)") }
                return .list([args[0]] + xs)
            },
            Builtin(name: "type", arity: 1) { .string($0[0].typeName) },
            Builtin(name: "str", arity: 1) { .string($0[0].description) },
            Builtin(name: "error", arity: 1) { throw RuntimeError.custom("error: \($0[0])") },
        ]
        for b in builtins {
            globals.define(b.name, .builtin(b))
        }
    }

    func run(_ source: String) throws -> Value {
        var lexer = Lexer(source)
        var parser = Parser(tokens: try lexer.tokenize())
        let program = try parser.program()
        var last: Value = .null
        for stmt in program {
            last = try execute(stmt, in: globals)
        }
        return last
    }

    func execute(_ stmt: Stmt, in env: Environment) throws -> Value {
        switch stmt {
        case let .define(name, e):
            let v = try evaluate(e, in: env)
            // a function bound by `let` takes the binding's name (and can call itself by it)
            if case .closure(let c) = v, c.name == "<lambda>" { c.name = name }
            env.define(name, v)
            return .null
        case let .assign(name, e):
            let v = try evaluate(e, in: env)
            guard env.assign(name, v) else { throw RuntimeError.undefined(name) }
            return .null
        case .expr(let e):
            return try evaluate(e, in: env)
        }
    }

    func evaluate(_ expr: Expr, in env: Environment) throws -> Value {
        switch expr {
        case .number(let n): return .number(n)
        case .string(let s): return .string(s)
        case .bool(let b): return .bool(b)
        case .null: return .null
        case .variable(let name):
            guard let v = env.lookup(name) else { throw RuntimeError.undefined(name) }
            return v
        case let .unary(op, e):
            let v = try evaluate(e, in: env)
            switch (op, v) {
            case ("-", .number(let n)): return .number(-n)
            case ("not", _): return .bool(!v.isTruthy)
            default: throw RuntimeError.typeMismatch(op: op, v.typeName, "nothing")
            }
        case let .binary("and", l, r):
            let lv = try evaluate(l, in: env)
            return lv.isTruthy ? try evaluate(r, in: env) : lv
        case let .binary("or", l, r):
            let lv = try evaluate(l, in: env)
            return lv.isTruthy ? lv : try evaluate(r, in: env)
        case let .binary(op, l, r):
            return try binary(op, try evaluate(l, in: env), try evaluate(r, in: env))
        case let .cond(c, t, e):
            return try evaluate(try evaluate(c, in: env).isTruthy ? t : e, in: env)
        case let .lambda(params, body):
            return .closure(Closure(params: params, body: body, env: env))
        case let .block(stmts, result):
            let scope = Environment(parent: env)
            for s in stmts { _ = try execute(s, in: scope) }
            return try result.map { try evaluate($0, in: scope) } ?? .null
        case let .call(callee, argExprs):
            let f = try evaluate(callee, in: env)
            let args = try argExprs.map { try evaluate($0, in: env) }
            return try apply(f, args)
        }
    }

    func apply(_ f: Value, _ args: [Value]) throws -> Value {
        calls += 1
        switch f {
        case .builtin(let b):
            if let n = b.arity, n != args.count {
                throw RuntimeError.arity(name: b.name, expected: n, got: args.count)
            }
            return try b.run(args)
        case .closure(let c):
            guard c.params.count == args.count else {
                throw RuntimeError.arity(name: c.name, expected: c.params.count, got: args.count)
            }
            guard depth < maxDepth else { throw RuntimeError.tooDeep(maxDepth) }
            depth += 1
            defer { depth -= 1 }
            let scope = Environment(parent: c.env)
            for (p, a) in zip(c.params, args) { scope.define(p, a) }
            return try evaluate(c.body, in: scope)
        default:
            throw RuntimeError.notCallable(f.typeName)
        }
    }

    private func binary(_ op: String, _ l: Value, _ r: Value) throws -> Value {
        switch (op, l, r) {
        case let ("+", .number(a), .number(b)): return .number(a + b)
        case let ("-", .number(a), .number(b)): return .number(a - b)
        case let ("*", .number(a), .number(b)): return .number(a * b)
        case let ("/", .number(a), .number(b)):
            if b == 0 { throw RuntimeError.divisionByZero }
            return .number(a / b)
        case let ("%", .number(a), .number(b)):
            if b == 0 { throw RuntimeError.divisionByZero }
            return .number(a.truncatingRemainder(dividingBy: b))
        case let ("<", .number(a), .number(b)): return .bool(a < b)
        case let (">", .number(a), .number(b)): return .bool(a > b)
        case let ("<=", .number(a), .number(b)): return .bool(a <= b)
        case let (">=", .number(a), .number(b)): return .bool(a >= b)
        case let ("<", .string(a), .string(b)): return .bool(a < b)
        case ("==", _, _): return .bool(l == r)
        case ("!=", _, _): return .bool(!(l == r))
        case let ("++", .list(a), .list(b)): return .list(a + b)
        case ("++", _, _): return .string(l.description + r.description)
        default: throw RuntimeError.typeMismatch(op: op, l.typeName, r.typeName)
        }
    }

    func takeOutput() -> [String] {
        defer { output.removeAll() }
        return output
    }
}
