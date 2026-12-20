// A stored-property default of a generic struct that names the struct's own nested type
// (which carries the struct's generic parameters) or a generic parameter directly.
struct Heap<Element> {
    var storage: [Element] = []
    let less: (Element, Element) -> Bool
    init(by less: @escaping (Element, Element) -> Bool) { self.less = less }
    mutating func push(_ x: Element) {
        storage.append(x)
        storage.sort(by: less)
    }
}
struct PQ<Value, Priority: Comparable> {
    struct Entry { let value: Value; let priority: Priority }
    var heap = Heap<Entry>(by: { a, b in a.priority < b.priority })
    var seen: [Value] = [Value]()
    var n = 0
    mutating func add(_ v: Value, _ p: Priority) {
        heap.push(Entry(value: v, priority: p))
        seen.append(v)
        n += 1
    }
}
var q = PQ<String, Int>()
q.add("b", 2)
q.add("a", 1)
q.add("c", 3)
print(q.heap.storage.map { $0.value }, q.seen, q.n)
var r: PQ<Int, Double> = PQ()
r.add(7, 0.5)
print(r.heap.storage[0].priority, r.n)
