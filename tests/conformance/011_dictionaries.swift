// Dictionary lookup, update, removal and deterministic (sorted) iteration.
var ages: [String: Int] = ["ann": 31, "bob": 27]
ages["cy"] = 45
ages["bob"] = 28
print(ages.count)
print(ages["ann"]!)
print(ages["zed"])
print(ages["zed"] ?? 0)
for name in ages.keys.sorted() {
    print("\(name): \(ages[name]!)")
}
let old = ages.updateValue(50, forKey: "cy")
print(old)
let gone = ages.removeValue(forKey: "ann")
print(gone, ages.count)
ages["bob"] = nil
print(ages)
var counts: [Character: Int] = [:]
for c in "mississippi" {
    counts[c, default: 0] += 1
}
for (k, v) in counts.sorted(by: { $0.key < $1.key }) {
    print(k, v)
}
let squares = Dictionary(uniqueKeysWithValues: (1...4).map { ($0, $0 * $0) })
print(squares.keys.sorted().map { squares[$0]! })
let doubled = squares.mapValues { $0 * 2 }
print(doubled[3]!)
print(ages.isEmpty, [String: Int]().isEmpty)
let total = squares.values.reduce(0) { $0 + $1 }
print(total)
