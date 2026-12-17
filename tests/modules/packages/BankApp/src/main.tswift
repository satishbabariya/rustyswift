import Bank

// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).
// Inherited designated and convenience inits, `required`, `try super.init`, an `open var`
// overridden with a computed property.

class Savings: Account {
    var rate = 2
    override func describe() -> String { "savings " + super.describe() + " @\(rate)%" }
    override var balance: Int {
        get { super.balance }
        set { super.balance = max(0, newValue) }
    }
}

class Bonus: Savings {
    override func describe() -> String { "bonus/" + super.describe() }
}

class Checked: Account {
    let limit: Int
    required init(owner: String) {
        limit = 10
        super.init(owner: owner)
    }
    init(owner: String, limit: Int) throws {
        self.limit = limit
        try super.init(owner: owner, start: limit)
    }
}

let s = Savings(owner: "ann")
s.balance = -5
s.balance += 7
let b = Bonus()
b.balance = 3
print(report(s), report(b))
do {
    let c = try Checked(owner: "cy", limit: 4)
    print(c.describe(), c.limit)
    let d = try Checked(owner: "dee", limit: -1)
    print(d.describe())
} catch {
    print("failed: \(error)")
}
print(total([s, b, Checked(owner: "eve")]))
