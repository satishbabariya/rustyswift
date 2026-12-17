// #206: subscript requirements in protocols ({ get } and { get set }), used from generic
// code, protocol extensions and `any P` values.
protocol Indexed {
    associatedtype Element
    var count: Int { get }
    subscript(i: Int) -> Element { get set }
}
protocol Table {
    subscript(cell: (Int, Int)) -> Int { get }
}
struct Bag: Indexed {
    var items: [String]
    var count: Int { items.count }
    subscript(i: Int) -> String {
        get { items[i] }
        set { items[i] = newValue }
    }
}
struct Times: Table {
    subscript(cell: (Int, Int)) -> Int { cell.0 * cell.1 }
}
func reverseInPlace<C: Indexed>(_ c: inout C) {
    var i = 0
    var j = c.count - 1
    while i < j {
        let t = c[i]
        c[i] = c[j]
        c[j] = t
        i += 1
        j -= 1
    }
}
func diagonal<T: Table>(_ t: borrowing T, _ n: Int) -> [Int] {
    var out: [Int] = []
    for k in 0..<n {
        out.append(t[(k, k)])
    }
    return out
}
func lastOf<C: Indexed>(_ c: borrowing C) -> C.Element {
    c[c.count - 1]
}
var b = Bag(items: ["a", "b", "c", "d"])
reverseInPlace(&b)
print(b.items, lastOf(b))
print(diagonal(Times(), 4))
struct Scores: Indexed {
    var values: [Int]
    var count: Int { values.count }
    subscript(i: Int) -> Int {
        get { values[i] }
        set { values[i] = newValue }
    }
}
var s = Scores(values: [3, 1, 2])
reverseInPlace(&s)
s[0] += 10
print(s.values, lastOf(s) + 1)
extension Indexed {
    func firstItem() -> Element {
        self[0]
    }
}
print(b.firstItem(), s.firstItem())
let tables: [any Table] = [Times()]
print(tables[0][(3, 4)])
