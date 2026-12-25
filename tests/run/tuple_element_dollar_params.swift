let dict = ["b": 2, "a": 1]
print(dict.sorted(by: <).map { "\($0)=\($1)" })
print(dict.sorted { $0.key < $1.key }.map { "\($0)=\($1)" })
print(dict.map { "\($0)=\($1)" }.sorted())
print(dict.sorted(by: <).map { k, v in "\(k)=\(v)" })
let pairs = [("x", 1)]
print(pairs.map { "\($0)-\($1)" })
let counts = ["x": 3, "y": 1]
print(counts.filter { $0.value > 1 }.map { $0.key }, counts.map { $1 * 2 }.sorted())
let triples = [(1, "a", true)]
print(triples.map { "\($0)\($1)\($2)" })
