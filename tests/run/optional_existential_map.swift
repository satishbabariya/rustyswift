protocol Animal { var name: String { get } }
struct Dog: Animal { let name: String }
let xs: [any Animal] = [Dog(name: "a"), Dog(name: "bcd")]
let m = xs.max { $0.name.count < $1.name.count }
print(m.map { $0.name } ?? "-")
