// Overload resolution with more local type information (#317): calls of closures held in
// locals and arrays, closure arguments by parameter count and body, and overloads that a
// call names only through default arguments.
func f(_ x: Int) -> String { "int" }
func f(_ x: String) -> String { "string" }
func f(_ x: Bool, y: Int = 0, z: Int = 0) -> String { "bool \(y) \(z)" }
func f(_ x: Double, _ y: Double = 1) -> String { "double \(y)" }
print(f(1), f("a"), f(true), f(false, z: 2), f(1.5), f(1.5, 2))
struct S {
    func g(_ x: Int) -> String { "int" }
    func g(_ x: String) -> String { "string" }
    func g(_ x: Bool, flag: Bool = true) -> String { "bool \(flag)" }
}
print(S().g(1), S().g("x"), S().g(true), S().g(true, flag: false))
func h(_ x: Int) -> String { "h int" }
func h(_ x: String) -> String { "h string" }
let c = { (a: Int) -> String in "c\(a)" }
print(h(c(1)))
let fns: [(Int) -> Int] = [{ $0 * 2 }]
print(h(fns[0](2)))
func run(_ f: (Int) -> Int) -> String { "int \(f(1))" }
func run(_ f: (String) -> String) -> String { "string \(f("a"))" }
func run(_ f: (Int, Int) -> Int) -> String { "pair \(f(1, 2))" }
print(run { (x: Int) in x + 1 })
print(run { (s: String) in s + "!" })
print(run { a, b in a + b })
print(run { $0 * 10 })
print(run { $0 * $1 })
func each(_ f: (Int) -> Int) -> String { "to int \(f(1))" }
func each(_ f: (Int) -> String) -> String { "to string \(f(1))" }
print(each { $0 + 1 })
print(each { "n\($0)" })
