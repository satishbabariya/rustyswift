// arrays with nil elements are optional; dictionary pairs keep their labels
let a = [1, nil, 3]
print(a, a.compactMap { $0 }, ["x", nil], [1.5, nil])
let b: [Int] = [1, 2]
print([true, false], [b, []])
let d = ["b": 2, "a": 1]
print(d.sorted { $0.key < $1.key })
let p = Dictionary(uniqueKeysWithValues: zip(["a", "b"], [1, 2]))
print(p.sorted { $0.key < $1.key })
let q: [String: Int] = Dictionary(uniqueKeysWithValues: [("x", 1)])
print(q.sorted { $0.key < $1.key }, d.min { $0.value < $1.value }!)
