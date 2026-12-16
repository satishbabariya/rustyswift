// Program extension members named like Rust std methods (`sum`, `find`, `len`, `pow`, …) are\n// the program's, not Rust's `Iterator::sum` or `i64::pow` (#347).
extension Collection where Element == Int {
    func sum() -> Int { reduce(0, +) }
    func product() -> Int { reduce(1, *) }
}
extension Collection where Element: Comparable {
    func find(_ x: Element) -> Bool { contains(x) }
    func any() -> Bool { !isEmpty }
    func len() -> Int { count }
}
extension Array {
    func rev() -> [Element] { reversed() }
    func all() -> Int { count }
}
extension String {
    func chars() -> Int { count }
    func lines() -> [String] { split(separator: "\n").map { String($0) } }
}
extension Int {
    func pow(_ e: Int) -> Int { var r = 1; for _ in 0..<e { r *= self }; return r }
    var abs: Int { self < 0 ? -self : self }
}
print((1...10).sum(), [1, 2, 3].sum(), (1...4).product(), (0..<3).sum())
print((1...3).find(2), [5].find(6), (1...3).any(), (1...3).len(), "héllo".chars())
print([1, 2].rev(), [1, 2].all(), "a\nb".lines())
print(2.pow(10), (-3).abs)

struct Digits: Collection {
    var startIndex: Int { 0 }
    var endIndex: Int { 3 }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { i + 1 }
}
struct Account {
    var xs: [Int]
    func sum() -> Int { xs.sum() * 10 }
}
func twice<C: Collection>(_ c: C) -> Int where C.Element == Int { c.sum() * 2 }
print(Digits().sum(), Account(xs: [1, 2]).sum(), twice(1...3), twice([4]))
