let d: [Character: Int] = ["a": 1]
print(d["a"] ?? 0)
let words = ["apple"]
let e = Dictionary(words.map { ($0.first!, $0) }, uniquingKeysWith: { a, _ in a })
print(e["a"] ?? "-")
var f = Dictionary(grouping: words, by: { $0.first! })
print(f["a"] ?? [])
