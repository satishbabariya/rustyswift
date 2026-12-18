// two protocols with the same settable requirement
protocol P { var x: Int { get set } }
protocol Q { var x: Int { get set } }
final class C: P, Q { var x = 0 }
func bump<T: P>(_ v: inout T) { v.x += 1 }
var c = C()
bump(&c)
print(c.x)

// synthesized Hashable on a generic struct with a Double field, conditionally
struct Pt<T> { var tag: T; var w: Double }
extension Pt: Equatable where T: Equatable {}
extension Pt: Hashable where T: Hashable {}
let s: Set<Pt<String>> = [Pt(tag: "a", w: 1.5), Pt(tag: "a", w: 1.5), Pt(tag: "b", w: 2)]
print(s.count)

// a source type named like the lazy storage
struct __TsLazy { var value: Int }
final class Tree {
    var kids: [Tree] = []
    lazy var size: Int = 1 + kids.reduce(0) { $0 + $1.size }
}
let t = Tree(); t.kids = [Tree(), Tree()]
print(t.size, __TsLazy(value: 7).value)

// a reduce accumulator named like an outer variable
struct Row { var price: Double }
let acc = 1
print([Row(price: 1.5), Row(price: 2.25)].reduce(0) { acc, row in acc + row.price }, acc)

// a protocol extension's default setter
protocol Named { var name: String { get set } }
extension Named {
    var name: String {
        get { "anon" }
        set { print("rename to", newValue) }
    }
}
struct Anon: Named {}
func rename<T: Named>(_ v: inout T) { v.name = v.name + "!" }
var a = Anon()
rename(&a)
a.name = "z"
print(a.name)

// `+=` of a String onto a user type's computed property
struct Log { var lines: [String] = []
    static func += (lhs: inout Log, rhs: String) { lhs.lines.append(rhs) } }
struct Box {
    var store = Log()
    var log: Log { get { store } set { store = newValue } }
}
var b = Box()
b.log += "one"
b.log += "two"
print(b.log.lines)

// a throwing closure passed to a user Sequence's inherited map
enum E: Error { case tooLong }
struct Words: Sequence {
    var items: [String]
    func makeIterator() -> IndexingIterator<[String]> { items.makeIterator() }
}
func check(_ n: Int) throws -> Int { if n > 4 { throw E.tooLong }; return n }
do {
    print(try Words(items: ["a", "bb"]).map { try check($0.count) })
    _ = try Words(items: ["toolong"]).map { try check($0.count) }
} catch { print("error", error) }
