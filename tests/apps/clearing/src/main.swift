// Opens accounts, streams a day's payment requests through the clearing house, fans out
// deposits and month-end settlement in task groups, and prints statements and the audit log.

func requests() -> AsyncStream<Request> {
    AsyncStream { continuation in
        let script: [Request] = [
            .deposit(id: 1, account: "A-1", amount: Cents(dollars: 250)),
            .transfer(id: 2, from: "A-1", to: "B-2", amount: Cents(dollars: 100, cents: 50)),
            .withdraw(id: 3, account: "B-2", amount: Cents(dollars: 500)),
            .transfer(id: 4, from: "C-3", to: "A-1", amount: Cents(dollars: 80)),
            .transfer(id: 5, from: "A-1", to: "Z-9", amount: Cents(dollars: 1)),
            .deposit(id: 6, account: "D-4", amount: Cents(0)),
            .freeze(id: 7, account: "D-4"),
            .transfer(id: 8, from: "B-2", to: "D-4", amount: Cents(dollars: 20)),
            .withdraw(id: 9, account: "C-3", amount: Cents(dollars: 40, cents: 5)),
            .transfer(id: 10, from: "B-2", to: "B-2", amount: Cents(dollars: 5)),
            .transfer(id: 11, from: "C-3", to: "B-2", amount: Cents(dollars: 30)),
        ]
        for r in script { continuation.yield(r) }
        continuation.finish()
    }
}

let house = ClearingHouse()
await house.open("A-1", owner: "Ada", opening: Cents(dollars: 100))
await house.open("B-2", owner: "Brook", opening: Cents(dollars: 50))
await house.open("C-3", owner: "Cyd", opening: Cents(dollars: 20), overdraft: Cents(dollars: 100))
await house.open("D-4", owner: "Dee", opening: Cents(dollars: 10))
print("opening total:", await house.totalDeposits())

print("== requests")
var failures: [Int: ClearingError] = [:]
for await request in requests() {
    let outcome = await house.apply(request)
    switch outcome.result {
    case .success(let note):
        print("ok  ", request, "->", note)
    case .failure(let e):
        failures[request.id] = e
        print("fail", request, "->", e)
    }
}
print("failed ids:", failures.keys.sorted())
if case .insufficientFunds(let account, _, let available)? = failures[3] {
    print("#3 was short; \(account) had \(available)")
}
print("#5 unknown account?", failures[5] == .unknownAccount("Z-9"))

print("== payroll (concurrent deposits)")
let payroll: [(String, Int)] = [("A-1", 1200), ("B-2", 950), ("C-3", 40)]
let paid = await withTaskGroup(of: Result<String, ClearingError>.self) { group in
    for (id, dollars) in payroll {
        group.addTask {
            do {
                try await house.account(id).deposit(Cents(dollars: dollars), memo: "payroll")
                return .success(id)
            } catch let e as ClearingError {
                return .failure(e)
            } catch {
                return .failure(.unknownAccount("?"))
            }
        }
    }
    var ok: [String] = []
    for await r in group {
        if case .success(let id) = r { ok.append(id) }
    }
    return ok.sorted()
}
print("paid:", paid.joined(separator: ", "))
print("total after payroll:", await house.totalDeposits())

print("== month end")
for rate in [-5, 125] {
    do {
        let settled = try await house.settleMonth(rateBasisPoints: rate, overdraftFee: Cents(dollars: 15))
        for (id, amount) in settled {
            print(id, amount.value >= 0 ? "+\(amount)" : "\(amount)")
        }
    } catch let e as ClearingError {
        print("settlement at \(rate) failed:", e)
    } catch {
        print("unexpected:", error)
    }
}

print("== statements")
for a in await house.allAccounts {
    print(await a.summary)
    for e in await a.entries {
        print("   ", e)
    }
}

print("== audit")
let log = await house.audit.all()
for line in log { print(line) }
print("processed \(await house.processed), audited \(await house.audit.count), failures \(await house.audit.failureCount)")
print("closing total:", await house.totalDeposits())

