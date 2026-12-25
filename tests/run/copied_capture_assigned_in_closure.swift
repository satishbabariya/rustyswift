// A closure that keeps its own copy of a captured variable (here because the program
// observes object lifetimes, through `weak` and `deinit`) can still change that copy.
class Node<T> {
    var value: T
    var next: Node<T>?
    init(_ v: T, next: Node<T>? = nil) { value = v; self.next = next }
}
final class LinkedList<T>: Sequence {
    private var head: Node<T>?
    func prepend(_ v: T) { head = Node(v, next: head) }
    func makeIterator() -> AnyIterator<T> {
        var cur = head
        return AnyIterator { defer { cur = cur?.next }; return cur?.value }
    }
    func values() -> AnyIterator<T> {
        var cur = head
        return AnyIterator { let v = cur?.value; cur = cur?.next; return v }
    }
}
class Owner {
    weak var list: LinkedList<Int>?
    deinit { print("owner gone") }
}
let l = LinkedList<Int>()
for i in 1...4 { l.prepend(i * 10) }
print(Array(l), Array(l.values()))
do {
    let o = Owner()
    o.list = l
    print(o.list?.map { $0 + 1 } ?? [])
}
