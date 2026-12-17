// Set algebra; results are sorted before printing because Set order is unspecified.
var primes: Set = [2, 3, 5, 7]
let odds: Set = [1, 3, 5, 7, 9]
print(primes.count)
print(primes.contains(5), primes.contains(4))
primes.insert(11)
let (inserted, _) = primes.insert(3)
print(inserted)
print(primes.union(odds).sorted())
print(primes.intersection(odds).sorted())
print(primes.subtracting(odds).sorted())
print(primes.symmetricDifference(odds).sorted())
print(Set([3, 5]).isSubset(of: primes))
primes.remove(2)
print(primes.sorted())
let words = ["b", "a", "b", "c", "a"]
print(Set(words).count)
var seen = Set<String>()
var unique: [String] = []
for w in words {
    if !seen.contains(w) {
        seen.insert(w)
        unique.append(w)
    }
}
print(unique)
