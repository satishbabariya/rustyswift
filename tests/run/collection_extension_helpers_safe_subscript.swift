extension Array where Element: Numeric {
    func sum() -> Element { reduce(0, +) }
    func scaled(by k: Element) -> [Element] { map { $0 * k } }
}
extension Array where Element: Comparable {
    func isSorted() -> Bool { zip(self, dropFirst()).allSatisfy { $0 <= $1 } }
    func clamped(_ lo: Element, _ hi: Element) -> [Element] { map { Swift.min(Swift.max($0, lo), hi) } }
}
extension Sequence where Element: Hashable {
    func frequencies() -> [Element: Int] { reduce(into: [:]) { $0[$1, default: 0] += 1 } }
    func uniqued() -> [Element] { var seen = Set<Element>(); return filter { seen.insert($0).inserted } }
}
extension Collection {
    subscript(safe i: Index) -> Element? { indices.contains(i) ? self[i] : nil }
    func chunked(_ n: Int) -> [[Element]] {
        var out: [[Element]] = []; var cur: [Element] = []
        for x in self { cur.append(x); if cur.count == n { out.append(cur); cur = [] } }
        if !cur.isEmpty { out.append(cur) }
        return out
    }
}
print([1, 2, 3].sum(), [1.5, 2].scaled(by: 2), [1, 2, 2, 5].isSorted(), [3, 9, -1].clamped(0, 5))
print("mississippi".frequencies().sorted { $0.key < $1.key }.map { "\($0.key)\($0.value)" }.joined(), [3, 1, 3, 2, 1].uniqued())
print([10, 20][safe: 1] ?? -1, [10, 20][safe: 5] ?? -1, Array(1...7).chunked(3), "abcde".chunked(2).map { String($0) })
