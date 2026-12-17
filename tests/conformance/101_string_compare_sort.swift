// String comparison and sorting: lexicographic order by scalars, case-insensitive sort via
// lowercased keys, sorting by length then alphabetically, min/max, canonical equality in sort.
let names = ["bob", "Alice", "émile", "Zoe", "alice", "Bob", "eve"]
print(names.sorted())
print(names.sorted { $0.lowercased() < $1.lowercased() || ($0.lowercased() == $1.lowercased() && $0 < $1) })
print(names.sorted { ($0.count, $0) < ($1.count, $1) })
print(names.min()!, names.max()!)
print("apple" < "apricot", "Zebra" < "apple", "a" < "ab", "" < "a")
print("e\u{301}" == "é", "e\u{301}" < "f", "é" > "e")
let versions = ["1.10", "1.2", "1.9", "2.0", "1.2.1"]
let sortedVersions = versions.sorted { a, b in
    let pa = a.split(separator: ".").map { Int($0)! }
    let pb = b.split(separator: ".").map { Int($0)! }
    for i in 0..<min(pa.count, pb.count) where pa[i] != pb[i] {
        return pa[i] < pb[i]
    }
    return pa.count < pb.count
}
print(sortedVersions)
var words = ["delta", "Alpha", "charlie", "Bravo"]
words.sort { $0.uppercased() > $1.uppercased() }
print(words)
print(["b", "a", "c"].sorted(by: >), ["x"].sorted().first!)
