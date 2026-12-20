// `.zero` / implicit members typed by the context: a `reduce` seed, a closure over tuple
// elements, a `reduce(into:)` accumulator, and the result of a method on `any P`.
struct Money: AdditiveArithmetic, Comparable, CustomStringConvertible {
    var cents: Int
    static var zero: Money { Money(cents: 0) }
    static func + (a: Money, b: Money) -> Money { Money(cents: a.cents + b.cents) }
    static func - (a: Money, b: Money) -> Money { Money(cents: a.cents - b.cents) }
    static func < (a: Money, b: Money) -> Bool { a.cents < b.cents }
    var description: String { "$\(cents / 100).\(cents % 100 < 10 ? "0" : "")\(cents % 100)" }
}

protocol Priced { func price() -> Money }
struct Item: Priced { var c: Int; func price() -> Money { Money(cents: c) } }

let amounts = [Money(cents: 150), Money(cents: 275), Money(cents: -40)]
let total = amounts.reduce(.zero) { $0 + $1 }
print(total)
let pairs = [("rent", Money(cents: -9000)), ("pay", Money(cents: 12000)), ("fee", Money(cents: -5))]
let debits = pairs.filter { $0.1 < .zero }
print(debits.map { $0.0 })
let byCat = pairs.reduce(into: [String: Money]()) { acc, p in
    acc[p.0 > "m" ? "late" : "early", default: .zero] += p.1
}
for k in byCat.keys.sorted() { print(k, byCat[k]!) }
let things: [any Priced] = [Item(c: 5), Item(c: 7)]
var sum = Money.zero
for t in things where t.price() > .zero { sum += t.price() }
print(sum)
