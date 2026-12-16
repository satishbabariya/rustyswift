// optional chaining (#45): reads, calls, subscripts, nested chains, assignment, mutating calls
struct Address { var city: String; func label() -> String { "City of \(city)" } }
struct Person { var name: String; var address: Address?
  func cityName() -> String? { address?.city }
}
let p = Person(name: "a", address: Address(city: "Bern"))
let q = Person(name: "b", address: nil)
print(p.address?.city, q.address?.city ?? "none")
print(p.address?.label(), q.address?.label())
print(p.cityName(), q.cityName())
let names: [String]? = ["x", "yz"]
print(names?.first?.count)
print(names?[1], names?[1].count)
let people: [Person] = [copy p, copy q]
for x in people { print(x.address?.city.uppercased() ?? "-") }
if let n = names?.count, n > 1 { print("many", n) }
let d: [String: [Int]] = ["a": [1, 2]]
print(d["a"]?.count, d["b"]?.count)
print(p.address?.city == "Bern")
var pm = Person(name: "c", address: Address(city: "Bern"))
pm.address?.city = "Zurich"
print(pm.address?.city)
var xs: [Int]? = [1]
xs?.append(2)
print(xs)
