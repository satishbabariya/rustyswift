var x: UInt8 = 250
x &+= 10
print(x)
var a = [Int8(127)]
a[0] &+= 1
print(a[0])
print(Int8(1) &<< 9, UInt8(255) &>> 9, Int.max &+ 1 == Int.min, UInt8(0) &- 1, UInt8(200) &* 2)

var primes: Set = [2, 3, 5, 7]
let odds: Set = [1, 3, 5, 7, 9]
let (inserted, _) = primes.insert(3)
print(inserted, primes.insert(11).inserted)
print(primes.union(odds).sorted(), primes.intersection(odds).sorted())
print(Set([3, 5]).isSubset(of: primes), odds.count)

let words = ["b", "a", "b", "c"]
var seen = Set<String>()
var unique: [String] = []
for w in words {
    if !seen.contains(w) {
        seen.insert(w)
        unique.append(w)
    }
}
print(unique)
