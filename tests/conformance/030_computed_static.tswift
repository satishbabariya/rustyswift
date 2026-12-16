// Computed properties, static constants and static methods.
struct Temperature {
    static let freezing = 0.0
    static let boiling = 100.0
    var celsius: Double

    var fahrenheit: Double { celsius * 9 / 5 + 32 }
    var isFreezing: Bool { celsius <= Temperature.freezing }

    static func fromKelvin(_ k: Double) -> Temperature {
        Temperature(celsius: k - 273.15)
    }
}

let t = Temperature(celsius: 25)
print(t.fahrenheit, t.isFreezing)
print(Temperature(celsius: -5).isFreezing)
print(Temperature.boiling)
print(Temperature.fromKelvin(373.15).celsius)

struct MathUtil {
    static let primes = [2, 3, 5, 7]

    static func isPrime(_ n: Int) -> Bool {
        if n < 2 { return false }
        var i = 2
        while i * i <= n {
            if n % i == 0 { return false }
            i += 1
        }
        return true
    }
}

print(MathUtil.primes.count)
print((1...20).filter { MathUtil.isPrime($0) })

struct Rect {
    var w: Double
    var h: Double
    var perimeter: Double { 2 * (w + h) }
    var isSquare: Bool { w == h }
    var label: String { "\(w)x\(h)" }
}

let r = Rect(w: 2, h: 3.5)
print(r.perimeter, r.isSquare, r.label)
