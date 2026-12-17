// Constrained extensions with concrete same-type requirements (#304).

extension Array where Element == Int {
    func total() -> Int {
        var s = 0
        for x in self { s += x }
        return s
    }
    var doubled: [Element] { return map { $0 * 2 } }
}

extension Array where Element == String {
    func joinedWithDashes() -> String { return joined(separator: "-") }
}

extension [Double] {
    func mean() -> Double { return isEmpty ? 0 : reduce(0, +) / Double(count) }
}

extension Sequence where Element == Int {
    func product() -> Int {
        var p = 1
        for x in self { p *= x }
        return p
    }
}

extension Dictionary where Key == String, Value == Int {
    func describeSorted() -> String {
        var parts: [String] = []
        for k in keys.sorted() { parts.append("\(k)=\(self[k]!)") }
        return parts.joined(separator: ",")
    }
}

extension Optional where Wrapped == Int {
    func orZero() -> Int { return self ?? 0 }
}

struct Box<T> {
    var value: T
}

extension Box where T == String {
    func shout() -> String { return value.uppercased() + "!" }
    mutating func append(_ s: T) { value += s }
}

extension Box<Int> {
    func twice() -> Int { return value * 2 }
}

struct Pair<First, Second> {
    var first: First
    var second: Second
}

extension Pair where First == Second {
    func both() -> [First] { return [copy first, copy second] }
}

extension Pair where First: Comparable, First == Second {
    func larger() -> First { return first < second ? copy second : copy first }
}

print([1, 2, 3].total())
print([1, 2, 3].doubled)
print(["a", "b"].joinedWithDashes())
print([1.0, 2.0, 6.0].mean())
print([2, 3, 4].product())
print(["b": 2, "a": 1].describeSorted())
let n: Int? = nil
print(n.orZero(), Optional(5).orZero())
var b = Box(value: "hi")
b.append(" there")
print(b.shout())
print(Box(value: 21).twice())
print(Pair(first: 1, second: 2).both())
print(Pair(first: "x", second: "y").larger())

// more element types, overloads by element type, conformances, generic methods
struct Point: Equatable { var x: Int; var y: Int }

protocol Summable { func sum() -> Int }

extension Array where Element == Point {
    func xs() -> [Int] { return map { $0.x } }
}

extension Array where Element == Int {
    func describe() -> String { return "ints \(count)" }
}

extension Array where Element == String {
    func describe() -> String { return "strings \(count)" }
}

extension Array where Element == [Int] {
    func flat() -> [Int] {
        var out: [Int] = []
        for row in self { out += row }
        return out
    }
}

extension Dictionary where Value == Int {
    func sumValues() -> Int {
        var s = 0
        for (_, v) in self { s += v }
        return s
    }
}

struct Cell<T> { var value: T }

extension Cell: Summable where T == [Int] {
    func sum() -> Int {
        var s = 0
        for v in borrow value { s += v }
        return s
    }
}

extension Cell where T == Int {
    func map<U>(_ f: (Int) -> U) -> Cell<U> { return Cell<U>(value: f(value)) }
}

func total(_ s: some Summable) -> Int { return s.sum() }

print([Point(x: 1, y: 2), Point(x: 3, y: 4)].xs())
print([1, 2].describe(), ["a"].describe())
print([[1, 2], [3]].flat())
print(["a": 1, "b": 2].sumValues())
print(total(Cell(value: [1, 2, 3])))
print(Cell(value: 4).map { "v\($0)" }.value)

// a protocol extension constrained by its associated type
protocol Container { associatedtype Item
 func first() -> Item }
extension Container where Item == Int {
    func doubled() -> Int { return first() * 2 }
}
struct Two: Container { func first() -> Int { return 2 } }
print(Two().doubled())
