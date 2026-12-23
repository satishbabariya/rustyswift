// `try` over an expression with no call to a throwing function: Swift warns ("no calls to
// throwing functions occur within 'try' expression") and uses the value as it is.
// expect-warning

struct Money {
    var cents: Int
    func plus(_ other: Money) -> Money { Money(cents: cents + other.cents) }
    var text: String { "$\(cents / 100).\(cents % 100 < 10 ? "0" : "")\(cents % 100)" }
}

enum ParseError: Error { case empty }

func cents(_ s: String) throws -> Int {
    guard let n = Int(s) else { throw ParseError.empty }
    return n
}

func half(_ n: Int) -> Int { n / 2 }
func name(_ n: Int) -> String? { n == 0 ? nil : "n\(n)" }

let a = try half(10)
let b = try? half(7)
let c = try! Money(cents: 150).plus(Money(cents: 5)).text
let d = try? name(0)
let e = try? name(2)
print(a, b as Any, c, d as Any, e as Any)

func total(_ xs: [String]) throws -> Int {
    var sum = try half(0)
    for x in xs { sum += try cents(x) }
    return sum
}
print(try total(["1", "2"]), (try? total(["x"])) as Any)

let words = ["pear", "fig", "apple"]
let lengths = try words.map { $0.count }
let sorted = try words.filter { $0.count > 3 }.sorted(by: <)
print(lengths, sorted)

do {
    let h = try half(9)
    print("half", h)
    _ = try cents("")
} catch {
    print("caught", error)
}
