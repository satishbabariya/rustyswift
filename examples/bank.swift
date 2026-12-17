// A small bank account simulation: ownership modes, labeled loops, repeat-while, typealias.

import Foundation

typealias AccountID = Int

public enum TransactionKind: Equatable {
    case deposit
    case withdrawal
    case transfer(to: AccountID)
}

@derive(Debug, Clone)
public struct Transaction {
    let kind: TransactionKind
    let amount: Int
}

public struct Account: CustomStringConvertible {
    public let id: AccountID
    var balance: Int = 0
    var history: [Transaction] = []

    public init(id: AccountID) {
        self.id = id
    }

    init?(id: AccountID, opening: Int) {
        guard opening >= 0 else { return nil }
        self.id = id
        self.balance = opening
    }

    public var description: String {
        "Account #\(id): \(balance)"
    }

    mutating func apply(_ t: consuming Transaction) -> Bool {
        switch t.kind {
        case .deposit:
            balance += t.amount
        case .withdrawal, .transfer:
            if t.amount > balance {
                return false
            }
            balance -= t.amount
        }
        history.append(t)
        return true
    }

    static func merge(_ a: consuming Account, into b: inout Account) {
        b.balance += a.balance
    }
}

func transfer(_ amount: Int, from source: inout Account, to target: inout Account) -> Bool {
    let out = Transaction(kind: .transfer(to: target.id), amount: amount)
    guard source.apply(out) else {
        return false
    }
    _ = target.apply(Transaction(kind: .deposit, amount: amount))
    return true
}

var alice = Account(id: 1)
var bob = Account(id: 2, opening: 100)!
_ = alice.apply(Transaction(kind: .deposit, amount: 50))
if transfer(30, from: &alice, to: &bob) {
    print("transferred; \(alice) and \(bob)")
}

var rounds = 0
repeat {
    rounds += 1
} while rounds < 3

outer: for i in 0..<3 {
    for j in 0..<3 {
        if i * j == 2 {
            break outer
        }
        if j > i { continue outer }
        print(i, j)
    }
}

let copyOfBob = copy bob
Account.merge(consume copyOfBob, into: &alice)
let total = alice.balance + bob.balance; print("total \(total)")
