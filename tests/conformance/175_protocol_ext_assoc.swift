// Protocol extensions on a protocol with an associated type: default members for every
// conforming type, a default constrained to Equatable elements, and a type that overrides one.
protocol Bag {
    associatedtype Element
    var elements: [Element] { get }
}

extension Bag {
    var size: Int { elements.count }
    func describe() -> String {
        "bag of \(size)"
    }
}

extension Bag where Element: Equatable {
    func occurrences(of x: Element) -> Int {
        elements.filter { $0 == x }.count
    }
}

struct Marbles: Bag {
    var elements: [String]
}

struct Dice: Bag {
    var elements: [Int]
    func describe() -> String {
        "dice " + elements.map { String($0) }.joined(separator: ",")
    }
}

struct Pairs: Bag {
    var elements: [(Int, Int)]
}

let m = Marbles(elements: ["red", "blue", "red"])
let d = Dice(elements: [6, 2, 6, 6])
let s = Pairs(elements: [(1, 2), (3, 4)])
print(m.describe(), m.size, m.occurrences(of: "red"))
print(d.describe(), d.size, d.occurrences(of: 6))
print(s.describe(), s.size)
