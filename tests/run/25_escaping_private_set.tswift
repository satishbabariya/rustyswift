struct Counter {
    private(set) var value = 0
    public private(set) var label = "c"
    mutating func tick() { value += 1 }
}
func run(_ f: @escaping () -> Int) -> Int { f() }
var c = Counter()
c.tick()
print(c.value, c.label, run({ 4 }))
var handlers: [() -> Int] = []
for i in 1...3 { handlers.append({ i * 10 }) }
let copies = copy handlers
print(copies.map { $0() }, handlers.count)
struct Money { var cents: Int
    static func * (m: Money, k: Double) -> Money { Money(cents: Int(Double(m.cents) * k)) }
}
let m = Money(cents: 250)
print((m * 2).cents, m.cents)
