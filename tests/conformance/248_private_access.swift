// `private` (SE-0169): visible in the type's declaration, in types nested in it, and in the
// type's extensions in the same file. A private top-level declaration is visible in its file.

private let greeting = "hello"

private func shout(_ s: String) -> String { s.uppercased() }

struct Temperature {
    private var celsius: Double
    private static let freezing = 32.0

    init(celsius: Double) { self.celsius = celsius }

    private func scaled(_ factor: Double) -> Double { celsius * factor }

    struct Formatter {
        // a nested type reads the enclosing type's private members
        func format(_ t: Temperature) -> String { "\(t.celsius)C / \(t.fahrenheit)F" }
    }
}

extension Temperature {
    // an extension in the same file reads them too
    var fahrenheit: Double { scaled(9.0 / 5.0) + Temperature.freezing }
    mutating func warm(by d: Double) { celsius += d }
}

extension Temperature {
    // and its own private members are visible to the other extensions and the declaration
    private var isFreezing: Bool { celsius <= 0 }
}

extension Temperature {
    var summary: String { isFreezing ? "freezing" : "above freezing" }
}

final class Ledger {
    private var entries: [Int] = []
    private func total() -> Int { entries.reduce(0, +) }
    func add(_ x: Int) { entries.append(x) }
    var balance: Int { total() }
    func each(_ f: (Int) -> Void) { entries.forEach { f($0) } }
}

enum Light {
    case red, green
    private var code: Int {
        switch self {
        case .red: return 1
        case .green: return 2
        }
    }
    var label: String { "\(self)#\(code)" }
}

var t = Temperature(celsius: -5)
print(t.summary, Temperature.Formatter().format(t))
t.warm(by: 25)
print(t.summary, Temperature.Formatter().format(t))
let ledger = Ledger()
ledger.add(3)
ledger.add(4)
print(ledger.balance)
ledger.each { print("entry", $0) }
print(Light.red.label, Light.green.label)
print(shout(greeting))
