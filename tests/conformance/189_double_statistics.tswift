// Statistics over Doubles: mean, min/max, population variance and standard deviation with
// squareRoot(), rounding to fixed places with rounded(), unit conversion, and a running maximum.
// Ownership: the loop iterates `copy temps` because temps is used afterwards (valid Swift 5.9+).
func roundTo(_ x: Double, _ places: Int) -> Double {
    var f = 1.0
    for _ in 0..<places {
        f *= 10
    }
    return (x * f).rounded() / f
}

let temps = [18.5, 21.0, 19.5, 23.0, 20.0]
let mean = temps.reduce(0, +) / Double(temps.count)
print(mean, temps.min()!, temps.max()!)
let variance = temps.map { ($0 - mean) * ($0 - mean) }.reduce(0, +) / Double(temps.count)
print(roundTo(variance, 2), roundTo(variance.squareRoot(), 3))
print(temps.map { roundTo($0 * 9 / 5 + 32, 1) })
var running: [Double] = []
var best = -Double.infinity
for t in copy temps {
    best = max(best, t)
    running.append(best)
}
print(running)
print(temps.filter { $0 > mean }.count, Int(mean), Int(mean.rounded(.up)))
