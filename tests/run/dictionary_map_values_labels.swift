// `mapValues` / `compactMapValues` / `filter` on a Dictionary keep a Dictionary, so sorting
// it prints `(key:, value:)` labels.
let stock = ["apple": 3, "pear": 0, "fig": 12]
let doubled = stock.mapValues { $0 * 2 }
print(doubled.sorted { $0.key < $1.key })
let names = ["a": "1", "b": "x", "c": "3"]
let nums = names.compactMapValues { Int($0) }
print(nums.sorted { $0.key < $1.key })
let inStock = stock.filter { $0.value > 0 }
print(inStock.sorted { $0.key < $1.key })
for (k, v) in inStock.sorted(by: { $0.value > $1.value }) { print(k, v) }
