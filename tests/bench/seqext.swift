// `extension Sequence` members (#372) on an Array, a range, a Set and a String: each member is
// lowered once, for every sequence, and reads the receiver in place.
extension Sequence where Element == Int {
    func sumOfSquares() -> Int {
        var s = 0
        for x in self { s = s &+ x &* x }
        return s
    }
    func countOdd() -> Int { reduce(0) { $1 % 2 == 1 ? $0 + 1 : $0 } }
}
extension Sequence where Element: Comparable {
    func largest() -> Element? {
        var best: Element? = nil
        for x in self {
            if let b = copy best, b >= x { continue }
            best = x
        }
        return best
    }
}

var xs: [Int] = []
var seed = 7
for _ in 0..<200_000 {
    seed = (seed &* 1103515245 &+ 12345) & 0x7fffffff
    xs.append(seed % 1000)
}
let set = Set(xs)
let text = String(repeating: "rustyswift sequence ", count: 500)

var checksum = 0
for round in 0..<60 {
    checksum = checksum &+ xs.sumOfSquares() &+ xs.countOdd() &+ xs.largest()!
    checksum = checksum &+ (0..<(100_000 + round)).sumOfSquares() &+ (1...50_000).countOdd()
    checksum = checksum &+ set.sumOfSquares() &+ set.largest()!
    checksum = checksum &+ Int(text.largest()!.asciiValue!)
}
print("checksum: \(checksum)")
