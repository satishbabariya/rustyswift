// Set algorithms: union/intersection/subtracting/symmetricDifference, subset tests, insert's
// result tuple, formUnion/remove, and deduplicating while keeping first-occurrence order.
let a: Set = [1, 2, 3, 4, 5]
let b: Set = [4, 5, 6, 7]
print(a.union(b).sorted(), a.intersection(b).sorted())
print(a.subtracting(b).sorted(), a.symmetricDifference(b).sorted())
print(Set([1, 2]).isSubset(of: a), a.isSuperset(of: [2, 3]), a.isDisjoint(with: [8, 9]))
var seen = Set<String>()
let r1 = seen.insert("x")
let r2 = seen.insert("x")
print(r1.inserted, r2.inserted, r2.memberAfterInsert, seen.count)
func dedupe(_ xs: [Int]) -> [Int] {
    var seen = Set<Int>()
    var out: [Int] = []
    for x in xs where !seen.contains(x) {
        seen.insert(x)
        out.append(x)
    }
    return out
}
print(dedupe([3, 1, 3, 2, 1, 4]))
var tags: Set<String> = ["swift", "rust"]
tags.formUnion(["go", "swift"])
tags.remove("rust")
print(tags.sorted(), tags.contains("go"), tags.count)
let letters = Set("mississippi")
print(letters.count, String(letters.sorted()))
