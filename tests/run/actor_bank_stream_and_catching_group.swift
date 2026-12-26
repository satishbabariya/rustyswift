actor BankAccount {
    let id: String; private(set) var balance: Int
    private var history: [Int] = []
    init(id: String, balance: Int) { self.id = id; self.balance = balance }
    func deposit(_ x: Int) { balance += x; history.append(x) }
    func withdraw(_ x: Int) throws -> Int { guard x <= balance else { throw Err.insufficient(balance) }; balance -= x; history.append(-x); return balance }
    var count: Int { history.count }
    enum Err: Error { case insufficient(Int) }
}
func transfer(_ amt: Int, from a: BankAccount, to b: BankAccount) async -> Bool {
    do { _ = try await a.withdraw(amt); await b.deposit(amt); return true } catch { return false }
}
func ticker(_ n: Int) -> AsyncStream<Int> {
    AsyncStream { cont in for i in 1...n { cont.yield(i * i) }; cont.finish() }
}
@MainActor func main() async {
    let a = BankAccount(id: "a", balance: 100), b = BankAccount(id: "b", balance: 0)
    await withTaskGroup(of: Bool.self) { g in
        for _ in 0..<10 { g.addTask { await transfer(15, from: a, to: b) } }
        var ok = 0; for await r in g where r { ok += 1 }
        print("ok transfers", ok)
    }
    print(await a.balance, await b.balance, await a.count + b.count)
    var sum = 0
    for await v in ticker(5) { sum += v }
    print("stream sum", sum)
    let t = Task { () -> Int in try await Task.sleep(nanoseconds: 1_000); return 42 }
    print(try! await t.value)
    let results = await withThrowingTaskGroup(of: Int.self) { g -> [Int] in
        for i in 1...3 { g.addTask { if i == 2 { throw BankAccount.Err.insufficient(i) }; return i } }
        var out: [Int] = []
        do { for try await v in g { out.append(v) } } catch { out.append(-1) }
        return out.sorted()
    }
    print(results.contains(-1))
}
await main()
