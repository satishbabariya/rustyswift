struct Op {
    let name: String
    let apply: (Int) -> Int
}
func twice(_ f: (Int) -> Int, _ x: Int) -> Int { f(f(x)) }
func unused(a: Int, b: String) -> Int { 1 }
let f: (Int) -> Int = { x in x * 2 }
print(f(21))
let g: (Int, Int) -> Int = { $0 + $1 }
print(g(2, 3))
let op = Op(name: "inc", apply: { $0 + 1 })
print(op.name, op.apply(41))
let ops: [(Int) -> Int] = [{ $0 + 1 }, { $0 * 10 }]
print(ops[1](4), ops.count)
print(twice({ $0 + 3 }, 1))
let s: Set<Int> = [1, 2, 2, 3]
print(s.count, s.contains(2))
var e: Set<String> = []
e.insert("a")
print(e.count)
let d: [String: Int] = [:]
print(d.isEmpty, unused(a: 1, b: "x"))
