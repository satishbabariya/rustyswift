// #211: operator functions whose operands are `borrowing` (binary, prefix, compound, == and <).
struct Money: Equatable, Comparable {
    var cents: Int
    var tags: [String]
    static func + (a: borrowing Money, b: borrowing Money) -> Money {
        Money(cents: a.cents + b.cents, tags: a.tags + b.tags)
    }
    static func * (a: borrowing Money, k: Int) -> Money {
        Money(cents: a.cents * k, tags: copy a.tags)
    }
    static prefix func - (a: borrowing Money) -> Money {
        Money(cents: -a.cents, tags: copy a.tags)
    }
    static func += (a: inout Money, b: borrowing Money) {
        a.cents += b.cents
        a.tags += b.tags
    }
    static func == (a: borrowing Money, b: borrowing Money) -> Bool {
        a.cents == b.cents
    }
    static func < (a: borrowing Money, b: borrowing Money) -> Bool {
        a.cents < b.cents
    }
}
let x = Money(cents: 250, tags: ["x"])
let y = Money(cents: 100, tags: ["y"])
let s = x + y
print(s.cents, s.tags, x.cents, y.tags)
print((x * 3).cents, (-y).cents, (x + x).tags)
var t = Money(cents: 1, tags: [])
t += x
t += y
print(t.cents, t.tags)
print(x == y, x == Money(cents: 250, tags: []), y < x, x < y, x >= y)
print([x, y, s].sorted().map { $0.cents })
