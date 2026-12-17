// Exact rational arithmetic: a normalised fraction type with gcd reduction, sign kept in the
// numerator, arithmetic operators, Comparable/Hashable, and a few classic sums.
// Ownership: values put into a collection and used again are written `copy` (valid Swift 5.9+).
func gcd(_ a: Int, _ b: Int) -> Int {
    var (x, y) = (abs(a), abs(b))
    while y != 0 {
        (x, y) = (y, x % y)
    }
    return x
}

struct Rational: Comparable, Hashable, CustomStringConvertible {
    let num: Int
    let den: Int

    init(_ n: Int, _ d: Int = 1) {
        precondition(d != 0, "zero denominator")
        let g = max(gcd(n, d), 1)
        let sign = d < 0 ? -1 : 1
        num = sign * n / g
        den = sign * d / g
    }

    static func + (a: Rational, b: Rational) -> Rational { Rational(a.num * b.den + b.num * a.den, a.den * b.den) }
    static func - (a: Rational, b: Rational) -> Rational { Rational(a.num * b.den - b.num * a.den, a.den * b.den) }
    static func * (a: Rational, b: Rational) -> Rational { Rational(a.num * b.num, a.den * b.den) }
    static func / (a: Rational, b: Rational) -> Rational { Rational(a.num * b.den, a.den * b.num) }
    static func < (a: Rational, b: Rational) -> Bool { a.num * b.den < b.num * a.den }

    static func += (a: inout Rational, b: Rational) { a = a + b }

    var description: String { den == 1 ? "\(num)" : "\(num)/\(den)" }
    var reciprocal: Rational { Rational(den, num) }
}

let half = Rational(1, 2)
let third = Rational(2, 6)
print(half, third, Rational(-4, -8), Rational(3, -9), Rational(10, 5), Rational(0, 7))
print(half + third, half - third, half * third, half / third)
print(half > third, Rational(2, 4) == half, [Rational(3, 4), copy half, Rational(-1, 3), copy third].sorted())

var harmonic = Rational(0)
for k in 1...6 {
    harmonic += Rational(1, k)
}
print("H6 =", harmonic)

var egyptian = Rational(0)
var terms: [String] = []
var d = 2
while egyptian < Rational(1) && terms.count < 4 {
    let next = egyptian + Rational(1, d)
    if next <= Rational(1) {
        egyptian = next
        terms.append("1/\(d)")
    }
    d += 1
}
print(terms.joined(separator: " + "), "=", egyptian)
print(Set([copy half, Rational(3, 6), copy third, Rational(1, 3)]).count, third.reciprocal, Rational(-3, 4).reciprocal)
let partial = (1...5).map { Rational(1, $0 * ($0 + 1)) }.reduce(Rational(0), +)
print("telescoping:", partial)
