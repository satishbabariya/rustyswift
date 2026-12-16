/// A list is shared, like a reference, so `push` through one name is seen through another.
final class ListBox {
    var items: [Value]
    init(_ items: [Value]) { self.items = items }
}

final class Function {
    let name: String
    let params: [String]
    let body: [Stmt]
    let closure: Env

    init(name: String, params: [String], body: [Stmt], closure: Env) {
        self.name = name
        self.params = params
        self.body = body
        self.closure = closure
    }
}

enum Value {
    case number(Double)
    case string(String)
    case bool(Bool)
    case nilValue
    case list(ListBox)
    case function(Function)
    case builtin(String)

    var truthy: Bool {
        switch self {
        case .bool(let b): return b
        case .nilValue: return false
        case .number(let n): return n != 0
        default: return true
        }
    }

    var typeName: String {
        switch self {
        case .number: return "number"
        case .string: return "string"
        case .bool: return "bool"
        case .nilValue: return "nil"
        case .list: return "list"
        case .function, .builtin: return "function"
        }
    }

    func show() -> String {
        switch self {
        case .number(let n):
            return n == n.rounded() && abs(n) < 1e15 ? String(Int(n)) : String(n)
        case .string(let s): return copy s
        case .bool(let b): return b ? "true" : "false"
        case .nilValue: return "nil"
        case .list(let box): return "[" + box.items.map { $0.show() }.joined(separator: ", ") + "]"
        case .function(let f): return "<fn \(f.name)>"
        case .builtin(let n): return "<builtin \(n)>"
        }
    }
}

final class Env {
    private var vars: [String: Value] = [:]
    let parent: Env?

    init(parent: Env?) {
        self.parent = parent
    }

    func define(_ name: String, _ v: Value) {
        vars[name] = v
    }

    func lookup(_ name: borrowing String) -> Value? {
        if let v = vars[name] { return v }
        return parent?.lookup(name)
    }

    /// Assigns to the nearest scope that has `name`; false if none does.
    func assign(_ name: String, _ v: Value) -> Bool {
        if vars[name] != nil {
            vars[name] = v
            return true
        }
        guard let p = parent else { return false }
        return p.assign(name, v)
    }
}

/// How a statement list finished.
enum Flow {
    case normal
    case returned(Value)
}

final class Interpreter {
    let globals = Env(parent: nil)
    private(set) var output: [String] = []
    private(set) var steps = 0
    private var depth = 0
    let stepLimit: Int

    init(stepLimit: Int = 1_000_000) {
        self.stepLimit = stepLimit
        for b in ["print", "len", "push", "str", "type", "range"] { globals.define(copy b, .builtin(b)) }
    }

    func run(_ program: borrowing [Stmt]) throws(LangError) {
        _ = try exec(program, globals)
    }

    private func exec(_ stmts: borrowing [Stmt], _ env: borrowing Env) throws(LangError) -> Flow {
        for s in borrow stmts {
            steps += 1
            if steps > stepLimit { throw LangError(line: 0, message: "step limit exceeded") }
            switch s {
            case .letDecl(let name, let e):
                env.define(copy name, try eval(e, env))
            case .assign(let name, let e, let line):
                let v = try eval(e, env)
                if !env.assign(copy name, v) { throw LangError(line: line, message: "assignment to undeclared `\(name)`") }
            case .setIndex(let target, let i, let e, let line):
                let t = try eval(target, env)
                let idx = try eval(i, env)
                let v = try eval(e, env)
                guard case .list(let box) = t, case .number(let n) = idx else { throw LangError(line: line, message: "can only index a list with a number") }
                let k = Int(n)
                if k < 0 || k >= box.items.count { throw LangError(line: line, message: "index \(k) out of range") }
                box.items[k] = v
            case .expr(let e):
                _ = try eval(e, env)
            case .ifElse(let c, let a, let b):
                let flow = try exec(try eval(c, env).truthy ? a : b, Env(parent: copy env))
                if case .returned = flow { return flow }
            case .whileLoop(let c, let body):
                while try eval(c, env).truthy {
                    let flow = try exec(body, Env(parent: copy env))
                    if case .returned = flow { return flow }
                }
            case .function(let name, let params, let body):
                env.define(copy name, .function(Function(name: copy name, params: copy params, body: copy body, closure: copy env)))
            case .returnStmt(let e):
                return .returned(try eval(e, env))
            }
        }
        return .normal
    }

    private func number(_ v: borrowing Value, _ line: Int, _ what: String) throws(LangError) -> Double {
        if case .number(let n) = v { return n }
        throw LangError(line: line, message: "\(what) needs a number, got \(v.typeName)")
    }

