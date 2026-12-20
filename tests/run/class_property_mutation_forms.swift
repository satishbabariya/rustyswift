// Mutating a class's stored struct/dictionary property: a `default:` subscript compound
// assignment, and a throwing mutating method called with `try`.
enum WalletError: Error { case insufficient(Int) }

struct Wallet {
    var balance: Int
    mutating func take(_ n: Int) throws -> Int {
        guard n <= balance else { throw WalletError.insufficient(balance) }
        balance -= n
        return n
    }
}

final class Account {
    var wallet = Wallet(balance: 100)
    var spent: [String: Int] = [:]

    func buy(_ what: String, _ cost: Int) throws {
        let got = try wallet.take(cost)
        spent[what, default: .zero] += got
    }
}

struct Order { var name: String; var total: Int }

let acct = Account()
for (w, c) in [("tea", 30), ("cake", 50), ("tea", 15), ("cake", 40)] {
    do {
        try acct.buy(w, c)
        print("bought", w)
    } catch WalletError.insufficient(let left) {
        print("cannot buy", w, "left", left)
    } catch {
        print("other")
    }
}
for k in acct.spent.keys.sorted() { print(k, acct.spent[k]!) }

// a compound assignment whose key and right-hand side read the same value
var byName: [String: Int] = [:]
let orders = [Order(name: "a", total: 3), Order(name: "b", total: 4), Order(name: "a", total: 5)]
for o in orders {
    byName[o.name, default: .zero] += o.total
}
print(byName.sorted { $0.key < $1.key })
