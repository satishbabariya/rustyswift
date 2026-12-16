// Dictionary transformations: grouping, reduce(into:), mapValues, compactMapValues, filter,
// merging with a combining closure, uniqueKeysWithValues, and sorted views for stable output.
struct Sale {
    let region: String
    let product: String
    let amount: Int
}

let sales = [
    Sale(region: "north", product: "tea", amount: 30),
    Sale(region: "south", product: "coffee", amount: 50),
    Sale(region: "north", product: "coffee", amount: 20),
    Sale(region: "east", product: "tea", amount: 10),
    Sale(region: "south", product: "tea", amount: 5),
]
let byRegion = Dictionary(grouping: sales, by: { $0.region })
for region in byRegion.keys.sorted() {
    print(region, byRegion[region]!.map { $0.product })
}
let totals = sales.reduce(into: [String: Int]()) { acc, s in
    acc[s.product, default: 0] += s.amount
}
print(totals.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" })
let regionTotals = byRegion.mapValues { $0.reduce(0) { $0 + $1.amount } }
print(regionTotals.sorted { $0.value > $1.value }.map { $0.key })
let big = regionTotals.filter { $0.value >= 50 }
print(big.keys.sorted(), big.count)
let raw = ["a": "1", "b": "x", "c": "3"]
let parsed = raw.compactMapValues { Int($0) }
print(parsed.keys.sorted(), parsed.values.sorted())
var inventory = ["tea": 3, "milk": 1]
inventory.merge(["tea": 2, "sugar": 7]) { old, new in old + new }
print(inventory.sorted { $0.key < $1.key }.map { "\($0.key):\($0.value)" })
let merged = inventory.merging(["milk": 100]) { old, _ in old }
print(merged["milk"]!, merged.count)
let squares = Dictionary(uniqueKeysWithValues: (1...4).map { ($0, $0 * $0) })
print(squares.keys.sorted().map { squares[$0]! })
let firstLetters = Dictionary(grouping: ["apple", "avocado", "banana", "blueberry", "cherry"], by: { $0.first! })
print(firstLetters.keys.sorted(), firstLetters["b"]!)
let wordLengths = ["one", "three", "five", "eleven"].reduce(into: [Int: [String]]()) { $0[$1.count, default: []].append($1) }
for k in wordLengths.keys.sorted() {
    print(k, wordLengths[k]!)
}
