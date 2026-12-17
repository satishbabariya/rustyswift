// A stored-property default may construct its own struct when it passes that field
// explicitly; only a default that needs itself again is an error.
struct Node {
    var value: Int
    var children: [Node] = [Node(value: 0, children: [])]
}
let n = Node(value: 1)
print(n.value, n.children.count, n.children[0].value, n.children[0].children.count)
let m = Node(value: 2, children: [])
print(m.children.count)
