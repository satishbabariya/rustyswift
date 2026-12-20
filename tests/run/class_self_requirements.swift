// Protocol requirements returning `Self` (and initializer requirements) met by classes:
// through generics (`T: P`, `T.init`, `T.make()`) and existentials (`any P`).
protocol Duplicable {
    var label: String { get }
    func duplicate() -> Self
    func shrunk() -> Self?
}
protocol Makeable {
    static func make() -> Self
    static var kind: String { get }
}
protocol Buildable {
    init(seed: Int)
    var seed: Int { get }
}

// a final class may name itself where the requirement says `Self`
final class Token: Duplicable, Makeable, Buildable {
    let seed: Int
    init(seed: Int) { self.seed = seed }
    var label: String { "Token(\(seed))" }
    func duplicate() -> Token { Token(seed: seed + 1) }
    func shrunk() -> Token? { seed > 0 ? Token(seed: seed - 1) : nil }
    static func make() -> Token { Token(seed: 42) }
    static var kind: String { "token" }
}

// a class that may have subclasses returns `Self`, built with a `required init`
class Note: Duplicable, Makeable, Buildable {
    let seed: Int
    required init(seed: Int) { self.seed = seed }
    var label: String { "Note(\(seed))" }
    func duplicate() -> Self { Self(seed: seed * 2) }
    func shrunk() -> Self? { seed > 1 ? Self(seed: seed / 2) : nil }
    static func make() -> Self { Self(seed: 7) }
    static var kind: String { "note" }
}

func twice<T: Duplicable>(_ x: T) -> T { x.duplicate().duplicate() }
func smallest<T: Duplicable>(_ x: T) -> T {
    var cur = x
    while let next = cur.shrunk() { cur = next }
    return cur
}
func fresh<T: Makeable>(_ t: T.Type) -> T { T.make() }
func kindOf<T: Makeable>(_ t: T.Type) -> String { T.kind }
func build<T: Buildable>(_ t: T.Type, _ n: Int) -> T { T.init(seed: n) }
func buildAll<T: Buildable>(_ t: T.Type, _ ns: [Int]) -> [T] { ns.map { T(seed: $0) } }

let t = Token(seed: 1)
let t2 = twice(t)
print(t2.label, t.label, t2 === t)
print(smallest(Token(seed: 3)).label)
print(fresh(Token.self).label, kindOf(Token.self))
print(build(Token.self, 9).label)
print(buildAll(Token.self, [1, 2, 3]).map { $0.label })
print(Token.make().label, t.duplicate().label, Token.kind)

let n = Note(seed: 3)
print(twice(n).label, n.duplicate().label)
print(smallest(Note(seed: 20)).label)
print(fresh(Note.self).label, kindOf(Note.self))
print(build(Note.self, 5).label)
print(Note.make().label)

// through existentials: `Self` is the existential
let all: [any Duplicable] = [Token(seed: 10), Note(seed: 10)]
for d in all {
    let c = d.duplicate()
    print(d.label, "->", c.label, c.shrunk()?.label ?? "none")
}

// a Sendable class is shared through an `Arc`
protocol Versioned: Sendable {
    var version: Int { get }
    func bumped() -> Self
    static func initial() -> Self
}
final class Config: Versioned {
    let version: Int
    init(version: Int) { self.version = version }
    func bumped() -> Config { Config(version: version + 1) }
    static func initial() -> Config { Config(version: 1) }
}
func bumpTwice<T: Versioned>(_ x: T) -> T { x.bumped().bumped() }
func start<T: Versioned>(_ t: T.Type) -> T { T.initial() }
print(bumpTwice(Config(version: 5)).version, start(Config.self).version)

// structs still meet the same requirements
struct Point: Duplicable, Buildable {
    var seed: Int
    init(seed: Int) { self.seed = seed }
    var label: String { "Point(\(seed))" }
    func duplicate() -> Point { Point(seed: seed + 5) }
    func shrunk() -> Point? { seed > 0 ? Point(seed: seed - 3) : nil }
}
print(twice(Point(seed: 1)).label, smallest(Point(seed: 7)).label, build(Point.self, 4).label)
let mixed: [any Duplicable] = [Point(seed: 2), Token(seed: 2), Note(seed: 2)]
print(mixed.map { $0.duplicate().label })
