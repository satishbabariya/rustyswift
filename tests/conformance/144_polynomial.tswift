// Polynomials with integer coefficients: normalisation, +, -, * operators, evaluation by
// Horner's rule, derivative, Equatable, and a readable description.
struct Poly: Equatable, CustomStringConvertible {
    private(set) var coeffs: [Int]   // coeffs[i] is the coefficient of x^i

    init(_ coeffs: [Int]) {
        var c = coeffs
        while let last = c.last, last == 0 {
            c.removeLast()
        }
        self.coeffs = c
    }

    var degree: Int { coeffs.count - 1 }

    static func + (a: Poly, b: Poly) -> Poly {
        let n = max(a.coeffs.count, b.coeffs.count)
        return Poly((0..<n).map { (i: Int) -> Int in
            (i < a.coeffs.count ? a.coeffs[i] : 0) + (i < b.coeffs.count ? b.coeffs[i] : 0)
        })
    }

    static prefix func - (p: Poly) -> Poly {
        Poly(p.coeffs.map { -$0 })
    }

    static func - (a: Poly, b: Poly) -> Poly {
        a + (-b)
    }

    static func * (a: Poly, b: Poly) -> Poly {
        if a.coeffs.isEmpty || b.coeffs.isEmpty { return Poly([]) }
        var out = [Int](repeating: 0, count: a.coeffs.count + b.coeffs.count - 1)
        for (i, x) in a.coeffs.enumerated() {
            for (j, y) in b.coeffs.enumerated() {
                out[i + j] += x * y
            }
        }
        return Poly(out)
    }

    func callAsFunction(_ x: Int) -> Int {
        coeffs.reversed().reduce(0) { $0 * x + $1 }
    }

    var derivative: Poly {
        Poly(coeffs.enumerated().dropFirst().map { $0.offset * $0.element })
    }

    var description: String {
        if coeffs.isEmpty { return "0" }
        var parts: [String] = []
        for (i, c) in coeffs.enumerated().reversed() where c != 0 {
            let sign = c < 0 ? "-" : "+"
            let mag = abs(c)
            let term: String
            switch i {
            case 0: term = "\(mag)"
            case 1: term = mag == 1 ? "x" : "\(mag)x"
            default: term = mag == 1 ? "x^\(i)" : "\(mag)x^\(i)"
            }
            if parts.isEmpty {
                parts.append(sign == "-" ? "-" + term : term)
            } else {
                parts.append(sign + " " + term)
            }
        }
        return parts.joined(separator: " ")
    }
}

let p = Poly([1, -3, 0, 2])      // 2x^3 - 3x + 1
let q = Poly([-1, 1])            // x - 1
print("p =", p, "degree", p.degree)
print("q =", q)
print("p + q =", p + q)
print("p - p =", p - p, (p - p).degree)
print("p * q =", p * q)
print("q * q * q =", q * q * q)
print("p(2) =", p(2), "p(-1) =", p(-1), "q(1) =", q(1))
print("p' =", p.derivative, "p'' =", p.derivative.derivative)
print(Poly([0, 0, 0]) == Poly([]), Poly([1, 2, 0]) == Poly([1, 2]), p == q)
print(Poly([0, -1]), Poly([5]), Poly([0, 0, -1, 0, 1]))
