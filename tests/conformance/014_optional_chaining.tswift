// Optional chaining through properties and methods.
struct Address {
    var city: String
    var zip: String?
}
struct Person {
    var name: String
    var address: Address?
}
let p1 = Person(name: "Ann", address: Address(city: "Bern", zip: "3000"))
let p2 = Person(name: "Bob", address: nil)
print(p1.address?.city)
print(p2.address?.city)
print(p1.address?.zip?.count)
print(p2.address?.city ?? "unknown")
let names: [String]? = ["x", "yy"]
print(names?.count)
print(names?.first?.count)
let empty: [Int]? = nil
print(empty?.isEmpty)
if let c = p1.address?.city {
    print("lives in \(c)")
}
