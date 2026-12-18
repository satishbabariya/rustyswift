// `{ get set }` property requirements, satisfied by stored and computed properties of
// structs and classes; changed through generics, `Self` in an extension and `any P`
protocol Named {
    var name: String { get set }
    var tag: Int { get }
}
extension Named {
    mutating func shout() { name = name.uppercased() }
    var label: String { "\(type(of: self)) \(name)" }
}
struct A: Named {
    var raw = "a"
    var name: String { get { raw } set { raw = newValue + "!" } }
    let tag = 1
}
final class B: Named {
    var name = "b"
    var tag: Int { 2 }
}
struct C: Named {
    var name: String
    var tag = 3
}
func rename<T: Named>(_ x: inout T, _ n: String) {
    x.name = n
    x.name += "?"
}
var a = A()
a.shout()
rename(&a, "q")
print(a.name, a.tag, a.label)
let b = B()
var bref = b
bref.shout()
rename(&bref, "z")
print(b.name, b.tag, b.label)
var c = C(name: "c")
c.shout()
print(c.name, c.label)
var items: [any Named] = [A(), B(), C(name: "x")]
for i in items.indices { items[i].name = "n\(i)" }
print(items.map(\.name))

protocol Container {
    associatedtype Item
    var items: [Item] { get set }
}
extension Container {
    mutating func add(_ item: Item) { items.append(item) }
    mutating func double() { items += items }
    var count: Int { items.count }
}
struct Stack<T>: Container {
    var items: [T] = []
    mutating func pop() -> T? { items.popLast() }
}
var st = Stack<String>()
st.add("a")
st.add("b")
st.double()
print(st.count, st.pop() ?? "-", st.items)

// a shared annotation; `.pi` inside arithmetic
struct Rect { var w, h: Double }
struct Circle { var r: Double; var area: Double { .pi * r * r } }
let r = Rect(w: 2, h: 3)
print(r.w * r.h, Circle(r: 1).area == Double.pi)

// through `inout any P`
protocol HasList { var list: [Int] { get set } }
struct L: HasList { var list: [Int] = [7] }
func fill<T: HasList>(_ x: inout T) { x.list.append(1) }
func reset(_ x: inout any HasList) { x.list = [] }
var l = L()
fill(&l)
print(l.list)
var al: any HasList = l
reset(&al)
al.list.append(2)
print(al.list, l.list)
