// A member's own `where` clause on its type's parameters (SE-0267): methods, initializers,
// subscripts and static methods of generic types and of extensions, with same-type and
// conformance requirements.

struct Pair<First, Second> {
    var first: First
    var second: Second

    init(first: First, second: Second) {
        self.first = first
        self.second = second
    }

    // only when both halves have one type
    init(both: First) where First == Second {
        first = both
        second = both
    }

    func same() -> Bool where First == Second, First: Equatable {
        first == second
    }

    func swapped() -> Pair where First == Second {
        Pair(first: second, second: first)
    }

    // a constrained member calls another one
    func palindrome() -> Bool where First == Second, First: Equatable {
        same() && swapped().same()
    }

    mutating func flip() where First == Second {
        let t = first
        first = second
        second = t
    }

    static func twin(_ x: First) -> Pair where First == Second {
        Pair(first: x, second: x)
    }

    subscript(i: Int) -> First where First == Second {
        get { i == 0 ? first : second }
        set {
            if i == 0 { first = newValue } else { second = newValue }
        }
    }

    // a conformance requirement alone
    func describeFirst() -> String where First: CustomStringConvertible {
        "first is \(first.description)"
    }

    func larger() -> First where First == Second, First: Comparable {
        first > second ? first : second
    }

    // the member's own generic parameter keeps its requirement
    func startsAny<S: Sequence>(_ s: S) -> Bool where S.Element == First, First: Equatable {
        for x in s where x == first { return true }
        return false
    }
}

extension Pair where First: Numeric {
    // the extension's requirement and the member's together
    func sum() -> First where First == Second { first + second }
}

enum Either<A, B> {
    case left(A)
    case right(B)

    func value() -> A where A == B {
        switch self {
        case .left(let a): return a
        case .right(let b): return b
        }
    }
}

final class Counter<T> {
    var items: [T] = []
    init() {}
    func add(_ x: T) { items.append(x) }
    func total() -> Int where T == Int {
        var s = 0
        for x in items { s += x }
        return s
    }
    func distinct() -> Int where T: Hashable { Set(items).count }
}

extension Array {
    func total() -> Int where Element == Int {
        var s = 0
        for x in self { s += x }
        return s
    }

    func unique() -> [Element] where Element: Hashable {
        var seen = Set<Element>()
        var out: [Element] = []
        for x in self where seen.insert(x).inserted { out.append(x) }
        return out
    }
}

extension Sequence {
    func joinedWords() -> String where Element == String {
        var out = ""
        for w in self { out += out.isEmpty ? w : " " + w }
        return out
    }
}

// a generic caller meets the requirement through its own
func isSame<T: Equatable>(_ p: Pair<T, T>) -> Bool { p.same() }

var p = Pair(both: 3)
print(p.same(), p.swapped().first, p.palindrome())
p[1] = 9
print(p.first, p.second, p[0], p[1])
p.flip()
print(p.first, p.second, p.larger())
print(Pair<String, String>.twin("hi").same())
print(Pair(first: 1, second: "one").describeFirst())
print(p.startsAny([1, 9]), p.startsAny([1, 2]))
print(p.sum(), Pair(first: 1.5, second: 2.25).sum())
print(isSame(Pair(first: "a", second: "a")), isSame(Pair(first: 1, second: 2)))
let e: Either<String, String> = .right("r")
print(e.value(), Either<Int, Int>.left(5).value())
let c = Counter<Int>()
c.add(4)
c.add(4)
c.add(6)
print(c.total(), c.distinct())
print([1, 2, 3].total(), [3, 1, 3, 2, 1].unique())
print(["a", "b", "c"].joinedWords())
