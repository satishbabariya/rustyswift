// Generic functions and types.
// Ownership: `Box.map` moves `value` out of `self`, so it is a `consuming` method (valid Swift 5.9+).
func swapPair<A, B>(_ p: (A, B)) -> (B, A) {
    (p.1, p.0)
}
print(swapPair((1, "one")))

func largest<T: Comparable>(_ xs: [T]) -> T? {
    guard var best = xs.first else { return nil }
    for x in xs where x > best {
        best = x
    }
    return best
}
print(largest([3, 9, 2])!)
print(largest(["pear", "apple", "zoo"])!)
print(largest([Int]()))

struct Stack<Element> {
    private var items: [Element] = []
    mutating func push(_ x: Element) { items.append(x) }
    mutating func pop() -> Element? { items.popLast() }
    func peek() -> Element? { items.last }
    var size: Int { items.count }
}
var st = Stack<String>()
st.push("a")
st.push("b")
st.push("c")
print(st.size, st.peek()!)
print(st.pop()!, st.pop()!, st.size)

struct Pair<T: Equatable> {
    let first: T
    let second: T
    var isSame: Bool { first == second }
}
print(Pair(first: 1, second: 1).isSame, Pair(first: "a", second: "b").isSame)

func countMatches<T: Equatable>(_ xs: [T], _ target: T) -> Int {
    var n = 0
    for x in xs where x == target {
        n += 1
    }
    return n
}
print(countMatches([1, 2, 1, 1], 1), countMatches(["a", "b"], "c"))

struct Box<T> {
    var value: T
    consuming func map<U>(_ f: (T) -> U) -> Box<U> {
        Box<U>(value: f(value))
    }
}
let b = Box(value: 21).map { $0 * 2 }.map { "v=\($0)" }
print(b.value)
