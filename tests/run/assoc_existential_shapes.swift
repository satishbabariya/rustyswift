// `any P` members whose results mention associated types in tuples, dictionaries and arrays (erased structurally); fixed ones as parameters
protocol Container<Item> {
    associatedtype Item
    func pairs() -> [(Item, Int)]
    func table() -> [String: Item]
    func both() -> (Item, Item?)
    mutating func pushAll(_ xs: [Item])
    var count: Int { get }
}
struct Ints: Container {
    var xs: [Int]
    func pairs() -> [(Int, Int)] { xs.map { ($0, $0 * 2) } }
    func table() -> [String: Int] { ["a": xs[0]] }
    func both() -> (Int, Int?) { (xs[0], xs.last) }
    mutating func pushAll(_ xs: [Int]) { self.xs += xs }
    var count: Int { xs.count }
}
func grow<C: Container>(_ c: C) -> C { var d = c; d.pushAll(c.table().values.map { $0 }); return d }
let c: any Container = Ints(xs: [1, 2])
print(c.pairs().count, c.pairs()[1].1, c.pairs()[0].0)
print(c.table()["a"]!, c.both().0, c.both().1 ?? "none")
print(grow(c).count)
var t: any Container<Int> = Ints(xs: [3])
t.pushAll([4, 5])
print(t.count, t.pairs().map { $0.0 + $0.1 }, t.both().0 + 1)
