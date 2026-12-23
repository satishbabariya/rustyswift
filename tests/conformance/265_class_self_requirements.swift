// Protocol requirements returning `Self` met by classes: plain, final, Sendable and in a
// hierarchy, through generics, metatypes and `any P`.

protocol Duplicable {
    var label: String { get }
    func duplicate() -> Self
    func maybeShrunk() -> Self?
}

protocol Factory {
    static func make() -> Self
}

protocol Seeded {
    init(seed: Int)
    var seed: Int { get }
}

final class Token: Duplicable, Factory {
    let n: Int
    init(_ n: Int) { self.n = n }
    var label: String { "token \(n)" }
    func duplicate() -> Token { Token(n + 1) }
    func maybeShrunk() -> Token? { n > 0 ? Token(n - 1) : nil }
    static func make() -> Token { Token(100) }
}

class Note: Duplicable, Seeded {
    var text: String
    let seed: Int
    required init(seed: Int) { self.seed = seed; text = "seeded \(seed)" }
    var label: String { "note \(text)" }
    func duplicate() -> Self {
        let c = Self(seed: seed + 1)
        c.text = text + "'"
        return c
    }
    func maybeShrunk() -> Self? { seed > 0 ? Self(seed: seed - 1) : nil }
}

final class Sticky: Note {
    override var label: String { "sticky \(text)" }
}

final class Config: Duplicable, Sendable {
    let level: Int
    init(level: Int) { self.level = level }
    var label: String { "config \(level)" }
    func duplicate() -> Config { Config(level: level * 2) }
    func maybeShrunk() -> Config? { nil }
}

struct Point: Duplicable {
    var x: Int
    var label: String { "point \(x)" }
    func duplicate() -> Point { Point(x: x + 10) }
    func maybeShrunk() -> Point? { Point(x: x - 1) }
}

func twice<T: Duplicable>(_ v: T) -> T { v.duplicate().duplicate() }
func shrinkAll<T: Duplicable>(_ v: T) -> Int {
    var count = 0
    var cur: T? = v
    while let c = cur, count < 5 {
        cur = c.maybeShrunk()
        count += 1
    }
    return count
}
func build<T: Seeded>(_ t: T.Type, _ n: Int) -> T { T.init(seed: n) }
func fresh<T: Factory>(_ t: T.Type) -> T { T.make() }
func describe(_ v: any Duplicable) -> String { v.duplicate().label }

let t = twice(Token(1))
print(t.label, t.n)
print(fresh(Token.self).n)
print(shrinkAll(Token(2)), shrinkAll(Note(seed: 1)))

let n: Note = Sticky(seed: 4)
let d = twice(n)
print(d.label, d is Sticky, d.seed)
print(build(Sticky.self, 7).label, build(Note.self, 3).label)
print(n.maybeShrunk()?.label ?? "none")

let c = twice(Config(level: 3))
print(c.label)

print(twice(Point(x: 1)).label)

let items: [any Duplicable] = [Token(5), Note(seed: 1), Config(level: 1), Point(x: 0)]
for item in items {
    print(describe(item))
}
