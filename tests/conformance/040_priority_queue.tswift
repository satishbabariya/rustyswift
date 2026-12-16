// A generic binary min-heap priority queue.
struct PriorityQueue<T> {
    private var heap: [(priority: Int, value: T)] = []

    var count: Int { heap.count }
    var isEmpty: Bool { heap.isEmpty }

    mutating func push(_ value: T, priority: Int) {
        heap.append((priority, value))
        var i = heap.count - 1
        while i > 0 {
            let parent = (i - 1) / 2
            if heap[parent].priority <= heap[i].priority { break }
            heap.swapAt(parent, i)
            i = parent
        }
    }

    mutating func pop() -> T? {
        if heap.isEmpty { return nil }
        heap.swapAt(0, heap.count - 1)
        let top = heap.removeLast()
        var i = 0
        while true {
            let l = 2 * i + 1, r = 2 * i + 2
            var smallest = i
            if l < heap.count && heap[l].priority < heap[smallest].priority { smallest = l }
            if r < heap.count && heap[r].priority < heap[smallest].priority { smallest = r }
            if smallest == i { break }
            heap.swapAt(i, smallest)
            i = smallest
        }
        return top.value
    }
}

var pq = PriorityQueue<String>()
let tasks = [("write tests", 3), ("fix bug", 1), ("lunch", 5), ("review", 2), ("deploy", 4), ("coffee", 0)]
for (name, p) in tasks {
    pq.push(name, priority: p)
}
print(pq.count)
while let t = pq.pop() {
    print(t)
}
print(pq.isEmpty)

var nums = PriorityQueue<Int>()
for x in [9, 4, 7, 1, 8, 2, 2, 6] {
    nums.push(x, priority: x)
}
var sorted: [Int] = []
while let x = nums.pop() {
    sorted.append(x)
}
print(sorted)
