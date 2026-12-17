class Node<T> {
    var value: T
    var next: Node<T>?
    init(_ v: T) { value = v }
    func find(_ pred: (T) -> Bool) -> T? { pred(value) ? value : next?.find(pred) }
}
func show(_ n: Node<Int>) -> String { "int node \(n.value)" }
func show(_ n: Node<String>) -> String { "string node \(n.value)" }
let a = Node(1)
a.next = Node(2)
print(show(a), show(Node("s")), a.find { $0 > 1 } ?? 0)
