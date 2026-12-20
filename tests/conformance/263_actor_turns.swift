// Actors serialize their state: each actor runs one task's code at a time, an `await` inside
// an actor method lets other calls in (reentrancy), and a `@globalActor` gives code in
// different types one shared queue; a function with an `isolated` parameter runs on that
// actor. The results here don't depend on scheduling.
actor Account {
    let name: String
    private(set) var balance: Int
    private(set) var history: [String] = []

    init(name: String, balance: Int) {
        self.name = name
        self.balance = balance
    }

    func deposit(_ amount: Int) {
        balance += amount
        history.append("+\(amount)")
    }

    func withdraw(_ amount: Int) -> Bool {
        guard balance >= amount else {
            history.append("refused \(amount)")
            return false
        }
        balance -= amount
        history.append("-\(amount)")
        return true
    }

    func transfer(_ amount: Int, to other: Account) async -> Bool {
        guard withdraw(amount) else { return false }
        await other.deposit(amount)
        return true
    }
}

@globalActor
actor Ledger {
    static let shared = Ledger()
}

@Ledger
enum Journal {
    static var lines: [String] = []
    static func note(_ s: String) { lines.append(s) }
}

@Ledger
func record(_ s: String) {
    Journal.note(s)
}

actor Counter {
    var value = 0
    func bump() -> Int {
        value += 1
        return value
    }
}

func settle(_ account: isolated Account, fee: Int) -> Int {
    if account.withdraw(fee) {
        account.deposit(1)
    }
    return account.balance
}

@main
struct Main {
    static func main() async {
        let a = Account(name: "a", balance: 100)
        let b = Account(name: "b", balance: 20)
        print(await a.transfer(30, to: b))
        print(await b.transfer(80, to: a))
        print(await b.transfer(50, to: a))
        print(await a.balance, await b.balance)
        print(await settle(a, fee: 10), await settle(b, fee: 10))
        print(await a.history)
        print(await b.history)

        let c = Counter()
        let total = await withTaskGroup(of: Int.self) { group in
            for _ in 0..<100 {
                group.addTask { await c.bump() }
            }
            var sum = 0
            for await x in group { sum += x }
            return sum
        }
        print(total, await c.value)

        await record("open")
        for i in 1...3 { await record("line \(i)") }
        await record("close")
        print(await Journal.lines)
    }
}
