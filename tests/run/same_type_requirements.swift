// Same-type requirements (#296): between associated types, and on a function's own parameters.

protocol Container {
    associatedtype Item
    var count: Int { get }
    func item(at i: Int) -> Item
}

struct Stack<Element>: Container {
    var items: [Element] = []
    mutating func push(_ x: Element) { items.append(x) }
    var count: Int { return items.count }
    func item(at i: Int) -> Element { return items[i] }
}

struct Wrapper: Container {
    var values: [Int]
    var count: Int { return values.count }
    func item(at i: Int) -> Int { return values[i] }
}

func allItemsMatch<C1: Container, C2: Container>(_ a: C1, _ b: C2) -> Bool where C1.Item == C2.Item, C1.Item: Equatable {
    if a.count != b.count { return false }
    for i in 0..<a.count {
        if a.item(at: i) != b.item(at: i) { return false }
    }
    return true
}

func increment<T>(_ x: T) -> T where T == Int { return x + 1 }

func bothEqual<T, U: Equatable>(_ a: T, _ b: U) -> Bool where T == U {
    return a == b
}

func three<T: Comparable, U, V>(_ a: T, _ b: U, _ c: V) -> T where T == U, U == V {
    return max(a, max(b, c))
}

struct Pair<First, Second> {
    var first: First
    var second: Second
    func isFirst<A: Equatable>(_ a: A) -> Bool where A == First, First: Equatable { return a == first }
}

struct Labeled<T> {
    var label: String
    var value: T
    init<U>(_ label: String, _ v: U) where U == T { self.label = label; self.value = v }
}

func sameElements<A: Sequence, B: Sequence>(_ a: A, _ b: B) -> Bool where A.Element == B.Element, A.Element: Equatable {
    var xs: [A.Element] = []
    for x in a { xs.append(x) }
    var ys: [B.Element] = []
    for y in b { ys.append(y) }
    return xs == ys
}

func firstMatch<S: Sequence, T>(_ s: S, _ t: T) -> Bool where T == S.Element, T: Equatable {
    for x in s { if x == t { return true } }
    return false
}

var s = Stack<Int>()
s.push(1); s.push(2)
print(allItemsMatch(copy s, Wrapper(values: [1, 2])))
print(allItemsMatch(s, Wrapper(values: [1, 3])))
print(increment(41))
print(bothEqual("a", "a"))
print(three(4, 9, 2))
print(Pair(first: 3, second: "x").isFirst(3))
print(Labeled("n", 5).value)
print(sameElements([1, 2, 3], [1, 2, 3]), sameElements([1, 2, 3], [1, 2]), sameElements(["a"], ["a"]))
print(firstMatch([1, 2, 3], 2), firstMatch(["x"], "y"))
