// Methods named like the std traits' methods that Rust values have (`clone`, `eq`, `hash`, `into`…)
// on structs, classes, enums, protocols, extensions and free functions: they neither replace
// the copies the lowering makes nor clash with the traits.
struct P {
    var x: Int
    func clone() -> P { P(x: x + 1) }
    func eq(_ o: P) -> Bool { x == o.x }
    func cmp(_ o: P) -> Int { x - o.x }
    func hash() -> Int { x * 31 }
    func fmt() -> String { "P(\(x))" }
    func into() -> [Int] { [x] }
    func drop() -> Int { 0 }
    func deref() -> Int { x }
    func to_string() -> String { "p" }
    func get() -> Int { x }
    func map(_ f: (Int) -> Int) -> Int { f(x) }
    func len() -> Int { 1 }
    func next() -> Int { x + 1 }
    func borrow() -> Int { 7 }
}
let p = P(x: 1)
var q = p
q.x = 5
print(p.clone().x, p.eq(q), p.cmp(q), p.hash(), p.fmt(), p.drop(), p.deref(), p.to_string(), p.get(), p.map { $0 * 2 }, p.len(), p.next(), p.borrow())
print(p.x, q.x)
var r = p
print(r.x)
r.x += 10
print(p.x, r.x)
let arr = [p, q]
let arr2 = arr
print(arr2.map { $0.x })
func take(_ v: P) -> Int { v.x }
print(take(p), take(p))
protocol Copyable2 {
    func hash() -> Int
}
extension Copyable2 {
    func eq(_ other: any Copyable2) -> Bool { hash() == other.hash() }
    func fmt() -> String { "#\(hash())" }
}
class Doc: Copyable2 {
    var text: String
    required init(text: String) { self.text = text }
    func clone() -> Self { Self(text: text + "'") }
    func hash() -> Int { text.count }
    func into() -> [String] { [text] }
    func cmp(_ o: Doc) -> Int { text.count - o.text.count }
}
class Memo: Doc {
    override func hash() -> Int { 100 + text.count }
    func to_string() -> String { "memo " + text }
}
final class Note {
    var s = "n"
    func clone() -> Note { let n = Note(); n.s = s + "!"; return n }
    func deref() -> String { s }
}
enum Color: Copyable2 {
    case red, green
    func clone() -> Color { self == .red ? .green : .red }
    func hash() -> Int { self == .red ? 1 : 2 }
    func borrow() -> String { "\(self)" }
}
struct Box<T> {
    var v: T
    func clone() -> Box<T> { self }
    func into() -> [T] { [v, v] }
}
let d = Doc(text: "ab")
let m = Memo(text: "xyz")
print(d.clone().text, d.hash(), d.into(), d.cmp(m), d.eq(d.clone()), d.fmt())
print(m.clone().text, m.hash(), m.to_string(), m.fmt())
let docs: [Doc] = [d, m]
print(docs.map { $0.hash() }, docs.map { $0.clone().text })
let n = Note()
let n2 = n
print(n.clone().s, n2.s, n.deref(), n === n2)
let c = Color.red
let c2 = c
print(c.clone(), c2, c.hash(), c.eq(Color.green), c.borrow(), c.fmt())
let b = Box(v: 3)
let b2 = b
print(b.clone().v, b2.v, b.into())
func gen<T: Copyable2>(_ t: T) -> Int { t.hash() + t.hash() }
print(gen(d), gen(m), gen(Color.green))
func clone(_ x: Int) -> Int { x + 1 }
func hash() -> Int { 42 }
let f = clone
print(clone(1), hash(), f(5), [1, 2].map(clone))
struct W { var v: [Int]; func into() -> Int { v.count } }
let w = W(v: [1, 2])
var w2 = w
w2.v.append(3)
print(w.into(), w2.into())
extension Int { func clone() -> Int { self * 2 }; var hash: Int { self + 1 } }
extension String { func eq(_ o: String) -> Bool { self == o } }
extension Array { func into() -> Int { count } }
let five = 5
let five2 = five
print(five.clone(), five2, five.hash, "x".eq("x"), [1, 2, 3].into())
