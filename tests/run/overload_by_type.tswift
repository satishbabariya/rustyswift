// Functions and methods that differ only in parameter types: each call picks the overload its
// argument types match (#266).
func describe(_ x: Int) -> String { "int \(x)" }
func describe(_ x: String) -> String { "string \(x)" }
func describe(_ x: [Int]) -> String { "ints \(x.count)" }
func scale(_ x: Double, by f: Double) -> Double { x * f }
func scale(_ x: Int, by f: Int) -> Int { x * f }

enum Block { case text(String), rule }

struct Writer {
    var out: [String] = []
    mutating func write(_ b: Block) {
        switch b {
        case .text(let s): out.append(s)
        case .rule: out.append("---")
        }
    }
    mutating func write(_ bs: [Block]) {
        for b in bs { write(b) }
    }
    mutating func write(_ s: String) throws {
        if s.isEmpty { throw WriteError.empty }
        out.append(s)
    }
    static func make(_ n: Int) -> Writer { Writer(out: Array(repeating: "x", count: n)) }
    static func make(_ s: String) -> Writer { Writer(out: [s]) }
}

enum WriteError: Error { case empty }

print(describe(3))
print(describe("hi"))
print(describe([1, 2]))
let n = 4
let s = "yo"
print(describe(n), describe(s))
print(scale(2.0, by: 1.5), scale(2, by: 3))
let d = describe(7)
print(d.count)
var w = Writer()
w.write(.rule)
w.write([.text("a"), .text("b")])
try w.write("c")
do { try w.write("") } catch { print("caught") }
print(w.out)
print(Writer.make(2).out, Writer.make("z").out)
func pick(_ x: Int8) -> Int { 1 }
func pick(_ x: Int) -> Int { 2 }
func pick(_ x: Double) -> Int { 3 }
func pick(_ x: Character) -> Int { 4 }
func pick(_ x: String?) -> Int { 5 }
let c: Character = "c"
let i8: Int8 = 1
print(pick(3), pick(i8), pick(2.5), pick(c), pick(nil), pick(Int8(3)))
// a literal promoted to an optional of its default type (`String?`) beats a non-default
// literal type (`Character`), as in Swift
let picked = pick(4) + pick("s")
print(picked)
