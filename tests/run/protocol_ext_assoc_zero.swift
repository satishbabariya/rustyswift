// In a protocol extension constrained on an associated type (`where Value: AdditiveArithmetic`),
// `.zero` and `Value.zero` are that type's zero, and a requirement called with an implicit
// `self` has the requirement's type (so `value(for: k) ?? .zero` works inside a closure too).
protocol Ledger {
    associatedtype Key
    associatedtype Value
    var keys: [Key] { get }
    func value(for key: Key) -> Value?
}

extension Ledger where Value: AdditiveArithmetic {
    func value(or key: Key) -> Value { value(for: key) ?? .zero }
    func total() -> Value { keys.reduce(.zero) { $0 + (value(for: $1) ?? .zero) } }
    func base() -> Value { Value.zero }
}

struct Prices: Ledger {
    var keys: [String] { ["tea", "cake", "jam"] }
    func value(for key: String) -> Double? { key == "jam" ? nil : Double(key.count) / 2 }
}

struct Counts: Ledger {
    var keys: [Int] { [1, 2, 3] }
    func value(for key: Int) -> Int? { key * 10 }
}

let p = Prices()
print(p.value(or: "tea"), p.value(or: "jam"), p.total(), p.base())
let c = Counts()
print(c.value(or: 2), c.total(), c.base())
