// #267: a stored property typed by a static member of a type declared later in the file.
final class Account {
    private(set) var balance = Money.zero
    var limit = Money.standardLimit
    var history = Ledger.empty
    func add(_ m: Money) { balance = Money(cents: balance.cents + m.cents) }
}
struct Money: Copyable {
    let cents: Int
    static let zero = Money(cents: 0)
    static var standardLimit: Money { Money(cents: 500) }
}
struct Ledger {
    var entries: [Int]
    static let empty = Ledger(entries: [])
}
let a = Account()
a.add(Money(cents: 250))
print(a.balance.cents, a.limit.cents, a.history.entries.count)