    private func eval(_ e: borrowing Expr, _ env: borrowing Env) throws(LangError) -> Value {
        switch e {
        case .number(let n): return .number(n)
        case .string(let s): return .string(copy s)
        case .bool(let b): return .bool(b)
        case .nilValue: return .nilValue
        case .variable(let name, let line):
            guard let v = env.lookup(name) else { throw LangError(line: line, message: "undefined variable `\(name)`") }
            return v
        case .list(let items):
            var vs: [Value] = []
            for x in borrow items { vs.append(try eval(x, env)) }
            return .list(ListBox(vs))
        case .lambda(let params, let body):
            return .function(Function(name: "lambda", params: copy params, body: copy body, closure: copy env))
        case .unary(let op, let x, let line):
            let v = try eval(x, env)
            if op == "not" { return .bool(!v.truthy) }
            return .number(-(try number(v, line, "unary -")))
        case .binary(let op, let a, let b, let line):
            if op == "and" {
                let l = try eval(a, env)
                return l.truthy ? try eval(b, env) : l
            }
            if op == "or" {
                let l = try eval(a, env)
                return l.truthy ? l : try eval(b, env)
            }
            return try binary(op, try eval(a, env), try eval(b, env), line)
        case .index(let target, let i, let line):
            let t = try eval(target, env)
            let idx = try number(try eval(i, env), line, "an index")
            let k = Int(idx)
            switch t {
            case .list(let box):
                if k < 0 || k >= box.items.count { throw LangError(line: line, message: "index \(k) out of range") }
                return box.items[k]
            case .string(let s):
                if k < 0 || k >= s.count { throw LangError(line: line, message: "index \(k) out of range") }
                return .string(String(Array(s)[k]))
            default:
                throw LangError(line: line, message: "cannot index a \(t.typeName)")
            }
        case .call(let callee, let args, let line):
            let f = try eval(callee, env)
            var vs: [Value] = []
            for a in borrow args { vs.append(try eval(a, env)) }
            return try call(f, vs, line)
        }
    }

    private func binary(_ op: borrowing String, _ a: Value, _ b: Value, _ line: Int) throws(LangError) -> Value {
        switch (copy a, copy b) {
        case (.number(let x), .number(let y)):
            switch op {
            case "+": return .number(x + y)
            case "-": return .number(x - y)
            case "*": return .number(x * y)
            case "/":
                if y == 0 { throw LangError(line: line, message: "division by zero") }
                return .number(x / y)
            case "%":
                if y == 0 { throw LangError(line: line, message: "division by zero") }
                return .number(x.truncatingRemainder(dividingBy: y))
            case "<": return .bool(x < y)
            case "<=": return .bool(x <= y)
            case ">": return .bool(x > y)
            case ">=": return .bool(x >= y)
            case "==": return .bool(x == y)
            case "!=": return .bool(x != y)
            default: break
            }
        case (.string(let x), .string(let y)):
            switch op {
            case "+": return .string(x + y)
            case "==": return .bool(x == y)
            case "!=": return .bool(x != y)
            case "<": return .bool(x < y)
            default: break
            }
        case (.string(let x), _) where op == "+":
            return .string(x + b.show())
        case (.list(let x), .list(let y)) where op == "+":
            return .list(ListBox(x.items + y.items))
        default:
            if op == "==" { return .bool(a.show() == b.show() && a.typeName == b.typeName) }
            if op == "!=" { return .bool(!(a.show() == b.show() && a.typeName == b.typeName)) }
        }
        throw LangError(line: line, message: "cannot apply `\(op)` to \(a.typeName) and \(b.typeName)")
    }

    private func call(_ f: Value, _ args: [Value], _ line: Int) throws(LangError) -> Value {
        switch f {
        case .builtin(let name):
            return try builtin(name, args, line)
        case .function(let fn):
            if args.count != fn.params.count {
                throw LangError(line: line, message: "\(fn.name) takes \(fn.params.count) argument(s), got \(args.count)")
            }
            depth += 1
            defer { depth -= 1 }
            if depth > 200 { throw LangError(line: line, message: "recursion too deep") }
            let local = Env(parent: fn.closure)
            for (p, v) in zip(fn.params, args) { local.define(p, v) }
            switch try exec(fn.body, local) {
            case .returned(let v): return v
            case .normal: return .nilValue
            }
        default:
            throw LangError(line: line, message: "cannot call a \(f.typeName)")
        }
    }

    private func builtin(_ name: String, _ args: [Value], _ line: Int) throws(LangError) -> Value {
        switch name {
        case "print":
            output.append(args.map { $0.show() }.joined(separator: " "))
            return .nilValue
        case "len":
            guard args.count == 1 else { throw LangError(line: line, message: "len takes 1 argument") }
            switch args[0] {
            case .list(let box): return .number(Double(box.items.count))
            case .string(let s): return .number(Double(s.count))
            default: throw LangError(line: line, message: "len of a \(args[0].typeName)")
            }
        case "push":
            guard args.count == 2, case .list(let box) = args[0] else { throw LangError(line: line, message: "push(list, value)") }
            box.items.append(args[1])
            return .nilValue
        case "str":
            return .string(args.map { $0.show() }.joined(separator: ""))
        case "type":
            return .string(args.first?.typeName ?? "nil")
        case "range":
            guard args.count == 1, case .number(let n) = args[0] else { throw LangError(line: line, message: "range(n)") }
            var vs: [Value] = []
            var k = 0.0
            while k < n {
                vs.append(.number(k))
                k += 1
            }
            return .list(ListBox(vs))
        default:
            throw LangError(line: line, message: "unknown builtin \(name)")
        }
    }
}
