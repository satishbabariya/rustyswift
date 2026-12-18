// Sequence parameters that accept a borrowed sequence (docs/design/proposals/stdlib-in-rustyswift.md
// §5.2): `S: Sequence where S.Element == X` and `some Sequence<X>` take an Array, a Set, a range,
// a literal, or `borrow xs`, which reads `xs` in place.

extension Set {
    func merged(with other: some Sequence<Element>) -> Set<Element> {
        var r = self
        for x in other { r.insert(x) }
        return r
    }
    func sharing<S: Sequence>(_ other: S) -> [Element] where S.Element == Element {
        other.filter { contains($0) }
    }
}

func joined<S: Sequence>(_ words: S) -> String where S.Element == String {
    var out = ""
    for w in words { out += w + "." }
    return out
}

func total(_ xs: some Sequence<Int>) -> Int { xs.reduce(0, +) }

func stats<S: Sequence>(_ s: S) -> (count: Int, hasThree: Bool, first: S.Element?) where S.Element == Int {
    let all = Array(s)
    return (all.count, s.contains(3), all.first)
}

func forward<S: Sequence>(_ s: S) -> Int where S.Element == Int { total(s) * 2 }

func describe<S: Sequence>(_ s: S) -> [String] where S.Element: CustomStringConvertible {
    s.map { $0.description }
}

func longest<S: Sequence>(_ words: S) -> S.Element? where S.Element == String {
    var best: S.Element? = nil
    for w in words where w.count > (best?.count ?? -1) { best = w }
    return best
}

let words = ["pear", "fig", "banana"]
let primes: Set = [2, 3, 5]
let ages = ["ann": 31]

print(joined(borrow words), joined(words), joined(["x"]), words.count)
print(total(borrow primes), total([1, 2]), total(1...4), total(borrow [5, 6]))
print(stats(borrow primes).count, stats(borrow primes).hasThree, stats([7]).first ?? 0, stats(0..<3).count)
print(forward(borrow primes), forward(1...3))
print(describe(borrow words), describe(borrow primes).sorted(), describe(1...2))
print(longest(borrow words) ?? "-", longest([String]()) ?? "-")
print(primes.merged(with: borrow [7, 2]).sorted(), primes.merged(with: 1...2).sorted(), primes.sharing(borrow [3, 4, 5]))
var fruit: Set = ["kiwi"]
fruit.formUnion(borrow words)
print(fruit.sorted(), fruit.union(borrow words).count, Set(words).isSubset(of: borrow fruit), words)
for (k, v) in borrow ages { print(k, v) }
