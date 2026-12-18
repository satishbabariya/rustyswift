// Extensions of `Range` and `ClosedRange`, with their implicit generic parameter `Bound`
// (docs/design/proposals/stdlib-in-rustyswift.md §5.1).

extension Range where Bound: Comparable {
    func overlapsAll(_ other: Range<Bound>) -> Bool {
        !isEmpty && !other.isEmpty && lowerBound < other.upperBound && other.lowerBound < upperBound
    }
    func holds(_ x: Bound) -> Bool { contains(x) }
    var bounds: (Bound, Bound) { (lowerBound, upperBound) }
}

extension ClosedRange where Bound: Comparable {
    func clamp(_ x: Bound) -> Bound {
        x < lowerBound ? lowerBound : (x > upperBound ? upperBound : x)
    }
    func limited(to limits: ClosedRange<Bound>) -> ClosedRange<Bound> {
        limits.clamp(lowerBound)...limits.clamp(upperBound)
    }
}

extension ClosedRange where Bound: CustomStringConvertible {
    var span: String { "\(lowerBound) through \(upperBound)" }
}

extension Range where Bound == Int {
    var width: Int { upperBound - lowerBound }
}

func describe<T: Comparable>(_ r: Range<T>, _ x: T) -> String {
    r.holds(x) ? "in" : "out"
}

print((0..<5).overlapsAll(4..<9), (0..<5).overlapsAll(5..<9), (0..<0).overlapsAll(0..<9))
print((0..<5).holds(3), ("a"..<"c").holds("b"), (1.0..<2.0).holds(2.0))
print((2..<7).bounds, ("x"..<"z").bounds)
let grades: ClosedRange<Int> = 0...100
print(grades.clamp(142), grades.clamp(-3), grades.clamp(57))
print((1.5...9.5).clamp(0.25), ("b"..."d").clamp("a"))
print((-10...50).limited(to: grades))
print((1...3).span, ("a"..."c").span)
print((3..<10).width)
print(describe(1..<4, 3), describe("m"..<"p", "z"))
print(("a"..<"a").isEmpty, (1.0..<1.0).isEmpty, ("a"..."a").isEmpty, (1.0..<1.5).isEmpty)
