// map, filter, reduce, compactMap, flatMap, grouping and friends.
let words = ["apple", "Banana", "cherry", "date", "elderberry", "fig"]
print(words.map { $0.count })
print(words.filter { $0.count > 4 })
print(words.reduce(0) { $0 + $1.count })
print(words.map { $0.uppercased() }.sorted())
print(String(words.compactMap { $0.first }))
let byLength = Dictionary(grouping: words, by: { $0.count })
for k in byLength.keys.sorted() {
    print(k, byLength[k]!)
}
let numbers = Array(1...10)
print(numbers.filter { $0 % 2 == 0 }.map { $0 * $0 }.reduce(0) { $0 + $1 })
let (evens, odds) = numbers.reduce(into: ([Int](), [Int]())) { acc, n in
    if n % 2 == 0 {
        acc.0.append(n)
    } else {
        acc.1.append(n)
    }
}
print(evens, odds)

func applyN(_ f: (Int) -> Int, _ n: Int, _ x: Int) -> Int {
    var v = x
    for _ in 0..<n {
        v = f(v)
    }
    return v
}
print(applyN({ $0 * 2 }, 10, 1))
print(words.max { $0.count < $1.count }!)
print(words.contains { $0.hasPrefix("ch") })
let flat = [[1, 2], [3], [4, 5, 6]].flatMap { $0 }
print(flat, flat.count)
print(numbers.prefix(while: { $0 < 4 }), numbers.drop(while: { $0 < 8 }))
