// CustomStringConvertible controls print, interpolation and collection output.
struct Money: CustomStringConvertible {
    let cents: Int
    var description: String {
        let c = cents % 100
        return "$\(cents / 100).\(c < 10 ? "0" : "")\(c)"
    }
}

enum Suit: CustomStringConvertible {
    case hearts, spades
    var description: String {
        self == .hearts ? "H" : "S"
    }
}

struct Card: CustomStringConvertible {
    let rank: Int
    let suit: Suit
    var description: String { "\(rank)\(suit)" }
}

print(Money(cents: 1234))
print("total: \(Money(cents: 5))")
print([Money(cents: 100), Money(cents: 250)])
print(Suit.hearts, [Suit.spades])
print(Card(rank: 10, suit: .spades))
print(String(describing: Card(rank: 2, suit: .hearts)))
let opt: Money? = Money(cents: 99)
print(opt)
