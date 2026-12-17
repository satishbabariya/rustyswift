// Ownership: `name!` as a value moves the optional in rustyswift, so it prints `(copy name)!` (valid Swift 5.9+).
// Optionals in depth: optional chaining through structs and arrays, `??` chains, `map` and
// `flatMap` on optionals, `if case .some`, optional tuples, and implicit promotion in returns.
struct Address {
    var city: String
    var zip: String?
}

struct Person {
    var name: String
    var address: Address?
    var friends: [Person] = []

    func friend(named n: String) -> Person? {
        friends.first { $0.name == n }
    }
}

let carol = Person(name: "carol", address: Address(city: "Oslo", zip: nil))
let bob = Person(name: "bob", address: nil)
let ann = Person(name: "ann", address: Address(city: "Rome", zip: "00100"), friends: [carol, bob])

print(ann.address?.city ?? "?", ann.address?.zip ?? "no zip")
print(ann.friend(named: "carol")?.address?.city ?? "?", ann.friend(named: "carol")?.address?.zip ?? "no zip")
print(ann.friend(named: "bob")?.address?.city ?? "homeless", ann.friend(named: "dan")?.name ?? "nobody")
print(ann.friends.first?.friends.first?.name ?? "none", ann.friends.count)

let numbers = ["4", "x", "16"]
let parsed = numbers.map { Int($0) }
print(parsed)
print(parsed.compactMap { $0 }, parsed.map { $0.map { $0 * 2 } ?? 0 })
let root: Int? = parsed[2].flatMap { $0 > 0 ? Int(Double($0).squareRoot()) : nil }
print(root!, Optional(9).flatMap { $0 % 2 == 0 ? $0 : nil } == nil)
let first: Int? = nil
let second: Int? = nil
let third: Int? = 3
print(first ?? second ?? third ?? 0)
for v in [first, third] {
    if case .some(let x) = v {
        print("some", x)
    } else {
        print("none")
    }
}
func lookup(_ k: String) -> (id: Int, label: String)? {
    switch k {
    case "a": return (1, "alpha")
    case "b": return (2, "beta")
    default: return nil
    }
}
if case let (id, label)? = lookup("b") {
    print(id, label)
}
print(lookup("a")?.label ?? "-", lookup("z")?.id ?? -1)
var cache: [String: Int?] = ["hit": 5, "known-miss": nil]
print(cache["hit"]!!, cache["known-miss"]! == nil, cache["unknown"] == nil)
var counter: Int? = 0
counter? += 1
counter! += 10
print(counter!)
var name: String? = "x"
name?.append("yz")
print((copy name)!, name?.count ?? 0)
