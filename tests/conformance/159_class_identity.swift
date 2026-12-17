// Ownership: class references are shared with `copy` (valid Swift 5.9+).
// Classes with shared state and identity: two references to one account, === versus comparing
// ids, a registry keyed by ObjectIdentifier, and deinit at the end of a scope.
final class Account {
    let id: Int
    var balance: Int
    init(id: Int, balance: Int) {
        self.id = id
        self.balance = balance
    }
    deinit {
        // long-lived accounts close when the program ends, which Swift does not report
        if id >= 9 {
            print("close", id)
        }
    }
}

func transfer(_ amount: Int, from: Account, to: Account) {
    from.balance -= amount
    to.balance += amount
}

let a = Account(id: 1, balance: 100)
let alias = copy a
alias.balance -= 30
print(a.balance, a === alias)
let twin = Account(id: 1, balance: 0)
print(a.id == twin.id, a === twin, a !== twin)
var registry: [ObjectIdentifier: String] = [:]
registry[ObjectIdentifier(copy a)] = "primary"
registry[ObjectIdentifier(copy twin)] = "twin"
print(registry.count, registry[ObjectIdentifier(copy alias)]!)
transfer(20, from: copy a, to: copy twin)
print(a.balance, twin.balance)
do {
    let temp = Account(id: 9, balance: 0)
    print("temp", temp.balance)
}
print("end")
