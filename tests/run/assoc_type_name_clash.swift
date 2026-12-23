// associated types named like a Rust supertrait's (Iterator's Item, Add's Output, the subscript's Value)
protocol Gen: IteratorProtocol { associatedtype Item; var label: Item { get } }
struct G: Gen, IteratorProtocol { var n = 0; var label: String { "g" }; mutating func next() -> Int? { n += 1; return n < 3 ? n : nil } }
func lab<T: Gen>(_ g: T) -> T.Item { g.label }
var g = G()
print(lab(g), g.next() ?? 0)
protocol Bag: Sequence { associatedtype Item; associatedtype Output; func first2() -> Item; func out() -> Output }
struct B3: Bag, Sequence { func makeIterator() -> IndexingIterator<[Int]> { [1,2].makeIterator() }; func first2() -> String { "x" }; func out() -> Int { 3 } }
func f3<T: Bag>(_ b: T) -> (T.Item, T.Output) { (b.first2(), b.out()) }
print(f3(B3()), Array(B3()))
protocol Num: AdditiveArithmetic { associatedtype Output; func o() -> Output }
struct N4: Num, AdditiveArithmetic { var v = 0; static var zero: N4 { N4() }; static func + (a: N4, b: N4) -> N4 { N4(v: a.v + b.v) }; static func - (a: N4, b: N4) -> N4 { N4(v: a.v - b.v) }; func o() -> String { "o\(v)" } }
func f4<T: Num>(_ x: T) -> T.Output { (x + x).o() }
print(f4(N4(v: 2)))
protocol Store {
    associatedtype Key: Hashable
    associatedtype Value
    subscript(key: Key) -> Value? { get }
    func pairs() -> [(Key, Value)]
    var first: Value? { get }
}
extension Store {
    var first: Value? { pairs().first.map { $0.1 } }
    func value(or d: Value, at k: Key) -> Value { self[k] ?? d }
}
struct Ages5: Store {
    var d: [String: Int]
    subscript(key: String) -> Int? { d[key] }
    func pairs() -> [(String, Int)] { d.sorted { $0.key < $1.key }.map { ($0.key, $0.value) } }
}
func look<S: Store>(_ s: S, _ k: S.Key) -> S.Value? { s[k] }
func firstOf<S: Store>(_ s: S) -> S.Value? where S.Value: Comparable { s.pairs().map { $0.1 }.max() }
let a5 = Ages5(d: ["ann": 30, "bob": 25])
print(look(a5, "bob") ?? 0, a5.value(or: 1, at: "zed"), firstOf(a5) ?? 0, a5.first ?? 0)
let s: any Store = a5
for (k, v) in s.pairs() { print(k, v) }
print(s.first ?? "none")
