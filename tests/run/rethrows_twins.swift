// The throwing twins of the standard library's `rethrows` algorithms (stdlib/Rethrows.swift):
// the parts that are RustySwift's own, or not in the conformance program.
enum E: Error { case bad(Int) }
var calls = 0
func key(_ x: Int) throws -> Int {
    calls += 1
    if x < 0 { throw E.bad(x) }
    return x
}

// more than 20 elements: a stable merge sort; the order is the plain `sorted(by:)`'s
let many = (0..<50).map { ($0 * 37) % 50 }
let byKey = try many.sorted { try key($0 % 10) < key($1 % 10) }
print(byKey == many.sorted { $0 % 10 < $1 % 10 })
var big = many
big.append(-1)
do {
    try big.sort { try key($0) < key($1) }
} catch {
    print("caught", error, big == many + [-1])
}

// `split` gives Arrays
print(try [1, 0, 2].split { try key($0) == 0 })
print(try "a,b,,c".split { c throws -> Bool in c == "," })

// a local of a throwing function type, and a function
let desc: (Int, Int) throws -> Bool = { try key($0) > key($1) }
print(try [1, 3, 2].sorted(by: desc), try [1, 3, 2].max(by: desc)!)

// a closure inside the closure has its own `try`: the call does not throw
let parsed = ["1", "x"].map { s in Result { try key(Int(s) ?? -1) } }
print(parsed.map { (try? $0.get()) ?? 0 })

// `try?` of an optional result is one optional
print(String(describing: try? [Int]().min { try key($0) < key($1) }))
print(String(describing: try? [2, 1].min { try key($0) < key($1) }))

// `try` covers the call inside a longer expression
print(try [3, 1].min { try key($0) < key($1) }! + 1, try [3, 1].sorted { try key($0) < key($1) }.count)
