let xs = [1, 2, 3, 4]
print(xs[2...], xs[..<1])
func sign(_ n: Int) -> String {
    switch n {
    case Int.min..<0: return "neg"
    case 1...: return "pos"
    default: return "zero"
    }
}
print(sign(-3), sign(0), sign(9))
struct Config {
    static let ratio = 0.5
    static let name = "app"
    static let primes: [Int] = [2, 3]
    static let squares = [1, 4]
    static func describe() -> String { "\(name) \(Self.primes.count)" }
}
print(Config.ratio, Config.name, Config.primes.count, Config.squares.count)
print(Config.describe())
struct Palette {
    static let colors = ["red", "green"]
    var index = 0
    func current() -> String { Palette.colors[index] }
}
print(Palette().current(), Palette.colors.count)
