// A generic type's `description` printing its own type parameter, and a conditional
// `CustomStringConvertible` conformance (#397)
struct SortedList<Element: Comparable>: CustomStringConvertible {
    private var storage: [Element] = []
    init(_ xs: [Element]) { storage = xs.sorted() }
    var first: Element? { storage.first }
    var description: String { "\(storage) (first \(String(describing: first)))" }
}
print(SortedList([3, 1, 2]))
print([SortedList(["b", "a"])])
let words = SortedList(["pear", "fig"])
print("words: \(words)", words.description)

struct Pair<A, B>: CustomStringConvertible {
    let a: A
    let b: B
    var description: String { "<\(a)|\(b)>" }
}
print(Pair(a: 1, b: "x"), Pair(a: Pair(a: 2.5, b: true), b: [1]))

struct Stack<Element> {
    private var items: [Element] = []
    mutating func push(_ x: Element) { items.append(x) }
    var count: Int { items.count }
}
extension Stack: CustomStringConvertible where Element: CustomStringConvertible {
    var description: String { "Stack\(items)" }
}
var s = Stack<Int>()
s.push(1)
s.push(2)
print(s, "\(s)", s.description, [s])
struct Token { let id: Int }
var t = Stack<Token>()
t.push(Token(id: 1))
print(t.count)
