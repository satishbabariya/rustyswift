// A compound operator function on a class value stored in a class's property: get, apply, set
// (`w.m += x`), as for a property with a setter.
class Money {
    let cents: Int
    init(cents: Int) { self.cents = cents }
    static func += (a: inout Money, b: Money) { a = Money(cents: a.cents + b.cents) }
    static func -= (a: inout Money, b: Int) { a = Money(cents: a.cents - b) }
}
final class Coin: Money {}
final class Wallet {
    var m = Money(cents: 1)
    var all: [Money] = [Money(cents: 10)]
    func add(_ x: Money) { m += x; self.m += x }
}
let w = Wallet()
w.m += Money(cents: 2)
w.m -= 1
w.add(Coin(cents: 5))
w.all[0] += w.m
print(w.m.cents, w.all[0].cents)
struct Purse { var m = Money(cents: 3) }
var p = Purse()
p.m += Money(cents: 4)
print(p.m.cents)
