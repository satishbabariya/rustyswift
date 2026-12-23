var ring = Ring<Int>(capacity: 4)
for n in 1...6 {
    if let dropped = ring.push(n * 10) {
        print("dropped \(dropped)")
    }
}
print(ring)
print("count \(ring.count), first \(ring.first!), last \(ring.last!)")
print("indices \(Array(ring.indices))")
print("reversed \(Array(ring.reversed()))")
print("offset 2: \(ring[offset: 2]), offsets 1..<3: \(ring[offsets: 1..<3])")

// slicing keeps the ring's indices
let middle = ring[ring.index(after: ring.startIndex)..<ring.index(before: ring.endIndex)]
print("slice \(Array(middle)) from \(middle.startIndex) to \(middle.endIndex), first \(middle.first!)")
print("slice sum \(middle.reduce(0, +)), max \(middle.max()!)")

// MutableCollection: in-place algorithms
ring[RingIndex(offset: 0)] = 99
ring.swapAt(ring.startIndex, ring.index(before: ring.endIndex))
print("after swap \(ring)")
ring.sort()
print("sorted in place \(ring)")
ring.reverse()
print("reversed in place \(ring)")

// the generic algorithms
print("mean \(ring.mean()!), median \(ring.median()!)")
print("firstIndex(of: 40) \(ring.firstIndex(of: 40)!)")
print("contains 50: \(ring.contains(50)), allSatisfy > 20: \(ring.allSatisfy { $0 > 20 })")
print("prefix 2 \(Array(ring.prefix(2))), suffix 2 \(Array(ring.suffix(2))), dropFirst \(Array(ring.dropFirst()))")
print("chunks \(ring.chunks(of: 3).map { Array($0) })")
print("palindromes \(Ring(capacity: 5, [1, 2, 3, 2, 1]).isPalindrome) \(Ring(capacity: 3, "abc").isPalindrome) \([7, 7].isPalindrome)")
print("equal \(Ring(capacity: 3, [1, 2, 3]) == Ring(capacity: 5, [1, 2, 3])) \(Ring(capacity: 3, [1, 2]) == Ring(capacity: 3, [2, 1]))")

// pops, then a wrapped ring of strings
var words = Ring<String>(capacity: 3, ["a", "b", "c", "d", "e"])
print(words, words.popFirst()!, words)
words.push("f")
words.push("g")
print(words, words.joined(separator: "-"), words.map { $0.uppercased() })
print("moving averages \(movingAverages([3, 5, 7, 9, 11, 2], window: 3))")
print("array median \([5, 1, 4].median()!), slice mean \([1, 2, 3, 4][1...].mean()!)")
