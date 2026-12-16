// #212: a later binding of an `if let` / `guard let` chain reads part of an earlier one; the
// earlier binding stays whole (Swift's bindings are copies).
struct Address {
    var city: String
    var zip: String?
}
struct Person {
    var name: String
    var address: Address?
    var tags: [String]
}
let people = [
    Person(name: "Ann", address: Address(city: "Oslo", zip: "0150"), tags: ["a"]),
    Person(name: "Bo", address: nil, tags: []),
]
if let p = people.first, let a = p.address, let z = a.zip {
    print(p.name, a.city, z, p.address?.city ?? "-")
}
if let p = people.last, let a = p.address {
    print(p.name, a.city)
} else {
    print("no address")
}
func describe(_ who: Person?) -> String {
    guard let p = who, let a = p.address, let first = p.tags.first else {
        return "incomplete"
    }
    return "\(p.name) in \(a.city) tagged \(first) (\(p.tags.count))"
}
print(describe(people[0]), describe(people[1]), describe(nil))
