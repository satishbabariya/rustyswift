// A member `typealias` of a generic class (and of a struct) used to call its target's
// initializer: `Node(key: k, value: v)` for `typealias Node = LN<K, V>`.
final class LN<K: Hashable, V> {
    let key: K
    var value: V
    var next: LN<K, V>?
    weak var prev: LN<K, V>?
    init(key: K, value: V) { self.key = key; self.value = value }
}
final class Cache<K: Hashable, V> {
    typealias Node = LN<K, V>
    var head: Node?
    var tail: Node?
    func add(_ k: K, _ v: V) {
        let node = Node(key: k, value: v)
        node.next = head
        head?.prev = node
        head = node
        if tail == nil { tail = node }
    }
    func unlink(_ node: Node) {
        let p = node.prev
        let n = node.next
        if let p { p.next = n } else { head = n }
        if let n { n.prev = p } else { tail = p }
        node.next = nil
        node.prev = nil
    }
}
let c = Cache<String, Int>()
c.add("a", 1); c.add("b", 2); c.add("c", 3)
c.unlink(c.head!.next!)
print(c.head!.key, c.head!.next!.key, c.tail!.key, c.tail!.prev!.key)
struct Point { let x: Int; let y: Int }
struct Shape {
    typealias P = Point
    var pts: [P] = []
    mutating func add(_ x: Int) { pts.append(P(x: x, y: x * 2)) }
}
var s = Shape()
s.add(1); s.add(2)
print(s.pts.map { $0.y })
