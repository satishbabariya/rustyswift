// Expected output written by hand from Swift's semantics (no Swift toolchain is available, #5).

// computed properties: overrides, `super.p` reads and writes
class Rect {
    var width = 1
    var height = 1
    var area: Int {
        get { width * height }
        set { height = newValue / width }
    }
    init(width: Int, height: Int) {
        self.width = width
        self.height = height
    }
    func describe() -> String { "\(width)x\(height) area \(area)" }
}

class Padded: Rect {
    override var area: Int {
        get { super.area + 10 }
        set { super.area = newValue - 10 }
    }
}

class Tripled: Padded {
    override var area: Int {
        get { super.area * 3 }
        set { super.area = newValue / 3 }
    }
    func grow() {
        super.area += 30
        super.width = 2
    }
}

let p = Padded(width: 2, height: 3)
print(p.describe())
p.area = 30
print(p.describe())

let t = Tripled(width: 1, height: 2)
print(t.area)
t.grow()
print(t.describe())

let shapes: [Rect] = [Rect(width: 2, height: 2), copy p, copy t]
for s in borrow shapes {
    print(s.area)
}

// stored properties overridden with observers, or with a computed getter and setter
class Account {
    var balance: Int
    var owner = "nobody"
    init(balance: Int) {
        // the class's own initializer sets the storage: no observers run
        self.balance = balance
        self.balance += 0
    }
    convenience init() { self.init(balance: 0) }
    func deposit(_ n: Int) { balance += n }
}

class Audited: Account {
    override var balance: Int {
        willSet { print("audit: \(balance) -> \(newValue)") }
        didSet(previous) { print("audit: was \(previous)") }
    }
}

class Loud: Audited {
    override var balance: Int {
        didSet { print("LOUD: \(oldValue) -> \(balance)") }
    }
    override var owner: String {
        get { super.owner.uppercased() }
        set { super.owner = newValue + "!" }
    }
}

let a = Audited(balance: 10)
a.deposit(5)
print(a.balance)

let l = Loud()
l.deposit(1)
l.owner = "ann"
print(l.owner, l.balance)

let accounts: [Account] = [copy a, copy l]
for x in borrow accounts {
    x.balance -= 1
}
print(accounts.map { $0.balance })

// static members through the chain, and `final` members
class Unit {
    static var made = 0
    static let symbol = "u"
    static func label(_ n: Int) -> String { "\(n)\(symbol)" }
    init() { Unit.made += 1 }
    final func id() -> String { "unit #\(Unit.made)" }
}

class Meter: Unit {
    static func describe() -> String { label(made) + " via " + symbol }
    func twice() -> String { Self.label(2) + Meter.symbol }
}

let m = Meter()
print(Meter.describe(), m.twice(), m.id())
Meter.made += 10
print(Unit.made, Meter.label(3))
