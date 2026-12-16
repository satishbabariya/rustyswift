func padRight(_ s: borrowing String, _ n: Int) -> String {
    s.count >= n ? copy s : s + String(repeating: " ", count: n - s.count)
}

func padLeft(_ s: borrowing String, _ n: Int) -> String {
    s.count >= n ? copy s : String(repeating: " ", count: n - s.count) + s
}

func statement(_ a: borrowing Account) {
    print("Statement for \(a.id) (\(a.owner), \(a.kind.rawValue))")
    for e in a.entries {
        print("  day " + padLeft(String(e.day), 2) + "  " + padRight(e.memo, 26) + padLeft(e.amount.description, 12) + padLeft(e.balance.description, 13))
    }
    print("  closing balance: \(a.balance)")
}

func summary(_ bank: borrowing Bank) {
    print("== \(bank.name), day \(bank.day) ==")
    for id in bank.ids() {
        let a = try! bank.account(id)
        let flag = a.frozen ? " [frozen]" : ""
        print(padRight(id, 6) + padRight(a.owner, 8) + padRight(a.kind.rawValue, 10) + padLeft(a.balance.description, 13) + flag)
    }
    print("total: \(bank.total)")
}
