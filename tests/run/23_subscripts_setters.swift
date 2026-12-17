struct Matrix {
    let rows: Int
    let cols: Int
    var grid: [Double]
    init(rows: Int, cols: Int) {
        self.rows = rows
        self.cols = cols
        grid = Array(repeating: 0.0, count: rows * cols)
    }
    subscript(row: Int, col: Int) -> Double {
        get { grid[row * cols + col] }
        set { grid[row * cols + col] = newValue }
    }
}
struct Stack {
    var items: [String] = []
    subscript(i: Int) -> String { items[items.count - 1 - i] }
}
struct Temperature {
    var celsius: Double = 0
    var fahrenheit: Double {
        get { celsius * 9 / 5 + 32 }
        set(f) { celsius = (f - 32) * 5 / 9 }
    }
}
struct Account {
    var log: [String] = []
    var balance: Int = 0 {
        willSet { log.append("will set \(newValue)") }
        didSet {
            log.append("did set from \(oldValue) to \(balance)")
            if balance < 0 { balance = 0 }
        }
    }
    mutating func deposit(_ n: Int) {
        balance += n
    }
}
var m = Matrix(rows: 2, cols: 2)
m[0, 1] = 1.5
m[1, 0] = 2.5
m[1, 0] += 1
print(m[0, 1], m[1, 0], m[0, 0])
var s = Stack()
s.items.append("a")
s.items.append("b")
print(s[0], s[1])
var t = Temperature()
t.fahrenheit = 212
print(t.celsius, t.fahrenheit)
t.fahrenheit += 18
print(t.celsius)
var acct = Account()
acct.balance = 10
acct.deposit(5)
acct.balance = -3
print(acct.balance)
for line in acct.log { print(line) }
