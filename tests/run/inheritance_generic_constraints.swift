// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Generic classes in hierarchies with `where` clauses on their parameters, with `Equatable` and
// `Hashable`, and with a parameter no field uses (#346).
protocol Named {
    var name: String { get }
}

struct Pet: Named, Equatable {
    let name: String
}

class Shelf<T> where T: Named, T: Equatable {
    var items: [T] = []
    init() {}
    func add(_ t: T) {
        if !items.contains(t) { items.append(t) }
    }
    func names() -> String { items.map { $0.name }.joined(separator: ",") }
}

class PetShelf: Shelf<Pet> {
    override func names() -> String { "pets: " + super.names() }
}

class Counted<T>: Shelf<T> where T: Named & Equatable {
    var adds = 0
    override func add(_ t: T) {
        super.add(t)
        adds += 1
    }
}

class Node<T: Hashable & CustomStringConvertible>: Hashable, CustomStringConvertible {
    let v: T
    init(_ v: T) { self.v = v }
    static func == (l: Node<T>, r: Node<T>) -> Bool { l.v == r.v }
    func hash(into h: inout Hasher) { h.combine(v) }
    var description: String { "Node(\(v))" }
}

class IntNode: Node<Int> {
    override var description: String { "IntNode(\(v))" }
}

class Tagged<T: Hashable & CustomStringConvertible>: Node<T> {
    var tag = "t"
}

class Base {
    func kind() -> String { "base" }
}

class Marker<X>: Base {
    override func kind() -> String { "marker" }
}

func shelves() {
    let s: Shelf<Pet> = PetShelf()
    s.add(Pet(name: "a"))
    s.add(Pet(name: "a"))
    s.add(Pet(name: "b"))
    print(s.names())
    let c = Counted<Pet>()
    c.add(Pet(name: "c"))
    c.add(Pet(name: "c"))
    print(c.names(), c.adds)
}

func nodes() {
    print(Node(1) == IntNode(1), IntNode(2) == IntNode(3), Node("a") == Tagged("a"))
    let s: Set<Node<Int>> = [Node(1), IntNode(1), IntNode(2)]
    print(s.count)
    let d: [Node<String>: Int] = [Tagged("x"): 1, Node("y"): 2]
    print(d[Node("x")] ?? 0, d[Tagged("y")] ?? 0)
    let ints: Set<IntNode> = [IntNode(5), IntNode(5)]
    print(ints.count, ints.first!)
}

func markers() {
    let bs: [Base] = [Base(), Marker<Int>(), Marker<String>()]
    for b in borrow bs {
        print(b.kind(), b is Marker<Int>)
    }
}

shelves()
nodes()
markers()
