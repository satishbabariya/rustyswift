// A stored-property default that constructs its own struct again (#362) is evaluated at each
// construction, as in Swift: it recurses only as far as the program's own condition lets it.
var depth = 0
func more() -> Bool { depth += 1; return depth < 4 }

struct Tree {
    var id: Int
    var kids: [Tree] = more() ? [Tree(id: depth)] : []
}

func size(_ t: borrowing Tree) -> Int { 1 + t.kids.map { size($0) }.reduce(0, +) }

let t = Tree(id: 0)
print(size(t), depth, t.kids[0].id, t.kids[0].kids[0].id)
// passing the field skips its default
print(Tree(id: 9, kids: []).kids.count, depth)

// through another struct's default
var budget = 3
func take() -> Bool { budget -= 1; return budget >= 0 }
struct A {
    var name: String
    var bs: [B] = take() ? [B(tag: 1)] : []
}
struct B {
    var tag: Int
    var a: [A] = take() ? [A(name: "inner")] : []
}
let a = A(name: "outer")
print(a.bs.count, a.bs[0].a.count, a.bs[0].a[0].name, a.bs[0].a[0].bs.count, budget)

// a closure default that constructs the struct when it is called
struct Lazy {
    var n: Int
    var make: () -> Int = { Lazy(n: 7).n * 2 }
}
print(Lazy(n: 1).make())

// a default that passes the field is still inlined
struct Node {
    var value: Int
    var children: [Node] = [Node(value: 0, children: [])]
}
print(Node(value: 1).children.count)
