// The Set algebra of the core (`stdlib/Set.swift`; docs/design/proposals/stdlib-in-rustyswift.md
// §2.8): every operation with an Array, a Set, a range, a literal and `borrow` arguments, over Ints
// and Strings, and from generic callers. Its output equals swiftc's for the same program without
// `borrow`.

func show<T: Comparable>(_ s: Set<T>) -> String { "\(s.sorted())" }

let a: Set = [1, 2, 3, 4]
let b: Set = [3, 4, 5]
let xs = [4, 5, 6, 6]

print(show(a.union(b)), show(a.union(xs)), show(a.union(5...7)), show(a.union([9])))
print(show(a.union(borrow b)), show(a.union(borrow xs)), b.count, xs.count)
print(show(a.intersection(b)), show(a.intersection(xs)), show(a.intersection(0..<3)), show(a.intersection(borrow b)))
print(show(a.subtracting(b)), show(a.subtracting(xs)), show(a.subtracting(borrow xs)), show(a.subtracting(2...3)))
print(show(a.symmetricDifference(b)), show(a.symmetricDifference(xs)), show(a.symmetricDifference(borrow b)))
print(show(a.symmetricDifference([1, 1, 9, 9])))

var m = a
m.formUnion(borrow xs)
print(show(m))
m.formIntersection(b)
print(show(m))
m.formIntersection(borrow xs)
print(show(m))
m.subtract([5])
print(show(m))
m.formSymmetricDifference(borrow xs)
print(show(m))
m.formSymmetricDifference(1...2)
print(show(m))
m.subtract(borrow b)
print(show(m))

print(Set([3, 4]).isSubset(of: a), Set([3, 9]).isSubset(of: a), a.isSubset(of: a), a.isSubset(of: borrow xs), Set([5, 6]).isSubset(of: borrow xs))
print(Set([3, 4]).isStrictSubset(of: a), a.isStrictSubset(of: a), Set([4, 5]).isStrictSubset(of: xs), Set([4, 5, 6]).isStrictSubset(of: xs))
print(a.isSuperset(of: [1, 2]), a.isSuperset(of: borrow b), a.isSuperset(of: 1...4), a.isSuperset(of: 1...5), a.isSuperset(of: [Int]()))
print(a.isStrictSuperset(of: [1, 2, 2]), a.isStrictSuperset(of: 1...4), a.isStrictSuperset(of: borrow b))
print(a.isDisjoint(with: [7, 8]), a.isDisjoint(with: borrow b), a.isDisjoint(with: 5...9), a.isDisjoint(with: 4...9))

let s: Set = ["pear", "fig", "kiwi"]
let t: Set = ["fig", "plum"]
let words = ["kiwi", "lime", "lime"]
print(show(s.union(borrow t)), show(s.union(words)), show(s.intersection(borrow words)), show(s.subtracting(borrow t)))
print(show(s.symmetricDifference(borrow t)), show(s.symmetricDifference(["fig", "fig", "date"])))
var u = s
u.formUnion(borrow words)
u.subtract(borrow t)
print(show(u), t.count, words.count)
u.formIntersection(["kiwi", "lime", "pear"])
print(show(u))
u.formSymmetricDifference(borrow words)
print(show(u))
print(s.isSuperset(of: borrow t), s.isSuperset(of: ["fig"]), Set(["fig"]).isSubset(of: borrow s), s.isDisjoint(with: borrow words), t.isDisjoint(with: words))
print(Set(["fig"]).isStrictSubset(of: borrow t), t.isStrictSuperset(of: ["plum"]), t.isStrictSuperset(of: borrow t))
print(show(Set<String>().union(borrow words)), Set<String>().isSubset(of: [String]()), Set<String>().isStrictSubset(of: ["a"]))

func merged<T: Hashable & Comparable>(_ x: Set<T>, _ y: [T]) -> String {
    var r = x.union(y)
    r.formIntersection(y)
    return "\(r.sorted()) \(x.isSuperset(of: y)) \(x.isDisjoint(with: y)) \(x.subtracting(y).sorted())"
}
print(merged(a, xs), merged(s, words))

extension Set {
    func overlapCount<S: Sequence>(_ other: S) -> Int where S.Element == Element {
        intersection(other).count
    }
}
print(a.overlapCount(borrow xs), s.overlapCount(words))
