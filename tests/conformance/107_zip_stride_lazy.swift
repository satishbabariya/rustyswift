// zip, stride(from:to:by:) and stride(from:through:by:), lazy sequences evaluated on demand,
// sequence(first:next:), repeatElement, and chunking an array with stride.
let a = [1, 2, 3, 4]
let b = ["one", "two", "three"]
print(Array(zip(a, b)).map { "\($0.0)-\($0.1)" })
print(zip(a, a.dropFirst()).map { $1 - $0 }, Array(zip(a, b)).count)
print(Array(stride(from: 0, to: 10, by: 3)), Array(stride(from: 10, through: 0, by: -5)))
print(Array(stride(from: 1.0, through: 2.0, by: 0.25)))
var evaluated: [Int] = []
let lazyEvens = (1...).lazy.filter { n in
    evaluated.append(n)
    return n % 2 == 0
}.map { $0 * $0 }
print(Array(lazyEvens.prefix(3)))
print(evaluated)
let firstBig = (1...).lazy.map { $0 * $0 * $0 }.first { $0 > 500 }
print(firstBig!)
let powers = sequence(first: 1) { $0 < 200 ? $0 * 3 : nil }
print(Array(powers))
let collatz = Array(sequence(first: 6) { $0 == 1 ? nil : ($0 % 2 == 0 ? $0 / 2 : 3 * $0 + 1) })
print(collatz, collatz.count)
print(Array(repeatElement("ab", count: 3)).joined())
let data = Array(1...10)
let chunks = stride(from: 0, to: data.count, by: 4).map { Array(data[$0..<min($0 + 4, data.count)]) }
print(chunks)
for (i, j) in zip(stride(from: 0, to: 6, by: 2), stride(from: 10, to: 0, by: -3)) {
    print(i, j, terminator: "; ")
}
print()
