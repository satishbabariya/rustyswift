import Herd

// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

class Lamb: Sheep {
    override func bleat() -> String { "meh" }
    override func hash(into hasher: inout Hasher) {
        print("hashing lamb \(name)")
        super.hash(into: &hasher)
    }
}
final class Ram: Lamb {}
final class BigPen: Pen {
    init() { super.init(size: 10) }
}

// this module's own operator on the library's class
func - (a: Feed, b: Feed) -> Feed { Feed(kg: a.kg - b.kg) }

func run() {
    let a = Lamb(name: "dolly")
    let b = Lamb(name: "dolly")
    print(a == b, a != Lamb(name: "shaun"), Ram(name: "r") == Ram(name: "r"))
    let s: Sheep = Sheep(name: "dolly")
    print(a == s, s == Ram(name: "x"), same(copy a, Ram(name: "dolly")))
    let flock: Set<Lamb> = [Lamb(name: "p"), Ram(name: "p")]
    print(flock.count)
    var tags: [Sheep: Int] = [:]
    tags[Sheep(name: "q")] = 1
    tags[Sheep(name: "q")] = 2
    print(tags.count, tags[Sheep(name: "q")] ?? 0)
    print(BigPen() == BigPen(), BigPen() == Pen(size: 3), Pen(size: 10) == BigPen())
    let herd: [Lamb] = [Ram(name: "c"), Lamb(name: "a"), Lamb(name: "b")]
    var feed = Feed(kg: 2) + Feed(kg: 3) * 2
    feed += Feed(kg: 1)
    let bags = [Feed(kg: 4), Feed(kg: 1)]
    print(feed.kg, (-feed).kg, feed < Feed(kg: 10), bags.sorted(by: <).map { $0.kg }, (BigPen() + Pen(size: 1)).size, (feed - Feed(kg: 4)).kg)
    print(herd.sorted().map { $0.name }, Ram(name: "z") > Lamb(name: "y"), BigPen() < Pen(size: 11))
}
run()
