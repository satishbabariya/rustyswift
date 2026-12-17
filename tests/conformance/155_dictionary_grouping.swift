// Dictionary algorithms: grouping with default subscripts and Dictionary(grouping:by:),
// counting, merging, inverting, filter and mapValues. Keys are sorted before printing,
// because dictionary order is unspecified.
let words = ["apple", "avocado", "banana", "blueberry", "cherry", "apricot", "beet"]
var byLetter: [Character: [String]] = [:]
for w in copy words {
    byLetter[w.first!, default: []].append(w)
}
for k in byLetter.keys.sorted() {
    print(k, byLetter[k]!)
}
let grouped = Dictionary(grouping: words, by: { $0.count })
for k in grouped.keys.sorted() {
    print(k, grouped[k]!.sorted())
}
var counts: [String: Int] = [:]
for t in "a b a c b a".split(separator: " ") {
    counts[String(t), default: 0] += 1
}
print(counts.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" })
let more = ["c": 10, "d": 1]
let merged = counts.merging(more) { old, new in old + new }
print(merged.keys.sorted().map { "\($0):\(merged[$0]!)" })
let inverted = Dictionary(uniqueKeysWithValues: merged.map { ($0.value, $0.key) })
print(inverted.keys.sorted())
let big = merged.filter { $0.value > 1 }.mapValues { $0 * 100 }
print(big.keys.sorted(), big["a"]!, big["c"]!)
