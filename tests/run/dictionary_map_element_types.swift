var scores: [String: [Int]] = ["amy": [90, 85], "bob": [70]]
scores["amy"]!.append(100); scores["cat"] = []; scores["bob"]?.removeAll()
let avgs = scores.compactMapValues { $0.isEmpty ? nil : Double($0.reduce(0, +)) / Double($0.count) }
print(avgs.sorted { $0.key < $1.key }.map { "\($0.key)=\($0.value)" })
let flat = scores.flatMap { k, v in v.map { "\(k)\($0)" } }.sorted(); print(flat)
let inverted = Dictionary(uniqueKeysWithValues: ["a": 1, "b": 2].map { ($1, $0) }); print(inverted.sorted { $0.key < $1.key })
var merged = ["x": 1, "y": 2]; merged.merge(["y": 10, "z": 3]) { $0 + $1 }; print(merged.sorted { $0.key < $1.key })
let filtered = merged.filter { $0.value > 2 }; print(filtered.keys.sorted(), filtered.count)
if let (k, v) = merged.max(by: { $0.value < $1.value }) { print(k, v) }
print(merged.reduce(0) { $0 + $1.value }, merged.values.sorted(), merged.contains { $0.key == "z" })
for (k, v) in merged.sorted(by: { $0.value > $1.value }).prefix(2) { print(k, v, terminator: "; ") }; print()
var counts = [String: Int](); "a b a c b a".split(separator: " ").forEach { counts[String($0), default: 0] += 1 }
print(counts.sorted { ($1.value, $0.key) < ($0.value, $1.key) }.map(\.key))
let src = ["a": 1, "b": 2]
let m = src.map { ($1, $0) }
let d = Dictionary(uniqueKeysWithValues: m)
print(d.sorted { $0.key < $1.key })
let m2: [(Int, String)] = src.map { ($1, $0) }
print(Dictionary(uniqueKeysWithValues: m2).sorted { $0.key < $1.key })
let e = Dictionary(uniqueKeysWithValues: zip([1, 2], ["x", "y"]))
print(e.sorted { $0.key < $1.key })
