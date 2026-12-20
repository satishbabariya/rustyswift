// Initializer and static requirements: throwing, failable and async initializers, calls on
// metatype values (`T.Type`, `any P.Type`), `any P` values of such a protocol, and an operator
// choosing among overloads that differ only by result type.

struct ParseError: Error {
    let text: String
}

protocol Unit {
    init(amount: Int)
    init?(text: String) throws
    init(loading n: Int) async
    static var symbol: String { get }
    static func zero() -> Self
    var amount: Int { get }
}

extension Unit {
    static func describe() -> String { "unit \(symbol)" }
    var text: String { "\(amount)\(Self.symbol)" }
}

struct Meters: Unit {
    let amount: Int
    init(amount: Int) { self.amount = amount }
    init?(text: String) throws {
        guard text.hasSuffix("m") else { throw ParseError(text: text) }
        guard let n = Int(text.dropLast()) else { return nil }
        amount = n
    }
    init(loading n: Int) async { amount = n * 100 }
    static var symbol: String { "m" }
    static func zero() -> Meters { Meters(amount: 0) }
}

final class Grams: Unit {
    let amount: Int
    init(amount: Int) { self.amount = amount }
    init?(text: String) throws {
        guard text.hasSuffix("g") else { throw ParseError(text: text) }
        guard let n = Int(text.dropLast()) else { return nil }
        amount = n
    }
    init(loading n: Int) async { amount = n * 1000 }
    static var symbol: String { "g" }
    static func zero() -> Grams { Grams(amount: 0) }
}

func parse<T: Unit>(_ t: T.Type, _ s: String) -> String {
    do {
        guard let v = try t.init(text: s) else { return "nil" }
        return v.text
    } catch let e as ParseError {
        return "bad \(e.text)"
    } catch {
        return "other"
    }
}

func load<T: Unit>(_ t: T.Type, _ n: Int) async -> Int { await T(loading: n).amount }

func doubled<T: Unit>(_ t: T.Type, _ n: Int) -> T { t.init(amount: 2 * n) }

print(parse(Meters.self, "12m"), parse(Meters.self, "xm"), parse(Meters.self, "12"))
print(parse(Grams.self, "5g"), parse(Grams.self, "5kg"))
print(await load(Meters.self, 3), await load(Grams.self, 2))
print(doubled(Meters.self, 4).text, doubled(Grams.self, 1).text)

let units: [any Unit.Type] = [Meters.self, Grams.self]
for u in units {
    print(u, u.symbol, u.describe(), u.zero().text, u.init(amount: 7).text)
}

let things: [any Unit] = [Meters(amount: 3), Grams(amount: 250)]
for t in things {
    let kind = type(of: t)
    print(t.text, kind.symbol, kind.init(amount: t.amount + 1).text)
}

func total() -> Int { 42 }
func total() -> Double { 4.5 }
func total() -> String { "forty-two" }

let a = total() + 1
let b = total() * 2.0
let c = total() + "!"
let d: Double = total() - 1
print(a, b, c, d)
