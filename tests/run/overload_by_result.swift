// Overloads that differ only by result type, chosen by the call's context.
func value() -> Int { 42 }
func value() -> String { "forty-two" }
func value() -> Double { 4.2 }

func parse(_ s: String) -> Int { s.count }
func parse(_ s: String) -> [String] { s.split(separator: ",").map(String.init) }
func parse(_ s: String) -> Bool { !s.isEmpty }

struct Box {
    var n: Int
    func get() -> Int { n }
    func get() -> String { "box \(n)" }
    func get(scaled k: Int) -> Int { n * k }
    func get(scaled k: Int) -> String { "box \(n) x\(k)" }
    static func make() -> Box { Box(n: 7) }
    static func make() -> [Box] { [Box(n: 1), Box(n: 2)] }
}

func takesInt(_ x: Int) -> String { "int \(x)" }
func takesString(_ s: String) -> String { "string \(s)" }
func half() -> Double { value() / 2 }
func label() -> String { return value() }

let a: Int = value()
let b: String = value()
let c: Double = value()
print(a, b, c)
print(value() as Int, value() as String)
print(takesInt(value()), takesString(value()))
print(half(), label())
let maybe: Int? = value()
print(maybe ?? 0)

let n: Int = parse("a,b,c")
let parts: [String] = parse("a,b,c")
let ok: Bool = parse("")
print(n, parts, ok)

let box = Box(n: 3)
let gi: Int = box.get()
let gs: String = box.get()
print(gi, gs, box.get(scaled: 2) as Int, box.get(scaled: 2) as String)
let one: Box = Box.make()
let many: [Box] = Box.make()
print(one.n, many.map { $0.n })
var total: Int = 0
total = value()
total += box.get() as Int
print(total)

// with overloads by parameter type, in extensions, classes and generic types
func f(_ x: Int) -> Int { x * 2 }
func f(_ x: Int) -> String { "int \(x)" }
func f(_ x: String) -> String { "str \(x)" }
let fa: Int = f(3)
let fb: String = f(3)
let fc = f("q")
print(fa, fb, fc)
extension Int {
    func shown() -> String { "#\(self)" }
    func shown() -> [Int] { [self, self] }
}
let s: String = 5.shown()
let l: [Int] = 5.shown()
print(s, l)
class Base {
    func describe() -> String { "base" }
    func describe() -> Int { 1 }
}
let base = Base()
let ds: String = base.describe()
let di: Int = base.describe()
print(ds, di)
struct G<T> {
    var v: T
    func get() -> T { v }
    func get() -> [T] { [v, v] }
}
let g = G(v: "x")
let g1: String = g.get()
let g2: [String] = g.get()
print(g1, g2)
func noResult() { print("void") }
func noResult() -> Int { 9 }
noResult() as Void
let nr: Int = noResult()
print(nr)
