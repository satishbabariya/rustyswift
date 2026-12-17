// #265: module qualification (`Swift.min`) reaches the global function even where a member
// of the same name shadows it.
struct Range2 {
    let lo: Int
    let hi: Int
    func min(_ x: Int) -> Int { Swift.min(x, hi) }
    var max: Int { Swift.max(lo, hi) }
}
let r = Range2(lo: 3, hi: 9)
print(Swift.min(4, 2), Swift.max(1, 7), r.min(20), r.max)
let n: Swift.Int = Swift.Int("42")!
print(n, Swift.abs(-3), Swift.String(5) + "!", Swift.Int.max > 0)
