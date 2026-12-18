// Property wrappers: storage `_x` plus a computed `x` over its `wrappedValue`
@propertyWrapper
struct Clamped {
    private var value: Int
    let range: ClosedRange<Int>
    init(wrappedValue: Int, _ range: ClosedRange<Int>) {
        self.range = range
        value = min(max(wrappedValue, range.lowerBound), range.upperBound)
    }
    var wrappedValue: Int {
        get { value }
        set { value = min(max(newValue, range.lowerBound), range.upperBound) }
    }
}

@propertyWrapper
struct Trimmed {
    private var text = ""
    var wrappedValue: String {
        get { text }
        set { text = String(newValue.filter { $0 != " " }) }
    }
    init(wrappedValue: String) { self.wrappedValue = wrappedValue }
}

// a generic wrapper: `Logged<Int>`
@propertyWrapper
struct Logged<Value> {
    var log: [String] = []
    private var stored: Value
    init(wrappedValue: Value) { stored = wrappedValue }
    var wrappedValue: Value {
        get { stored }
        set { log.append("set \(newValue)"); stored = newValue }
    }
}

struct Thermostat {
    @Clamped(10...30) var target: Int = 20
    @Trimmed var label: String
    var room: String
}

var t = Thermostat(label: "living room", room: "A")
print(t.target, t.label, t.room)
t.target = 99
t.label = "a b c"
print(t.target, t.label)
var u = t
u.target = 0
print(t.target, u.target)
let w = Thermostat(target: 25, label: "x y", room: "B")
print(w.target, w.label, w.room)

final class Account {
    @Logged var balance: Int
    @Clamped(0...5) var stars: Int = 3
    init(balance: Int) {
        self.balance = balance
    }
    func deposit(_ n: Int) { balance += n }
    var history: [String] { _balance.log }
}
let a = Account(balance: 10)
a.deposit(5)
a.deposit(1)
a.stars = 9
print(a.balance, a.stars, a.history)

// a projected value: `$name` is the wrapper's `projectedValue`
@propertyWrapper
struct Validated<Value> {
    private var value: Value
    private(set) var projectedValue: Bool = true
    let check: (Value) -> Bool
    init(wrappedValue: Value, _ check: @escaping (Value) -> Bool) {
        self.check = check
        value = wrappedValue
        projectedValue = check(wrappedValue)
    }
    var wrappedValue: Value {
        get { value }
        set { value = newValue; projectedValue = check(newValue) }
    }
}
struct Form {
    @Validated({ $0.count >= 3 }) var name: String = "al"
    @Validated({ $0 > 0 }) var age: Int = 5
    func report() -> String { "\(name) \($name) \(age) \($age)" }
}
var f = Form()
print(f.report())
f.name = "alice"; f.age = -1
print(f.$name, f.$age, f.report())
