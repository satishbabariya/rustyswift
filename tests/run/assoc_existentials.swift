// `any P` of a protocol with associated types (`assoc_exist.rs`): members, erased results, arrays, opening for generic parameters
protocol Container {
    associatedtype Item
    var count: Int { get }
    func first() -> Item?
    func all() -> [Item]
    mutating func push(_ x: Item)
}
struct IntBag: Container {
    var xs: [Int]
    var count: Int { xs.count }
    func first() -> Int? { xs.first }
    func all() -> [Int] { xs }
    mutating func push(_ x: Int) { xs.append(x) }
}
struct StrBag: Container {
    var s: [String]
    var count: Int { s.count }
    func first() -> String? { s.first }
    func all() -> [String] { s }
    mutating func push(_ x: String) { s.append(x) }
}
func total<C: Container>(_ c: C) -> Int { c.count }
func grow<C: Container>(_ c: C) -> C {
    var d = c
    if let f = c.first() { d.push(f) }
    return d
}
func size(_ c: some Container) -> Int { c.count }
let cs: [any Container] = [IntBag(xs: [1, 2]), StrBag(s: ["a"])]
for c in cs {
    print(c.count, c.first() ?? "none", c.all())
    print(total(c), size(c), grow(c).count)
}
let one: any Container = IntBag(xs: [7])
if let f = one.first() { print("first:", f) }
// opening an `any P` of a protocol without associated types (SE-0352)
protocol Named { var name: String { get }; mutating func rename(_ s: String) }
struct Person: Named { var name: String; mutating func rename(_ s: String) { name = s } }
func hello<T: Named>(_ x: T) -> String { "hi " + x.name }
func renamed<T: Named>(_ x: T) -> T { var y = x; y.rename("bo"); return y }
func hey(_ x: some Named) -> String { "hey " + x.name }
let n: any Named = Person(name: "al")
print(hello(n), hey(n), renamed(n).name, n.name)
