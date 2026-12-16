// Local types: in functions, methods, closures and nested blocks (a shadowing redeclaration),
// with their own nested types, conformances and members; printed by their own name.
func area() -> Int {
    struct Rect {
        var w: Int
        var h: Int
        var area: Int { w * h }
    }
    let r = Rect(w: 3, h: 4)
    print(r)
    return r.area
}

func classify(_ xs: [Int]) -> String {
    enum Sign: String {
        case negative, zero, positive
    }
    struct Tally {
        var counts: [Sign: Int] = [:]
        mutating func add(_ s: Sign) {
            counts[s, default: 0] += 1
        }
    }
    var t = Tally()
    for x in xs {
        t.add(x < 0 ? .negative : (x == 0 ? .zero : .positive))
    }
    return [Sign.negative, .zero, .positive].map { "\($0.rawValue)=\(t.counts[$0] ?? 0)" }.joined(separator: " ")
}

struct Parser {
    enum Token { case num(Int), plus }
    func run() -> Int {
        struct Acc {
            var total = 0
            var last: Token?
        }
        var a = Acc()
        for t in [Token.num(2), .plus, .num(3)] {
            if case .num(let n) = t { a.total += n }
            a.last = t
        }
        return a.total
    }
}

func shapes() {
    struct Shape {
        enum Kind { case circle, square }
        let kind: Kind
    }
    let s = Shape(kind: .square)
    print(s.kind, [s.kind])
    if true {
        struct Shape { let sides: Int }
        print(Shape(sides: 3).sides)
    }
    let closure = { () -> Int in
        struct Pair { let a: Int; let b: Int }
        return Pair(a: 1, b: 2).a + Pair(a: 3, b: 4).b
    }
    print(closure())
}

func a() -> String {
    struct Item: CustomStringConvertible, Comparable {
        let n: Int
        var description: String { "#\(n)" }
        static func < (l: Item, r: Item) -> Bool { l.n < r.n }
    }
    let xs = [Item(n: 3), Item(n: 1), Item(n: 2)].sorted()
    return "\(xs)"
}
func b() -> Int {
    struct Item { let w: Int }
    final class Counter {
        var count = 0
        func bump(_ i: Item) { count += i.w }
    }
    let c = Counter()
    c.bump(Item(w: 2))
    c.bump(Item(w: 5))
    return c.count
}
print(area())
print(classify([-1, 0, 2, 3]))
print(Parser().run())
shapes()
print(a())
print(b())
