// A protocol with mutating requirements, a two-stack queue, and breadth-first search.
protocol Queue {
    associatedtype Element
    mutating func enqueue(_ e: Element)
    mutating func dequeue() -> Element?
    var isEmpty: Bool { get }
}

struct ArrayQueue<T>: Queue {
    private var inbox: [T] = []
    private var outbox: [T] = []

    var isEmpty: Bool { inbox.isEmpty && outbox.isEmpty }

    mutating func enqueue(_ e: T) {
        inbox.append(e)
    }

    mutating func dequeue() -> T? {
        if outbox.isEmpty {
            while let x = inbox.popLast() {
                outbox.append(x)
            }
        }
        return outbox.popLast()
    }
}

func drain<Q: Queue>(_ q: inout Q) -> [Q.Element] {
    var out: [Q.Element] = []
    while let x = q.dequeue() {
        out.append(x)
    }
    return out
}

var q = ArrayQueue<Int>()
for i in 1...3 {
    q.enqueue(i)
}
print(q.dequeue()!)
q.enqueue(4)
print(drain(&q))
print(q.isEmpty)

let graph: [Int: [Int]] = [0: [1, 2], 1: [3], 2: [3, 4], 3: [5], 4: [5], 5: []]
var dist = [0: 0]
var frontier = ArrayQueue<Int>()
frontier.enqueue(0)
while let node = frontier.dequeue() {
    for next in graph[node]! where dist[next] == nil {
        dist[next] = dist[node]! + 1
        frontier.enqueue(next)
    }
}
print(dist.keys.sorted().map { "\($0):\(dist[$0]!)" }.joined(separator: " "))
