// Optionals in a data model: optional chaining through nested structs, ?? defaults, map and
// flatMap on optionals, compactMap over records, first(where:) with chaining, and if-let chains.
struct Address {
    var city: String
    var zip: String?
}

struct Person {
    var name: String
    var address: Address?
    var manager: String?
}

let people = [
    Person(name: "Ana", address: Address(city: "Lisbon", zip: "1000"), manager: "Rui"),
    Person(name: "Ben", address: Address(city: "Porto", zip: nil), manager: nil),
    Person(name: "Cy", address: nil, manager: "Ana"),
]
for p in copy people {
    let city = p.address?.city ?? "unknown"
    let zip = p.address?.zip ?? "-"
    let zipLen = p.address?.zip?.count
    print(p.name, city, zip, zipLen.map { "\($0)" } ?? "none")
}
let managers = people.compactMap { $0.manager }
print(managers)
let firstZip = people.first { $0.address?.zip != nil }?.name
print(firstZip ?? "none")
let n: Int? = Int("42")
print(n.map { $0 * 2 } ?? 0, n.flatMap { $0 > 40 ? $0 : nil } ?? -1, Int("x").map { $0 + 1 } == nil)
if let p = people.last, let a = p.address {
    print(a.city)
} else {
    print("no address for", people.last!.name)
}
