class Node<T> { var value: T; var next: Node<T>?; init(_ v: T, next: Node<T>? = nil) { value = v; self.next = next } }
struct LinkedList<T>: Sequence {
    var head: Node<T>?
    mutating func push(_ v: T) { head = Node(v, next: head) }
    func makeIterator() -> AnyIterator<T> {
        var cur = head
        return AnyIterator { defer { cur = cur?.next }; return cur?.value }
    }
}
var l = LinkedList<Int>(); for i in 1...5 { l.push(i * i) }
print(Array(l), l.map { $0 + 1 }, l.reduce(0, +), l.contains(9), l.first { $0 < 10 } ?? 0)
struct Fib: Sequence, IteratorProtocol { var a = 0, b = 1
    mutating func next() -> Int? { defer { (a, b) = (b, a + b) }; return a } }
print(Array(Fib().prefix(10)), Fib().first { $0 > 100 }!)
let s = stride(from: 10, to: 0, by: -3).map { $0 }
print(s, Array((0..<7)[2..<4]), (1...4).map(String.init).joined(separator: "-"))
var words = ["pear", "fig", "apple", "kiwi"]
words.sort { ($0.count, $0) < ($1.count, $1) }
print(words, words.enumerated().map { "\($0.offset):\($0.element)" })
