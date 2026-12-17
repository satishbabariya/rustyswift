// A class's object stored in a field (or init parameter) typed by a parameter constrained to
// Sequence or IteratorProtocol, with the type spelled W<Bag> in annotations (#359).
final class Bag: Sequence {
    var items: [Int] = [1, 2]
    func add(_ x: Int) { items.append(x) }
    func makeIterator() -> IndexingIterator<[Int]> { items.makeIterator() }
}
final class Counter: IteratorProtocol {
    var n = 0
    func next() -> Int? {
        n += 1
        return n <= 2 ? n : nil
    }
}
struct W<S: Sequence> { let s: S }
struct E<S> where S: Sequence {
    let s: S
    let label: String
    init(of s: S, label: String) {
        self.s = s
        self.label = label
    }
}
struct Steps<I: IteratorProtocol> {
    var it: I
    mutating func take() -> I.Element? { it.next() }
}
let w = W(s: Bag())
print(Array(w.s), w.s.map { $0 * 3 })
let e = E(of: Bag(), label: "bag")
print(e.label, Array(e.s))
var st = Steps(it: Counter())
print(st.take()!, st.take()!, st.take() == nil)
func makeW() -> W<Bag> { W(s: Bag()) }
let w2: W<Bag> = makeW()
w2.s.add(5)
for x in borrow w2.s { print(x, terminator: " ") }
print(w2.s.items.count)
var ws: [W<Bag>] = []
ws.append(W(s: Bag()))
print(ws.count)
