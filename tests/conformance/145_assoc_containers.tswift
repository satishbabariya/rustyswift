// A protocol with an associated type and two conforming containers (a FIFO queue and a
// LIFO stack); generic functions fill and drain either one, and move a buffer's contents
// into a stack of the same element type.
protocol Buffer {
    associatedtype Element
    var isEmpty: Bool { get }
    mutating func put(_ e: Element)
    mutating func take() -> Element?
}

struct Queue<Element>: Buffer {
    private var items: [Element] = []
    private var head = 0
    var isEmpty: Bool { head >= items.count }
    mutating func put(_ e: Element) { items.append(e) }
    mutating func take() -> Element? {
        guard head < items.count else { return nil }
        head += 1
        return items[head - 1]
    }
}

struct Stack<Element>: Buffer {
    private var items: [Element] = []
    var isEmpty: Bool { items.isEmpty }
    mutating func put(_ e: Element) { items.append(e) }
    mutating func take() -> Element? { items.popLast() }
}

func fill<B: Buffer>(_ b: inout B, with xs: [B.Element]) {
    for x in xs {
        b.put(x)
    }
}

func drain<B: Buffer>(_ b: inout B) -> [B.Element] {
    var out: [B.Element] = []
    while let x = b.take() {
        out.append(x)
    }
    return out
}

func moveAll<A: Buffer>(_ a: inout A, into s: inout Stack<A.Element>) -> Int {
    var n = 0
    while let x = a.take() {
        s.put(x)
        n += 1
    }
    return n
}

var q = Queue<Int>()
var s = Stack<Int>()
fill(&q, with: [1, 2, 3, 4])
fill(&s, with: [1, 2, 3, 4])
print(drain(&q), drain(&s), q.isEmpty, s.isEmpty)

var words = Queue<String>()
fill(&words, with: ["a", "b", "c"])
var more = Stack<String>()
fill(&more, with: ["x", "y"])
print(moveAll(&words, into: &more), words.isEmpty, drain(&more))

q.put(10)
q.put(20)
print(q.take() ?? -1, q.take() ?? -1, q.take() ?? -1)
