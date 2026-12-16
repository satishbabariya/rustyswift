// Associated types are implicitly Clone + 'static like generic parameters (#305): elements
// of [S.Element] / [C.Item] are copied out by index; Array(s) over a generic Sequence.
func firstTwo<S: AsyncSequence>(_ s: S) async throws -> [S.Element] {
    var out: [S.Element] = []
    for try await x in s { out.append(x) }
    let y = out[0]
    return [y, out[1]]
}
protocol Container {
    associatedtype Item
    func items() -> [Item]
}
func pick<C: Container>(_ c: C) -> C.Item {
    let xs = c.items()
    return xs[0]
}
func pickSeq<S: Sequence>(_ s: S) -> S.Element {
    let xs = Array(s)
    return xs[0]
}
struct Bag: Container { func items() -> [Int] { [4, 5] } }
let st = AsyncStream<Int> { c in c.yield(1); c.yield(2); c.finish() }
print(try await firstTwo(st))
print(pick(Bag()))
func lastAndFirst<C: Container>(_ c: C) -> (C.Item, C.Item) {
    let xs = c.items()
    return (xs[xs.count - 1], xs[0])
}
let (l, f) = lastAndFirst(Bag())
print(l, f)
print(pickSeq([7, 8]), pickSeq(1...3), Array(pickSeq([[1], [2]])))
