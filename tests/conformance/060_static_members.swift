// Static constants, static methods, enums as namespaces, and a counter kept in a value.
// Rust-core deviation: rustyswift has no `static var` (Rust has no safe mutable statics),
// so the instance counter lives in an `IdGenerator` value instead of `static var instances`.
struct IdGenerator {
    var issued = 0

    mutating func next() -> Int {
        issued += 1
        return issued
    }
}

struct Counter {
    let id: Int

    init(_ gen: inout IdGenerator) {
        id = gen.next()
    }
}

enum Config {
    static let maxUsers = 100
    static let name = "app"
    static func describe() -> String {
        "\(name) supports \(maxUsers) users"
    }
}

struct Color {
    let r: Int, g: Int, b: Int

    static let red = Color(r: 255, g: 0, b: 0)
    static let black = Color(r: 0, g: 0, b: 0)

    static func gray(_ v: Int) -> Color {
        Color(r: v, g: v, b: v)
    }

    var hex: String {
        let parts = [r, g, b].map { v -> String in
            let s = String(v, radix: 16)
            return s.count == 1 ? "0" + s : s
        }
        return "#" + parts.joined()
    }
}

var gen = IdGenerator()
let c1 = Counter(&gen)
let c2 = Counter(&gen)
let c3 = Counter(&gen)
print(c1.id, c2.id, c3.id, gen.issued)
print(Config.describe())
print(Color.red.hex, Color.black.hex, Color.gray(171).hex)
