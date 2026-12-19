func evens(upTo n: Int) -> some Sequence<Int> { stride(from: 0, to: n, by: 2) }
print(evens(upTo: 10).map { $0 * 3 })
for x in evens(upTo: 5) { print(x) }
print(Array(evens(upTo: 7)))
print(evens(upTo: 9).reduce(0, +))
print(evens(upTo: 9).filter { $0 > 2 })
let s = evens(upTo: 6)
print(s.contains(4), s.min() ?? -1, s.max() ?? -1)
print(s.map { $0 + 1 }.count)
print(s.sorted(by: >))
print(s.first(where: { $0 > 1 }) ?? -1)
print(s.enumerated().map { "\($0.offset):\($0.element)" })
struct Deck {
    var cards: [String]
    func faceCards() -> some Sequence<String> { cards.filter { $0.hasPrefix("K") || $0.hasPrefix("Q") } }
}
let deck = Deck(cards: ["K♠", "2♥", "Q♦", "7♣"])
print(deck.faceCards().map { $0.count })
print(Array(deck.faceCards()))
func squares(_ n: Int) -> some Sequence<Int> { (1...n).map { $0 * $0 } }
print(squares(4).reduce(0, +))
for x in squares(3) { print("sq", x) }
