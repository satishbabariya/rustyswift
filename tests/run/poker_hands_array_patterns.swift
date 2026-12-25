enum Suit: String, CaseIterable, Comparable { case clubs = "♣", diamonds = "♦", hearts = "♥", spades = "♠"
  static func < (a: Suit, b: Suit) -> Bool { allCases.firstIndex(of: a)! < allCases.firstIndex(of: b)! } }
enum Rank: Int, CaseIterable, Comparable { case two = 2, three, four, five, six, seven, eight, nine, ten, jack, queen, king, ace
  static func < (a: Rank, b: Rank) -> Bool { a.rawValue < b.rawValue }
  var label: String { switch self { case .jack: "J"; case .queen: "Q"; case .king: "K"; case .ace: "A"; default: "\(rawValue)" } } }
struct Card: Comparable, Hashable, CustomStringConvertible { let rank: Rank; let suit: Suit
  static func < (a: Card, b: Card) -> Bool { (a.rank, a.suit) < (b.rank, b.suit) }
  var description: String { rank.label + suit.rawValue } }
func classify(_ hand: [Card]) -> String {
  let counts = Dictionary(grouping: hand, by: \.rank).values.map(\.count).sorted(by: >)
  let flush = Set(hand.map(\.suit)).count == 1
  let rs = hand.map(\.rank.rawValue).sorted()
  let straight = zip(rs, rs.dropFirst()).allSatisfy { $1 - $0 == 1 }
  switch (counts, flush, straight) {
  case (_, true, true): return "straight flush"
  case ([4, 1], _, _): return "four of a kind"
  case ([3, 2], _, _): return "full house"
  case (_, true, _): return "flush"
  case (_, _, true): return "straight"
  case ([3, 1, 1], _, _): return "three of a kind"
  case ([2, 2, 1], _, _): return "two pair"
  case ([2, 1, 1, 1], _, _): return "pair"
  default: return "high card"
  }
}
let c = { (r: Rank, s: Suit) in Card(rank: r, suit: s) }
let hands = [[c(.ten, .hearts), c(.jack, .hearts), c(.queen, .hearts), c(.king, .hearts), c(.ace, .hearts)],
             [c(.two, .clubs), c(.two, .spades), c(.two, .hearts), c(.five, .clubs), c(.five, .diamonds)],
             [c(.three, .clubs), c(.four, .spades), c(.five, .hearts), c(.six, .clubs), c(.seven, .diamonds)],
             [c(.nine, .clubs), c(.nine, .spades), c(.king, .hearts), c(.king, .clubs), c(.ace, .diamonds)]]
for h in hands { print(h.sorted(), classify(h), h.max()!) }
let xs2 = [1, 2]
switch xs2 { case []: print("empty"); case [1, 2]: print("one two"); default: print("other") }
if case [1, 2] = xs2 { print("matched") }
let names = ["a"]
switch (names, 3) { case (["a"], 3): print("a3"); default: print("no") }
func f(_ v: [Int]?) -> String { switch v { case [7]?: "seven"; case nil: "nil"; default: "x" } }
print(f([7]), f(nil), f([1]))
