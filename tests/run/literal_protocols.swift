// `ExpressibleBy…Literal` on the program's own types: a literal where the type is expected
// calls its literal initializer
struct Money: ExpressibleByIntegerLiteral, CustomStringConvertible {
    var cents: Int
    init(integerLiteral v: Int) { cents = v * 100 }
    init(cents: Int) { self.cents = cents }
    static func + (a: Money, b: Money) -> Money { Money(cents: a.cents + b.cents) }
    var description: String { "$\(cents / 100)" }
}
struct Ratio: ExpressibleByFloatLiteral { let v: Double; init(floatLiteral v: Double) { self.v = v } }
struct Path: ExpressibleByStringLiteral, CustomStringConvertible {
    let parts: [String]
    init(stringLiteral s: String) { parts = s.split(separator: "/").map(String.init) }
    var description: String { parts.joined(separator: " > ") }
}
struct Bag: ExpressibleByArrayLiteral {
    var items: [Int]
    init(arrayLiteral elements: Int...) { items = elements }
}
struct Env: ExpressibleByDictionaryLiteral {
    var d: [String: String]
    init(dictionaryLiteral pairs: (String, String)...) {
        d = [:]
        for (k, v) in pairs { d[k] = v }
    }
}
struct Flag: ExpressibleByBooleanLiteral { let on: Bool; init(booleanLiteral v: Bool) { on = v } }
let m: Money = 5
let r: Ratio = 0.25
let p: Path = "usr/local/bin"
let b: Bag = [1, 2, 3]
let e: Env = ["HOME": "/root"]
let f: Flag = true
func pay(_ x: Money) -> String { "paid \(x)" }
print(m, r.v, p, b.items, e.d["HOME"]!, f.on)
print(pay(7), m + 2)
let wallet: [Money] = [1, 2]
print(wallet)

// `.zero` for a generic numeric parameter; a literal array passed to a generic parameter
func sum<T: Numeric>(_ xs: [T]) -> T { xs.reduce(.zero, +) }
func total<T: AdditiveArithmetic>(_ xs: [T]) -> T {
    var t: T = .zero
    for x in xs { t += x }
    return t
}
print(sum([1, 2, 3]), sum([1.5, 2]), total([4, 5]))
