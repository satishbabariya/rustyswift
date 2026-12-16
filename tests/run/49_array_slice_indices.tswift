// Array slices keep their base Array's indices (#103).
let xs = [10, 20, 30, 40, 50]
let tail = xs[2...]
print(tail.firstIndex(of: 40)!, tail.startIndex, tail.endIndex, tail.first!, tail.count)
print(tail[3], tail[tail.startIndex], xs[tail.firstIndex(of: 50)!])
print(xs[1..<4].firstIndex(where: { $0 > 15 })!, xs.dropFirst(2).startIndex, xs.dropFirst(2).indices)
print(xs.suffix(2).startIndex, xs.prefix(2).endIndex, xs.dropLast(2).indices)
print(tail.lastIndex(of: 30)!, tail.lastIndex(where: { $0 < 50 })!)

// slicing a slice uses the same indices
let mid = tail[3...4]
print(mid, mid.startIndex, mid[4])
for i in tail.indices {
    print(i, tail[i], terminator: "; ")
}
print()

// a slice behaves like an Array otherwise
print(tail.map { $0 / 10 }, tail.contains(30), tail.reduce(0, +), tail.sorted(by: >))
print(tail == [30, 40, 50], Array(tail), Array(tail).startIndex)
var s = xs[1...3]
s[2] = 99
s.append(7)
print(s, s.indices, s.removeFirst(), s.startIndex)
for x in xs[3...] {
    print(x, terminator: " ")
}
print()
let joined = xs[..<2] + [1, 2]
print(joined, joined.startIndex)
