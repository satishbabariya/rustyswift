// Ownership: `copy` (valid Swift 5.9+) shares a new node between the list and its tail.
// A generic value type that stores generic class references: a queue built on a linked list
// of nodes, and a binary search tree whose wrapper struct owns the root.
final class ListNode<Element> {
    let value: Element
    var next: ListNode<Element>?

    init(_ value: Element) {
        self.value = value
    }
}

struct Queue<Element> {
    var head: ListNode<Element>?
    var tail: ListNode<Element>?
    var count = 0

    mutating func enqueue(_ value: Element) {
        let node = ListNode(value)
        if tail == nil {
            head = copy node
        } else {
            tail!.next = copy node
        }
        tail = node
        count += 1
    }

    mutating func dequeue() -> Element? {
        guard head != nil else { return nil }
        let value = head!.value
        head = head!.next
        if head == nil {
            tail = nil
        }
        count -= 1
        return value
    }
}

final class TreeNode<Key: Comparable> {
    let key: Key
    var left: TreeNode<Key>?
    var right: TreeNode<Key>?

    init(_ key: Key) {
        self.key = key
    }

    func insert(_ k: Key) {
        if k < key {
            if let l = left { l.insert(k) } else { left = TreeNode(k) }
        } else {
            if let r = right { r.insert(k) } else { right = TreeNode(k) }
        }
    }

    func inOrder(_ visit: (Key) -> Void) {
        left?.inOrder(visit)
        visit(key)
        right?.inOrder(visit)
    }

    var height: Int {
        1 + max(left?.height ?? 0, right?.height ?? 0)
    }
}

struct SearchTree<Key: Comparable> {
    var root: TreeNode<Key>?

    mutating func insert(_ k: Key) {
        if root == nil {
            root = TreeNode(k)
        } else {
            root!.insert(k)
        }
    }

    func sorted() -> [Key] {
        var out: [Key] = []
        root?.inOrder { out.append($0) }
        return out
    }
}

var q = Queue<String>()
for word in ["first", "second", "third"] {
    q.enqueue(word)
}
print(q.dequeue() ?? "-", q.count)
q.enqueue("fourth")
while let w = q.dequeue() {
    print(w)
}
print(q.head == nil, q.tail == nil)

var t = SearchTree<Int>()
for k in [50, 30, 70, 20, 40, 60, 80, 35] {
    t.insert(k)
}
print(t.sorted())
print(t.root?.height ?? 0)

let single = Queue(head: ListNode(7), tail: nil, count: 1)
print(single.head?.value ?? 0)
