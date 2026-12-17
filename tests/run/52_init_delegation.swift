// `self.init(…)`, `self = v` in a struct init, and initializers on enums (#133).
struct Temp {
    var celsius: Int
    init(celsius: Int) { self.celsius = celsius }
    init(fahrenheit: Int) {
        self.init(celsius: (fahrenheit - 32) * 5 / 9)
    }
    init(copying other: Temp) {
        self = other
    }
    init?(text: String) {
        guard let n = Int(text) else { return nil }
        self.init(celsius: n)
        celsius += 1
    }
    init?(checked n: Int) {
        self.init(text: String(n))
        self.celsius *= 10
    }
}
enum ParseError: Error { case empty }
struct Name {
    var text: String
    init(text: String) { self.text = text }
    init(parsing s: String) throws(ParseError) {
        if s.isEmpty { throw .empty }
        self = Name(text: s.uppercased())
    }
}
enum Light {
    case on, off
    init(_ flag: Bool) {
        self = flag ? .on : .off
    }
    init?(symbol: Character) {
        switch symbol {
        case "+": self = .on
        case "-": self = .off
        default: return nil
        }
    }
    init(reversing other: Light) {
        self.init(other == .off)
    }
}
print(Temp(fahrenheit: 212).celsius, Temp(copying: Temp(celsius: 5)).celsius)
print(Temp(text: "41")!.celsius, Temp(text: "x") == nil, Temp(checked: 7)!.celsius)
let ann = try! Name(parsing: "ann")
print(ann.text)
do {
    _ = try Name(parsing: "")
} catch {
    print("caught", error)
}
print(Light(true), Light(false), Light(symbol: "+")!, Light(symbol: "?") == nil, Light(reversing: .on))
