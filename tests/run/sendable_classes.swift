// `Sendable` classes (docs/design/proposals/multithreaded-concurrency.md, stage 1): a
// `final class C: Sendable` with only `let`s of Sendable types is an `Arc<C>`, so `T: Sendable`
// (`Send + Sync`) accepts it; it works as any class does otherwise.
protocol Shape { func area() -> Int }
protocol Named: Sendable { var name: String { get } }

final class Square: Shape, Named, Hashable, CustomStringConvertible {
    let side: Int
    let name: String
    init(side: Int) { self.side = side; self.name = "square \(side)" }
    func area() -> Int { side * side }
    func doubled() -> Square { Square(side: side * 2) }
    func me() -> Square { self }
    var description: String { "Square(\(side))" }
    static func == (a: Square, b: Square) -> Bool { a.side == b.side }
    func hash(into h: inout Hasher) { h.combine(side) }
}

struct Triangle: Shape { let base: Int; func area() -> Int { base } }

// a generic Sendable class
final class Pair<T: Sendable>: Sendable {
    let first: T
    let second: T
    init(_ first: T, _ second: T) { self.first = first; self.second = second }
    func swapped() -> Pair<T> { Pair(second, first) }
    subscript(i: Int) -> T { i == 0 ? first : second }
}

final class Resource: Sendable {
    let name: String
    init(name: String) { self.name = name }
    deinit { print("released \(name)") }
}

// conformance in an extension
final class Token {
    let id: Int
    init(id: Int) { self.id = id }
}
extension Token: Sendable {}

// value types are Sendable when what they store is
struct Point { var x: Int; var y: Int }
enum Move { case step(Point), stay }
struct Path { var points: [Point]; var token: Token; var label: String? }

func send<T: Sendable>(_ value: T) -> T { value }
func total(_ shapes: [any Shape]) -> Int { shapes.reduce(0) { $0 + $1.area() } }
func describe<S: Shape & Named>(_ s: S) -> String { "\(s.name): \(s.area())" }
func names(_ xs: [any Named]) -> [String] { xs.map { $0.name } }

func run() async {
    let a = Square(side: 2)
    let b = a
    let d = a.doubled()
    print(a, a.area(), a === b, a.me() === a, d, d === a)
    print(send(a).name, describe(a), names([a]))
    print(total([a, Triangle(base: 5)]))
    print(a == Square(side: 2), Set([a, b, Square(side: 3)]).count)
    var counts: [Square: Int] = [:]
    counts[a, default: 0] += 1
    print(counts[b] ?? 0)

    let shapes: [any Shape] = [a, Triangle(base: 1)]
    for s in shapes {
        if let sq = s as? Square { print("a square of side", sq.side) } else { print("not a square:", s is Square) }
    }

    let p = Pair(1, 2)
    print(p.swapped().first, p[1], send(p).second)
    let words = Pair("x", "y")
    print(words.first + words.second, send(Pair(a, a)).first.side)

    let t = Token(id: 7)
    print(send(t).id, send(t) === t)
    if case .step(let q) = send(Move.step(Point(x: 3, y: 4))) { print(q.x + q.y) }
    print(send(Point(x: 1, y: 2)).x, send(Path(points: [], token: t, label: nil)).token.id)
    print(send([a, b].map { $0.side }), send(Optional(a))?.side ?? 0)

    // a task can use the object
    let task = Task { a.area() + p.first }
    print(await task.value)
    let maybe: Square? = a
    print(maybe?.area() ?? 0, maybe.map { $0.side } ?? 0)
}
await run()
do {
    let r = Resource(name: "file")
    let copy = send(r)
    print(copy.name)
}
print("done")
