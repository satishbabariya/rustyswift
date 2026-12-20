// A `RandomAccessCollection` whose `Index` is `Int` gets `index(after:)` and `index(before:)`
// from the standard library, so `startIndex`, `endIndex` and a subscript are enough.
struct Countdown: RandomAccessCollection {
    let from: Int
    var startIndex: Int { 0 }
    var endIndex: Int { from }
    subscript(i: Int) -> Int { from - i }
}

let c = Countdown(from: 4)
print(Array(c), c.count, c.first!, c.last!, Array(c.reversed()))
print(c.index(after: 1), c.index(before: 3), c.index(c.startIndex, offsetBy: 2))
for x in c where x % 2 == 0 { print("even", x) }
print(c.map { $0 * 10 }, c.firstIndex(of: 2)!, c.dropFirst().count)
