// A class that is a sequence or an iterator (#359): `for`-in, `S: Sequence` and `some Sequence`
// arguments, `zip`, `.lazy`, `AnySequence`/`AnyIterator`, a class that is
// its own iterator (iterating advances the object), and `for`-in over a class collection.
final class Bag: Sequence {
    var items: [String] = []
    func add(_ x: String) { items.append(x) }
    func makeIterator() -> IndexingIterator<[String]> { items.makeIterator() }
}
final class Ticker: Sequence, IteratorProtocol {
    var n = 0
    func next() -> Int? {
        n += 1
        return n <= 5 ? n : nil
    }
}
final class Counter: IteratorProtocol {
    var n = 0
    func next() -> Int? {
        n += 1
        return n <= 3 ? n * 100 : nil
    }
}
func tally<S: Sequence>(_ s: S) -> Int {
    var c = 0
    for _ in s { c += 1 }
    return c
}
func firstOf<S>(_ s: S) -> S.Element? where S: Sequence {
    for x in s { return x }
    return nil
}
let b = Bag()
b.add("x"); b.add("y"); b.add("z")
print(tally(copy b), firstOf(copy b)!)
print(Array(zip(copy b, [1, 2, 3])).map { "\($0)\($1)" })
print(Array(b.lazy.map { $0.uppercased() }))
print(Array(AnySequence(copy b)))
for s in b { print(s, terminator: " ") }
print()
let t = Ticker()
print(t.next()!, t.next()!)
for x in t { print(x, terminator: " ") }
print()
let t2 = Ticker()
print(t2.map { $0 * 2 }, Array(t2))
let t3 = Ticker()
print(tally(copy t3), t3.next() == nil)
let t4 = Ticker()
print(Array(t4.lazy.filter { $0 % 2 == 1 }))
let it = AnyIterator(Counter())
print(Array(it))
func total<S: Sequence>(_ s: S) -> Int where S.Element == Int {
    var t = 0
    for x in s { t += x }
    return t
}
final class Numbers: Sequence {
    var xs = [4, 5, 6]
    func makeIterator() -> IndexingIterator<[Int]> { xs.makeIterator() }
}
let nums = Numbers()
print(total(copy nums), nums.reduce(0, +))
final class Store: Collection {
    var xs: [Int] = [7, 8]
    var startIndex: Int { 0 }
    var endIndex: Int { xs.count }
    func index(after i: Int) -> Int { i + 1 }
    subscript(i: Int) -> Int { xs[i] }
}
let store = Store()
for x in borrow store { print(x, terminator: " ") }
print(tally(copy store))
func size(_ s: some Sequence) -> Int {
    var c = 0
    for _ in s { c += 1 }
    return c
}
print(size(copy nums), size(Ticker()))
