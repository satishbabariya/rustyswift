// Generic arguments of constructed values are inferred from initializer and case arguments
// (#327): `Node(1)` is a `Node<Int>`, so overloads by type argument resolve.
class Node<T> {
    var value: T
    init(_ v: T) { value = v }
}
struct Box<T> {
    var v: T
    init(wrapping x: T) { v = x }
}
func show(_ n: Node<Int>) -> String { "int node" }
func show(_ n: Node<String>) -> String { "string node" }
func show(_ b: Box<Int>) -> String { "int box" }
func show(_ b: Box<String>) -> String { "string box" }
let a = Node(1)
let b = Box(wrapping: "s")
print(show(a), show(Node("s")), show(b), show(Box(wrapping: 2)))
enum Tree<T> { case leaf(T); case empty }
func show(_ t: Tree<Int>) -> String { "int tree" }
func show(_ t: Tree<String>) -> String { "string tree" }
struct Pair<A, B> {
    var a: A
    var b: B
    init(_ a: A, _ b: B) { self.a = a; self.b = b }
}
func show(_ p: Pair<Int, String>) -> String { "int-string" }
func show(_ p: Pair<String, Int>) -> String { "string-int" }
struct Bag<T> {
    var items: [T]
    init(_ xs: T...) { items = xs }
}
func show(_ b: Bag<Int>) -> String { "int bag \(b.items.count)" }
func show(_ b: Bag<Bool>) -> String { "bool bag" }
let t = Tree.leaf(3)
print(show(t), show(Tree.leaf("x")))
print(show(Pair(1, "a")), show(Pair("a", 1)))
print(show(Bag(1, 2, 3)), show(Bag(true)))
let p = Pair(1, "z")
print(p.b.count)
