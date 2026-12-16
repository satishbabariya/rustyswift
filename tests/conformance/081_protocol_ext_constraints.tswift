// Protocol extensions: defaults, a refined protocol's more specific extension, extensions of
// Sequence/Collection constrained on the element type, and a requirement overridden by a type.
protocol Animal {
    var name: String { get }
    var legs: Int { get }
    func sound() -> String
}

extension Animal {
    var isBiped: Bool { legs == 2 }
    func sound() -> String { "..." }
    func intro() -> String { "\(name) walks on \(legs) legs" }
}

protocol Pet: Animal {
    var owner: String { get }
}

extension Pet {
    func intro() -> String { "\(name), pet of \(owner)" }
}

struct Bird: Animal {
    let name: String
    var legs: Int { 2 }
    func sound() -> String { "tweet" }
}

struct Dog: Pet {
    let name: String
    let owner: String
    var legs: Int { 4 }
}

extension Sequence where Element: Animal {
    func totalLegs() -> Int {
        var n = 0
        for a in self {
            n += a.legs
        }
        return n
    }
}

extension Collection where Element: Comparable {
    func isAscending() -> Bool {
        var prev: Element? = nil
        for x in self {
            if let p = prev, p > x {
                return false
            }
            prev = x
        }
        return true
    }
}

extension Array where Element: Equatable {
    func occurrences(of x: Element) -> Int {
        var n = 0
        for i in indices where self[i] == x {
            n += 1
        }
        return n
    }
}

let bird = Bird(name: "Tweety")
let dog = Dog(name: "Rex", owner: "Ann")
print(bird.intro(), "|", bird.sound(), bird.isBiped)
print(dog.intro(), "|", dog.sound(), dog.isBiped)
print([Bird(name: "a"), Bird(name: "b")].totalLegs(), [Dog(name: "x", owner: "y")].totalLegs())
print([1, 2, 2, 5].isAscending(), [3, 1].isAscending(), "abcz".isAscending(), "abca".isAscending())
print([1, 2, 1, 1].occurrences(of: 1), ["x", "y"].occurrences(of: "z"))
