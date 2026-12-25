protocol Source { mutating func next() throws -> Int?; func peek(_ k: Int) throws -> Int }
struct Counter: Source { var i = 0; mutating func next() -> Int? { i += 1; return i <= 3 ? i : nil }; func peek(_ k: Int) -> Int { i + k } }
func drain<S: Source>(_ s: inout S) throws -> [Int] { var out: [Int] = []; while let v = try s.next() { out.append(v) }; return out }
var c = Counter(); print(c.next()!, c.peek(10)); print(try drain(&c))
var anyS: any Source = Counter(); print(try anyS.next() ?? -1, try anyS.peek(1))
protocol Expr { func eval(_ env: [String: Double]) throws -> Double; var text: String { get } }
enum EvalError: Error { case unbound(String), divZero }
struct Num: Expr { let v: Double; func eval(_ env: [String: Double]) -> Double { v }; var text: String { "\(v)" } }
struct Var: Expr { let n: String; func eval(_ env: [String: Double]) throws -> Double { guard let v = env[n] else { throw EvalError.unbound(n) }; return v }; var text: String { n } }
struct Bin: Expr { let op: Character; let l, r: any Expr
  func eval(_ env: [String: Double]) throws -> Double {
    let a = try l.eval(env), b = try r.eval(env)
    switch op { case "+": return a + b; case "*": return a * b; case "/": guard b != 0 else { throw EvalError.divZero }; return a / b; default: return a - b }
  }
  var text: String { "(\(l.text) \(op) \(r.text))" } }
let e: any Expr = Bin(op: "+", l: Num(v: 2), r: Bin(op: "*", l: Var(n: "x"), r: Num(v: 3)))
print(e.text, try e.eval(["x": 4]))
for env in [["x": 1.0], [:]] { do { print(try e.eval(env)) } catch EvalError.unbound(let n) { print("unbound", n) } }
let d: any Expr = Bin(op: "/", l: Num(v: 1), r: Var(n: "z"))
print((try? d.eval(["z": 0])) as Any, (try? d.eval(["z": 2])) ?? -1)
