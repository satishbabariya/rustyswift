// Untyped throws, do/catch with patterns, try?, try!.
enum BankError: Error {
    case insufficientFunds(needed: Int)
    case accountClosed
    case invalidAmount(Int)
}

struct Account {
    var balance: Int
    var open = true

    mutating func withdraw(_ amount: Int) throws -> Int {
        guard open else { throw BankError.accountClosed }
        guard amount > 0 else { throw BankError.invalidAmount(amount) }
        guard amount <= balance else {
            throw BankError.insufficientFunds(needed: amount - balance)
        }
        balance -= amount
        return balance
    }
}

var acct = Account(balance: 100)
do {
    print(try acct.withdraw(30))
    print(try acct.withdraw(100))
    print("not reached")
} catch BankError.insufficientFunds(let needed) {
    print("short by \(needed)")
} catch {
    print("other: \(error)")
}

do {
    _ = try acct.withdraw(-5)
} catch BankError.invalidAmount(let a) {
    print("invalid amount \(a)")
} catch {
    print("unexpected")
}

acct.open = false
do {
    _ = try acct.withdraw(1)
} catch {
    print("error: \(error)")
}
let r = try? acct.withdraw(1)
print(r)
acct.open = true
print(try? acct.withdraw(10))
print((try? acct.withdraw(1000)) == nil)

func parse(_ s: String) throws -> Int {
    guard let n = Int(s) else { throw BankError.invalidAmount(-1) }
    return n
}

func sum(_ a: String, _ b: String) throws -> Int {
    try parse(a) + parse(b)
}

print(try sum("4", "5"))
do {
    _ = try sum("4", "x")
} catch {
    print("caught \(error)")
}
print(try! parse("77"))
