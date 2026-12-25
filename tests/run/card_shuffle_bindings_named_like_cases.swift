enum Suit: CaseIterable { case s, h, d, c }
struct Card: CustomStringConvertible { let r: Int; let s: Suit; var description: String { "\(r)\(s)" } }
struct Rng { var state: UInt64; mutating func next() -> UInt64 { state = state &* 6364136223846793005 &+ 1442695040888963407; return state >> 33 } }
var rng = Rng(state: 42)
var deck = Suit.allCases.flatMap { s in (1...13).map { Card(r: $0, s: s) } }
for i in stride(from: deck.count - 1, to: 0, by: -1) { let j = Int(rng.next() % UInt64(i + 1)); deck.swapAt(i, j) }
let hands = stride(from: 0, to: 20, by: 5).map { Array(deck[$0..<$0 + 5]) }
for h in hands { let pairs = Dictionary(grouping: h, by: \.r).filter { $0.value.count >= 2 }.count; print(h, pairs, h.map(\.r).reduce(0, +)) }
print(deck.count, Set(deck.map(\.description)).count)
var bits: UInt8 = 0b1010_0101; bits.toggleBit(1); print(String(bits, radix: 2), bits.nonzeroBitCount, bits.leadingZeroBitCount, UInt8.max &+ 1)
extension UInt8 { mutating func toggleBit(_ i: Int) { self ^= 1 << i } }
print([7].first!, (0..<5).reversed().count)
