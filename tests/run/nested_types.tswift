// Nested types: outer generic parameters used only in methods (phantom field), qualified
// generic references, a nested type of a nested type, and qualified printing.
struct Stack<Element> {
    struct Frame {
        let depth: Int
        func describe(_ e: Element) -> String { "\(depth): \(e)" }
    }
    var items: [Element] = []
    func top() -> Frame { Frame(depth: items.count) }
}
var st = Stack<Int>()
st.items.append(5)
print(st.top().describe(st.items[0]))
let f: Stack<String>.Frame = Stack<String>.Frame(depth: 0)
print(f.depth)
struct Matrix<T> {
    struct Index: Hashable {
        let row: Int
        let col: Int
    }
    var cells: [Index: T] = [:]
}
var m = Matrix<String>()
m.cells[Matrix<String>.Index(row: 0, col: 1)] = "x"
print(m.cells.count)
struct Plain<T> {
    let x: Int
    func f(_ t: T) -> Int { x }
}
print(Plain<String>(x: 1).f("a"))
struct A {
    struct B {
        struct C { let x: Int }
        let c: C
    }
}
let c = A.B.C(x: 1)
print(c, A.B(c: c))
