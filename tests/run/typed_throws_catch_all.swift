// #131: a `do` whose body only calls `throws(E)` functions catches an `E`
enum BankError: Error {
    case insufficient(need: Int)
    case frozen
}
enum ParseError: Error {
    case bad
}

struct Account {
    var balance: Int
    mutating func withdraw(_ n: Int) throws(BankError) -> Int {
        if balance < 0 { throw .frozen }
        if n > balance { throw .insufficient(need: n - balance) }
        balance -= n
        return balance
    }
}

func parse(_ s: String) throws(ParseError) -> Int {
    guard let n = Int(s) else { throw .bad }
    return n
}

func untyped(_ n: Int) throws -> Int {
    if n < 0 { throw ParseError.bad }
    return n
}

var acct = Account(balance: 10)
for amount in [3, 20] {
    do {
        print(try acct.withdraw(amount))
    } catch {
        switch error {
        case .insufficient(let need): print("need", need)
        case .frozen: print("frozen")
        }
    }
}
acct.balance = -1
do {
    _ = try acct.withdraw(1)
} catch let e {
    if case .frozen = e { print("frozen account") }
}
do {
    print(try parse("12") + 1)
    print(try parse("x"))
} catch {
    print(error == .bad)
}
do {
    print(try untyped(4))
    print(try untyped(-1))
} catch {
    print("untyped:", error)
}
