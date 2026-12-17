// #384: a String where a generic `Sequence` is required, `count`/`isEmpty` of lazy sequences,
// generic code reading and printing a sequence's elements, `Self` from an `extension Sequence`
// member on a lazy sequence, and `extension Sequence`/`extension Collection` twins chosen by Rust.

// a String as `S: Sequence`: its Characters
func chars<S: Sequence>(_ s: S) -> [S.Element] { Array(s) }
func show<S: Sequence>(_ s: S) { print(s) }
struct Box<S: Sequence> {
    var items: S
}
let typed: Box<String> = Box(items: "ok")
let word = "naïve"
print(chars(copy word), word, chars(copy typed.items), typed.items.count)
show("printed as itself")

// lazy count and isEmpty: a map knows its count without calling the closure
var calls = 0
let mapped = [1, 2, 3].lazy.map { (x: Int) -> Int in
    calls += 1
    return x
}
print(mapped.count, calls, [1, 2].lazy.filter { $0 > 5 }.isEmpty, [1, 2].lazy.filter { $0 > 1 }.isEmpty)

// generic algorithms and printing
func summary<S: Sequence>(_ s: S) -> String where S.Element: Comparable {
    let sorted = s.sorted()
    var out = ""
    for x in sorted { out += "\(x) " }
    return out + "max \(s.max()!) of \(s.map { _ in 1 }.count)"
}
print(summary([3, 1, 2]), "|", summary("bca"))

// `Self` on a lazy sequence
extension Sequence {
    func same() -> Self { self }
}
print(Array([1, 2].lazy.map { $0 + 1 }.same()))

// twins: the Collection member on a collection, from anywhere
extension Sequence {
    func kind() -> String { "sequence" }
    func outer() -> String { "s:" + kind() }
}
extension Collection {
    func kind() -> String { "collection" }
    func inner() -> String { "c:" + kind() }
}
func generic<C: Collection>(_ c: C) -> String { c.kind() }
for (a, b) in zip([AnySequence([1])], ["x"]) {
    print(a.kind(), b.kind(), [1].outer(), [1].inner(), generic([1]), AnySequence([1]).outer())
}
