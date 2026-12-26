enum Size: Comparable { case small, medium, large }
enum Suit: String, CaseIterable, Comparable { case clubs, diamonds, hearts, spades
    static func < (a: Suit, b: Suit) -> Bool { allCases.firstIndex(of: a)! < allCases.firstIndex(of: b)! } }
struct Card: Comparable, Hashable, CustomStringConvertible { let rank: Int; let suit: Suit
    static func < (a: Card, b: Card) -> Bool { (a.rank, a.suit) < (b.rank, b.suit) }
    var description: String { "\(rank)\(suit.rawValue.first!)" } }
print([Size.large, .small, .medium].sorted(), Size.small < .large, [Size.medium, .large].max()!)
var deck = Suit.allCases.flatMap { s in (1...3).map { Card(rank: $0, suit: s) } }
print(deck.count, deck.sorted().prefix(4), deck.max()!, deck.filter { $0.suit >= .hearts }.count)
var rng = SystemRandomNumberGenerator()
deck.shuffle(using: &rng)
print(deck.sorted() == deck.sorted { $0 < $1 }, Set(deck).count, deck.contains(Card(rank: 2, suit: .spades)))
enum Shape: Equatable { case circle(r: Double), rect(w: Double, h: Double)
    var area: Double { switch self { case .circle(let r): .pi * r * r; case let .rect(w, h): w * h } } }
print(Shape.circle(r: 1) == .circle(r: 1), Shape.rect(w: 1, h: 2) != .rect(w: 2, h: 1), [Shape.rect(w: 2, h: 3), .circle(r: 0)].map(\.area))
