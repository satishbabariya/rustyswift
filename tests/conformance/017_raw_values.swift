// Raw-value enums and CaseIterable.
enum Planet: Int, CaseIterable {
    case mercury = 1, venus, earth, mars
}

enum Suit: String, CaseIterable {
    case hearts = "♥", spades = "♠"
    case clubs, diamonds
}

enum Status: Character {
    case active = "A", inactive = "I"
}

print(Planet.earth.rawValue)
print(Planet(rawValue: 4)!)
print(Planet(rawValue: 9))
print(Planet.allCases.count)
for p in Planet.allCases {
    print(p, p.rawValue)
}
print(Suit.hearts.rawValue, Suit.clubs.rawValue)
print(Suit(rawValue: "♠")!)
print(Suit.allCases.map { $0.rawValue })
print(Status.inactive.rawValue)
