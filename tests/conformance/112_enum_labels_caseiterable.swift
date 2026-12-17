// Enums: associated values with labels, CaseIterable with allCases, Int and String raw values,
// init?(rawValue:), computed properties and mutating methods on enums.
enum Suit: String, CaseIterable {
    case spades = "♠", hearts = "♥", diamonds = "♦", clubs = "♣"

    var isRed: Bool { self == .hearts || self == .diamonds }
}

enum Rank: Int, CaseIterable, Comparable {
    case two = 2, three, four, five, six, seven, eight, nine, ten
    case jack, queen, king, ace

    static func < (a: Rank, b: Rank) -> Bool { a.rawValue < b.rawValue }

    var label: String {
        switch self {
        case .jack: return "J"
        case .queen: return "Q"
        case .king: return "K"
        case .ace: return "A"
        default: return String(rawValue)
        }
    }
}

enum Direction: CaseIterable {
    case north, east, south, west

    mutating func turnRight() {
        let all = Direction.allCases
        self = all[(all.firstIndex(of: self)! + 1) % all.count]
    }
}

enum Shape {
    case circle(radius: Int)
    case rect(width: Int, height: Int)
    case triangle(base: Int, height: Int)

    var area: Int {
        switch self {
        case .circle(let r): return 3 * r * r
        case .rect(let w, let h): return w * h
        case .triangle(base: let b, height: let h): return b * h / 2
        }
    }
}

print(Suit.allCases.map { $0.rawValue }.joined(), Suit.allCases.filter { $0.isRed }.count)
print(Rank.allCases.count, Rank.allCases.first!.rawValue, Rank.ace.rawValue, Rank.jack.label)
print(Rank(rawValue: 11)!.label, Rank(rawValue: 1) == nil, Suit(rawValue: "♥")!, Suit(rawValue: "x") == nil)
let hand: [(Rank, Suit)] = [(.king, .hearts), (.two, .spades), (.ace, .clubs), (.ten, .diamonds)]
print(hand.sorted { $0.0 > $1.0 }.map { "\($0.0.label)\($0.1.rawValue)" })
print(hand.map { $0.0 }.max()!, Rank.queen < Rank.king, Rank.allCases.filter { $0 >= .jack }.map { $0.label })
var d = Direction.north
var path: [Direction] = []
for _ in 0..<5 {
    d.turnRight()
    path.append(d)
}
print(path, d)
let shapes: [Shape] = [.circle(radius: 2), .rect(width: 3, height: 4), .triangle(base: 5, height: 3)]
print(shapes.map { $0.area }, shapes[1])
for s in shapes {
    if case .rect(width: let w, height: _) = s, w > 2 {
        print("wide rect", w)
    }
    if case let .triangle(base, height) = s {
        print("triangle", base, height)
    }
}
