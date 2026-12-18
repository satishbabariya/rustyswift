// an annotated `let` closure that changes what it captures borrows them, as in Swift
var counter = 0
let incr: () -> Int = { counter += 1; return counter }
_ = incr()
_ = incr()
print("counter", counter)

func collect() -> [String] {
    var log: [String] = []
    let note: (String, Int) -> Void = { msg, n in log.append("\(msg)#\(n)") }
    note("a", 1)
    note("b", 2)
    return log
}
print(collect())

var total = 0
let add: (Int) -> Void = { total += $0 }
for i in 1...4 { add(i) }
print(total)
