// methods of a generic type print values of the type's parameter (#233)
struct Box<T> {
    let v: T
    func show() { print(v) }
    func twice() { show(); self.show() }
    func label() -> String { "box(\(v))" }
    var desc: String { "<\(self.v)>" }
    func with(_ extra: T) -> String { "\(v) and \(extra)" }
}
Box(v: 3).show()
Box(v: "hi").twice()
print(Box(v: [1, 2]).label(), Box(v: 2.5).desc, Box(v: 1).with(2))
struct Pair<A, B: CustomStringConvertible> {
    let a: A
    let b: B
    func both() -> String { "\(a)-\(b)" }
}
print(Pair(a: Optional(1.5), b: 2).both())
enum Tree<T> {
    case leaf(T)
    case node(Int)
    func dump() {
        switch self {
        case .leaf(let x): print("leaf", x)
        case .node(let n): print("node", n)
        }
    }
}
Tree.leaf("x").dump()
Tree<Int>.node(3).dump()

// a generic struct with a closure field over its own parameter (#234)
struct Scorer<K> {
    let f: (K) -> Int
    func apply(_ k: K) -> Int { f(k) }
}
let s = Scorer<String>(f: { $0.count })
print(s.apply("abcd"), s.f("xy"))
let t = Scorer(f: { (x: Int) in x * 2 })
print(t.apply(21))
struct Keyed<K, V> {
    var key: (V) -> K
    var items: [V] = []
    func keys() -> [K] { items.map { key($0) } }
}
var k = Keyed<String, Int>(key: { "#\($0)" })
k.items = [1, 2]
print(k.keys())
