protocol Shape { func area() -> Double }
struct Sq: Shape { let s: Double; func area() -> Double { s * s } }
struct Ci: Shape { let r: Double; func area() -> Double { 3.0 * r * r } }
func total(_ xs: [any Shape]) -> Double {
    var t = 0.0
    for x in xs { t += x.area() }
    return t
}
print(total([Sq(s: 2.0), Ci(r: 1.0)]))
let a: any Shape = Sq(s: 2.0)
func pick(_ big: Bool) -> any Shape {
    if big { return Sq(s: 10.0) }
    return Ci(r: 1.0)
}
func show(_ s: borrowing any Shape) -> Double { s.area() }
print(a.area(), pick(true).area(), pick(false).area(), show(Sq(s: 1.0)))
var shapes: [any Shape] = []
shapes.append(Sq(s: 3.0))
shapes.append(Ci(r: 2.0))
print(shapes.count, total(shapes))
struct Holder { var s: any Shape }
var h = Holder(s: Sq(s: 1.0))
h.s = Ci(r: 1.0)
print(h.s.area())
let pair: (any Shape, Int) = (Sq(s: 2.0), 1)
print(pair.0.area())
protocol Queue {
    associatedtype Element
    mutating func push(_ x: Element)
    mutating func pop() -> Element?
    var count: Int { get }
}
struct IntQueue: Queue {
    var items: [Int] = []
    mutating func push(_ x: Int) { items.append(x) }
    mutating func pop() -> Int? { items.isEmpty ? nil : items.removeFirst() }
    var count: Int { items.count }
}
func drain<Q: Queue>(_ q: inout Q) -> Int {
    var n = 0
    while q.pop() != nil { n += 1 }
    return n
}
var q = IntQueue()
q.push(1); q.push(2); q.push(3)
print(q.count, q.pop() ?? -1, drain(&q))
