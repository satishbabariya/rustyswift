import Duplicators

final class Memo: Duplicating, Seeded {
    let seed: Int
    init(seed: Int) { self.seed = seed }
    var label: String { "Memo(\(seed))" }
    func copied() -> Memo { Memo(seed: seed * 2) }
    func halved() -> Memo? { nil }
}
class Card: Duplicating, Seeded {
    let seed: Int
    required init(seed: Int) { self.seed = seed }
    var label: String { "Card(\(seed))" }
    func copied() -> Self { Self(seed: seed + 10) }
    func halved() -> Self? { Self(seed: seed / 2) }
}
print(copyTwice(Sheet(seed: 1)).label, copyTwice(Memo(seed: 3)).label, copyTwice(Card(seed: 1)).label)
print(fresh(Sheet.self, 5).label, fresh(Memo.self, 6).label, fresh(Card.self, 7).label)
let xs: [any Duplicating] = [Sheet(seed: 4), Memo(seed: 4), Card(seed: 4)]
print(xs.map { $0.copied().label }, xs.map { $0.halved()?.label ?? "-" })
