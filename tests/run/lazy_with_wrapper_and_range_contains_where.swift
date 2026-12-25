// A `lazy var` next to a property wrapper is left out of the memberwise initializer, and
// its initializer can use the other members. `range.contains { … }` is `contains(where:)`.
@propertyWrapper struct Clamped<V: Comparable> {
    var value: V
    let range: ClosedRange<V>
    init(wrappedValue: V, _ range: ClosedRange<V>) {
        self.range = range
        value = min(max(wrappedValue, range.lowerBound), range.upperBound)
    }
    var wrappedValue: V {
        get { value }
        set { value = min(max(newValue, range.lowerBound), range.upperBound) }
    }
}
struct Player {
    let name: String
    @Clamped(0...100) var health = 100
    lazy var title: String = { "\(name) the brave" }()
    lazy var initials = String(name.prefix(1))
}
var p = Player(name: "Zed")
p.health -= 150
print(p.health, p.title, p.initials)
var q = Player(name: "Ann", health: 40)
print(q.health, q.title)
extension Int {
    var isPrime: Bool { self > 1 && !(2..<self).contains { self % $0 == 0 } }
}
print((1...30).filter(\.isPrime))
let n = 12
print((2...n).contains { n % $0 == 5 }, (1..<4).contains(where: { $0 * $0 == 9 }), (1...3).contains(2))
struct Tile { var area: Double { 4 } }
let maybe: Tile? = Tile()
print(maybe.map { $0.area } ?? 0)
let k: Int? = 3
print(k.map { Double($0) * 1.5 } ?? 0)
