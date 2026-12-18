indirect enum Expr: CustomStringConvertible {
    case num(Double), variable(String)
    case binary(Character, Expr, Expr)
    case call(String, [Expr])
    var description: String {
        switch self {
        case .num(let v): return v == v.rounded() ? String(Int(v)) : String(v)
        case .variable(let n): return n
        case let .binary(op, l, r): return "(\(l) \(op) \(r))"
        case let .call(f, args): return "\(f)(\(args.map { $0.description }.joined(separator: ", ")))"
        }
    }
    func eval(_ env: [String: Double]) throws -> Double {
        switch self {
        case .num(let v): return v
        case .variable(let n):
            guard let v = env[n] else { throw EvalError.unbound(n) }
            return v
        case let .binary(op, l, r):
            let (a, b) = (try l.eval(env), try r.eval(env))
            switch op {
            case "+": return a + b
            case "-": return a - b
            case "*": return a * b
            case "/": guard b != 0 else { throw EvalError.divByZero }; return a / b
            default: throw EvalError.badOp(op)
            }
        case let .call(f, args):
            let vs = try args.map { try $0.eval(env) }
            switch (f, vs.count) {
            case ("max", 1...): return vs.max()!
            case ("sqrt", 1): return vs[0].squareRoot()
            default: throw EvalError.unknownFunction(f)
            }
        }
    }
    func simplified() -> Expr {
        switch self {
        case let .binary("*", .num(1), e), let .binary("*", e, .num(1)), let .binary("+", .num(0), e), let .binary("+", e, .num(0)):
            return e.simplified()
        case let .binary(op, l, r): return .binary(op, l.simplified(), r.simplified())
        case let .call(f, a): return .call(f, a.map { $0.simplified() })
        default: return self
        }
    }
}
enum EvalError: Error { case unbound(String), divByZero, badOp(Character), unknownFunction(String) }
let e: Expr = .binary("+", .binary("*", .num(1), .variable("x")), .call("max", [.num(2), .binary("/", .variable("y"), .num(2))]))
print(e)
print(e.simplified())
do { print(try e.eval(["x": 3, "y": 10])) } catch { print("err", error) }
do { print(try e.eval(["x": 3])) } catch EvalError.unbound(let n) { print("unbound", n) } catch { print("other") }
do { _ = try Expr.binary("/", .num(1), .num(0)).eval([:]) } catch { print(error) }
print(try! Expr.call("sqrt", [.num(16)]).eval([:]))
class Animal {
    let name: String
    init(name: String) { self.name = name }
    func speak() -> String { "..." }
    final func intro() -> String { "\(name) says \(speak())" }
}
class Dog: Animal {
    var tricks: [String] = []
    override func speak() -> String { "woof" }
    convenience init(name: String, tricks: String...) { self.init(name: name); self.tricks = tricks }
}
class Puppy: Dog { override func speak() -> String { super.speak() + "!" } }
let pets: [Animal] = [Animal(name: "generic"), Dog(name: "rex", tricks: "sit", "roll"), Puppy(name: "bit")]
for p in pets {
    print(p.intro(), terminator: "")
    if let d = p as? Dog, !d.tricks.isEmpty { print(" tricks:", d.tricks.joined(separator: "+"), terminator: "") }
    print(p is Puppy ? " (puppy)" : "")
}
print(pets.filter { $0 is Dog }.count, type(of: pets[2]))
