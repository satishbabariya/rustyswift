struct Stack<Element>: Sequence {
  private var items: [Element] = []
  mutating func push(_ e: Element) { items.append(e) }
  mutating func pop() -> Element? { items.popLast() }
  var isEmpty: Bool { items.isEmpty }
  func makeIterator() -> IndexingIterator<[Element]> { items.reversed().makeIterator() }
}
extension Stack: ExpressibleByArrayLiteral { init(arrayLiteral es: Element...) { items = es } }
extension Stack where Element: Numeric { var sum: Element { items.reduce(0, +) } }
var s: Stack<Int> = [1, 2, 3]; s.push(4)
print(Array(s), s.sum, s.map { $0 * 2 }, s.contains(3))
func balanced(_ str: String) -> Bool {
  var st = Stack<Character>(); let pairs: [Character: Character] = [")": "(", "]": "[", "}": "{"]
  for c in str { if "([{".contains(c) { st.push(c) } else if let o = pairs[c] { guard st.pop() == o else { return false } } }
  return st.isEmpty
}
print(["(a[b]{c})", "(]", "((", "{[()()]}"].map(balanced))
struct Pair<A: Comparable, B> { let a: A; let b: B }
func maxBy<A, B>(_ ps: [Pair<A, B>]) -> B? { ps.max { $0.a < $1.a }?.b }
print(maxBy([Pair(a: 3, b: "x"), Pair(a: 9, b: "y"), Pair(a: 1, b: "z")]) ?? "none")
