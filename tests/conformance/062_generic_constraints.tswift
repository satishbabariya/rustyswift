// Generic constraints, protocol-typed generic arrays and constrained extensions.
// Ownership: `maxBy` passes `x` to `key` and then keeps it, so it says `copy` (valid Swift 5.9+).
protocol Describable {
    var summary: String { get }
}

struct Book: Describable {
    let title: String
    let pages: Int
    var summary: String { "\(title) (\(pages)p)" }
}

struct Song: Describable {
    let name: String
    var summary: String { "~ \(name)" }
}

func summarize<T: Describable>(_ items: [T]) -> String {
    items.map { $0.summary }.joined(separator: "; ")
}
print(summarize([Book(title: "Dune", pages: 412), Book(title: "Emma", pages: 474)]))
print(summarize([Song(name: "Help")]))

func allEqual<T: Equatable>(_ xs: [T]) -> Bool {
    guard let f = xs.first else { return true }
    return xs.allSatisfy { $0 == f }
}
print(allEqual([1, 1, 1]), allEqual(["a", "b"]), allEqual([Int]()))

func maxBy<T, K: Comparable>(_ xs: [T], _ key: (T) -> K) -> T? {
    var best: T? = nil
    var bestKey: K? = nil
    for x in xs {
        let k = key(copy x)
        if bestKey == nil || k > (copy bestKey)! {
            best = x
            bestKey = k
        }
    }
    return best
}
let books = [Book(title: "A", pages: 100), Book(title: "B", pages: 300), Book(title: "C", pages: 200)]
print(maxBy(books) { $0.pages }!.title)
print(maxBy(["kiwi", "banana", "fig"]) { $0.count }!)

func pairUp<A, B>(_ a: [A], _ b: [B]) -> [(A, B)] {
    Array(zip(a, b))
}
print(pairUp([1, 2, 3], ["x", "y"]))

extension Array where Element: Comparable {
    func isSorted() -> Bool {
        for i in indices.dropFirst() where self[i - 1] > self[i] {
            return false
        }
        return true
    }
}
print([1, 2, 2, 5].isSorted(), [3, 1].isSorted())
