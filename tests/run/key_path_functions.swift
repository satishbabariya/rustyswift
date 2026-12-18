// A key path used as a function (SE-0249): `\.name` is `{ $0.name }`.
struct Person {
    var name: String
    var age: Int
    var address: Address
}

struct Address {
    var city: String
}

let people = [
    Person(name: "Ana", age: 31, address: Address(city: "Lisbon")),
    Person(name: "Bo", age: 25, address: Address(city: "Oslo")),
]
print(people.map(\.name))
print(people.map(\.address.city).joined(separator: ", "))
print(people.map(\Person.age).reduce(0, +))
print(people.filter { $0.age > 30 }.map(\.name.count))
print(people.sorted { $0.age < $1.age }.map(\.name))
print(people.contains(where: \.name.isEmpty))
