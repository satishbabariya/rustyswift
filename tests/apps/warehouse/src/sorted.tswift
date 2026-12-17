/// An Array kept in ascending order. Lookups are binary searches.
struct SortedList<Element: Comparable>: RandomAccessCollection, CustomStringConvertible {
    private var storage: [Element] = []

    init() {}

    init<S: Sequence>(_ elements: S) where S.Element == Element {
        storage = elements.sorted()
    }

    var startIndex: Int { 0 }
    var endIndex: Int { storage.count }
    func index(after i: Int) -> Int { i + 1 }
    func index(before i: Int) -> Int { i - 1 }
    subscript(position: Int) -> Element { storage[position] }

    /// Where `value` is, or where it would go.
    func insertionPoint(for value: borrowing Element) -> Int {
        var lo = 0
        var hi = storage.count
        while lo < hi {
            let mid = (lo + hi) / 2
            if storage[mid] < value {
                lo = mid + 1
            } else {
                hi = mid
            }
        }
        return lo
    }

    mutating func insert(_ value: Element) {
        let at = insertionPoint(for: value)
        storage.insert(value, at: at)
    }

    func contains(_ value: borrowing Element) -> Bool {
        let i = insertionPoint(for: value)
        return i < storage.count && storage[i] == value
    }

    @discardableResult
    mutating func remove(_ value: borrowing Element) -> Bool {
        let i = insertionPoint(for: value)
        guard i < storage.count && storage[i] == value else { return false }
        storage.remove(at: i)
        return true
    }

    /// The elements in `lower...upper`.
    func range(_ lower: Element, _ upper: Element) -> [Element] {
        var out: [Element] = []
        var i = insertionPoint(for: lower)
        while i < storage.count && storage[i] <= upper {
            out.append(storage[i])
            i += 1
        }
        return out
    }

    var description: String { "\(storage)" }
}
