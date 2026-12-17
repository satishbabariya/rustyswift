// Grouping into dictionaries of arrays, merging, inverting and filtering.
let people = [("ann", "eng"), ("bob", "ops"), ("cy", "eng"), ("di", "hr"), ("ed", "ops")]
var byDept: [String: [String]] = [:]
for (name, dept) in people {
    byDept[dept, default: []].append(name)
}
for dept in byDept.keys.sorted() {
    print(dept, byDept[dept]!)
}
var stock = ["apple": 3, "pear": 1]
stock.merge(["pear": 4, "plum": 2]) { old, new in old + new }
print(stock.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" })
let inverted = Dictionary(uniqueKeysWithValues: stock.map { ($0.value, $0.key) })
print(inverted[5] ?? "?", inverted[3] ?? "?", inverted[4] ?? "?")
print(stock.filter { $0.value > 2 }.keys.sorted())
let cheapest = stock.min { $0.value < $1.value }!
print(cheapest.key, cheapest.value)
var nested: [String: [String: Int]] = ["a": ["x": 1]]
nested["a", default: [:]]["y"] = 2
print(nested["a"]!.count)
