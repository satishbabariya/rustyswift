// A generic FIFO queue built from two stacks: elements move from the inbox to the outbox only
// when the outbox is empty, private(set) transfer statistics, peek, and draining with while-let.
struct TwoStackQueue<T> {
    private var inbox: [T] = []
    private var outbox: [T] = []
    private(set) var transfers = 0
    var count: Int { inbox.count + outbox.count }
    var isEmpty: Bool { count == 0 }

    mutating func enqueue(_ x: T) {
        inbox.append(x)
    }

    private mutating func shift() {
        if outbox.isEmpty {
            while let x = inbox.popLast() {
                outbox.append(x)
                transfers += 1
            }
        }
    }

    mutating func dequeue() -> T? {
        shift()
        return outbox.popLast()
    }

    mutating func peek() -> T? {
        shift()
        return outbox.last
    }
}

var q = TwoStackQueue<Int>()
for i in 1...4 {
    q.enqueue(i)
}
print(q.dequeue()!, q.dequeue()!, q.count)
q.enqueue(5)
print(q.peek()!, q.count, q.transfers)
var drained: [Int] = []
while let x = q.dequeue() {
    drained.append(x)
}
print(drained, q.isEmpty, q.transfers)
var names = TwoStackQueue<String>()
for n in ["ann", "bob"] {
    names.enqueue(n)
}
names.enqueue("cy")
print(names.dequeue() ?? "-", names.dequeue() ?? "-", names.dequeue() ?? "-", names.dequeue() ?? "-")
