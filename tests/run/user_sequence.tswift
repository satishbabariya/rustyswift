// The program's own `Sequence` and `IteratorProtocol` types (#359): `for`-in (by value and
// `borrow`), the Sequence algorithms, `Array(_:)`, generic functions over `S: Sequence`,
// `extension Sequence` members (one for `Element == Int` too), a type that is its own iterator,
// a class that is a sequence, and `AnyIterator`/`AnySequence`.
struct Repeat<T>: Sequence {
    let value: T
    let times: Int
    struct Iterator: IteratorProtocol {
        let value: T
        var left: Int
        mutating func next() -> T? {
            if left == 0 { return nil }
            left -= 1
            return value
        }
    }
    func makeIterator() -> Iterator { Iterator(value: copy value, left: times) }
}
struct Words: Sequence {
    let text: String
    func makeIterator() -> IndexingIterator<[String]> { text.split(separator: " ").map { String($0) }.makeIterator() }
}
final class Bag: Sequence {
    var items: [Int] = []
    func add(_ x: Int) { items.append(x) }
    func makeIterator() -> IndexingIterator<[Int]> { items.makeIterator() }
}
struct Countdown: Sequence, IteratorProtocol {
    var n: Int
    mutating func next() -> Int? {
        if n == 0 { return nil }
        defer { n -= 1 }
        return n
    }
}
extension Sequence where Element == Int {
    func total() -> Int { reduce(0, +) }
}
extension Sequence {
    func countAll() -> Int {
        var n = 0
        for _ in self { n += 1 }
        return n
    }
}
func sum<S: Sequence>(_ s: S) -> Int where S.Element == Int {
    var t = 0
    for x in s { t += x }
    return t
}
let r = Repeat(value: "ab", times: 3)
print(Array(r), r.joined(separator: "-"), r.countAll())
let w = Words(text: "the quick brown fox")
print(w.map { $0.count }, w.sorted(), w.min()!, w.countAll())
let b = Bag()
b.add(3); b.add(1); b.add(2)
print(b.total(), b.sorted(), sum(Array(b)), b.max()!)
for x in borrow b { print(x, terminator: " ") }
print()
let cd = Countdown(n: 4)
print(cd.total(), sum(copy cd), Array(cd), cd.countAll(), Set(cd).count)
for x in borrow cd { print(x, terminator: " ") }
print()
var it = copy cd
while let x = it.next() { print(x, terminator: ",") }
print()
print(Dictionary(uniqueKeysWithValues: zip(w, cd)).count)
print(cd.lazy.filter { $0 % 2 == 0 }.map { $0 * 10 }.first!)
print(cd.dropFirst().map { $0 }, cd.prefix(2).map { $0 }, cd.allSatisfy { $0 > 0 }, cd.compactMap { $0 > 2 ? $0 : nil })
struct Fib: Sequence, IteratorProtocol {
    var a = 0, b = 1
    mutating func next() -> Int? {
        defer { (a, b) = (b, a + b) }
        return a
    }
}
final class Names: Sequence {
    var items: [String] = []
    func add(_ x: String) { items.append(x) }
    func makeIterator() -> IndexingIterator<[String]> { items.makeIterator() }
}
func describe<S: Sequence>(_ s: S) -> String where S.Element == Int {
    var parts: [String] = []
    for x in s { parts.append("\(x)") }
    return parts.joined(separator: "|")
}
func firstTwo<S: Sequence>(_ s: S) -> [S.Element] {
    var out: [S.Element] = []
    for x in s {
        if out.count == 2 { break }
        out.append(x)
    }
    return out
}
var k = 0
let counter = AnyIterator<Int> {
    k += 1
    return k <= 3 ? k * k : nil
}
print(Array(counter))
let evens = AnySequence { () -> AnyIterator<Int> in
    var i = 0
    return AnyIterator {
        i += 2
        return i <= 6 ? i : nil
    }
}
print(Array(evens), evens.map { $0 + 1 }, evens.reduce(0, +), evens.countAll(), evens.total())
for e in evens { print(e, terminator: " ") }
print()
let wrapped = AnySequence(Fib().prefix(5))
print(Array(wrapped), describe(wrapped))
let it2 = AnyIterator(Fib())
print(it2.next()!, it2.next()!, it2.next()!)
print(describe(Fib().prefix(6)), firstTwo(Fib()))
print(Array(Fib().lazy.filter { $0 % 2 == 0 }.prefix(4)))
let names = Names()
names.add("x"); names.add("y")
for s in borrow names { print(s, terminator: " ") }
print()
print(names.joined(separator: "+"), Array(names), names.map { $0.uppercased() }, names.contains("y"), names.countAll())
for s in names { print(s, terminator: " ") }
print()

struct EvenNumbers: Sequence {
    typealias Element = Int
    let limit: Int
    func makeIterator() -> AnyIterator<Element> {
        var i = 0
        let limit = self.limit
        return AnyIterator {
            i += 2
            return i <= limit ? i : nil
        }
    }
}
extension EvenNumbers {
    func doubled() -> [Element] { map { $0 * 2 } }
}
let en = EvenNumbers(limit: 6)
print(en.doubled(), en.first(where: { $0 > 2 }) ?? 0)
