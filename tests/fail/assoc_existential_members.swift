// error: member 'push' cannot be used on value of type 'any Container'; consider using a generic constraint instead
// error: member 'same' cannot be used on value of type 'any Container'; consider using a generic constraint instead
// error: member 'pairs' of 'any Container' is not supported in rustyswift
// not-error: E0308
protocol Container<Item> {
    associatedtype Item
    mutating func push(_ x: Item)
    func same(as other: Self) -> Bool
    func pairs() -> [(Item, Int)]
}
struct Ints: Container {
    mutating func push(_ x: Int) {}
    func same(as other: Ints) -> Bool { true }
    func pairs() -> [(Int, Int)] { [] }
}
var c: any Container = Ints()
c.push(1)
print(c.same(as: c))
print(c.pairs().count)
var d: any Container<Int> = Ints()
d.push(1)
