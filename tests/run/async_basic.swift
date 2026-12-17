// Top-level `await` runs on the executor; `await` covers its whole operand.
func double(_ x: Int) async -> Int {
    return x * 2
}

func sum(_ xs: [Int]) async -> Int {
    var total = 0
    for x in xs {
        total += await double(x)
    }
    return total
}

struct Counter {
    var n = 0
    mutating func bump(by k: Int) async -> Int {
        n += await double(k)
        return n
    }
}

class Ledger {
    var balance = 0
    var entries: [String] = []
    func deposit(_ x: Int) async {
        balance += await double(x)
        entries.append("+\(await double(x))")
    }
    func report() async -> String {
        "\(entries.count) entries, balance \(balance + (await double(0)))"
    }
}

print(await double(21))
print(await double(2) + double(3))
print(await sum([1, 2, 3]))

var c = Counter()
_ = await c.bump(by: 1)
print(await c.bump(by: 5))

let ledger = Ledger()
await ledger.deposit(5)
await ledger.deposit(7)
print(ledger.balance, ledger.entries)
print(await ledger.report())
