// 'any' of standard protocols with associated types: Identifiable, and Sequence, Collection,
// IteratorProtocol without their element (of 'Any')
struct U: Identifiable { var id: Int; var name: String }
struct W: Identifiable { var id: String }
let us: [any Identifiable] = [U(id: 1, name: "a"), W(id: "w")]
for u in us { print(u.id) }
func key<T: Identifiable>(_ x: T) -> String { "\(x.id)" }
print(key(us[0]), key(us[1]))
let q: any Sequence = [1, 2, 3]
for x in q { print(x) }
func total<S: Sequence>(_ s: S) -> Int { s.reduce(0) { a, _ in a + 1 } }
print(total(q))
var it: any IteratorProtocol = [5, 6].makeIterator()
print(it.next() ?? "none")
let c: any Collection = ["a", "b"]
print(c.count, c.isEmpty)
struct Countdown: Sequence, IteratorProtocol {
    var n: Int
    mutating func next() -> Int? { if n == 0 { return nil }; defer { n -= 1 }; return n }
}
let xs = ["a", "b"]
let s1: any Sequence = xs
let s2: any Sequence = Set([7])
let s3: any Sequence = Countdown(n: 2)
let c1: any Collection = xs
for s in [s1, s2, s3] { for x in s { print(x, terminator: " ") }; print() }
print(c1.count)
func show(_ s: any Sequence) { for x in s { print(x) } }
show(1...2)
let anys: [Any] = xs
print(anys.count)
let xu: Any = U(id: 4, name: "n")
if let i = xu as? any Identifiable { print(i.id, i) }
print(xu is any Identifiable, 3 is any Identifiable)
// an 'any P' of the program's protocol with associated types prints its value
protocol HasCount { associatedtype Unit; var n: Int { get } }
struct Counted: HasCount { typealias Unit = Int; var n = 2 }
let hc: any HasCount = Counted()
print(hc, [hc])
