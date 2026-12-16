// #120: `Sequence`/`Collection` as generic constraints, and extensions of them
protocol Shape {
    func area() -> Double
}
struct Sq: Shape {
    var s: Double
    func area() -> Double { s * s }
}

func totalArea<S: Sequence>(_ shapes: S) -> Double where S.Element: Shape {
    var t = 0.0
    for s in shapes {
        t += s.area()
    }
    return t
}

func countAbove<C: Collection>(_ xs: C, _ limit: C.Element) -> Int where C.Element: Comparable {
    var n = 0
    for x in xs where x > limit {
        n += 1
    }
    return n
}

extension Sequence where Element: Comparable {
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
    func countLess(than v: Element) -> Int {
        var n = 0
        for x in self where x < v {
            n += 1
        }
        return n
    }
}

extension Collection where Element: Shape {
    func largest() -> Double {
        var best = 0.0
        for s in self {
            best = max(best, s.area())
        }
        return best
    }
}

print(totalArea([Sq(s: 1), Sq(s: 2)]), [Sq(s: 3), Sq(s: 1)].largest())
print(countAbove([1, 5, 9], 4), countAbove(1...10, 7))
print([1, 2, 2, 5].isAscending(), [3, 1].isAscending(), "abcz".isAscending(), "abca".isAscending())
print([4, 1, 7].countLess(than: 5), "hello".countLess(than: Character("i")))
let words = ["b", "a"]
print(words.isAscending(), words)
