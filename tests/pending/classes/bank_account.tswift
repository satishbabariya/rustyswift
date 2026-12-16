// Two references to one account: a mutation through either is visible through both.

final class Account {
    let owner: String
    var balance: Int
    var history: [Int] = []

    init(owner: String, balance: Int) {
        self.owner = owner
        self.balance = balance
    }

    func deposit(_ amount: Int) {
        balance += amount
        history.append(amount)
    }

    func withdraw(_ amount: Int) -> Bool {
        guard amount <= balance else { return false }
        balance -= amount
        history.append(-amount)
        return true
    }
}

func transfer(_ amount: Int, from source: borrowing Account, to target: borrowing Account) -> Bool {
    guard source.withdraw(amount) else { return false }
    target.deposit(amount)
    return true
}

func run() {
    let alice = Account(owner: "Alice", balance: 100)
    let joint = copy alice
    let bob = Account(owner: "Bob", balance: 20)
    joint.deposit(50)
    print(alice.balance, joint.balance)
    print(transfer(120, from: alice, to: bob))
    print(transfer(500, from: joint, to: bob))
    print(alice.balance, bob.balance, alice.history)
    print(alice === joint, alice === bob, alice !== bob)
    print(ObjectIdentifier(alice) == ObjectIdentifier(joint))
    print(transfer(10, from: alice, to: joint), joint.balance, joint.history)
    print(bob)
}

run()
