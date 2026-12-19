// A program's own types conform to the core's `Strideable` (#481): witnesses taking `Self` by
// value, an inferred or declared `Stride`, and `==` and `<` by `distance(to:)`, as Swift's
// `extension Strideable` gives them (a declared `==` replaces its own).
struct Day: Strideable, Hashable, CustomStringConvertible {
    var n: Int
    var label: String = ""
    func distance(to other: Day) -> Int { other.n - n }
    func advanced(by k: Int) -> Day { Day(n: n + k, label: label) }
    var description: String { "day \(n)" }
}

struct Meters {
    var v: Double
}
extension Meters: Strideable {
    typealias Stride = Double
    func distance(to other: Meters) -> Double { other.v - v }
    func advanced(by d: Double) -> Meters { Meters(v: v + d) }
}

enum Note: Strideable {
    case c, d, e, f
    var index: Int {
        switch self {
        case .c: return 0
        case .d: return 1
        case .e: return 2
        case .f: return 3
        }
    }
    func distance(to other: Note) -> Int { other.index - index }
    func advanced(by k: Int) -> Note { [Note.c, .d, .e, .f][index + k] }
}

struct Version: Strideable {
    var major: Int
    func distance(to other: Version) -> Int { other.major - major }
    func advanced(by k: Int) -> Version { Version(major: major + k) }
    static func == (a: Version, b: Version) -> Bool { a.major % 10 == b.major % 10 }
}

func span<T: Strideable>(_ a: T, _ b: T) -> T.Stride { a.distance(to: b) }
func hop<T: Strideable>(_ a: T, _ n: T.Stride, _ times: Int) -> [T] {
    var out: [T] = []
    var x = a
    for _ in 0..<times {
        out.append(x)
        x = x.advanced(by: n)
    }
    return out
}
func largest<T: Strideable>(_ xs: [T]) -> T {
    var best = xs[0]
    for x in xs where x > best { best = x }
    return best
}

let a = Day(n: 1, label: "a")
let b = Day(n: 1, label: "b")
print(a == b, a != b, a < b, a <= b, a > Day(n: 0), a >= Day(n: 2))
print(a.advanced(by: 4), a.distance(to: Day(n: 10)), span(a, Day(n: -3)))
print(hop(a, 2, 3), largest([Day(n: 4), Day(n: 9), Day(n: 2)]))
// Equal values with equal fields (a == b above, but their labels hash differently).
print(Set([a, Day(n: 1, label: "a"), Day(n: 2)]).count)
let m = Meters(v: 1.5)
print(m.advanced(by: 0.25).v, span(m, Meters(v: 4)), m < Meters(v: 2), m == Meters(v: 1.5))
print(hop(m, 0.5, 3).map { $0.v })
print(Note.c.advanced(by: 2), span(Note.f, Note.d), Note.d < Note.e, largest([Note.e, Note.c, Note.f, Note.d]))
print(Version(major: 3) == Version(major: 13), Version(major: 3) < Version(major: 13), [Version(major: 2), Version(major: 1)].sorted().map { $0.major })
print([Day(n: 3), Day(n: 1), Day(n: 2)].sorted(), [Day(n: 3), Day(n: 1)].min()!)
