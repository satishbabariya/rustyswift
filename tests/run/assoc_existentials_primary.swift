// `any P<Int>`: primary associated types constrain an existential; `Self` requirements through opening
protocol Container<Item> {
    associatedtype Item
    var count: Int { get }
    func first() -> Item?
    mutating func push(_ x: Item)
    func same(as other: Self) -> Bool
    func copy() -> Self
}
struct Bag<T>: Container {
    var xs: [T]
    var count: Int { xs.count }
    func first() -> T? { xs.first }
    mutating func push(_ x: T) { xs.append(x) }
    func same(as other: Bag<T>) -> Bool { count == other.count }
    func copy() -> Bag<T> { self }
}
struct Ints: Container {
    var count: Int { 3 }
    func first() -> Int? { 10 }
    mutating func push(_ x: Int) {}
    func same(as other: Ints) -> Bool { true }
    func copy() -> Ints { self }
}
var typed: [any Container<Int>] = [Bag(xs: [1, 2]), Ints()]
for i in typed.indices {
    typed[i].push(5)
    let f: Int = typed[i].first() ?? 0
    print(typed[i].count, f + 1, typed[i].copy().count)
}
let erased: any Container = typed[0]
print(erased.count, erased.copy().count)
func check<C: Container>(_ c: C) -> Bool { c.same(as: c.copy()) }
print(check(erased), check(typed[1]))
let strs: any Container<String> = Bag(xs: ["x"])
print(strs.first()!.uppercased())
