// Extension members reach the standard collections as in Swift: an `extension Sequence` member
// works on ranges, Sets and Dictionaries (#359), and a String or Array extension member wins
// over an `extension Collection` member of the same name (#358).
extension Collection {
    func describe() -> String { "collection of \(count)" }
}
extension String {
    func describe() -> String { "string \(self)" }
}
extension Array {
    func describe() -> String { "array of \(count)" }
}
func generic<C: Collection>(_ c: C) -> String { c.describe() }
print("hi".describe(), [1, 2].describe(), (1...3).describe(), generic("hi"), generic([1]))

extension Sequence where Element == Int {
    func total() -> Int { reduce(0, +) }
}
extension Sequence where Element: Comparable {
    func isAscending() -> Bool {
        var prev: Element? = nil
        for x in self {
            if let p = prev, p > x { return false }
            prev = x
        }
        return true
    }
}
let s: Set<Int> = [3]
print((1...10).total(), (0..<4).total(), s.total(), [1, 2].total())
print((1...3).isAscending(), "abc".isAscending(), [3, 1].isAscending())
