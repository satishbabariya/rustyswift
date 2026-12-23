// Throwing closures passed to the standard library's `rethrows` algorithms: the call throws the
// first error its closure throws, and the closure is not called again after it.

enum KeyError: Error {
    case negative(Int)
    case empty
}

var calls = 0

func key(_ x: Int) throws -> Int {
    calls += 1
    if x < 0 {
        throw KeyError.negative(x)
    }
    return x
}

func run(_ name: String, _ body: () throws -> String) {
    calls = 0
    do {
        let r = try body()
        print("\(name): \(r) after \(calls) calls")
    } catch {
        print("\(name): threw \(error) after \(calls) calls")
    }
}

// Ordering
run("sorted") { "\(try [3, 1, 2].sorted { try key($0) < key($1) })" }
run("sorted, error") { "\(try [3, -1, 2].sorted { try key($0) < key($1) })" }
run("min") { "\(try [3, 1, 2].min(by: { try key($0) < key($1) })!)" }
run("max") { "\(try [3, 1, 2].max { try key($0) < key($1) }!)" }
run("min, empty") { "\(String(describing: try [Int]().min { try key($0) < key($1) }))" }
var ys = [3, 1, 2]
run("sort") {
    try ys.sort { try key($0) > key($1) }
    return "\(ys)"
}
var bad = [3, -1, 2]
run("sort, error") {
    try bad.sort { try key($0) < key($1) }
    return "\(bad)"
}
print("after the failed sort:", bad)

// Folding
run("reduce") { "\(try [3, 1, 2].reduce(0) { try $0 + key($1) })" }
run("reduce, error") { "\(try [3, -1, 2].reduce(0) { try $0 + key($1) })" }
run("reduce(into:)") { "\(try [3, 1, 2].reduce(into: [Int]()) { $0.append(try key($1) * 10) })" }
run("flatMap") { "\(try [3, 1].flatMap { [try key($0), 0] })" }
run("count(where:)") { "\(try [3, 1, 4].count { try key($0) > 2 })" }

// Searching
run("allSatisfy") { "\(try [1, 2, -3, 4].allSatisfy { try key($0) > 0 })" }
run("contains") { "\(try [3, 7, -1].contains { try key($0) > 5 })" }
run("first(where:)") { "\(String(describing: try [3, -1].first { try key($0) > 5 }))" }
run("firstIndex") { "\(String(describing: try [1, 5, -3].firstIndex { try key($0) > 2 }))" }
run("last(where:)") { "\(String(describing: try [-1, 2, 5, 4].last { try key($0) > 3 }))" }
run("last(where:), error") { "\(String(describing: try [3, -1, 2].last(where: { try key($0) > 5 })))" }
run("lastIndex") { "\(String(describing: try [-1, 2, 5, 4].lastIndex { try key($0) > 3 }))" }

// Slicing
run("prefix(while:)") { "\(try [3, 4, 1, -2].prefix { try key($0) > 2 })" }
run("drop(while:)") { "\(try [3, 4, 1, -2].drop { try key($0) > 2 })" }
run("drop(while:), error") { "\(try [3, -1, 2].drop(while: { try key($0) > 0 }))" }
run("split") { "\(try [1, 0, 2, 0, 0, 3].split { try key($0) == 0 }.map { $0.count })" }
run("split, error") { "\(try [1, 0, -2, 0, 3].split(whereSeparator: { try key($0) == 0 }).count)" }
run("split(maxSplits:)") { "\(try [1, 0, 2, 0, -3].split(maxSplits: 1, whereSeparator: { try key($0) == 0 }).map { $0.count })" }
run("split, keeping empty") { "\(try [0, 1, 0, 0, 2].split(omittingEmptySubsequences: false) { try key($0) == 0 }.map { $0.count })" }

// Comparing two sequences
run("elementsEqual") { "\(try [1, 2, 3].elementsEqual([1, 2, 3]) { try key($0) == key($1) })" }
run("elementsEqual, error") { "\(try [1, -2, 3].elementsEqual([1, 2, 3], by: { try key($0) == key($1) }))" }
run("starts(with:)") { "\(try [1, 2, 3].starts(with: [1, 2]) { try key($0) == $1 })" }
run("lexicographicallyPrecedes") { "\(try [1, 2, 3].lexicographicallyPrecedes([1, 3]) { try key($0) < key($1) })" }
print([1, 2].elementsEqual(["1", "2"]) { String($0) == $1 }, [1, 2].lexicographicallyPrecedes([1, 2, 0]) { $0 < $1 })

// Reordering in place
var zs = [5, 1, 4, 2]
run("partition") {
    let p = try zs.partition { try key($0) > 2 }
    return "\(p) \(zs)"
}
var ws = [1, 2, 3, 4]
run("removeAll(where:)") {
    try ws.removeAll { try key($0) % 2 == 0 }
    return "\(ws)"
}

// Strings, ranges, Sets, Dictionaries and the program's own sequences
func separator(_ c: Character) throws -> Bool {
    if c == "!" {
        throw KeyError.empty
    }
    return c == ","
}
run("String split") { "\(try "a,b,,c".split { try separator($0) })" }
run("String split, error") { "\(try "a,!".split { try separator($0) })" }
run("String prefix(while:)") { "\(try "ab,c".prefix { try !separator($0) })" }
run("range sorted") { "\(try (1...4).sorted { try key($0) % 2 < key($1) % 2 })" }
let set: Set = [4]
run("Set sorted") { "\(try set.sorted { try key($0) < key($1) })" }
let dict = ["a": 1, "b": 2]
run("Dictionary reduce") { "\(try dict.reduce(0) { try $0 + key($1.value) })" }

struct Countdown: Sequence, IteratorProtocol {
    var n: Int
    mutating func next() -> Int? {
        if n == 0 {
            return nil
        }
        defer { n -= 1 }
        return n
    }
}
run("own sequence") { "\(try Countdown(n: 3).sorted { try key($0) < key($1) })" }

// A function as the closure, and `try?`
func less(_ a: Int, _ b: Int) throws -> Bool { try key(a) < key(b) }
run("function") { "\(try [2, 3, 1].sorted(by: less))" }
run("try?") { "\(String(describing: try? [3, -1].sorted { try key($0) < key($1) }))" }
run("try? optional") { "\(String(describing: try? [3, 1].min { try key($0) < key($1) }))" }

// In a throwing function, and a closure that does not throw inside `try`
func total(_ xs: [Int]) throws -> Int {
    try xs.reduce(0) { try $0 + key($1) }
}
run("in a function") { "\(try total([1, 2, 3]))" }
run("closure that does not throw") { "\(try [3, 1, 2].sorted { $0 < $1 } + [key(4)])" }
